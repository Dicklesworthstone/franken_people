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

const root=fileURLToPath(new URL('../',import.meta.url));
const {chromium}=createRequire(path.join(root,'out/vis/package.json'))('playwright-core');
const stub=path.join(await mkdtemp(path.join(tmpdir(),'fp-hair-')),'stub.obj');
await writeFile(stub,'# coordinates in metres\nv 0 0 0\nv .1 0 0\nv 0 .1 .1\nf 1 2 3\n');
const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),stub],{stdio:['ignore','pipe','inherit']});

/** Runs in the page. `crowd` hairs of 0.07 mm on a flat piece of skin, and one long hair that is no brow. */
async function field({crowd,parallel=false}) {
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
  const pick=fineHair(model);
  if(!fineHair(other))throw Error('Lost the fine hair between strips');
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
  const target=new T.RenderTarget(size,size,{type:T.HalfFloatType,samples:4,colorSpace:T.LinearSRGBColorSpace});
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
      const width=Math.abs(position.getX(1)-position.getX(0));
      const pitch=(8-depth)*.0041/8/zoom;
      poses.push({zoom,depth,span:width/pitch,coverage:width*color.getW(0)/7e-5});
    }
    if(errors.length)throw Error(errors.join('\n'));
    return {crowd,rows,poses,strands:pick(camera,size).strands,adapter:renderer._device.adapterInfo?.architecture};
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
  return {crowd,rows,left,short,total:index.length,strands:pick(camera,size).strands,adapter:renderer._device.adapterInfo?.architecture};
}

/** Runs in the page. Put a fringe at the eye and a long brow far from it. Neither belongs where distance would put it. */
async function roles() {
  const T=await import('three/webgpu'),{bothSides,fineHair}=await import('/fine_hair.mjs');
  const camera=new T.PerspectiveCamera(30,1,.01,10);
  camera.position.z=.1;
  const run=(scalp,brows,steps,legacy=false)=>{
    const root=new T.Group(),points=[],index=[];
    const add=(name,g)=>{
      const mesh=new T.Mesh(g,new T.MeshBasicMaterial());
      mesh.name=mesh.material.name=name;
      root.add(mesh);
      return mesh;
    };
    add('Corneal film and sclera',new T.SphereGeometry(.001,8,6));
    for(const [n,count] of steps.entries()){
      const from=points.length/3;
      const x=scalp&&!n?0:.08;
      for(let j=0;j<count;j++)for(const side of [-1,1])points.push(x+side*4e-5,j*(x ? .006 : .001),0);
      for(let j=0;j<count-1;j++){const k=from+2*j;index.push(k,k+1,k+2,k+1,k+3,k+2);}
    }
    const g=new T.BufferGeometry();
    g.setAttribute('position',new T.Float32BufferAttribute(points,3));
    g.setAttribute('normal',new T.Float32BufferAttribute(points.map((_,i)=>+(i%3===2)),3));
    g.setIndex(index);
    g.userData={part:'hair',brows};
    if(scalp&&!legacy)g.userData.groom='frankenpeople.groom/2';
    if(!scalp){
      g.morphAttributes.position=[new T.Float32BufferAttribute(new Float32Array(points.length),3)];
      g.morphTargetsRelative=true;
    }
    const mesh=add('Hair',g);
    bothSides(mesh);
    const pick=fineHair(root),face=root.getObjectByName('Hair fine 0');
    if(face&&face.geometry.attributes.position.getX(0)<.07)throw Error('A fringe became a brow');
    if(mesh.visible!==scalp||g.index.count!==(scalp?(steps[0]-1)*12:0))throw Error('Lost the scalp boundary');
    return pick?pick(camera,4096).strands:0;
  };
  const mixed=run(true,2,[5,5,5,6,6]),fixed=run(true,0,[6]),separate=run(false,1,[5,6]);
  const legacy=run(true,1,[5,5,6],true),oldFixed=run(true,0,[6],true);
  let refused=0;
  for(const [scalp,brows,steps] of [[true,-1,[5]],[true,2,[5,6]],[false,1,[5,5,6]],[true,1,[5,4,6]]]){
    try{run(scalp,brows,steps);}
    catch(error){
      if(!/^(Invalid brow count|Unexpected strands before the brows|Unexpected brow strip)$/.test(error.message))throw error;
      refused++;
    }
  }
  return {mixed,fixed,separate,refused,legacy,oldFixed};
}

