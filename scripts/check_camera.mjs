#!/usr/bin/env node
/** Compare what `--camera` does to a photograph with formulas, on the GPU: glare, sharpness, corners and noise.
 * node scripts/check_camera.mjs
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
const stub=path.join(await mkdtemp(path.join(tmpdir(),'fp-camera-')),'stub.obj');
await writeFile(stub,'# coordinates in metres\nv 0 0 0\nv .1 0 0\nv 0 .1 .1\nf 1 2 3\n');
const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),stub],{stdio:['ignore','pipe','inherit']});

/** Runs in the page. Measures charts whose light is known exactly. */
async function charts() {
  const {createCamera,settings}=await import('/camera.mjs');
  const device=await (await navigator.gpu.requestAdapter()).requestDevice(),errors=[];
  device.onuncapturederror=e=>errors.push(e.error.message);
  const record=createCamera(device),width=480,height=640,count=width*height;
  const buffer=()=>device.createBuffer({size:16*count,usage:GPUBufferUsage.STORAGE|GPUBufferUsage.COPY_DST|GPUBufferUsage.COPY_SRC});
  const light=buffer(),spare=[buffer(),buffer(),buffer()];
  const silent=c=>({...c,slope:[0,0,0],floor:[0,0,0]}),narrow=.01;
  async function take(chart,camera,{fov=narrow,exposure=2,seed=1}={}) {
    const data=new Float32Array(4*count);
    for(let y=0;y<height;y++)for(let x=0;x<width;x++)data.fill(chart(x,y),4*(y*width+x),4*(y*width+x)+3);
    device.queue.writeBuffer(light,0,data);
    record({light,spare,width,height,fov,exposure,seed,camera});
    const copy=device.createBuffer({size:16*count,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST});
    const encoder=device.createCommandEncoder();
    encoder.copyBufferToBuffer(spare[0],0,copy,0,16*count);
    device.queue.submit([encoder.finish()]);
    await copy.mapAsync(GPUMapMode.READ);
    const out=new Float32Array(copy.getMappedRange().slice(0));
    copy.destroy();
    return (x,y,c=1)=>out[4*(y*width+x)+c];
  }
  const mean=(f,c=1)=>{let s=0;for(let y=0;y<height;y++)for(let x=0;x<width;x++)s+=f(x,y,c);return s/count;};
  const out={},camera=settings({height,fov:26,aperture:.0035,iso:800});
  out.camera=camera;

  // A small lamp near the border. All of its light must stay in the picture.
  const lamp=(x,y)=>Math.hypot(x-40,y-30)<9?50:.02;
  out.kept=mean(await take(lamp,silent(camera)))/mean(lamp);

  // A black disc on white. In its middle there is only scattered light: whatever a spot of light sends farther than its rim.
  const r=60,disc=(x,y)=>Math.hypot(x+.5-width/2,y+.5-height/2)<r?0:1;
  const veiled=async glare=>{const f=await take(disc,silent({...camera,glare}));return (f(width/2,height/2)+f(width/2-1,height/2-1))/2;};
  out.veil=await veiled(camera.glare);
  out.veilExpected=camera.glare*(.25*Math.exp(-.5*(r/(.01*height))**2)+.35*Math.exp(-.5*(r/(.05*height))**2)+.4*(1-Math.PI*r*r/count));
  out.veilPlanted=await veiled(0);

  // A slanted edge, as in ISO 12233. Its rows show the same step at ten places inside a pixel.
  async function edge(resolved) {
    const c={...settings({height,fov:26,iso:800,resolved,glare:0})},slope=.1,at=y=>width/2+slope*(y-height/2);
    const f=await take((x,y)=>Math.min(1,Math.max(0,x+1-at(y))),silent(c)),bins=Array.from({length:240},()=>[0,0]);
    for(let y=height/2-150;y<height/2+150;y++)for(let x=width/2-40;x<width/2+40;x++){
      const b=Math.round((x+.5-at(y))*10)+120;
      if(b>=0&&b<240){bins[b][0]+=f(x,y);bins[b][1]++;}
    }
    const step=bins.map(([s,n])=>s/n),line=step.slice(1).map((v,i)=>v-step[i]);
    const kept=q=>{let a=0,b=0,s=0;line.forEach((v,i)=>{s+=v;a+=v*Math.cos(2*Math.PI*q*i/10);b+=v*Math.sin(2*Math.PI*q*i/10);});return Math.hypot(a,b)/s;};
    let q=.005;
    while(kept(q)>.5&&q<.5)q+=.0005;
    return {stated:c.resolution,measured:q};
  }
  out.edges=[await edge(3),await edge(6)];

  // Corners, from the angle at which light arrives there.
  const fov=40,even=await take(()=>1,silent(camera),{fov}),t=Math.tan(fov*Math.PI/360)/height;
  out.corner=even(0,0);
  out.cornerExpected=(1+(t*(width-1))**2+(t*(height-1))**2)**-2;

  // Eight stripes of even light. The blur would mix their borders, so measure inside.
  const levels=[0,.02,.05,.1,.2,.4,.7,1],wide=width/8,stripes=x=>levels[Math.floor(x/wide)]/2;
  const noisy=await take(stripes,{...camera,glare:0});
  out.noise=[0,1,2].flatMap(c=>levels.map((level,k)=>{
    let n=0,s=0,q=0;
    for(let y=0;y<height;y++)for(let x=k*wide+4;x<(k+1)*wide-4;x++){const v=2*noisy(x,y,c);n++;s+=v;q+=v*v;}
    const m=s/n;
    return {channel:c,level,mean:m,variance:q/n-m*m,expected:camera.slope[c]*level+camera.floor[c],n};
  }));
  // Neighbours, colours and other pictures must not share their noise.
  const again=await take(stripes,{...camera,glare:0}),other=await take(stripes,{...camera,glare:0},{seed:2});
  const x0=5*wide+4,x1=6*wide-5;
  function alike(f,g){let ab=0,aa=0,bb=0;for(let y=0;y<height-1;y++)for(let x=x0;x<x1;x++){const a=f(x,y)-.2,b=g(x,y)-.2;ab+=a*b;aa+=a*a;bb+=b*b;}return ab/Math.sqrt(aa*bb);}
  let same=true;
  for(let y=0;y<height;y++)for(let x=0;x<width;x++)if(again(x,y)!==noisy(x,y))same=false;
  out.same=same;
  out.alike={other:alike(noisy,other),right:alike(noisy,(x,y)=>noisy(x+1,y)),below:alike(noisy,(x,y)=>noisy(x,y+1)),red:alike(noisy,(x,y)=>noisy(x,y,0))};
  if(errors.length)throw Error(errors.join('\n'));
  return {out,adapter:device.adapterInfo?.architecture};
}

