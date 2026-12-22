#!/usr/bin/env node
/** Exercise the local editor against real Wasm, GLB bytes and the FrankenThreeD GPU renderer.
 * node scripts/check_editor.mjs WEB_BINDINGS NEW_DIRECTORY
 * Install playwright-core under out/vis. Use CHROMIUM_PATH for a different browser.
 */
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {createHash} from 'node:crypto';
import {once} from 'node:events';
import {mkdir,readFile,writeFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const [bindings,out] = process.argv.slice(2);
if (!bindings || !out) throw Error('Pass WEB_BINDINGS NEW_DIRECTORY.');
const root = fileURLToPath(new URL('../',import.meta.url));
const sha = b => createHash('sha256').update(b).digest('hex');
const {chromium} = createRequire(path.join(root,'out/vis/package.json'))('playwright-core');
const receipt = {errors:[],warnings:[],captures:[],downloads:[],
  wasm:sha(await readFile(path.join(bindings,'fp_wasm_bg.wasm')))};
await mkdir(out);
const server = spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),'--forms',bindings],
  {stdio:['ignore','pipe','inherit']});
/** The shape corrections of a squat with the arms held forward, in the order of the export. */
const bends=['Hip.L','Knee.L','Hip.R','Knee.R','Fold.L','Fold.R','Groin.L','Groin.R','Reach.L','Reach.R'];
let browser;