/** Runs in the page. Hairs of two lids that turn against each other, and how far the drawn hairs lie from them in mm. */
async function lids() {
  const T=await import('three/webgpu'),{fineHair}=await import('/fine_hair.mjs');
  const model=new T.Group(),head=new T.Group(),paint=(name,geometry)=>{
    const mesh=new T.Mesh(geometry,new T.MeshBasicMaterial());
    mesh.material.name=name;
    head.add(mesh);
    return mesh;
  };
  // The head is turned and off the middle, as in a walk.
  head.position.set(.3,1.6,.1);
  head.rotation.set(.2,.5,-.1);
  model.add(head);
  for(const x of [-.03,.03])paint('Corneal film and sclera',new T.SphereGeometry(.001,8,6).translate(x,0,-.02));
  const points=[],index=[],shapes=[[],[]];
  for(let i=0;i<300;i++) {
    const lid=i%2?1:-1,x=(i%30-15)*.001,y=lid*(.004+(i%7)*3e-4),from=points.length/3;
    for(let j=0;j<=6;j++)for(const side of [-1,1]) {
      const p=[x+side*3.5e-5,y+lid*j*5e-4,j*8e-4];
      points.push(...p);
      // Each lid turns by about half a radian around a line behind it. The second shape lifts both.
      shapes[0].push(0,-lid*.5*(p[2]+.012),lid*.5*p[1]);
      shapes[1].push(0,.004,p[0]*.1);
    }
    for(let j=0;j<6;j++){const k=from+2*j;index.push(k,k+1,k+2,k+1,k+3,k+2);}
  }
  const geometry=new T.BufferGeometry(),three=v=>new T.BufferAttribute(new Float32Array(v),3);
  geometry.setAttribute('position',three(points));
  geometry.setAttribute('normal',three(points.map((_,i)=>+(i%3===2))));
  geometry.morphAttributes.position=shapes.map(three);
  geometry.morphTargetsRelative=true;
  geometry.setIndex(index);
  const mesh=paint('Hair',geometry);
  mesh.updateMorphTargets();
  mesh.name='lashes';
  const camera=new T.PerspectiveCamera(30,1,.01,10);
  camera.position.set(.3,1.6,.2);
  // The studio frames the bind pose before it asks for a width. An unplaced copy can reach the world origin.
  const bounds=()=>new T.Box3().setFromObject(model,true);
  const before=bounds(),pick=fineHair(model),after=bounds(),rows=[],p=new T.Vector3();
  const shiftMm=1e3*Math.max(before.min.distanceTo(after.min),before.max.distanceTo(after.max));
  const miss=weights=>{
    model.updateMatrixWorld(true);
    let worst=0;
    const drawn=[];
    head.traverse(n=>{if(n.isMesh&&n.visible&&n.name==='lashes fine 0')for(let i=0;i<n.geometry.attributes.position.count;i++)drawn.push(p.fromBufferAttribute(n.geometry.attributes.position,i).applyMatrix4(n.matrixWorld).toArray());});
    for(let i=0;i<points.length;i+=3) {
      p.fromArray(points,i);
      shapes.forEach((shape,k)=>{p.x+=weights[k]*shape[i];p.y+=weights[k]*shape[i+1];p.z+=weights[k]*shape[i+2];});
      p.applyMatrix4(head.matrixWorld);
      worst=Math.max(worst,Math.min(...drawn.map(([x,y,z])=>Math.hypot(x-p.x,y-p.y,z-p.z))));
    }
    return worst*1e3;
  };
  for(const weights of [[0,0],[1,0],[.4,1]]) {
    // The planted fault: hairs that are not told of the new weights.
    const stale=miss(weights);
    weights.forEach((w,k)=>{mesh.morphTargetInfluences[k]=w;});
    // So close that the version with the true widths is shown.
    const {version,strands}=pick(camera,4096);
    rows.push({weights,version,strands,missMm:miss(weights),staleMm:stale});
  }
  return {rows,shiftMm,left:mesh.visible};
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

let browser;
try {
  const [url]=await once(server.stdout,'data').then(([d])=>String(d).trim().split('\n'));
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const open=async (crowd,work=field)=>{
    const page=await browser.newPage();
    await page.goto(url,{waitUntil:'domcontentloaded'});
    await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:60000});
    return page.evaluate(work,crowd);
  };
  const [groups,moved,bright,grid,...runs]=await Promise.all([
    open(undefined,roles),open(undefined,lids),open(undefined,sides),open({crowd:5,parallel:true}),open({crowd:6}),open({crowd:400})
  ]);
  const results=[],record=(what,value,least,most)=>results.push({what,value,least,most,ok:value>=least&&value<=most});
  record('mixed mesh: only the two brows and two lashes',groups.mixed,4,4);
  record('separate scalp: no lashes',groups.fixed,0,0);
  record('separate face: both hairs',groups.separate,2,2);
  record('mixed mesh before the groom tag: both hairs',groups.legacy,2,2);
  record('separate scalp before the groom tag: no lashes',groups.oldFixed,0,0);
  record('inconsistent hair layouts refused',groups.refused,4,4);
  for(const {crowd,rows,left,short,total,strands} of runs) {
    record(`${crowd} hairs: brow hairs found`,strands,crowd,crowd);
    record(`${crowd} hairs: the long hair stays`,left,total-short,total-short);
    // The skin that hair hides, in mm2, does not depend on the distance. From .5 m the 64 pictures look every .016 mm. From
    // 8 m it is every .26 mm, which hairs of .07 mm slip through. So the first row is the truth for all of them.
    const area=rows[0].truth.dark;
    if(crowd<10)record(`${crowd} hairs: skin hidden at .5 m over the area drawn`,area/(crowd*.07*8),.98,1.02);
    for(const {away,truth,live,planted,version} of rows) {
      const at=`${crowd} hairs at ${away} m`;
      if(away===.3){record(at+' keep their true width',version,0,0);continue;}
      // A few lone hairs may differ by 2 percent, a crowd by 5, because its hairs overlap by chance.
      const far=crowd>10?.05:.02;
      record(at+': darkness over the truth',live.dark/area,1-far,1+far);
      record(at+': darkness of opaque wide hairs, a planted fault',planted.dark/area,1+2*far,Infinity);
      record(at+': flicker over that of true hairs',live.flicker/truth.flicker,0,.5);
    }
  }
  record('light on a hair seen from its front',bright[0],.05,Infinity);
  record('light on a hair seen from its back over that',bright[1]/bright[0],.99,1.01);
  record('light on it without a twin over that, a planted fault',bright[2]/bright[0],0,.5);
  record('hairs of a moving face: shift of the initial bounds in mm',moved.shiftMm,0,.02);
  record('hairs of a moving face: all found',moved.rows[0].strands,300,300);
  record('hairs of a moving face: none left behind',+moved.left,0,0);
  for(const {weights,version,missMm,staleMm} of moved.rows) {
    const at=`hairs of a moving face at ${weights.join(' and ')}`;
    record(at+': true widths up close',version,0,0);
    record(at+': mm from where its shapes put them',missMm,0,.02);
    if(weights.some(w=>w))record(at+': mm if they did not follow, a planted fault',staleMm,1,Infinity);
  }
  record('parallel hairs found',grid.strands,grid.crowd,grid.crowd);
  for(const {away,raw,live,opaque} of grid.rows) {
    const at=`parallel hairs at ${away} m`;
    // Apply the same 2% darkness budget both to the mean and to any periodic swing across a pixel.
    record(at+': darkness over the area drawn',live.mean,.98,1.02);
    record(at+': strongest harmonic over the mean',live.peak,0,.02);
    record(at+': peak without widening, a planted fault',raw.peak,.04,Infinity);
    record(at+': darkness without thinning, a planted fault',opaque.mean,1.04,Infinity);
  }
  for(const [i,{zoom,depth,span,coverage}] of grid.poses.entries()) {
    const at=`parallel hairs in pose ${i} at zoom ${zoom} after moving ${depth} m`;
    record(at+': drawn width in pixels',span,1,1.5);
    record(at+': covered width over the area drawn',coverage,.98,1.02);
  }
  const ok=results.every(r=>r.ok);
  console.log(JSON.stringify({ok,adapter:runs[0].adapter,failed:results.filter(r=>!r.ok),results,groups,moved,bright,runs,grid},null,2));
  assert(ok,'Brows and lashes of the live view differ from the true hairs');
} finally {
  await browser?.close();
  server.kill();
}
