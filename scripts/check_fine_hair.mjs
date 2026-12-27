#!/usr/bin/env node
/** Compare brows and lashes of the live view with the same hairs averaged over 64 places of the pixel grid, on the GPU:
 * how dark they are and how much they flicker. Widened hairs that nothing shows through must fail. Hairs that a face moves
 * have to be where its shapes put them. A hair seen from its back has to be as bright as from its front.
 * node scripts/check_fine_hair.mjs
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
import {footprint,lids,roles} from './fine_hair_cases.mjs';

const root=fileURLToPath(new URL('../',import.meta.url));
const {chromium}=createRequire(path.join(root,'out/vis/package.json'))('playwright-core');
const stub=path.join(await mkdtemp(path.join(tmpdir(),'fp-hair-')),'stub.obj');
await writeFile(stub,'# coordinates in metres\nv 0 0 0\nv .1 0 0\nv 0 .1 .1\nf 1 2 3\n');
const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),stub],{stdio:['ignore','pipe','inherit']});

/** Runs in the page. `crowd` hairs of 0.07 mm on a flat piece of skin, and one long hair that is no brow. */
async function field({crowd,parallel=false,samples=4,widthRule=samples}) {
  const T=await import('three/webgpu'),{createStudio}=await import('/scene.mjs'),{fineHair}=await import('/fine_hair.mjs');
  const errors=[],size=256,canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer}=await createStudio(canvas,new URLSearchParams('preset=parity&staging=none'),e=>errors.push(e));
  renderer.toneMapping=T.NoToneMapping;
  renderer.setSize(size,size,false);
  const skin=[.6,.4,.3],hair=[.05,.03,.02],scene=new T.Scene(),model=new T.Group();
  scene.background=new T.Color(0);
  scene.add(model);
  const paint=(name,geometry,colour)=>{
    const n=geometry.attributes.position.count;
    geometry.setAttribute('color',new T.BufferAttribute(new Float32Array(3*n).map((_,i)=>colour[i%3]),3));
    const mesh=new T.Mesh(geometry,new T.MeshBasicMaterial({vertexColors:true,side:T.DoubleSide}));
    mesh.material.name=name;
    mesh.name=name;
    model.add(mesh);
    return mesh;
  };
  paint('Epidermis',new T.PlaneGeometry(3,3,600,600),skin);
  for(const x of [-.03,.03])paint('Corneal film and sclera',new T.SphereGeometry(.001,8,6).translate(x,0,-.02),skin);
  // A fixed sequence of random numbers, so that every run draws the same hairs.
  let seed=7;
  const random=()=>(seed=(seed*16807)%2147483647)/2147483647;
  const points=[],index=[];
  const strand=(x,y,angle,length,width,steps=6)=>{
    const from=points.length/3,c=Math.cos(angle),s=Math.sin(angle);
    for(let j=0;j<=steps;j++)for(const side of [-1,1])
      points.push(x+(j/steps-.5)*length*c-side*width/2*s,y+(j/steps-.5)*length*s+side*width/2*c,.0005);
    for(let j=0;j<steps;j++){const k=from+2*j;index.push(k,k+1,k+2,k+1,k+3,k+2);}
  };
  // The parallel field is deliberately aligned. All the hairs enter or leave a row of samples at once.
  if(parallel) for(let i=0;i<crowd;i++)strand((i-(crowd-1)/2)*.0082,0,Math.PI/2,.0164,7e-5);
  else for(let i=0;i<crowd;i++)strand((random()-.5)*.02,(random()-.5)*.02,random()*Math.PI,.008,7e-5);
  const short=index.length;
  strand(.02,0,0,.05,7e-5);
  const geometry=new T.BufferGeometry();
  geometry.setAttribute('position',new T.BufferAttribute(new Float32Array(points),3));
  geometry.setAttribute('normal',new T.BufferAttribute(new Float32Array(points.length).map((_,i)=>+(i%3===2)),3));
  geometry.setIndex(index);
  const mesh=paint('Hair',geometry,hair);
  // Expand the repeated ends of a glTF strip between each pair of hairs.
  // A bridge must never join their directions or send a corner into the other draw.
  const {tangents,strays}=await import('/fibre.mjs');
  const other=model.clone(),copy=other.getObjectByName('Hair'),bridged=[];
  for(let i=0;i<index.length;i+=6){
    const k=index[i];
    if(i && k!==index[i-6]+2)bridged.push(k-2,k-1,k-1, k,k-1,k-1, k-1,k,k, k+1,k,k);
    bridged.push(...index.slice(i,i+6));
  }
  copy.geometry=geometry.clone().setIndex(bridged);
  const equal=(a,b)=>a.length===b.length && a.every((v,i)=>v===b[i]);
  for(const field of [tangents,strays])
    if(!equal(field(geometry),field(copy.geometry)))throw Error('Light crossed between two hairs');
  const {bothSides}=await import('/fine_hair.mjs');
  const twin=g=>{
    const test={geometry:g.clone(),material:mesh.material.clone()};
    bothSides(test);
    return test.geometry.index.array;
  };
  const paired=twin(geometry);
  if(paired.length!==2*index.length||!equal(paired,twin(copy.geometry)))
    throw Error('Drew a bridge as a strand on the back of the head');
  const pick=fineHair(model,widthRule);
  if(!fineHair(other,widthRule))throw Error('Lost the fine hair between strips');
  const names=model.children.map(n=>n.name).filter(name=>/^Hair fine \d+$/.test(name));
  for(const name of ['Hair',...names]){
    const indices=root=>root.getObjectByName(name).geometry.index.array;
    if(!equal(indices(model),indices(other)))throw Error('A bridge changed '+name);
  }
  const left=mesh.geometry.index.count,versions=names.map(name=>model.getObjectByName(name));
  mesh.visible=false;
  // The planted fault: the same wide hairs, but opaque.
  versions.push(...versions.map(v=>v.parent.add(new T.Mesh(v.geometry,mesh.material)).children.at(-1)));
  versions.forEach(v=>{v.frustumCulled=false;});
  const target=new T.RenderTarget(size,size,{type:T.HalfFloatType,samples:samples===1?0:4,colorSpace:T.LinearSRGBColorSpace});
  const camera=new T.PerspectiveCamera(26,1,.05,30);
  async function draw(x,y) {
    camera.position.x=x;camera.position.y=y;
    camera.updateMatrixWorld();
    renderer.setRenderTarget(target);
    await renderer.renderAsync(scene,camera);
    const data=await renderer.readRenderTargetPixelsAsync(target,0,0,size,size);
    // How much darker than bare skin each pixel is, from 0 to 1 for a pixel full of hair.
    return Float64Array.from({length:size*size},(_,i)=>(skin[1]-T.DataUtils.fromHalfFloat(data[4*i+1]))/(skin[1]-hair[1]));
  }
  const rows=[];
  if(parallel) {
    // The strands are spaced by 32, 8 or 2 pixels at the specified distances.
    // Integrate two scan lines through the middle, away from the ends.
    for(const away of [.5,2,8]) {
      const pitch=.0082*away/16;
      camera.position.set(0,0,away+.0005);
      camera.fov=2*Math.atan(pitch*size/2/away)*180/Math.PI;
      camera.updateProjectionMatrix();
      const chosen=pick(camera,size);
      versions.forEach(v=>{v.visible=false;});
      const bare=await draw(0,0);
      const scan=async k=>{
        versions.forEach((v,n)=>{v.visible=n===k;});
        const ratios=[], N=64;
        for(let i=0;i<N;i++){
          const d=await draw((i+.5)/N*pitch,0);
          let total=0;
          for(let j=(size/2-1)*size;j<(size/2+1)*size;j++) total+=d[j]-bare[j];
          ratios.push(total*pitch/(2*crowd*7e-5));
        }
        const mean=ratios.reduce((a,b)=>a+b,0)/N;
        // Amplitudes relative to the mean, counting both sides of the spectrum except at Nyquist.
        const amplitudes=Array.from({length:N/2},(_,j)=>{
          const n=j+1;
          let re=0,im=0;
          ratios.forEach((d,i)=>{
            const angle=2*Math.PI*n*i/N;
            re+=(d-mean)*Math.cos(angle);
            im+=(d-mean)*Math.sin(angle);
          });
          return (n===N/2?1:2)*Math.hypot(re,im)/(N*mean);
        });
        const peak=Math.max(...amplitudes);
        return {mean,peak,harmonic:amplitudes.indexOf(peak)+1,range:[Math.min(...ratios),Math.max(...ratios)],ratios,amplitudes};
      };
      const raw=await scan(0),live=await scan(chosen.version),opaque=await scan(names.length+chosen.version);
      rows.push({away,pixelMm:pitch*1e3,widthMm:chosen.width*1e3,version:chosen.version,raw,live,opaque});
    }
    // Zoom without changing the eye distance, move the head, then return. Read both positions and alpha.
    const poses=[];
    for(const [zoom,depth] of [[1,0],[2,0],[2,1],[1,0]]){
      camera.zoom=zoom;
      camera.updateProjectionMatrix();
      model.position.z=depth;
      const {version}=pick(camera,size);
      const {position,color}=versions[version].geometry.attributes;
      const right=widthRule===1?3:1, pitch=(8-depth)*.0041/8/zoom;
      const width=Math.abs(position.getX(right)-position.getX(0));
      // Bound the error of storing both endpoints as Float32 before we subtract them.
      const rounding=(Math.abs(position.getX(0))+Math.abs(position.getX(right)))*2**-24/pitch;
      let area=0;
      for(let i=0;i<right;i++) {
        const half=Math.abs(position.getX(i+1)-position.getX(i));
        area+=half*(color.getW(i)+color.getW(i+1))/2;
      }
      poses.push({zoom,depth,span:width/pitch,coverage:area/7e-5,rounding,expected:1+7e-5/pitch});
    }
    if(errors.length)throw Error(errors.join('\n'));
    return {samples,crowd,rows,poses,strands:pick(camera,size).strands,adapter:renderer._device.adapterInfo?.architecture};
  }
  for(const [away,pixel] of [[.5,2.56e-4],[2,1.03e-3],[8,4.1e-3],[.3,5e-5]]) {
    camera.position.z=away;
    camera.fov=2*Math.atan(pixel*size/2/away)*180/Math.PI;
    camera.updateProjectionMatrix();
    const chosen=pick(camera,size);
    versions.forEach(v=>{v.visible=false;});
    // Bare skin differs from its colour by the rounding of the picture. Over many pixels that adds up.
    const bare=await draw(0,0);
    const over=async k=>{
      versions.forEach((v,n)=>{v.visible=n===k;});
      const sum=new Float64Array(size*size),square=new Float64Array(size*size);
      for(let i=0;i<64;i++){
        const d=await draw((i%8/8)*pixel,((i>>3)/8)*pixel);
        d.forEach((v,j)=>{v-=bare[j];sum[j]+=v/64;square[j]+=v*v/64;});
      }
      let dark=0,spread=0,strong=0;
      sum.forEach((v,j)=>{dark+=v;spread+=Math.max(0,square[j]-v*v);strong+=v*v;});
      return {dark:dark*pixel*pixel*1e6,flicker:Math.sqrt(spread/strong)};
    };
    const truth=await over(0),live=chosen.version?await over(chosen.version):truth;
    const planted=chosen.version?await over(names.length+chosen.version):null;
    rows.push({away,pixelMm:pixel*1e3,widthMm:chosen.width*1e3,version:chosen.version,truth,live,planted});
  }
  if(errors.length)throw Error(errors.join('\n'));
  return {samples,crowd,rows,left,short,total:index.length,strands:pick(camera,size).strands,adapter:renderer._device.adapterInfo?.architecture};
}

