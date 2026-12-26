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

/** How many pixels of a picture are strongly blue. */
async function blue(picture) {
  const page=await browser.newPage();
  const n=await page.evaluate(async data=>{
    const image=await createImageBitmap(await (await fetch('data:image/png;base64,'+data)).blob());
    const context=new OffscreenCanvas(image.width,image.height).getContext('2d');
    context.drawImage(image,0,0);
    const p=context.getImageData(0,0,image.width,image.height).data;
    let count=0;
    for(let i=0;i<p.length;i+=4)count+=p[i+2]-p[i]>90;
    return count;
  },picture.toString('base64'));
  await page.close();
  return n;
}

/** Put a small blue box beside the head. */
const beside=material=>({'studio.mjs':['scene.add(model.scene);',
  'scene.add(model.scene);{const box=new T.Mesh(new T.BoxGeometry(.05,.05,.05),new T.'+material+');box.position.set(.12,1.75,0);scene.add(box);}']});

try {
  const url=await serve(person);
  browser=await chromium.launch({executablePath:process.env.CHROMIUM_PATH??'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--enable-unsafe-webgpu','--enable-features=WebGPU','--no-first-run','--mute-audio']});
  const whole=await draw(url);
  // The same head without the note that its skin lets light in.
  // A person is too large to change on the way to the browser.
  copy=path.join(await mkdtemp(path.join(tmpdir(),'fp-receipts-')),'plain.glb');
  await writeFile(copy,swap(await readFile(person),'"fpThicknessM"','"xxThicknessM"'));
  const still=new URL(url);
  still.searchParams.set('photo','32');
  const [plain,unlit,dark,refused]=await Promise.all([
    draw(await serve(copy)),
    // The page asks for shadows but the renderer is told to draw none.
    draw(url,{'scene.mjs':["visualStaging:options.get('staging')??undefined","visualStaging:'none'"],
      'studio.mjs':['renderer.shadowMap.enabled=true','renderer.shadowMap.enabled=false']}),
    // The studio without its sky.
    draw(url,{'scene.mjs':['scene.add(light);','']}),
    // No room to deform the meshes on the pipeline that scatters light.
    draw(url,{'scene.mjs':['maxDeformationBytes:512*1024*1024','maxDeformationBytes:1024']})]);
  // One more thing in the scene, of a plain and of a brushed material.
  const [box,brushed]=await Promise.all([draw(url,beside('MeshStandardMaterial({color:0x2040ff})')),
    draw(url,beside('MeshPhysicalMaterial({color:0x2040ff,anisotropy:.7})'))]);
  // A photograph, one in which the renderer leaves out the light through the skin, and one without the light inside it.
  const [photo,dry,hard]=await Promise.all([draw(still.href),
    draw(still.href,{'scene.mjs':["skinScattering:photo?'through':undefined",'skinScattering:false']}),
    draw(still.href,{'studio.mjs':['skins:[...skins]','skins:[]']})]);
  for(const [name,r] of Object.entries({whole,plain,unlit,dark,refused,box,brushed,photo,dry,hard}))
    console.log(JSON.stringify({name,refusal:r.refusal?.split('\n')[0],missing:r.missing,features:r.features,draws:r.draws,deformed:r.deformedMeshes,gpuMs:r.gpuMs}));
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
  assert.ok(!dry.picture.equals(photo.picture),'The photograph looks the same without scattering');
  // The skin stays where it is when a plain box stands beside it, and the box is in the picture.
  const [seen,before]=[await blue(box.picture),await blue(whole.picture)];
  console.log(JSON.stringify({blueWithBox:seen,blueWithout:before}));
  assert.ok(before===0&&seen>1000,'The box is not in the picture');
  assert.deepEqual([box.missing,box.deformedMeshes],[[],whole.deformedMeshes]);
  // Two scenes that the renderer may refuse. It must never draw them without the light in the skin and keep quiet.
  const loud=r=>/_(LIMIT|BUDGET): /.test(r.refusal)||r.missing.includes('scattering');
  assert.ok(loud(brushed)||brushed.features.scattering.ran&&brushed.deformedMeshes===whole.deformedMeshes,'Brushed metal moved the skin');
  assert.ok(loud(hard),'A photograph without skins did not say so');
  if(!hard.refusal)assert.ok(!hard.picture.equals(photo.picture),'The photograph looks the same without scattering');
  assert.match(refused.refusal,/ANIMATION_GPU_LIMIT/);
} finally {
  await browser?.close();
  for(const server of servers)server.kill();
  if(copy)await unlink(copy);
}
