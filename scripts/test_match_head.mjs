#!/usr/bin/env node
/** Portrait controls stay fixed while the measured size of the head can change. */
import assert from 'node:assert/strict';
import {headPlan,matchHead} from './match_head.mjs';

function still(i,azimuth,sharp) {
  const shot={view:'head',time:0,azimuth,elevation:0,scale:1.12,roll:0,fov:17};
  const result={
    view:'head',time:0,preset:'studio',setup:'portrait',clay:null,height:.31,errors:[],
    executed:{enhanced:true,missing:[],features:{shadows:{ran:true},scattering:{ran:true}}},
    rust:{initialized:true},lights:[{at:[-.94,.91,1.13],lux:4.45}],
    photograph:{aim:[0,1.51,0],reachM:.28,lensRadiusM:.0035,exposure:2.6,sky:{lux:.98},
      stage:false,camera:null,count:64,bounce:16},
    headClipping:{nearM:.8,farM:1.6},
    optical:{focus:[0,1.53,0],position:azimuth?[1.2,1.53,0]:[0,1.53,1.2],mm:.001,sharp,fov:17,roll:0}
  };
  return {file:'00'+i+'-head.png',sha256:String(i).repeat(64),shot,result};
}
const source={warnings:[],viewport:{width:640,height:608},hashes:{'/person':'c'.repeat(64)},
  shots:[still(0,0,1.1),still(1,90,1.16)]};
const plan=headPlan(source);
assert.deepEqual(plan.options,{shots:'head',light:'portrait',width:'640',height:'608',photo:'64',bounce:'16'});
assert.deepEqual(plan.views,source.shots.map(x=>x.shot));
assert.deepEqual(plan.frames[1],{nearM:.8,farM:1.6,lensRadiusM:.0035,sharpM:1.16,aim:[0,1.51,0],reachM:.28});
assert.deepEqual(plan.reference,{heightM:.31,modelSha256:'c'.repeat(64)});
const candidate=structuredClone(source.shots[1].result);
candidate.height+=.000302;
plan.check(1,candidate);
assert.equal(candidate.height,.310302);
assert.throws(()=>plan.check(0,candidate),/camera or fit/);
const defaults=structuredClone(source);
delete defaults.shots[0].shot.fov;
assert.deepEqual(headPlan(defaults).frames,plan.frames);
assert.throws(()=>headPlan(null),/missing capture/);

function reject(change,reason) {
  const other=structuredClone(source);
  change(other.shots[1],other);
  assert.throws(()=>headPlan(other),reason);
}
reject((_,r)=>{r.film={fps:10}},/original capture/);
reject((_,r)=>{r.matchedHead=plan.reference},/original capture/);
reject((_,r)=>r.warnings.push('partial'),/original capture/);
reject((_,r)=>{r.viewport.width=0},/viewport/);
reject(s=>{s.file='000-head.png'},/index 1/);
reject(s=>{s.shot=null},/head shot/);
reject(s=>{s.shot.view='body'},/head shot/);
reject(s=>{s.shot.time=.5},/head shot/);
reject(s=>{s.shot.fov=25},/head shot/);
reject(s=>{s.shot.open=1},/head shot/);
reject(s=>{s.result.height+=.001},/inconsistent/);
reject(s=>{s.result.photograph.aim[0]+=.0001},/inconsistent/);
reject(s=>{s.result.photograph.lensRadiusM=.0012},/inconsistent/);
reject(s=>{s.result.photograph.lensRadiusM=0},/exposure/);
reject(s=>{s.result.optical.subjectM=0},/optical/);
reject(s=>{s.result.optical.subjectM=1.2},/focus mode/);
reject(s=>{s.result.photograph.bounce=12},/inconsistent/);
reject(s=>{s.result.headClipping=undefined},/clipping/);
reject(s=>{s.result.headClipping.farM=1.1},/clipping/);
reject(s=>{s.result.optical.sharp=Infinity},/optical/);
reject(s=>{s.result.executed.features.shadows.ran=false},/incomplete/);
reject(s=>{s.result.photograph.camera={iso:100}},/head stills/);

