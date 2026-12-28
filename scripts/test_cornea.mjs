#!/usr/bin/env node
/** Optical geometry, chart support and resampling in the native studio. */
import assert from 'node:assert/strict';
import {corneas,irisHit,reproject,through} from '../web/cornea.mjs';

// A second, meridional construction. Work in signed angles, intersect
// the back of the cornea by bisection and find the centre by shooting
// from the camera. This uses neither the vector refraction helper nor
// the inverse radial lookup used to display the painted iris.
function root(f,low,high){
  assert(f(low)<=0&&f(high)>=0,'ray outside bracket');
  for(let i=0;i<56;i++){
    const mid=(low+high)/2;
    if(f(mid)<0)low=mid;else high=mid;
  }
  return (low+high)/2;
}

function plane(x,camera){
  const near=Math.sqrt(12.1**2-x*x);
  const z=near+1.08*(1-(x/6.02)**2);
  const n=Math.atan(x/near+2*1.08*x/6.02**2);
  const view=Math.atan2(camera[0]-x,camera[2]-z);
  const glass=n+Math.asin(Math.sin(view-n)/1.376);
  const back=u=>5.88+Math.sqrt(6.8**2-u*u);
  const t=root(s=>back(x-s*Math.sin(glass))-z+s*Math.cos(glass),0,2);
  const u=x-t*Math.sin(glass);
  const axis=Math.asin(u/6.8);
  const inside=axis+Math.asin(Math.sin(glass-axis)*1.376/1.336);
  return u-(back(u)-9.58)*Math.tan(inside);
}

const camera=degrees=>{
  const t=Math.PI*degrees/180;
  return [820*Math.sin(t),0,820*Math.cos(t)];
};

const reports=[];
for(const angle of [0,20,30,45,60]){
  const eye=camera(angle);
  const expected=root(x=>plane(x,eye),-.1,4.1);
  const actual=root(x=>through(x,0,eye)[0],-.1,4.1);
  const error=Math.abs(expected-actual);
  assert(error<.1,'pupil centre differs from the ray construction');
  if(angle)assert(Math.abs(expected)>.1,'flat control has no parallax');
  assert(Math.abs(through(-actual,0,camera(-angle))[0])<1e-8);
  assert(Math.abs(through(0,actual,[0,eye[0],eye[2]])[1])<1e-8);
  reports.push({angleDeg:angle,expectedMm:expected,actualMm:actual,errorMm:error});
}

// Reference radii in the frontal *image*. No second magnification.
for(const r of [1,1.85,3,4.1,5.2]){
  for(let i=0;i<32;i++){
    const a=i*Math.PI/16,x=r*Math.cos(a),y=r*Math.sin(a);
    const [u,v]=through(x,y,[0,0,1e8]);
    assert(Math.hypot(u-x,v-y)<.0001);
  }
}
assert.deepEqual(irisHit(0,0,[0,0,-1]),[0,0]);
assert.equal(irisHit(5.8,0,[0,0,-1]),null);

for(const degrees of [0,20,30,45,60,70,80]){
  const eye=camera(degrees);
  let prev=-Infinity;
  for(let i=-600;i<=600;i++){
    const x=i/100;
    const [u,v]=through(x,0,eye);
    if(Math.abs(x)>=5.32)assert.deepEqual([u,v],[x,0]);
    assert(Number.isFinite(u)&&u>=prev&&v===0,'folded iris');
    if(i>-600)assert(u-prev<.1,'gap in the outer iris');
    prev=u;
  }
}

// Straddle the shoulder of the cap as well as its centre. The two
// directions sampled from each cell must retain their orientation on an
// oblique axis, including the strip already hidden from the camera.
for(const angle of [30,45,60,70,80,90]){
  const [s,,z]=camera(angle);
  const eye=[.8*s,.6*s,z];
  for(let i=-43;i<=43;i++){
    for(let j=-43;j<=43;j++){
      const x=i/8,y=j/8;
      const [a,b]=through(x,y,eye);
      const [c,d]=through(x+.125,y,eye);
      const [e,f]=through(x,y+.125,eye);
      assert((c-a)*(f-b)>(d-b)*(e-a),'inverted iris cell');
    }
  }
}

// Save an off-axis take, change the gaze and return. Each draw must
// sample the original chart and leave alpha and the white untouched.
const n=1024,src=new Uint8Array(4*n*n);
for(let i=0;i<src.length;i+=4){
  src[i]=(i>>2)%256;
  src[i+1]=(i>>12)%256;
  src[i+2]=17;
  src[i+3]=255;
}
const dst=src.slice();
reproject(src,dst,[0,0,1e8]);
assert.deepEqual(dst,src);
reproject(src,dst,camera(60));
const turned=dst.slice();
const centre=4*(512*n+512);
assert(Math.abs(turned[centre]-src[centre])>24);
reproject(src,dst,camera(-30));
assert.notEqual(dst[centre],turned[centre]);
reproject(src,dst,camera(60));
assert.deepEqual(dst,turned);
for(let i=0;i<n*n;i++){
  const x=i%n-511.5,y=Math.floor(i/n)-511.5;
  assert.equal(dst[4*i+2],17);
  assert.equal(dst[4*i+3],255);
  if(x*x+y*y>(32*5.52)**2){
    assert.equal(dst[4*i],src[4*i]);
    assert.equal(dst[4*i+1],src[4*i+1]);
  }
}
assert.throws(()=>reproject(src,src,camera(60)),/distinct/);
assert.throws(()=>reproject(src,dst,[NaN,0,40]),/camera/);
assert.throws(()=>reproject(src,dst,[0,1,0]),/camera/);
assert.throws(()=>reproject(src,dst.subarray(4),camera(30)),/distinct/);

// Skip construction and previous generations. Never silently accept a
// malformed chart on a supported detailed rig.
const earlier={asset:{generator:'FrankenPeople',extras:{model:'frankenpeople.body/15'}}};
assert.equal(corneas(earlier),undefined);
const bad={isSkinnedMesh:true,material:{name:'Corneal film and sclera'},geometry:{attributes:{}}};
const scene={traverse(f){f(bad);}};
const asset={generator:'FrankenPeople',extras:{model:'frankenpeople.body/16'}};
assert.equal(corneas({asset,scene}),undefined);
asset.extras.irisChart='frankenpeople.iris/1';
assert.throws(()=>corneas({asset,scene}),/eye attributes/);
assert.throws(()=>corneas({asset,scene:{traverse(){}}}),/two eyes/);
asset.extras.irisChart='frankenpeople.iris/2';
assert.equal(corneas({asset,scene}),undefined);
console.log(JSON.stringify({tests:'cornea',reports,passed:true}));