/** Runs in the page. How bright a lit hair is that shows its front, its back, and its back without a twin. */
async function sides() {
  const T=await import('three/webgpu'),{createStudio}=await import('/scene.mjs'),{bothSides}=await import('/fine_hair.mjs');
  const errors=[],size=64,canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer}=await createStudio(canvas,new URLSearchParams('preset=parity&staging=none'),e=>errors.push(e));
  renderer.toneMapping=T.NoToneMapping;
  renderer.setSize(size,size,false);
  const scene=new T.Scene(),light=new T.DirectionalLight(0xffffff,3),camera=new T.PerspectiveCamera(20,1,.05,10);
  scene.background=new T.Color(0);
  light.position.set(0,0,1);
  camera.position.z=1;
  scene.add(light);
  // Three hairs beside each other with the same normals. Only the order of their corners differs.
  const hair=(x,index)=>{
    const g=new T.BufferGeometry(),three=v=>new T.BufferAttribute(new Float32Array(v),3);
    g.setAttribute('position',three([x-.04,-.1,0,x+.04,-.1,0,x-.04,.1,0,x+.04,.1,0]));
    g.setAttribute('normal',three([0,0,1,0,0,1,0,0,1,0,0,1]));
    g.setIndex(index);
    return scene.add(new T.Mesh(g,new T.MeshStandardMaterial({color:0x808080,roughness:1,side:T.DoubleSide}))).children.at(-1);
  };
  const front=[0,1,2,1,3,2],back=[0,2,1,1,2,3];
  bothSides(hair(-.1,front));
  bothSides(hair(0,back));
  hair(.1,back);
  const target=new T.RenderTarget(size,size,{type:T.HalfFloatType,samples:4,colorSpace:T.LinearSRGBColorSpace});
  renderer.setRenderTarget(target);
  await renderer.renderAsync(scene,camera);
  const data=await renderer.readRenderTargetPixelsAsync(target,0,0,size,size);
  if(errors.length)throw Error(errors.join('\n'));
  const wide=2*Math.tan(10*Math.PI/180);
  return [-.1,0,.1].map(x=>T.DataUtils.fromHalfFloat(data[4*(size*size/2+Math.floor((x/wide+.5)*size))]));
}

