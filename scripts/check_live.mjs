#!/usr/bin/env node
/** Use the live view as a person would. First file: anyone who moves. Second: anyone. Exits with 1 when a control does nothing. */
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {createRequire} from 'node:module';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const repo=fileURLToPath(new URL('../',import.meta.url));
const people=process.argv.slice(2);
const hands=people[0]==='--hands';
if(hands)people.shift();
if(people.length!==2){console.error('node scripts/check_live.mjs [--hands] MOVING.glb OTHER.glb');process.exit(2);}
const {chromium}=createRequire(path.join(repo,'out/vis/package.json'))('playwright-core');
const server=spawn(process.execPath,[path.join(repo,'scripts/studio.mjs'),...people],{stdio:['ignore','pipe','inherit']});
let browser,failed=0;
const check=(what,ok)=>{console.log(ok?'ok    ':'FAILED',what);failed+=!ok;};
try{
  const [url]=await once(server.stdout,'data');
  const start=new URL(String(url).trim());
  if(hands)start.searchParams.set('view','hand.L');
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const page=await browser.newPage({viewport:{width:900,height:900}});
  const ready=async(photo=false)=>{
    await page.waitForFunction(p=>window.studyError||(p?window.study?.first?.taken:window.study?.live?.().frames>0),photo,{timeout:180000});
    const error=await page.evaluate(()=>window.studyError);
    if(error)throw Error(error);
  };
  const now=()=>page.evaluate(()=>window.study.live());
  await page.goto(start.href,{waitUntil:'domcontentloaded'});
  await ready();
  const wait=async()=>{
    await page.waitForFunction(n=>window.studyError||window.study.live().frames>n+1,(await now()).frames);
    const error=await page.evaluate(()=>window.studyError);
    if(error)throw Error(error);
  };
  const a=await now();await wait();const b=await now();
  const opening=await page.evaluate(()=>window.study.first.sampling);
  check('the first shot reports the live canvas',opening.mode==='live'&&opening.settle===3
    &&opening.width===1800&&opening.height===1800&&a.pixels.join('x')==='1800x1800');
  check('the motion runs',a.playing&&b.time!==a.time);
  check('new pictures are drawn',b.frames>a.frames);
  await page.getByRole('button',{name:'Pause'}).click();
  const c=await now();await wait();const d=await now();
  check('Pause stops it',!c.playing&&c.time===d.time);
  await page.mouse.move(400,300);await page.mouse.down();await page.mouse.move(520,300,{steps:4});await page.mouse.up();
  const e=await now();
  check('dragging turns the camera by 48 degrees',Math.abs(d.azimuth-e.azimuth-48)<.5);
  await page.mouse.wheel(0,-300);await wait();
  check('the wheel zooms in',(await now()).scale<.8*e.scale);
  const canvas=page.locator('canvas');
  await canvas.press('ArrowLeft');await wait();
  check('keyboard turns the displayed view',(await now()).shown.azimuth===e.azimuth+5);
  const slider=page.getByRole('slider',{name:'Time in seconds'});
  await slider.press('End');await wait();
  check('seek to the last pose',(await now()).shown.time===await page.evaluate(()=>window.study.duration));
  await slider.press('Home');await wait();
  check('seek back to the first pose',(await now()).shown.time===0);
  await page.getByRole('button',{name:'Play',exact:true}).click();await wait();
  check('motion restarts',(await now()).time>0);
  // Hold the handle where it is. It must stop there, without a change of its value.
  const held=async()=>{
    const {x,y,width,height}=await slider.boundingBox(),{time}=await now();
    // The handle is as wide as the slider is high. A frame passes between looking and pressing.
    await page.mouse.move(x+height/2+(time+.05)/await page.evaluate(()=>window.study.duration)*(width-height),y+height/2);
    await page.mouse.down();await wait();const one=await now();await wait();const two=await now();
    await page.mouse.up();
    return !one.playing&&one.time===two.time&&one.time>0;
  };
  check('holding the handle of the slider stops the motion',await held());
  if(!(await now()).playing)await page.getByRole('button',{name:'Play',exact:true}).click();
  await wait();
  await slider.click({position:{x:32,y:5}});await wait();
  const paused=await now();
  check('seeking pauses a moving subject',!paused.playing&&paused.shown.time>0);
  const camera=page.getByRole('combobox',{name:'Camera'});
  const hasEyes=!hands&&await camera.locator('option[value="iris"]').count()>0;
  const angle=hands?'thumb.R':hasEyes?'iris.R':await camera.locator('option').nth(1).getAttribute('value');
  if(hands){
    check('one left hand entry',await camera.getByRole('option',{name:'Left hand',exact:true}).count()===1);
    for(const side of ['shoulder.L','shoulder.R','elbow.L','elbow.R','knee.L','knee.R','hand.R','fingertip.R','fingertip.L','thumb.L','hand']){
      await camera.selectOption(side);await wait();
      check('switch to '+side,(await now()).shown.view===side);
    }
  }
  if(hasEyes){
    for(const side of ['L','R']){
      const view='iris.'+side;
      await camera.selectOption(view);await wait();
      check('follow '+view,(await now()).shown.view===view);
    }
  }
  await camera.selectOption(angle);await wait();
  check('camera changes and resets zoom',(await now()).shown.view===angle&&(await now()).scale===1);
  const light=page.getByRole('combobox',{name:'Light'});
  await Promise.all([page.waitForNavigation(),light.selectOption('window')]);
  await ready();
  const before=(await now()).shown;
  if(hasEyes)check('tracks right eye after navigation',await page.evaluate(()=>
    window.study.first.optical.tracking?.joint==='eye.R'));
  if(hands)check('tracks right thumb after navigation',await page.evaluate(()=>
    window.study.first.optical.tracking.joint==='finger1-3.R'));
  check('light changes at the same pose',before.time===paused.shown.time&&before.view===angle
    &&await page.evaluate(()=>window.study.first.setup==='window'));
  await page.setViewportSize({width:540,height:632});await wait();
  check('the live canvas samples thin features after resize',(await now()).pixels.join('x')==='1080x1264');
  const button=name=>page.getByRole('button',{name,exact:true});
  await Promise.all([page.waitForNavigation(),button('Photograph').click()]);
  await ready(true);
  const photo=await page.evaluate(()=>window.study.first);
  const canvases=await page.locator('canvas').evaluateAll(all=>all.map(c=>[c.width,c.height]));
  check('the exposure includes the extra column and two rows',photo.sampling.mode==='output'&&photo.sampling.settle===0
    &&photo.sampling.width===541&&photo.sampling.height===634
    &&canvases[0].join('x')==='541x634');
  check('the finished photograph is the size of the window',canvases[1]?.join('x')==='540x632');
  check('photograph uses the displayed frame and light',photo.view===angle&&photo.time===before.time&&photo.setup==='window');
  check('photograph ran all requested passes',photo.taken.frames.length>0&&photo.taken.reflected.frames>0&&!photo.executed.missing.length);
  const [download]=await Promise.all([page.waitForEvent('download'),button('Save PNG').click()]);
  const chunks=[];
  for await(const part of await download.createReadStream())chunks.push(part);
  const png=Buffer.concat(chunks);
  check('saved photograph is a viewport-sized PNG',png.toString('hex',0,8)==='89504e470d0a1a0a'
    &&png.readUInt32BE(16)===540&&png.readUInt32BE(20)===632);
  await Promise.all([page.waitForNavigation(),button('Back to live').click()]);
  await ready();
  const after=await now();
  check('return pauses on the same subject, frame and camera',!after.playing
    &&Object.keys(before).every(k=>after.shown[k]===before[k]));
  check('live and photographic cameras coincide',await page.evaluate(({focus,position})=>{
    const live=window.study.first.optical;
    return [focus,position].every((v,i)=>v.every((x,j)=>Math.abs(x-(i?live.position:live.focus)[j])<1e-7));
  },photo.optical));
  await Promise.all([page.waitForNavigation(),page.locator('#bar button').nth(1).click()]);
  await ready();
  const name=path.basename(people[1]).replace(/\.\w+$/,'');
  check('the bar switches to the second person',await page.locator('#bar button[aria-pressed=true]').textContent()===name);
  await page.emulateMedia({reducedMotion:'reduce'});
  await page.goto(start.href);
  await ready();
  check('reduced motion starts paused',!(await now()).playing);

  // Reuse this server for two scripted shots. Only the canvas density may change.
  const still=new URL(start);
  still.searchParams.delete('live');
  still.searchParams.set('view',angle);
  still.searchParams.set('light','window');
  const capture=async()=>{
    await page.goto(still.href);
    await page.waitForFunction(()=>window.study?.first||window.studyError,null,{timeout:60000});
    return page.evaluate(()=>{
      if(window.studyError)throw Error(window.studyError);
      const {sampling,optical,lights}=window.study.first;
      const {width,height}=document.querySelector('canvas');
      return {sampling,optical,lights,width,height};
    });
  };
  const normal=await capture();
  still.searchParams.set('live-sampling','');
  const dense=await capture();
  check('ordinary captures draw at the output size',normal.sampling.mode==='output'&&normal.sampling.settle===3
    &&normal.width===540&&normal.height===632&&normal.sampling.width===normal.width&&normal.sampling.height===normal.height);
  check('live sampling matches the resized viewer',dense.sampling.mode==='live'&&dense.sampling.settle===3
    &&dense.width===1080&&dense.height===1264&&dense.sampling.width===dense.width&&dense.sampling.height===dense.height);
  check('sampling keeps the same camera and lights',JSON.stringify([normal.optical,normal.lights])
    ===JSON.stringify([dense.optical,dense.lights]));
  if(hands){
    // The menu changing is not sufficient. Check what the camera actually
    // followed at a nonzero time, including the unsuffixed left views.
    for(const [part,node] of [['elbow','lowerarm01'],['shoulder','upperarm01'],['knee','lowerleg01']]){
      const views=await page.evaluate(async part=>{
        const time=window.study.duration/2, result=[];
        for(const suffix of ['', '.L', '.R']){
          const {optical}=await window.study.shot({view:part+suffix,time});
          result.push({focus:optical.focus,joint:optical.tracking?.joint});
        }
        return result;
      },part);
      const [plain,left,right]=views;
      check(part+' defaults to left',left.joint===node+'.L'&&JSON.stringify(plain)===JSON.stringify(left));
      check(part+' follows the other side',right.joint===node+'.R'
        &&Math.hypot(...left.focus.map((x,i)=>x-right.focus[i]))>0);
    }
  }
}finally{
  await browser?.close();
  server.kill();
}
process.exitCode=failed?1:0;