/** Runs in the page. The same box with and without a camera. */
async function pictures() {
  const T=await import('three/webgpu'),{createStudio}=await import('/scene.mjs'),{createExposure}=await import('/exposure.mjs');
  const errors=[],canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer}=await createStudio(canvas,new URLSearchParams('photo&staging=none'),e=>errors.push(e));
  const scene=new T.Scene();
  scene.background=new T.Color(0);
  const box=new T.Mesh(new T.BoxGeometry(.1,.1,.1,7,7,7),new T.MeshLambertMaterial({color:0x808080}));
  box.castShadow=box.receiveShadow=true;
  scene.add(box);
  const camera=new T.PerspectiveCamera(26,1,.05,3);
  camera.position.set(.3,.3,.5);
  camera.lookAt(0,0,0);
  camera.updateMatrixWorld();
  const {photograph,read,resize}=await createExposure(renderer,canvas);
  resize(256,256);
  const setup={scene,camera,aim:new T.Vector3(),radius:.1,lamps:[{at:[0,1,1],half:[.2,.2],lux:3,color:0xffffff}],sky:{lux:.5,above:0xffffff,below:0xffffff},count:32,lens:.0035,distance:.65};
  const plain=await photograph(setup),before=await read(),taken=await photograph({...setup,iso:3200,seed:4}),after=await read(),finished=await read(true);
  if(errors.length)throw Error(errors.join('\n'));
  const far=(a,b)=>{let d=0;for(let i=0;i<a.length;i++)d=Math.max(d,Math.abs(a[i]-b[i]));return d;};
  return {off:plain.camera,on:taken.camera,untouched:far(before,after),changed:far(after,finished),brightest:before.reduce((a,b)=>Math.max(a,b))};
}

let browser;
try {
  const [url]=await once(server.stdout,'data').then(([d])=>String(d).trim().split('\n'));
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const open=async work=>{const page=await browser.newPage();await page.goto(url,{waitUntil:'domcontentloaded'});await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:60000});return page.evaluate(work);};
  const [{out,adapter},shots]=await Promise.all([open(charts),open(pictures)]);
  const results=[],record=(what,value,expected,tolerance)=>results.push({what,value,expected,tolerance,ok:Math.abs(value-expected)<=tolerance});
  record('light kept in the picture',out.kept,1,.005);
  record('scattered light in a black disc on white',out.veil,out.veilExpected,.02*out.veilExpected);
  record('the same without glare must fail',+(Math.abs(out.veilPlanted-out.veilExpected)>.02*out.veilExpected),1,0);
  for(const {stated,measured} of out.edges)record('cycles per pixel at half contrast, slanted edge',measured,stated,.05*stated);
  record('light in the corner',out.corner,out.cornerExpected,1e-3*out.cornerExpected);
  // Five standard errors of a variance from n samples, and of a mean.
  for(const {channel,level,mean,variance,expected,n} of out.noise){
    record('variance of '+'RGB'[channel]+' at '+level,variance,expected,5*expected*Math.sqrt(2/n));
    record('mean of '+'RGB'[channel]+' at '+level,mean,level,5*Math.sqrt(expected/n)+2e-6);
  }
  record('noise repeats for the same seed',+out.same,1,0);
  for(const [what,value] of Object.entries(out.alike))record('noise shared with '+what,value,0,.04);
  record('no camera unless asked for',+(shots.off===null&&shots.on?.iso===3200),1,0);
  record('measured light with and without a camera',shots.untouched,0,1e-3*shots.brightest);
  record('the finished picture differs from it',+(shots.changed>.01*shots.brightest),1,0);
  const ok=results.every(r=>r.ok);
  console.log(JSON.stringify({ok,adapter,camera:out.camera,edges:out.edges,shots,failed:results.filter(r=>!r.ok),results},null,2));
  assert(ok,'The camera does not do what it says');
} finally {
  await browser?.close();
  server.kill();
}
