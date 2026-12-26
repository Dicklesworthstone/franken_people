#!/usr/bin/env node
/** Run on the four_weights.glb from study_sites.py, or on a walking or squatting whole person. Compare the draws that
 * the studio makes of a surface that is too large for one with a separate, unmodified load of the same animation. */
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {once} from 'node:events';
import {readFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {fileURLToPath} from 'node:url';

const input=process.argv[2];
if(!input)throw Error('node scripts/check_surface.mjs PATH/TO/four_weights.glb or PERSON_WALK.glb');
const sha256=createHash('sha256').update(await readFile(input)).digest('hex');
const {chromium}=createRequire(new URL('../out/vis/package.json',import.meta.url))('playwright-core');
const server=spawn(process.execPath,[fileURLToPath(new URL('studio.mjs',import.meta.url)),input],
  {stdio:['ignore','pipe','inherit']});
let browser;
try{
  const [line]=await Promise.race([once(server.stdout,'data'),once(server,'exit').then(([code])=>{
    throw Error('Studio stopped before listening, exit '+code);
  })]);
  const url=new URL(String(line).trim());
  url.searchParams.delete('live');
  url.searchParams.set('view','hand.L');
  url.searchParams.set('light','window');
  browser=await chromium.launch({headless:true,
    executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const page=await browser.newPage({viewport:{width:704,height:620}});
  await page.goto(url.href);
  await page.waitForFunction(()=>window.studyError||window.study,null,{timeout:90000});
  const result=await page.evaluate(async expected=>{
    if(window.studyError)throw Error(window.studyError);
    const check=(ok,message)=>{if(!ok)throw Error(message);};
    const T=await import('three/webgpu');
    const {GLTFLoader}=await import('three/addons/loaders/GLTFLoader.js');
    const {splitInspection}=await import('/scene.mjs');
    const {inspectThreeDeformation}=await import('/ingest/three_deformation_binding.mjs');
    const response=await fetch('/person',{signal:AbortSignal.timeout(90000)});
    check(response.ok,'surface read failed');
    const bytes=await response.arrayBuffer();
    const digest=new Uint8Array(await crypto.subtle.digest('SHA-256',bytes));
    check(Array.from(digest,x=>x.toString(16).padStart(2,'0')).join('')===expected,'wrong surface');
    const load=()=>new GLTFLoader().parseAsync(bytes.slice(0),'');
    const [original,model]=await Promise.all([load(),load()]);
    const meshes=m=>{
      const draws=[];
      m.scene.traverse(o=>{if(o.isSkinnedMesh)draws.push(o);});
      return draws;
    };
    const layout=splitInspection(model),name=layout?.[0].mesh;
    check(layout?.length>1 && layout.every(d=>d.mesh===name),'expected one surface too large for one draw');
    // The largest surface is cut and every other mesh stays as it was.
    const source=meshes(original).find(m=>m.name===name),full=source.geometry;
    const draws=meshes(model).filter(m=>m.name===name||m.name.startsWith(name+'_part'));
    check(draws.length===layout.length && meshes(model).length===meshes(original).length+layout.length-1,'lost a draw');
    const same=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
    check(same(layout,window.study.first.surfaceDraws),'studio loaded another layout');
    const streams=g=>[...Object.values(g.attributes),...Object.values(g.morphAttributes).flat()];
    const references=streams(full),seen=new Uint8Array(full.attributes.position.count);
    let components=0,indices=0;
    for(const draw of draws){
      const g=draw.geometry,{firstTriangle,sourceVertices:ids}=g.userData.surface;
      check(firstTriangle*3===indices && g.index.count%3===0,'triangle range');
      for(let i=0;i<g.index.count;i++)
        check(ids[g.index.getX(i)]===full.index.getX(indices++),'changed source corner');
      check(ids.length===g.attributes.position.count,'vertex map');
      for(const id of ids)seen[id]++;
      check(same(Object.keys(g.attributes),Object.keys(full.attributes)) &&
        same(Object.keys(g.morphAttributes),Object.keys(full.morphAttributes)) &&
        g.morphTargetsRelative===full.morphTargetsRelative,'changed channel layout');
      const actual=streams(g);
      check(actual.length===references.length,'missing target');
      for(const [j,a] of actual.entries()){
        const b=references[j],n=b.itemSize;
        check(a.count===ids.length && a.itemSize===n && a.normalized===b.normalized &&
          a.array.constructor===b.array.constructor,'changed attribute format');
        for(let v=0;v<ids.length;v++)for(let k=0;k<n;k++)
          check(Object.is(a.array[n*v+k],b.array[n*ids[v]+k]),'changed attribute value');
        components+=a.array.length;
      }
    }
    check(indices===full.index.count && seen.every(n=>n===1||n===2),'incomplete surface');
    const clip=original.animations[0],track=clip.tracks.find(t=>t.name.endsWith('.morphTargetInfluences'));
    const times=Array.from(track.times);
    check(times.length>1,'static control');
    const seeks=times.flatMap((t,i)=>i?[(times[i-1]+t)/2,t]:[t]);
    seeks.push(times[0]);
    // The clips of whole people are long. Look at about twelve poses over the whole clip, and at the first again.
    if(meshes(original).length>1)seeks.splice(0,seeks.length-1,...seeks.filter((_,i)=>i%Math.ceil(seeks.length/12)===0));
    const players=[original,model].map(m=>{
      const mixer=new T.AnimationMixer(m.scene);
      const action=mixer.clipAction(m.animations[0]).setLoop(T.LoopOnce,1).play();
      action.clampWhenFinished=true;
      return t=>{action.paused=false;mixer.setTime(t);m.scene.updateMatrixWorld(true);};
    });
    let positions=0;
    const a=new T.Vector3(),b=new T.Vector3();
    for(const t of seeks){
      for(const seek of players)seek(t);
      for(const draw of draws){
        check(same(draw.morphTargetInfluences,source.morphTargetInfluences),'lost a shape key');
        const ids=draw.geometry.userData.surface.sourceVertices;
        for(let i=0;i<ids.length;i++){
          source.getVertexPosition(ids[i],a).applyMatrix4(source.matrixWorld);
          draw.getVertexPosition(i,b).applyMatrix4(draw.matrixWorld);
          check(a.equals(b),'changed posed position');
        }
        positions+=ids.length;
      }
    }
    const {executed,errors}=await window.study.shot({view:'hand.L',time:1,azimuth:30,elevation:6,scale:.9,fov:18});
    check(!errors.length&&!executed.missing.length && executed.enhanced &&
      executed.deformedMeshes===executed.skinnedMeshes && executed.deformedMeshes>=draws.length && executed.shadowBytes>0 &&
      executed.shadow?.casters>=draws.length && executed.features.shadows.ran,'incomplete shadowed hand');
    // Damage only the independent load, after checking every posed copy.
    const refused=[];
    function reject(expected) {
      try{splitInspection(original);}
      catch(error){
        check(expected.test(error.message),'wrong refusal '+error.message);
        refused.push(error.message);
        return;
      }
      throw Error('admitted damaged mesh');
    }
    full.setDrawRange(3,full.index.count-3);
    reject(/complete indexed fitted surface/);
    full.setDrawRange(0,Infinity);
    full.morphAttributes.normal.pop();
    reject(/matching targets/);
    full.morphAttributes.position.pop();
    const large=()=>{
      try{inspectThreeDeformation(source,{three:T,sourceAttributeCallbacks:false});return false;}
      catch(error){return error.code==='THREE_DEFORMATION_LIMIT';}
    };
    while(large())for(const list of Object.values(full.morphAttributes))list.pop();
    const count=meshes(original).length;
    check(!splitInspection(original) && meshes(original).length===count &&
      source.geometry===full,'changed a surface that fits in one draw');
    return {layout,indices,components,shared:seen.filter(n=>n===2).length,keys:times.length,
      seeks:seeks.length,positions,executed,refused};
  },sha256);
  console.log(JSON.stringify({input,sha256,...result}));
}finally{
  await browser?.close();
  server.kill();
}
