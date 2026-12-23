#!/usr/bin/env node
/** Merged shape targets must give the same skin at every key, and only targets in step may merge. */
import assert from 'node:assert/strict';
import {mergeTargets,targetWeights} from '../web/morphs.mjs';

const POINTS=50,KEYS=7;
let seed=1;
const dice=()=>(seed=seed*48271%2147483647)/2147483647-.5;
/** A mesh whose targets follow the given courses, one function of the key for each. */
function make(courses,moving=true) {
  const table=()=>courses.map(()=>({array:Float32Array.from({length:3*POINTS},dice)}));
  const values=Float32Array.from({length:KEYS*courses.length},(_,i)=>courses[i%courses.length](Math.floor(i/courses.length)));
  return {mesh:{name:'skin',userData:{},geometry:{morphAttributes:{position:table(),normal:table()}},
      morphTargetInfluences:courses.map(f=>f(0)),morphTargetDictionary:{}},
    clip:moving?{tracks:[{name:'skin.morphTargetInfluences',values}]}:undefined};
}
/** Every coordinate of both attributes at every key. */
function skin({mesh,clip}) {
  const {position,normal}=mesh.geometry.morphAttributes,n=position.length;
  const rows=clip?Array.from({length:clip.tracks[0].values.length/n},(_,k)=>clip.tracks[0].values.slice(k*n,(k+1)*n)):[mesh.morphTargetInfluences];
  return rows.flatMap(row=>[position,normal].flatMap(all=>Array.from({length:3*POINTS},(_,p)=>all.reduce((a,t,i)=>a+row[i]*t.array[p],0))));
}
const near=(a,b)=>a.length===b.length&&a.every((x,i)=>Math.abs(x-b[i])<1e-5);
const rise=k=>k/6,late=k=>Math.max(0,k-3)/3;
for(const [what,courses,left,moving] of [
  ['left and right in step',[rise,rise,late,late],2],
  ['one at a fixed share of the other',[rise,k=>.25*rise(k),late],2],
  ['one that never acts',[rise,()=>0,late],2],
  ['all different',[rise,late,k=>rise(k)**2],3],
  ['a still pose',[()=>.3,()=>.9,()=>0],1,false],
]){
  const one=make(courses,moving),before=skin(one),row=[...one.mesh.morphTargetInfluences];
  assert.equal(mergeTargets(one.mesh,one.clip),left,what);
  assert.equal(one.mesh.geometry.morphAttributes.normal.length,left,what);
  assert(near(skin(one),before),what+': the skin moved');
  assert(near(targetWeights(one.mesh),row),what+': the reported weights changed');
  one.mesh.geometry.morphAttributes.position[0].array[0]+=.01;
  assert(!near(skin(one),before),what+': a planted fault went unseen');
  console.log('ok',what,courses.length,'->',left);
}
