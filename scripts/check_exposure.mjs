#!/usr/bin/env node
/** Compare the light in the studio's photographs with geometry, on the real FrankenThreeD GPU renderer.
 * node scripts/check_exposure.mjs
 * Install playwright-core under out/vis. Use CHROMIUM_PATH for a different browser.
 */
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {mkdtemp,writeFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {tmpdir} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const root=fileURLToPath(new URL('../',import.meta.url));
const {chromium}=createRequire(path.join(root,'out/vis/package.json'))('playwright-core');
// The studio page needs something to serve. The scenes below replace it.
const stub=path.join(await mkdtemp(path.join(tmpdir(),'fp-exposure-')),'stub.obj');
await writeFile(stub,'# coordinates in metres\nv 0 0 0\nv .1 0 0\nv 0 .1 .1\nf 1 2 3\n');
const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),stub],{stdio:['ignore','pipe','inherit']});

/** Runs in the page. Photograph boxes on level ground from straight above and return one row of light. */
async function row({boxes,lamps,sky,count,span,finish,slide,skin,paint,wet,radius=.15}) {
  const T=await import('three/webgpu');
  const {createStudio}=await import('/scene.mjs');
  const {createExposure}=await import('/exposure.mjs');
  const errors=[],size=512;
  const canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer}=await createStudio(canvas,new URLSearchParams('photo&staging=none'),e=>errors.push(e));
  const scene=new T.Scene();
  scene.background=new T.Color(0);
  const material=skin?new T.MeshPhysicalMaterial({color:0x808080,roughness:1,specularIntensity:0}):finish?new T.MeshStandardMaterial({color:0x808080,roughness:.63}):new T.MeshLambertMaterial({color:0x808080});
  if(paint){
    material.map=new T.DataTexture(new Uint8Array(paint),2,1);
    material.map.colorSpace=T.SRGBColorSpace;
    material.map.needsUpdate=true;
  }
  const ground=new T.Mesh(new T.PlaneGeometry(2,2).rotateX(-Math.PI/2),material);
  ground.receiveShadow=true;
  scene.add(ground);
  for(const {size:[x,y,z],at} of boxes){
    const box=new T.Mesh(new T.BoxGeometry(x,y,z),material);
    box.position.set(...at);
    box.castShadow=box.receiveShadow=true;
    scene.add(box);
  }
  if(wet){
    const ball=new T.Mesh(new T.SphereGeometry(.01,128,64),
      new T.MeshPhysicalMaterial({color:0,roughness:.19,clearcoat:.31,clearcoatRoughness:.15}));
    // Highlights are not widened on a material with a map of its roughness.
    if(wet==='mapped'){
      ball.material.roughnessMap=new T.DataTexture(new Uint8Array([255,255,255,255]),1,1);
      ball.material.roughnessMap.needsUpdate=true;
    }
    ball.position.y=.01;
    scene.add(ball);
  }
  // A black sheet on the ground whose edge slides across the middle while the shutter is open.
  const sheet=slide&&new T.Mesh(new T.BoxGeometry(.2,.0002,.2),new T.MeshBasicMaterial({color:0}));
  if(sheet)scene.add(sheet);
  const pose=sheet?s=>{sheet.position.set((s-.5)*slide-.1,.0001,0);return 1;}:undefined;
  const camera=new T.PerspectiveCamera(2*Math.atan(span/2)*180/Math.PI,1,.05,3);
  camera.position.set(0,1,0);
  camera.up.set(0,0,-1);
  camera.lookAt(0,0,0);
  camera.updateMatrixWorld();
  const {photograph,read,resize,bare}=await createExposure(renderer,canvas);
  resize(size,size);
  if(finish==='bare'||skin||wet)bare(scene);
  const taken=await photograph({scene,camera,aim:new T.Vector3(),radius,reach:1.5,lamps,sky,count,pose,
    skins:skin==='spread'?[material]:[]});
  const light=await read();
  if(errors.length)throw Error(errors.join('\n'));
  const [red,green,blue]=[0,1,2].map(c=>Array.from({length:size},(_,i)=>light[4*(size/2*size+i)+c]));
  return {taken,albedo:material.color.g,light:green,red,blue};
}