function assess({groups,moved,singleLids,bright,runs,grid,taper,single,mismatch,singleRuns}) {
  const results=[],record=(what,value,least,most)=>results.push({what,value,least,most,ok:value>=least&&value<=most});
  record('1×, four corners at each step of the taper',taper.vertices,24,24);
  record('1×, three bands per side per segment of the taper',taper.indices,180,180);
  for(const {width,area,error,meanSquare,peak} of taper.rows){
    const at='1×, taper at '+width+' px';
    record(at+': error in pixel overlap',error,0,1e-6);
    record(at+': error in integrated opacity',Math.abs(area-width),0,1e-6);
    if(width)record(at+': error in mean square tilt',Math.abs(meanSquare-1/3),0,1e-6);
    else record(at+': peak opacity at the tip',peak,0,0);
  }
  record('mixed mesh: only the two brows and two lashes',groups.mixed,4,4);
  record('separate scalp: no lashes',groups.fixed,0,0);
  record('separate face: both hairs',groups.separate,2,2);
  record('mixed mesh before the groom tag: both hairs',groups.legacy,2,2);
  record('separate scalp before the groom tag: no lashes',groups.oldFixed,0,0);
  record('inconsistent hair layouts refused',groups.refused,4,4);
  function checkField({samples,crowd,rows,left,short,total,strands}) {
    record(`${samples}×, ${crowd} hairs: brow hairs found`,strands,crowd,crowd);
    record(`${samples}×, ${crowd} hairs: the long hair stays`,left,total-short,total-short);
    // The skin that hair hides, in mm2, does not depend on the distance. From .5 m the 64 pictures look every .016 mm. From
    // 8 m it is every .26 mm, which hairs of .07 mm slip through. So the first row is the truth for all of them.
    const area=rows[0].truth.dark;
    if(crowd<10)record(`${samples}×, ${crowd} hairs: skin hidden at .5 m over the area drawn`,area/(crowd*.07*8),.98,1.02);
    for(const {away,truth,live,planted,version} of rows) {
      const at=`${samples}×, ${crowd} hairs at ${away} m`;
      if(away===.3){record(at+' keep their true width',version,0,0);continue;}
      // A few lone hairs may differ by 2 percent, a crowd by 5, because its hairs overlap by chance.
      const far=crowd>10?.05:.02;
      record(at+': darkness over the truth',live.dark/area,1-far,1+far);
      record(at+': darkness of opaque wide hairs, a planted fault',planted.dark/area,1+2*far,Infinity);
      record(at+': flicker over that of true hairs',live.flicker/truth.flicker,0,.5);
    }
  }
  [...runs,...singleRuns].forEach(checkField);
  record('light on a hair seen from its front',bright[0],.05,Infinity);
  record('light on a hair seen from its back over that',bright[1]/bright[0],.99,1.01);
  record('light on it without a twin over that, a planted fault',bright[2]/bright[0],0,.5);
  function checkMotion({samples,shiftMm,rows,left}) {
    const name=`${samples}×, hairs of a moving face`;
    record(name+': shift of the initial bounds in mm',shiftMm,0,.02);
    record(name+': all found',rows[0].strands,300,300);
    record(name+': none left behind',+left,0,0);
    for(const {pixels,weights,version,missMm,staleMm} of rows) {
      const at=`${name} at ${pixels} px, weights ${weights.join(' and ')}`;
      const expected=pixels===4096?0:1;
      record(at+': version',version,expected,expected);
      record(at+': mm from where its shapes put it',missMm,0,.02);
      if(weights.some(w=>w))record(at+': mm if it did not follow, a planted fault',staleMm,1,Infinity);
    }
  }
  checkMotion(moved);
  checkMotion(singleLids);
  function checkGrid({samples,strands,crowd,rows}) {
    record(`${samples}×, parallel hairs found`,strands,crowd,crowd);
    for(const {away,raw,live,opaque} of rows) {
      const at=`${samples}×, parallel hairs at ${away} m`;
      // Apply the same 2% darkness budget both to the mean and to any periodic swing across a pixel.
      record(at+': darkness over the area drawn',live.mean,.98,1.02);
      record(at+': strongest harmonic over the mean',live.peak,0,.02);
      record(at+': peak without widening, a planted fault',raw.peak,.04,Infinity);
      record(at+': darkness without thinning, a planted fault',opaque.mean,1.04,Infinity);
    }
  }
  checkGrid(grid);
  checkGrid(single);
  // Applying the four-sample rule on the single-sample raster must reveal the old periodic swing.
  for(const {away,live} of mismatch.rows)
    record(`1×, parallel hairs at ${away} m with the wrong width rule: peak`,live.peak,.04,Infinity);
  for(const [i,{span,coverage,rounding,expected}] of single.poses.entries()) {
    record('1×, width error in pixels in pose '+i,Math.abs(span-expected),0,rounding);
    record('1×, covered width over the area drawn in pose '+i,coverage,.98,1.02);
  }
  for(const [i,{zoom,depth,span,coverage}] of grid.poses.entries()) {
    const at=`parallel hairs in pose ${i} at zoom ${zoom} after moving ${depth} m`;
    record(at+': drawn width in pixels',span,1,1.5);
    record(at+': covered width over the area drawn',coverage,.98,1.02);
  }
  return results;
}

