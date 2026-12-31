#!/usr/bin/env node
/** Compare the translucent layer against Three's actual skin and normal transforms.
 * node scripts/check_envelope.mjs STANDING.glb WALKING.glb
 * Use fitted anatomy exports of the same subject with --overlay.
 */
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {createRequire} from 'node:module';
import {fileURLToPath} from 'node:url';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';

const root=fileURLToPath(new URL('../',import.meta.url));
const {chromium}=createRequire(path.join(root,'out/vis/package.json'))('playwright-core');
const paths=process.argv.slice(2);
assert.equal(paths.length,2,'Pass a standing and a moving anatomy GLB.');

/** Runs in the browser with the renderer's own imported Three module. */
async function compare() {
  const T=await import('three/webgpu');
  const {GLTFLoader}=await import('three/addons/loaders/GLTFLoader.js');
  const {poseEnvelope}=await import('/envelope.mjs');
  const response=await fetch('/person',{signal:AbortSignal.timeout(120000)});
  if(!response.ok)throw Error('Could not load the anatomy GLB, HTTP '+response.status);
  const raw=await response.arrayBuffer();
  const digest=Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',raw)),
    n=>n.toString(16).padStart(2,'0')).join('');
  const model=await new GLTFLoader().parseAsync(raw,'');
  const mixer=new T.AnimationMixer(model.scene), [clip]=model.animations;
  const play=clip&&mixer.clipAction(clip).setLoop(T.LoopOnce,1).play();
  if(play)play.clampWhenFinished=true;
  const source=model.scene.children.find(n=>n.userData.fittedEnvelope);
  if(!source?.isSkinnedMesh)throw Error('No fitted envelope');
  const original=source.geometry;
  const generator=model.asset.generator;
  model.asset.generator='elsewhere';
  if(poseEnvelope(T,model) || !source.visible)throw Error('Altered another generator’s mesh');
  model.asset.generator=generator;
  if(original.morphAttributes.normal?.length) {
    const {normal}=original.morphAttributes;
    original.morphAttributes.normal=normal.slice(1);
    let refused=false;
    try {poseEnvelope(T,model);}
    catch(e){refused=e.message.includes('matching normal targets');}
    if(!refused || !source.visible)throw Error('Drew an incomplete envelope');
    original.morphAttributes.normal=normal;
  }
  const pose=poseEnvelope(T,model);
  const shells=[];
  model.scene.traverseVisible(n=>{if(n.userData.fittedEnvelope)shells.push(n);});
  if(!pose || shells.length!==1)throw Error('Missing or repeated envelope');
  const [shell]=shells;
  if(shell.material!==source.material || original.index!==shell.geometry.index ||
     !shell.material.transparent || shell.castShadow)throw Error('Changed material, casting or connectivity');
  const {position,normal}=shell.geometry.attributes, normalShapes=original.morphAttributes.normal??[];
  const a=new T.Vector3(),b=new T.Vector3(),c=new T.Vector4(),d=new T.Vector3();
  const rows=[], times=clip?[0,.13,.375,1,.79,0].map(t=>t*clip.duration):[0];
  let first;
  for(const time of times) {
    if(play){play.paused=false;mixer.setTime(time);}
    const start=performance.now();
    pose.update(time);
    const ms=performance.now()-start;
    const version=position.version;
    pose.update(time);
    if(position.version!==version)throw Error('Turning a paused view recomputed the skin');
    if(!first)first=position.array.slice();
    let error=0,normalError=0,motion=0;
    for(let i=0;i<position.count;i++){
      source.getVertexPosition(i,a);
      b.fromBufferAttribute(position,i);
      error=Math.max(error,a.distanceTo(b));
      motion=Math.max(motion,a.fromArray(first,3*i).distanceTo(b));
      a.fromBufferAttribute(original.attributes.normal,i);
      for(let k=0;k<normalShapes.length;k++)
        a.addScaledVector(d.fromBufferAttribute(normalShapes[k],i),source.morphTargetInfluences[k]);
      c.set(a.x,a.y,a.z,0);
      source.applyBoneTransform(i,c);
      a.set(c.x,c.y,c.z).normalize();
      normalError=Math.max(normalError,a.distanceTo(b.fromBufferAttribute(normal,i)));
    }
    const shot=await window.study.shot({time,view:'elbow.L',scale:2.7});
    const {enhanced,missing,shadowBytes,deformedMeshes}=shot.executed;
    rows.push({time,ms,positions:position.count,error_m:error,normal_error:normalError,motion_m:motion,
      enhanced,missing,shadowBytes,deformedMeshes,layers:shot.envelope});
  }
  return {digest,animated:!!clip,rows};
}

async function verify(browser,file,animated) {
  const page=await browser.newPage({viewport:{width:352,height:512}});
  const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),file,'--stage','off','--light','window'],
    {stdio:['ignore','pipe','inherit']});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error')errors.push(m.text());});
  try {
    const message=await new Promise((resolve,reject)=>{
      const timer=setTimeout(()=>reject(Error('Studio did not start in 30 seconds')),30000);
      const fail=error=>{clearTimeout(timer);reject(error);};
      server.once('error',fail);
      server.once('exit',code=>fail(Error('Server exited with '+code)));
      server.stdout.once('data',bytes=>{clearTimeout(timer);resolve(bytes);});
    });
    const url=new URL(message.toString().trim());
    assert.equal(url.hostname,'127.0.0.1');
    url.searchParams.delete('live');
    url.searchParams.set('view','elbow.L');
    await page.goto(url.href);
    await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:120000});
    assert.equal(await page.evaluate(()=>window.studyError),undefined);
    const result=await page.evaluate(compare);
    // The studio floor can explicitly enable renderer shadows. A negative
    // control with that floor must still respect the user's staging switch.
    url.searchParams.set('stage','on');
    url.searchParams.set('staging','none');
    await page.goto(url.href);
    await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:120000});
    assert.equal(await page.evaluate(()=>window.studyError),undefined);
    const control=await page.evaluate(async()=>{
      const {executed}=await window.study.shot({time:0,view:'elbow.L',scale:2.7});
      return executed;
    });
    console.log(JSON.stringify({file,...result,control,errors}));
    assert(control.enhanced && control.deformedMeshes===result.rows[0].deformedMeshes);
    assert.deepEqual(control.features.shadows,{requested:false,ran:false});
    assert.equal(control.shadowBytes,0);
    assert.deepEqual(control.missing,[]);
    assert.deepEqual(errors,[]);
    assert.equal(result.digest,createHash('sha256').update(await readFile(file)).digest('hex'));
    assert.equal(result.animated,animated);
    for(const row of result.rows){
      assert.equal(row.positions,row.layers[0].vertices);
      assert(row.positions>0 && row.error_m<1e-6 && row.normal_error<1e-6);
      assert(row.enhanced && row.deformedMeshes>0 && row.shadowBytes>0);
      assert.deepEqual(row.missing,[]);
    }
    assert.equal(result.rows.at(-1).motion_m,0);
    if(animated)assert(result.rows.some(r=>r.motion_m>.01 && r.layers[0].targets>0));
  } finally {
    try {await page.close();}
    finally {
      if(server.pid && server.exitCode===null && server.signalCode===null) {
        const end=once(server,'exit');
        server.kill('SIGTERM');
        await end;
      }
    }
  }
}

const browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH ??
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,
  args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
try {
  for(const [i,file] of paths.entries())await verify(browser,file,i===1);
} finally {await browser.close();}