const results=[];
function record(name,measured,expected,limit) {
  results.push({name,measured:+measured.toPrecision(4),expected:+expected.toPrecision(4),limit,
    ok:Math.abs(measured-expected)<=limit});
}

let browser;
try {
  const [line]=await once(server.stdout,'data');
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run']});
  const page=await browser.newPage({viewport:{width:640,height:640}});
  page.on('pageerror',e=>console.error(e.message));
  await page.goto(String(line).trim());
  await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:60000});
  const dark={lux:0,above:0xffffff,below:0xffffff},lamp={at:[0,1,1e-4],half:[.15,.15],round:true,lux:1,color:0xffffff};
  const centre=l=>l.slice(252,260).reduce((a,b)=>a+b)/8;

  // A matte surface returns albedo/pi of the light that falls on it, from a lamp or from the sky.
  let shot=await page.evaluate(row,{boxes:[],lamps:[lamp],sky:dark,count:128,span:.1});
  const open=shot.albedo/Math.PI;
  // Points away from the centre of the lamp are farther off and shine at a slant.
  record('open ground under a lamp',centre(shot.light)/open,1/(1+.15**2),.01);
  shot=await page.evaluate(row,{boxes:[],lamps:[],sky:{...dark,lux:1},count:512,span:.1});
  record('open ground under the sky',centre(shot.light)/open,1,.01);

  // Plain plastic has to come out plain. Without `bare` the renderer grows grain on it.
  const grain=async finish=>{
    const l=(await page.evaluate(row,{boxes:[],lamps:[lamp],sky:dark,count:64,span:.1,finish})).light;
    return l.slice(1).reduce((sum,v,i)=>sum+Math.abs(v-l[i]),0)/l.reduce((a,b)=>a+b);
  };
  record('grain on plain plastic',await grain('bare'),0,.0005);
  assert(await grain('plain')>.0005,'the grain of the renderer went unnoticed');

  // A wet black ball mirrors an even sky evenly, and not as one dot for each lamp that stands for the sky.
  const dots=async wet=>{
    const l=(await page.evaluate(row,{boxes:[],lamps:[],sky:{...dark,lux:8},count:128,span:.01,wet})).light;
    const mean=l.reduce((a,b)=>a+b)/l.length;
    return Math.sqrt(l.reduce((sum,v)=>sum+(v/mean-1)**2,0)/l.length);
  };
  record('unevenness of the sky on a wet ball',await dots('plain'),0,.1);
  const mapped=await dots('mapped');
  assert(mapped>.3,'separate lamps on a wet ball went unnoticed: '+mapped);

  // An edge under a disc lamp 300 mm wide and 1 m away. Its shadow fades across width*h/(1-h).
  // The part of a disc beyond a chord gives the light at each point of the fade.
  const seen=x=>{const c=Math.max(-1,Math.min(1,x));return .5+(c*Math.sqrt(1-c*c)+Math.asin(c))/Math.PI;};
  const chord=level=>{let low=-1,high=1;for(let i=0;i<60;i++){const x=(low+high)/2;if(seen(x)<level)low=x;else high=x;}return low;};
  // The last run has a lamp a third smaller. It has to miss the limit.
  for(const [h,size] of [[.01,1],[.02,1],[.04,1],[.02,.67]]){
    const width=.3*h/(1-h),span=4*width;
    shot=await page.evaluate(row,{boxes:[{size:[.12,.001,.12],at:[-.06,h-.0005,0]}],lamps:[{...lamp,half:lamp.half.map(r=>r*size)}],sky:dark,count:512,span});
    // From above the plate hides the darker half of the fade.
    const l=shot.light,top=l.slice(-40).reduce((a,b)=>a+b)/40;
    const reach=level=>{let i=l.length-1;while(i>0&&l[i-1]>=level*top)i--;return 1000*span*(i/l.length-.5);};
    const measured=reach(.95)-reach(.6),expected=500*width*(chord(.95)-chord(.6));
    if(size===1)record(`fade below an edge ${h*1000} mm up, from 60 to 95 percent, mm`,measured,expected,.1*expected);
    else assert(Math.abs(measured-expected)>.1*expected,'a smaller lamp passed as the full one');
  }

  // The light behind a sliding edge rises evenly over the distance that it covers.
  const slide=.02;
  shot=await page.evaluate(row,{boxes:[],lamps:[lamp],sky:dark,count:512,span:.04,slide});
  const lit=shot.light.slice(-40).reduce((a,b)=>a+b)/40,first=level=>shot.light.findIndex(v=>v>=level*lit)*40/512;
  record('blur of an edge that slides 20 mm, from 10 to 90 percent, mm',first(.9)-first(.1),16,.4);

  // The middle of a slot as deep as it is wide sees the sine of its half angle of an even sky.
  const wall=.05,gap=.01,z=.2;
  shot=await page.evaluate(row,{boxes:[-1,1].map(s=>({size:[wall,gap,z],at:[s*(wall+gap)/2,gap/2,0]})),lamps:[],
    sky:{...dark,lux:1},count:1024,span:.02});
  record('light at the bottom of a slot 10 mm deep and wide',centre(shot.light)/open,Math.sin(Math.atan(.5)),.05);
  // The sharp shadow of a skin plate 20 mm above skin. Light from the bright side seeps under the edge.
  // Expected is a step under Burley's profile: a photon that travels r in a random direction crosses the edge or not.
  const seep=d=>{
    const n=4000,r=Array.from({length:n},(_,i)=>{
      let low=0,high=60*d;
      for(let k=0;k<50;k++){const m=(low+high)/2;if(1-.25*Math.exp(-m/d)-.75*Math.exp(-m/3/d)<(i+.5)/n)low=m;else high=m;}
      return low;
    });
    return x=>r.reduce((sum,q)=>sum+1-Math.acos(Math.max(-1,Math.min(1,x/q)))/Math.PI,0)/n;
  };
  const skin={boxes:[{size:[.02,.002,.04],at:[-.02,.019,0]}],lamps:[{...lamp,at:[-.5,1,1e-4],half:[5e-4,5e-4]}],sky:dark,count:64,span:.016,radius:.04};
  const sharp=await page.evaluate(row,{...skin,skin:'dry'}),soft=await page.evaluate(row,{...skin,skin:'spread'});
  for(const [colour,key,d] of [['red','red',.51],['green','light',.23],['blue','blue',.18]]){
    const step=sharp[key],low=step.slice(0,60).reduce((a,b)=>a+b)/60,high=step.slice(-60).reduce((a,b)=>a+b)/60;
    const edge=step.findLastIndex(v=>v<(low+high)/2)+.5,lit=seep(d);
    const expected=step.map((_,i)=>lit(1000*skin.span*(i-edge)/step.length));
    const error=row=>Math.sqrt(row.reduce((sum,v,i)=>sum+((v-low)/(high-low)-expected[i])**2,0)/row.length);
    record(`error of the ${colour} light under the edge of a shadow on skin`,error(soft[key]),0,.015);
    assert(error(step)>.03,'skin without scattering passed as skin');
  }
  // Light spreads, the colours of the skin do not. Under even light a brown patch keeps its sharp edge.
  // The lamp is bright because frames pass the canvas in steps of 3 percent where they are darkest.
  // One percent of red remains. A second bounce inside rough skin takes its colour twice, which `colour` leaves out.
  const painted={...skin,boxes:[],lamps:[{...skin.lamps[0],lux:16}],paint:[205,150,120,255,70,38,24,255]};
  const before=await page.evaluate(row,{...painted,skin:'dry'}),after=await page.evaluate(row,{...painted,skin:'spread'});
  for(const [colour,key] of [['red','red'],['green','light'],['blue','blue']]){
    assert(before[key][100]>2*before[key][400],'the patch was not painted');
    record(`largest change of ${colour} at the edge of a painted patch`,Math.max(...after[key].map((v,i)=>Math.abs(v/before[key][i]-1))),0,.02);
  }
  const mean=l=>l.slice(-60).reduce((a,b)=>a+b)/60;
  record('light on open skin after spreading',mean(soft.light)/mean(sharp.light),1,.01);
  console.log(JSON.stringify({ok:results.every(r=>r.ok),adapter:await page.evaluate(()=>window.study.first.adapter),results},null,2));
  assert(results.every(r=>r.ok));
} finally {
  await browser?.close();
  server.kill();
}