async function measure(browser,url) {
  const open=async (input,work=field)=>{
    const page=await browser.newPage();
    try {
      await page.goto(url,{waitUntil:'domcontentloaded'});
      await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:60000});
      return await page.evaluate(work,input);
    } finally {
      await page.close();
    }
  };
  const [groups,moved,bright,grid,...runs]=await Promise.all([
    open(undefined,roles),open(4,lids),open(undefined,sides),open({crowd:5,parallel:true}),open({crowd:6}),open({crowd:400})
  ]);
  const [taper,singleLids,single,mismatch,...singleRuns]=await Promise.all([
    open(undefined,footprint),open(1,lids),open({crowd:5,parallel:true,samples:1}),open({crowd:5,parallel:true,samples:1,widthRule:4}),
    open({crowd:6,samples:1}),open({crowd:400,samples:1})
  ]);
  return {groups,moved,singleLids,bright,runs,grid,taper,single,mismatch,singleRuns};
}

let browser;
try {
  const [url]=await once(server.stdout,'data').then(([d])=>String(d).trim().split('\n'));
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const data=await measure(browser,url);
  const results=assess(data);
  const failed=results.filter(r=>!r.ok);
  const ok=failed.length===0;
  console.log(JSON.stringify({ok,adapter:data.runs[0].adapter,failed,results,...data},null,2));
  assert(ok,'Brows and lashes of the live view differ from the true hairs');
} finally {
  await browser?.close();
  server.kill();
}