async function check(url) {
  const page = await browser.newPage({viewport:{width:1440,height:920},reducedMotion:'reduce'});
  const external = new Set();
  page.on('request', r => {
    if (/^https?:/.test(r.url()) && new URL(r.url()).origin!==url.origin) external.add(r.url());
  });
  page.on('console', msg => {
    if (msg.type()==='error') receipt.errors.push(msg.text());
    if (msg.type()==='warning') receipt.warnings.push(msg.text());
  });
  page.on('pageerror', error => receipt.errors.push(error.message));
  const state = () => page.locator('#stage').getAttribute('data-state');
  const settle = async (expected='ready') => {
    await page.waitForFunction(()=>['error','ready'].includes(document.querySelector('#stage').dataset.state));
    assert.equal(await state(),expected,await page.locator('#status').textContent());
    assert.equal(await page.locator('#export').isEnabled(),expected==='ready');
  };
  async function capture(file) {
    const metrics = await page.evaluate(() => {
      const canvas = document.querySelector('canvas');
      const rect = canvas.getBoundingClientRect();
      return {width:innerWidth,height:innerHeight,overflow:document.body.scrollWidth-innerWidth,
        canvas:[rect.width,rect.height,canvas.width,canvas.height],sections:document.querySelector('#depths').textContent};
    });
    assert.equal(metrics.overflow,0);
    assert(metrics.canvas.every(n=>n>0));
    const bytes = await page.screenshot({path:path.join(out,file+'.png')});
    receipt.captures.push({file,sha256:sha(bytes),...metrics});
  }
  async function download(kind,file) {
    const event = page.waitForEvent('download');
    await page.click('#'+kind);
    const download = await event;
    const bytes = await readFile(await download.path());
    await writeFile(path.join(out,file),bytes,{flag:'wx'});
    receipt.downloads.push({file,length:bytes.length,sha256:sha(bytes)});
    return bytes;
  }
  async function inspect(name) {
    if (!await page.locator('#record').isVisible()) await page.locator('#inspect summary').click();
    const report = JSON.parse(await download('record',name+'.json'));
    assert(report.scene.rust.enabled && report.scene.rust.initialized && report.scene.rust.wasmCalls>0);
    assert(report.scene.adapter && report.scene.visual.name==='studio');
    return report;
  }
  await page.goto(url.href);
  await settle();
  assert.equal((await page.request.get(new URL('/person',url).href)).status(),404);
  assert.equal((await page.request.get(new URL('/Cargo.toml',url).href)).status(),404);
  await capture('initial');
  await page.selectOption('#preset','muscular');
  await settle();
  const study = await inspect('muscular');
  const build = study.models.at(-1).info;
  assert.equal(build.person.request.muscularity,1);
  assert.equal(build.fit.muscle_source,'explicit');
  assert(Math.abs(build.fit.height_m-1.88)<1e-9);
  assert(Math.abs(build.fit.mass_proxy_kg-107)<1e-6);
  await capture('muscular');
  await page.selectOption('#preset','short');
  await settle();
  await page.click('#pin');
  await settle();
  await page.selectOption('#preset','tall');
  await settle();
  await page.click('#slice');
  await page.waitForSelector('#cuts li');
  await capture('torsos');
  const report = await inspect('torsos');
  assert.deepEqual(report.models.map(m=>m.info.person.request.height_m),[1.6,1.8796]);
  assert.deepEqual(report.models.map(m=>m.info.person.request.mass_kg),[100,55]);
  for (const {section,info} of report.models) {
    assert.equal(section.rings.length,3);
    assert.equal(section.open_components,0);
    assert(Math.abs(section.plane.origin_m[2]-info.fit.height_m*.6)<1e-9);
    assert(section.rings.every(r=>r.path_m.every(p=>Math.abs(p[2]-section.plane.origin_m[2])<1e-9)));
  }
  await page.locator('#level').fill('35');
  await page.waitForFunction(()=>document.querySelector('#cuts').textContent.includes('2 loops'));
  assert.equal(await page.locator('#cuts li').count(),4);
  await page.locator('canvas').press('ArrowRight');
  await page.waitForFunction(()=>document.querySelector('[data-angle="0"]').getAttribute('aria-pressed')==='false');
  await page.click('[data-angle="35"]');
  await page.waitForFunction(()=>document.querySelector('[data-angle="35"]').getAttribute('aria-pressed')==='true');
  await capture('thighs');
  await page.selectOption('#action','clip/squat');
  await settle();
  assert.equal(await page.locator('#guides path').count(),0);
  await page.locator('#time').fill('1.25');
  await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='1.25 s');
  const mid = await inspect('squat');
  assert.equal(mid.scene.position,1.25);
  assert.equal(mid.scene.weights.length,2);
  for (const row of mid.scene.weights) {
    assert.equal(row.length,bends.length);
    assert(row.slice(0,4).every(x=>x>0));
    assert(row.slice(4).every(x=>x>0 && x<=1));
  }
  await capture('squat');
  const glb = await download('export','squat.glb');
  assert.equal(glb.toString('ascii',0,4),'glTF');
  assert.equal(glb.readUInt32LE(8),glb.length);
  const model = JSON.parse(glb.toString('utf8',20,20+glb.readUInt32LE(12)));
  assert.equal(model.asset.extras.id,mid.models[1].info.person.id);
  assert.deepEqual(model.meshes[0].extras.targetNames,bends);
  assert(model.animations[0].channels.some(c=>c.target.path==='weights'));
  const saved = JSON.parse(await download('save','tall.json'));
  assert.deepEqual(saved,mid.models[1].info.person.request);
  await page.click('#play');
  await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='2.50 s');
  await page.click('#play');
  await page.waitForFunction(()=>Number(document.querySelector('#time').value)<1.25);
  await page.click('#play');
  assert.equal(await page.locator('#play').getAttribute('aria-label'),'Play');
  await page.fill('#mass_kg','30');
  await settle('error');
  assert.equal(await page.locator('#currentPath').getAttribute('d'),'');
  await page.fill('#mass_kg','60');
  await page.fill('#height_m','170');
  await page.fill('#waist','0.7');
  await page.fill('#waist','-0.1');
  await settle();
  const modified = JSON.parse(await download('save','edited.json'));
  assert.deepEqual([modified.height_m,modified.mass_kg,modified.build.waist],[1.7,60,-.1]);
  await page.locator('#file').setInputFiles(path.join(out,'tall.json'));
  await page.waitForFunction(()=>document.querySelector('#preset').value==='loaded');
  await settle();
  assert.equal(sha(await download('export','reopened.glb')),sha(glb));
  await page.selectOption('#action','clip/walk');
  await settle();
  await page.click('[data-angle="90"]');
  await page.locator('#time').fill('2.2');
  await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='2.20 s');
  const stride = await inspect('walk');
  // Both have covered more than two metres, and both are still on their own turntable.
  assert(stride.scene.travel_m.every(d=>d>2));
  assert(stride.scene.pelvis_m.every((p,i)=>Math.abs(p[0]-stride.scene.slots_m[i])<.05 && Math.abs(p[2])<.05));
  await capture('walk');
  await page.selectOption('#action','pose/stand');
  await settle();
  await page.click('#home');
  for (const [width,height] of [[768,900],[375,812]]) {
    await page.setViewportSize({width,height});
    await page.waitForFunction(()=>document.querySelector('canvas').clientWidth===innerWidth);
    await capture('width-'+width);
  }
  await page.click('#focus');
  await page.waitForFunction(()=>document.querySelector('canvas').clientHeight===innerHeight);
  await capture('focus');
  await page.keyboard.press('Escape');
  await page.waitForFunction(()=>!document.body.classList.contains('focus'));
  await page.click('#pin');
  await settle();
  await page.selectOption('#preset','woman');
  await settle();
  await capture('mobile');
  assert.equal(external.size,0);
  assert.deepEqual(receipt.errors,[]);
  const blocked = await browser.newPage();
  await blocked.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
  await blocked.goto(url.href);
  await blocked.waitForFunction(()=>document.querySelector('#stage').dataset.state==='error');
  assert.match(await blocked.locator('#status').textContent(),/WebGPU/);
  assert(await blocked.locator('#save').isDisabled());
}

try {
  const url = await new Promise((resolve,reject)=>{
    server.once('error',reject);
    server.once('exit', code=>reject(Error('Server exited with '+code)));
    server.stdout.once('data',data=>resolve(new URL(data.toString().trim())));
  });
  assert.equal(url.hostname,'127.0.0.1');
  browser = await chromium.launch({executablePath:process.env.CHROMIUM_PATH ??
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,
    args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  receipt.browser=browser.version();
  await check(url);
  receipt.ok=true;
} finally {
  await browser?.close();
  if (server.exitCode===null) {
    const exit=once(server,'exit');
    server.kill('SIGTERM');
    await exit;
  }
  await writeFile(path.join(out,'check.json'),JSON.stringify(receipt,null,2)+'\n',{flag:'wx'});
  console.log(JSON.stringify({ok:receipt.ok??false,captures:receipt.captures.length,
    downloads:receipt.downloads.length,warnings:receipt.warnings.length,errors:receipt.errors.length}));
}
