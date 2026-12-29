#!/usr/bin/env node
/** Compare the studio's merged velocity texture with a known elbow rotation.
 * Run node scripts/check_velocity.mjs with the same install as check_exposure.
 * This is an analytic test patch carried by a bone, in metres.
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
const stub=path.join(await mkdtemp(path.join(tmpdir(),'fp-motion-')),'stub.obj');
await writeFile(stub,'# coordinates in metres\nv 0 0 0\nv .1 0 0\nv 0 .1 .1\nf 1 2 3\n');
const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),stub],{stdio:['ignore','pipe','inherit']});

async function measure() {
  const T=await import('three/webgpu'),{createStudio}=await import('/scene.mjs');
  const errors=[],canvas=document.body.appendChild(document.createElement('canvas'));
  const {renderer,device}=await createStudio(canvas,new URLSearchParams('preset=studio&staging=full'),e=>errors.push(e));
  const width=320,height=256,fov=26;
  // The visual pipeline merges camera and object motion into this
  // attachment before temporal reconstruction. Observe its creation
  // on our device alone and read its existing COPY_SRC allocation.
  const textures=[];
  const allocate=device.createTexture;
  device.createTexture=function(description){
    const tex=allocate.call(this,description);
    if(tex.label==='f3d-tv-cam-vel')textures.push(tex);
    return tex;
  };
  renderer.setSize(width,height,false);
  const scene=new T.Scene();
  const camera=new T.PerspectiveCamera(fov,width/height,.1,10);
  camera.position.z=1;
  camera.updateMatrixWorld();
  scene.background=new T.Color(.12,.16,.14);
  scene.add(new T.HemisphereLight(0xffffff,0x898989,1));
  const light=new T.DirectionalLight(0xffffff,2);
  light.position.set(-.4,1,1);
  scene.add(light);
  const pivot=-.126,length=.252;
  const surface=new T.PlaneGeometry(length,.058,12,4);
  surface.translate(pivot+length*.5,0,0);
  const count=surface.getAttribute('position').count;
  const joints=new Uint16Array(count*4),weights=new Float32Array(count*4);
  for(let i=0;i<count;i++)joints[4*i]=weights[4*i]=1;
  surface.setAttribute('skinIndex',new T.Uint16BufferAttribute(joints,4));
  surface.setAttribute('skinWeight',new T.Float32BufferAttribute(weights,4));
  const mesh=new T.SkinnedMesh(surface,new T.MeshStandardMaterial({color:0x89624c}));
  const upper=new T.Bone(),forearm=new T.Bone();
  forearm.position.x=pivot;
  upper.add(forearm);
  mesh.add(upper);
  mesh.bind(new T.Skeleton([upper,forearm]));
  scene.add(mesh);

  async function draw(angle) {
    forearm.rotation.z=angle;
    scene.updateMatrixWorld(true);
    renderer._nodes.nodeFrame.update();
    await renderer.renderAsync(scene,camera);
    await renderer.waitForGPU();
    if(window.studyError)throw Error(window.studyError);
    if(errors.length)throw Error(errors.join('\n'));
    if(textures.length!==1)throw Error('Expected one studio velocity attachment, got '+textures.length);
    const [tex]=textures,w=tex.width,h=tex.height;
    if(tex.format!=='rgba16float'||!(tex.usage&GPUTextureUsage.COPY_SRC))throw Error('Unreadable velocity attachment');
    const bytesPerRow=Math.ceil(8*w/256)*256;
    const target=device.createBuffer({size:bytesPerRow*h,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ});
    try{
      const encoder=device.createCommandEncoder();
      encoder.copyTextureToBuffer({texture:tex},{buffer:target,bytesPerRow},[w,h]);
      device.queue.submit([encoder.finish()]);
      await target.mapAsync(GPUMapMode.READ);
      const bits=new Uint16Array(target.getMappedRange().slice(0));
      target.unmap();
      const velocity=(x,y)=>{
        const i=y*(bytesPerRow/2)+4*x;
        return [w*T.DataUtils.fromHalfFloat(bits[i]),h*T.DataUtils.fromHalfFloat(bits[i+1]),T.DataUtils.fromHalfFloat(bits[i+2])];
      };
      return {w,h,velocity};
    }finally{target.destroy()}
  }
  const frames=[];
  try{
    await draw(0);
    let previous=0;
    for(const angle of [0,.044,.085,.085,.04,-.005,-.05,-.05]){
      // The patch always lies in z=0. The vertical field gives metres
      // per pixel at 1 m, including any internal resolution change.
      const {w,h,velocity}=await draw(angle);
      const m=2*Math.tan(fov*Math.PI/360)/h;
      const cos=Math.cos(angle),sin=Math.sin(angle),dx=Math.cos(previous),dy=Math.sin(previous);
      let samples=0,maximum=-1,worst,unmoved=0;
      for(let y=3;y<h;y+=3)for(let x=3;x<w;x+=3){
        // Pixel centres run down the texture. Undo the current bone
        // angle and project that material point with the previous one.
        const px=(x+.5-w*.5)*m-pivot,py=(h*.5-y-.5)*m;
        const u=px*cos+py*sin,v=-px*sin+py*cos;
        if(u<.012||u>length-.012||Math.abs(v)>.019)continue;
        const [vx,vy,z]=velocity(x,y);
        const ex=(px-u*dx+v*dy)/m,ey=(u*dy+v*dx-py)/m;
        // Motion stores current UV minus previous UV and previous clip
        // w. Camera-only fallback has w=0 even where the elbow is still.
        if(!Number.isFinite(vx)||!Number.isFinite(vy)||z!==1)throw Error('Missing object motion at '+[x,y]);
        const error=Math.hypot(vx-ex,vy-ey);
        unmoved=Math.max(unmoved,Math.hypot(ex,ey));
        if(error>maximum){
          maximum=error;
          worst={x,y,vx,vy,ex,ey,z};
        }
        samples++;
      }
      frames.push({w,h,angle,previous,samples,maximum,unmoved,worst});
      previous=angle;
    }
    return {frames,adapter:device.adapterInfo?.architecture,revision:T.REVISION,errors};
  }finally{
    device.createTexture=allocate;
    renderer.dispose();
  }
}

let browser;
try {
  const [url]=await once(server.stdout,'data').then(([d])=>String(d).trim().split('\n'));
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run']});
  const page=await browser.newPage();
  await page.goto(url);
  await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:60000});
  const result=await page.evaluate(measure);
  const limit=.1;
  const moving=result.frames.filter(f=>f.previous!==f.angle);
  // The same comparison with frozen motion vectors must miss by
  // several pixels on every moving frame.
  const ok=result.frames.length===8&&moving.length===5&&!result.errors.length&&
    moving.every(f=>f.unmoved>4)&&result.frames.every(f=>f.samples>100&&f.maximum>=0&&f.maximum<=limit);
  console.log(JSON.stringify({...result,limit_px:limit,ok}));
  assert(ok,'Missing, stale or inaccurate forearm motion vectors');
} finally {
  await browser?.close();
  server.kill();
}
