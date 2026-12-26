#!/usr/bin/env node
/** Check that a capture says what the renderer did, with one person drawn in several ways.
 * FRANKEN_THREED=PATH node scripts/check_receipts.mjs PERSON.glb
 * Install playwright-core under out/vis. Use CHROMIUM_PATH for a different browser.
 */
import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {mkdtemp,readFile,unlink,writeFile} from 'node:fs/promises';
import {createRequire} from 'node:module';
import {tmpdir} from 'node:os';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const root=fileURLToPath(new URL('../',import.meta.url));
const person=process.argv[2];
if(!person)throw Error('Pass an exported PERSON.glb.');
const {chromium}=createRequire(path.join(root,'out/vis/package.json'))('playwright-core');
const servers=[];
let browser,copy;

/** Serve one person and return the address of the studio. */
async function serve(file) {
  const server=spawn(process.execPath,[path.join(root,'scripts/studio.mjs'),file],{stdio:['ignore','pipe','inherit']});
  servers.push(server);
  return String((await once(server.stdout,'data'))[0]).trim();
}

/** Replace some text in a file by as much other text. */
function swap(before,from,to) {
  const after=Buffer.from(before.toString('latin1').replaceAll(from,to),'latin1');
  assert.ok(!before.equals(after),'Nothing to change: '+from);
  return after;
}

/** Draw the face with some of the served files changed on their way. */
async function draw(url,changes={}) {
  const page=await browser.newPage({viewport:{width:480,height:600}}),changed=new Set();
  for(const [file,change] of Object.entries(changes)){
    await page.route('**/'+file,async route=>{
      const response=await route.fetch(),after=swap(await response.body(),...change);
      changed.add(file);
      await route.fulfill({response,body:after});
    });
  }
  await page.goto(url);
  await page.waitForFunction(()=>window.study||window.studyError,null,{timeout:60000});
  assert.deepEqual([...changed].sort(),Object.keys(changes).sort(),'A change was never served');
  const refusal=await page.evaluate(()=>window.studyError);
  if(refusal){await page.close();return {refusal};}
  const {executed}=await page.evaluate(()=>window.study.shot({view:'face',azimuth:20}));
  const picture=await page.screenshot();
  await page.close();
  return {...executed,picture};
}

try {
  const url=await serve(person);
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const whole=await draw(url);
  // The same head without the note that its skin lets light in.
  // A person is too large to change on the way to the browser.
  copy=path.join(await mkdtemp(path.join(tmpdir(),'fp-receipts-')),'plain.glb');
  await writeFile(copy,swap(await readFile(person),'"fpThicknessM"','"xxThicknessM"'));
  const plain=await draw(await serve(copy));
  // The page asks for shadows but the renderer is told to draw none.
  const unlit=await draw(url,{'scene.mjs':["visualStaging:options.get('staging')??undefined","visualStaging:'none'"],
    'studio.mjs':['renderer.shadowMap.enabled=true','renderer.shadowMap.enabled=false']});
  // The studio without its sky.
  const dark=await draw(url,{'scene.mjs':['scene.add(light);','']});
  // No room to deform the meshes on the pipeline that scatters light.
  const refused=await draw(url,{'scene.mjs':['maxDeformationBytes:512*1024*1024','maxDeformationBytes:1024']});
  // A photograph, one in which the renderer leaves out the light through the skin, and one without the light inside it.
  const still=new URL(url);
  still.searchParams.set('photo','32');
  const photo=await draw(still.href);
  const dry=await draw(still.href,{'scene.mjs':["skinScattering:photo?'through':undefined",'skinScattering:false']});
  const hard=await draw(still.href,{'studio.mjs':['skins:[...skins]','skins:[]']});
  for(const [name,r] of Object.entries({whole,plain,unlit,dark,photo,dry,hard}))
    console.log(JSON.stringify({name,refusal:r.refusal,missing:r.missing,features:r.features,draws:r.draws,deformed:r.deformedMeshes,gpuMs:r.gpuMs}));
  assert.deepEqual(whole.missing,[]);
  assert.ok(Object.values(whole.features).every(f=>f.requested&&f.ran));
  assert.ok(whole.gpuMs>0&&whole.shadow.casters>0);
  assert.deepEqual(plain.features.scattering,{requested:false,ran:false});
  assert.ok(!plain.picture.equals(whole.picture),'Skin looks the same without scattering');
  assert.deepEqual(unlit.missing,['shadows']);
  assert.ok(!unlit.picture.equals(whole.picture),'The head looks the same without shadows');
  assert.deepEqual(dark.missing,['environment']);
  assert.ok(!dark.picture.equals(whole.picture),'The head looks the same without the sky');
  assert.deepEqual(photo.missing,[]);
  assert.deepEqual(dry.missing,['scattering']);
  assert.deepEqual(hard.missing,['scattering']);
  for(const other of [dry,hard])assert.ok(!other.picture.equals(photo.picture),'The photograph looks the same without scattering');
  assert.match(refused.refusal,/ANIMATION_GPU_LIMIT/);
} finally {
  await browser?.close();
  for(const server of servers)server.kill();
  if(copy)await unlink(copy);
}
