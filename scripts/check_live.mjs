#!/usr/bin/env node
/** Use the live view as a person would. First file: anyone who moves. Second: anyone. Exits with 1 when a control does nothing. */
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {createRequire} from 'node:module';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const repo=fileURLToPath(new URL('../',import.meta.url));
const people=process.argv.slice(2);
if(people.length!==2){console.error('node scripts/check_live.mjs MOVING.glb OTHER.glb');process.exit(2);}
const {chromium}=createRequire(path.join(repo,'out/vis/package.json'))('playwright-core');
const server=spawn(process.execPath,[path.join(repo,'scripts/studio.mjs'),...people],{stdio:['ignore','pipe','inherit']});
let browser,failed=0;
const check=(what,ok)=>{console.log(ok?'ok    ':'FAILED',what);failed+=!ok;};
try{
  const [url]=await once(server.stdout,'data');
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const page=await browser.newPage({viewport:{width:900,height:900}});
  const ready=async()=>{
    await page.waitForFunction(()=>window.study?.live||window.studyError,null,{timeout:60000});
    const error=await page.evaluate(()=>window.studyError);
    if(error)throw Error(error);
  };
  const now=()=>page.evaluate(()=>window.study.live());
  await page.goto(String(url).trim(),{waitUntil:'domcontentloaded'});
  await ready();
  const wait=()=>page.waitForTimeout(1000);
  const a=await now();await wait();const b=await now();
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
  await Promise.all([page.waitForNavigation(),page.locator('#bar button').nth(1).click()]);
  await ready();
  const name=path.basename(people[1]).replace(/\.\w+$/,'');
  check('the bar switches to the second person',await page.locator('#bar button[aria-pressed=true]').textContent()===name);
}finally{
  await browser?.close();
  server.kill();
}
process.exitCode=failed?1:0;