for(const change of [
  r=>{r.photograph.reachM+=.001}, r=>{r.photograph.aim[1]+=.00015},
  r=>{r.optical.sharp+=.0001}, r=>{r.optical.position[2]+=.0001},
  r=>{r.headClipping.farM+=.0001}, r=>{r.lights[0].lux+=.01},
  r=>{r.executed.missing.push('scattering')}, r=>{r.errors.push('missing frame')}
]){
  const other=structuredClone(candidate);
  change(other);
  assert.throws(()=>plan.check(1,other),/--match-head/);
}
// A moving head changes the aim of the camera. Match each frame's focus and
// clipping planes, even if the new haircut changes the measured bounds.
const movie=structuredClone(source);
const first={...movie.shots[0].shot,time:.2};
movie.film={fps:10,shutter:0,start:.2,end:.5,count:3,keys:[first,{...first,time:.5,azimuth:90}]};
movie.shots=Array.from({length:3},(_,i)=>{
  const frame=still(i,30*i,1.09+i*.01);
  const time=.2+i/10;
  frame.file=String(i).padStart(5,'0')+'.png';
  frame.shot={time,open:0};
  frame.result.time=time;
  frame.result.headClipping.nearM+=i*.02;
  frame.result.optical.focus[0]=i*.01;
  return frame;
});
const filmPlan=headPlan(movie);
assert.deepEqual(filmPlan.views,movie.film.keys);
assert.deepEqual(filmPlan.options,{...plan.options,film:'10',shutter:'0'});
filmPlan.checkFilm(movie.film,2.4);
for(const [i,entry]of movie.shots.entries()){
  const frame=filmPlan.frames[i];
  assert.equal(frame.nearM,entry.result.headClipping.nearM);
  assert.equal(frame.sharpM,entry.result.optical.sharp);
  assert.equal(frame.time,entry.shot.time);
  filmPlan.check(i,{...entry.result,height:.312});
}
// A fixed lens follows the camera, even when the subject changes distance.
const manual=structuredClone(movie);
for(const {result:r} of manual.shots){
  r.optical.subjectM=r.optical.sharp;
  r.optical.sharp=1.15;
  r.photograph.lensRadiusM=.0012;
}
const manualPlan=headPlan(manual);
for(const [i,frame] of manualPlan.frames.entries()){
  assert.equal(frame.sharpM,1.15);
  assert.equal(frame.subjectM,movie.shots[i].result.optical.sharp);
  assert.equal(frame.lensRadiusM,.0012);
  manualPlan.check(i,manual.shots[i].result);
  assert.throws(()=>manualPlan.check(i,movie.shots[i].result),/exposure/);
}
manual.shots[1].result.optical.sharp+=.01;
assert.throws(()=>headPlan(manual),/fixed distance/);
const fixed=structuredClone(movie);
fixed.film.keys.pop();
headPlan(fixed).checkFilm(fixed.film,.5);
assert.throws(()=>filmPlan.check(1,movie.shots[0].result),/recorded time/);
assert.throws(()=>filmPlan.checkFilm(movie.film,.4),/timing/);
for(const extra of [{end:.51},{start:0},{fps:11},{count:4},{keys:[first]},{shutter:45}]){
  assert.throws(()=>filmPlan.checkFilm({...movie.film,...extra},2.4),/timing/);
}
for(const damage of [
  r=>{r.film.shutter=180}, r=>{r.film.count--}, r=>{r.film.end=.52;r.film.keys[1].time=.1},
  r=>{r.film.keys=[]}, r=>{r.film.keys[1].view='body'}, r=>{r.film.keys[1].time=.45},
  r=>{r.film.keys.splice(1,0,{...first})}, r=>{r.film.keys[0].time=.3},
  r=>{r.film.fps=0}, r=>{r.shots[0].file='000-head.png'}, r=>{r.shots[1].shot.open=.01},
  r=>{r.shots[1].shot.time+=.01}, r=>{r.shots[1].result.time+=.01},
  r=>{r.shots[1].result.headClipping.nearM=0}, r=>{r.shots[2].result.photograph.aim[0]+=.01}
]){
  const changed=structuredClone(movie);
  damage(changed);
  assert.throws(()=>headPlan(changed),/--match-head/);
}

const options={'match-head':'first/capture.json',capture:'second',preset:'studio',stage:'on'};
for(const extra of [{'focus-m':'.95'},{'aperture-mm':'7'},{film:'10'},{photo:'512'},{width:'640'},{turn:'90'},{shots:'body'},{clay:true},{'allow-missing':true}]){
  await assert.rejects(matchHead({...options,...extra},'head.glb'),/use MODEL/);
}
await assert.rejects(matchHead(options,'head.obj'),/use MODEL/);
// The test program itself is a readable file but cannot be a JSON receipt.
await assert.rejects(matchHead({...options,'match-head':process.argv[1]},'head.glb'),/invalid capture JSON/);
console.log('ok matched portrait stills and zero-shutter films, fixed and automatic focus, separate measured heights, rejected controls and option conflicts');
