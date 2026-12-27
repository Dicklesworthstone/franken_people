#!/usr/bin/env node
/** Local checks for the optional meter, including refusals before a browser opens. */
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {runInNewContext} from 'node:vm';
import {meterReading,watchMeter} from './record_gain.mjs';

const live={preset:'studio',requested:{autoExposure:true,localExposure:true},sampling:{settle:3}};
const sample=[1.5,.125,0,900000];
assert.deepEqual(meterReading(live,sample),{
  gain:1.5,globalMultiplier:1.5,averageLuma:.125,ev100:0,histogramWeight:900000,localExposure:true
});
for(const [gain,globalMultiplier] of [[.03125,1/16],[32,16]]){
  const row=meterReading(live,[gain,.25,1,4000]);
  assert.equal(row.gain,gain);
  assert.equal(row.globalMultiplier,globalMultiplier);
}
for(const shot of [null,{}, {...live,photograph:{}},{...live,preset:'parity'},
  {...live,sampling:{settle:0}},{...live,sampling:{settle:'3'}},{...live,requested:{autoExposure:true}},
  {...live,requested:{autoExposure:false,localExposure:false}}])
  assert.throws(()=>meterReading(shot,sample),/live studio meter/);
for(const values of [null,[],sample.slice(1),[...sample,1],[NaN,.125,0,1],[1,.125,Infinity,1],[1,.125,,1]])
  assert.throws(()=>meterReading(live,values),/four finite/);
for(const values of [[0,.125,0,1],[1,0,0,1],[1,.25,0,1],[1,.125,0,0],[1,.125,0,1.5]])
  assert.throws(()=>meterReading(live,values),/invalid exposure reading/);

// Serialize the observer the way Playwright does. Invalid buffers must fail before any GPU command.
function observe(buffers,origin='http://127.0.0.1:1234',top=true){
  class Device {
    createBuffer(descriptor){return descriptor;}
  }
  const window={};
  window.top=top?window:{};
  const context={window,location:{origin},GPUDevice:Device,GPUBufferUsage:{STORAGE:128,COPY_SRC:4}};
  const original=Device.prototype.createBuffer;
  runInNewContext('('+watchMeter.toString()+')("http://127.0.0.1:1234")',context);
  if(!window.readStudioMeter)assert.equal(Device.prototype.createBuffer,original);
  const device=new Device();
  for(const desc of buffers)assert.equal(device.createBuffer(desc),desc);
  return window.readStudioMeter;
}
assert.equal(observe([],'http://127.0.0.1:1235'),undefined);
assert.equal(observe([],undefined,false),undefined);
const descriptor={label:'f3d-auto-exposure-state',size:16,usage:132};
for(const buffers of [[],[{...descriptor,label:'other'}],[descriptor,descriptor],
  [{...descriptor,size:32}],[{...descriptor,usage:128}],[{...descriptor,usage:4}]])
  await assert.rejects(observe(buffers)(),/expected one readable/);

const studio=fileURLToPath(new URL('./studio.mjs',import.meta.url));
for(const options of [[],['--capture','.','--photo','16'],['--capture','.','--forward'],
  ['--capture','.','--preset','parity'],['--capture','.','--preset','cinematic']]){
  const run=spawnSync(process.execPath,[studio,'absent.glb','--record-gain',...options],{encoding:'utf8',timeout:10000});
  assert.ifError(run.error);
  assert.equal(run.status,1);
  assert.match(run.stderr,/--record-gain needs --capture/);
}
console.log('Studio meter checks passed');
