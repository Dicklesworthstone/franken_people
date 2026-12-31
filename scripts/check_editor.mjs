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
const bends=['Hip.L','Knee.L','Hip.R','Knee.R','Fold.L','Fold.R','Groin.L','Groin.R','Reach.L','Reach.R',
  'Lift.L','Lift.R','Collar.L','Collar.R','Shrug.L','Shrug.R','Rise.L','Rise.R',
  'StraightRollNeg.R','StraightRollPos.L','StraightRollArc.L','StraightRollArc.R',
  'ElbowRollNeg.R','ElbowRollPos.L','ElbowRollArc.L','ElbowRollArc.R'];
let browser;

// Read the vertices of one closed polygon. Browser path lengths use float
// coordinates and would hide a small error in the oblique cut projection.
function polygon(d) {
  assert(d.startsWith('M') && d.endsWith('Z'));
  const points = d.slice(1,-1).split('L').map(pair=>pair.split(',').map(Number));
  assert(points.length>=3 && points.every(p=>p.length===2 && p.every(Number.isFinite)));
  return points;
}

function perimeter(d) {
  const points = polygon(d);
  return points.reduce((sum,[x,y],i)=>{
    const [u,v] = points.at(i-1);
    return sum+Math.hypot(x-u,y-v);
  },0);
}

async function verifyPlot(page, report, key) {
  const graph = await page.evaluate(() => ({
    paths: ['currentPath','currentTape','referencePath','referenceTape'].map(
      id=>document.getElementById(id).getAttribute('d')),
    values: [...document.querySelectorAll('#tapeReadings td')].map(n=>n.textContent),
    summary: [...document.querySelectorAll('#measurements button[aria-pressed=true] span')].map(n=>n.textContent),
    selected: document.querySelector('#measurements button[aria-pressed=true]').dataset.site,
  }));
  assert.equal(graph.selected,key);
  const cm = v => (v*100).toFixed(1);
  assert.equal(graph.values.length,report.models.length*2);
  for (const [i,{info,measures}] of report.models.slice().reverse().entries()) {
    const {ring,side} = measures.sections.find(s=>s.name===key);
    assert.equal(measures.id,info.person.id);
    assert.equal(measures.basis_sha256,info.fit.basis_sha256);
    assert.equal(measures.posture,'fitted_bind');
    assert.equal(side,key.includes('.') ? key.split('.')[0] : null);
    assert.equal(measures.values[key],ring.tape_m);
    assert.equal(graph.summary[i],cm(ring.tape_m));
    for (const [j,length] of [ring.contour_m,ring.tape_m].entries()) {
      assert.equal(graph.values[i*2+j],cm(length));
      assert(Math.abs(perimeter(graph.paths[i*2+j])-length*1000)<1e-7,key);
    }
  }
  if (report.models.length===1) assert.deepEqual(graph.paths.slice(2),['','']);
}

async function verifyGuide(page,report,name) {
  assert.equal(report.action,'pose/fitted_bind');
  assert.deepEqual(report.tape,{name,posture:'fitted_bind',on_body:true});
  const {camera,slots_m} = report.scene;
  assert.deepEqual([camera.yaw,camera.pitch],[0,0]);
  const lines = await page.locator('#guides path').evaluateAll(paths=>paths.map(
    p=>({ref:p.classList.contains('ref'),d:p.getAttribute('d')})));
  assert.equal(lines.length,report.models.length);
  for (const [i,{ref,d}] of lines.entries()) {
    assert.equal(ref,i!==lines.length-1);
    const {ring} = report.models[i].measures.sections.find(s=>s.name===name);
    const projected = polygon(d);
    assert.equal(projected.length,ring.taut_m.length);
    // Front view of the orthographic camera. Anatomical left is +X.
    const scale = camera.height/camera.span_m;
    for (const [k,[x,,z]] of ring.taut_m.entries()) {
      const u = camera.width/2+scale*(x+slots_m[i]-camera.position_m[0]);
      const v = camera.height/2+scale*(camera.position_m[1]-z);
      assert(Math.hypot(u-projected[k][0],v-projected[k][1])<1e-7);
    }
  }
}

// Damage only the next outgoing copy. Keep the worker's cached models,
// measurements and the downloads from the positive tests intact.
async function damage(page,indices,fault) {
  const worker = page.workers().find(w=>w.url().endsWith('/forms_worker.mjs'));
  assert(worker);
  await worker.evaluate(({indices,fault})=>{
    const send = self.postMessage;
    self.postMessage = function(packet,...args) {
      self.postMessage = send;
      for (const i of indices) {
        const row = packet.results[i];
        const m = row.measures = structuredClone(row.measures);
        const info = row.info = structuredClone(row.info);
        const chest = m.sections.find(s=>s.name==='chest_m');
        const wrist = m.sections.find(s=>s.name==='left.wrist_m');
        switch (fault) {
          case 'missing':
          case 'zero':
            chest.reason = 'chest_includes_arm';
            chest.ring = null;
            m.values.chest_m = fault==='zero' ? 0 : null;
            break;
          case 'missing elbow': info.fit.elbow_limits.pop(); break;
          case 'swapped elbows': info.fit.elbow_limits.reverse(); break;
          case 'beyond contact': info.fit.elbow_limits[0].max_deg = info.fit.elbow_limits[0].compression_end.contact_deg + 1; break;
          case 'other model': m.model = info.fit.model = 'other'; break;
          case 'other ID': m.id = info.person.id = 'other'; break;
          case 'other face': info.person.request.face=74; break;
          case 'other basis': m.basis_sha256 = info.fit.basis_sha256 = 'other'; break;
          case 'stale report': m.model = 'other'; break;
          case 'pose': m.posture = 'stand'; break;
          case 'omitted': m.sections.splice(m.sections.indexOf(wrist),1); break;
          case 'duplicate': m.sections[m.sections.indexOf(wrist)] = chest; break;
          case 'side': wrist.side = 'right'; break;
          case 'method': wrist.method = 'perimeter'; break;
          case 'missing corner':
          case 'path': wrist.ring.taut_m.pop(); break;
          case 'reversed tape': wrist.ring.taut_m.reverse(); break;
          case 'repeated point': wrist.ring.taut_m.push(wrist.ring.taut_m[0]); break;
          case 'area': wrist.ring.area_m2 *= 2; break;
          case 'bounds': chest.ring.bounds_m[1][1] += .01; break;
          case 'plane': chest.plane.origin_m[2] += .01; break;
          case 'support':
            for (const p of chest.ring.taut_m) p[0] += .01;
            break;
          case 'value': m.values[wrist.name] += .01; break;
          default: throw Error(fault);
        }
      }
      send.call(self,packet,...args);
    };
  },{indices,fault});
  await page.click('#reset');
}

async function missingTapes(page,settle) {
  await page.setViewportSize({width:1440,height:920});
  await page.click('[data-region="torso"]');
  await page.click('[data-site="chest_m"]');
  await page.click('#pin');
  await settle();
  await page.selectOption('#preset','short');
  await settle();
  const guides = () => page.locator('#guides path').evaluateAll(list=>list.map(n=>n.getAttribute('d')));
  const original = await guides();
  assert.equal(original.length,2);
  assert.notEqual(original[0],original[1]);
  const cases = [];
  for (const indices of [[0],[1],[0,1]]) {
    await damage(page,indices,'missing');
    await settle();
    assert.deepEqual(await guides(),original.filter((_,i)=>!indices.includes(i)));
    assert.equal(await page.locator('#locate').isDisabled(),indices.length===2);
    const text = await page.locator('#tapeMissing').textContent();
    const cells = await page.locator('#tapeReadings td').allTextContents();
    for (const [i,label] of ['Pinned','Editing'].entries()) {
      const missing = indices.includes(i);
      assert.equal(text.includes(label+' · The chest loop includes an upper arm.'),missing);
      for (const value of cells.slice(2-2*i,4-2*i)) assert(missing ? value==='—' : Number(value)>0);
      for (const kind of ['Path','Tape']) {
        const d = await page.locator((i?'#current':'#reference')+kind).getAttribute('d');
        assert.equal(d==='',missing);
      }
    }
    cases.push(text);
  }
  await page.click('#reset');
  await settle();
  assert.deepEqual(await guides(),original);
  assert(await page.locator('#tapeMissing').isHidden());
  return cases;
}

async function mismatches(page,settle) {
  const failures = {};
  const before = await page.locator('#tapeReadings td').allTextContents();
  assert.equal(before.length,4);
  for (const [i,fault] of ['other model','other ID','other face','other basis','stale report','pose',
    'omitted','duplicate','side','method','path','plane','support','value','zero','area','bounds',
    'reversed tape','repeated point','missing corner','missing elbow','swapped elbows','beyond contact'].entries()) {
    await damage(page,[i%2],fault);
    await settle('error');
    const error = await page.locator('#status').textContent();
    assert.match(error,['missing elbow','swapped elbows','beyond contact'].includes(fault) ? /elbow limits/i : /another fit|measurements|tape|face number/i);
    for (const id of ['save','record','locate']) assert(await page.locator('#'+id).isDisabled());
    assert.equal(await page.locator('#guides path, #tapeReadings td').count(),0);
    assert.equal(await page.locator('#facts').textContent(),'');
    failures[fault] = error;
  }
  await page.click('#reset');
  await settle();
  assert.deepEqual(await page.locator('#tapeReadings td').allTextContents(),before);
  assert.equal(await page.locator('#guides path').count(),2);
  return failures;
}

// Intercept a single reply, never the worker cache. The stale clip is an
// actual 8 Hz export of the selected body with a 24 Hz response label.
async function squatPackets(page,settle) {
  const worker = page.workers().find(w=>w.url().endsWith('/forms_worker.mjs'));
  const cells = () => page.locator('#support td').allTextContents();
  assert.equal(await page.inputValue('#rate'),'24');
  await page.click('#pin');
  await settle();
  const original = await cells();
  assert.equal(original.length,8);
  const rejected = {};
  const faults = ['rate','action','missing fit','stale clip','interior time','keys','midpoints','band','negative'];
  for (const [index,fault] of [...faults,'missing L','missing R'].entries()) {
    const slot = index%2;
    await worker.evaluate(({fault,slot})=>{
      const handle = self.onmessage;
      const send = self.postMessage;
      self.onmessage = event=>{
        self.onmessage = handle;
        if (fault==='stale clip') event.data.fps = 8;
        self.postMessage = function(packet,...args) {
          self.postMessage = send;
          if (fault==='rate') packet.fps = 8;
          else if (fault==='action') packet.action = 'clip/wave';
          else if (fault==='missing fit') packet.results.pop();
          else if (fault==='stale clip') packet.fps = 24;
          else {
            const bytes = packet.results[slot].bytes;
            const view = new DataView(bytes.buffer,bytes.byteOffset,bytes.length);
            const size = view.getUint32(12,true);
            const gltf = JSON.parse(new TextDecoder().decode(bytes.subarray(20,20+size)));
            if (fault==='interior time') {
              const input = gltf.accessors[gltf.animations[0].samplers[0].input];
              const buffer = gltf.bufferViews[input.bufferView];
              const offset = 28+size+(buffer.byteOffset||0)+(input.byteOffset||0);
              // Keep the key count, duration and ordering intact.
              view.setFloat32(offset+4,1/32,true);
            } else {
              const sole = gltf.asset.extras.soleMotion;
              if (fault==='keys') sole.L.keys.samples--;
              if (fault==='midpoints') sole.R.midpoints.samples++;
              if (fault==='band') sole.bind_band_m = .005;
              if (fault==='negative') sole.R.midpoints.peak_displacement_m = -1;
              if (fault==='missing L') sole.L = null;
              if (fault==='missing R') sole.R = null;
              const json = new TextEncoder().encode(JSON.stringify(gltf));
              if (json.length>size) throw Error('Unexpected GLB header length.');
              bytes.fill(32,20,20+size);
              bytes.set(json,20);
            }
          }
          send.call(self,packet,...args);
        };
        handle(event);
      };
    },{fault,slot});
    await page.dispatchEvent('#rate','change');
    if (index<faults.length) {
      await settle('error');
      rejected[fault] = await page.locator('#status').textContent();
      assert.match(rejected[fault],/selected|sole measurements/);
      for (const id of ['save','record','play','time']) assert(await page.locator('#'+id).isDisabled());
      assert.deepEqual(await cells(),[]);
    } else {
      await settle();
      // Results arrive pinned first, but the table puts the editing fit first.
      assert.deepEqual(await cells(),original.map((v,i)=>i%2===1-slot?'—':v));
      assert((await page.locator('#soleReadings').textContent()).includes(
        (slot?'Editing':'Pinned')+' · Sole measurements unavailable'));
    }
  }
  await page.dispatchEvent('#rate','change');
  await settle();
  assert.deepEqual(await cells(),original);
  await page.click('#pin');
  await settle();
  return rejected;
}

// Hold a real section reply while the level changes. Neither the old cut
// nor a half-filled inspection should be available to download.
async function slicePackets(page) {
  const worker = page.workers().find(w=>w.url().endsWith('/forms_worker.mjs'));
  const level = page.locator('#level');
  const reading = () => page.locator('#depths').textContent();
  const ready = () => page.waitForFunction(()=>!document.getElementById('record').disabled &&
    document.querySelector('#cuts h3'));
  const unavailable = async()=>{
    assert(await page.locator('#record').isDisabled());
    for (const id of ['export','save']) assert(await page.locator('#'+id).isEnabled());
    assert.equal(await reading(),'');
    assert.equal(await page.locator('#guides path,#cuts li').count(),0);
    for (const path of ['currentPath','referencePath'])
      assert.equal(await page.locator('#'+path).getAttribute('d'),'');
  };
  const original = await reading();
  assert.equal(await level.inputValue(),'60');
  await worker.evaluate(()=>{
    const send=self.postMessage;
    self.held=new Promise(resolve=>{
      self.postMessage=function(packet,...args) {
        self.postMessage=send;
        self.releaseCut=()=>send.call(self,packet,...args);
        resolve();
      };
    });
  });
  await level.fill('35');
  await worker.evaluate(()=>Promise.race([self.held,new Promise((_,reject)=>
    setTimeout(()=>reject(Error('No slice received.')),30000))]));
  await unavailable();
  await level.fill('60');
  await unavailable();
  await worker.evaluate(()=>{
    self.releaseCut();
    delete self.releaseCut;
    delete self.held;
  });
  await ready();
  assert.equal(await reading(),original);

  const rejected = {};
  for (const [i,fault] of ['swapped','missing','id','model','basis','posture','level','normal','open',
    'contour','path','area','bounds','hull','frame','units','translation','error'].entries()) {
    await worker.evaluate(({i,fault})=>{
      const send=self.postMessage;
      self.postMessage=function(packet,...args) {
        self.postMessage=send;
        const source=packet.sections[i%2];
        const {section}=source;
        const ring=section.rings[0];
        // Exercise the versioned frame checks even with older bindings.
        if (['frame','units','translation'].includes(fault) && !('schema' in source))
          Object.assign(source,{schema:'frankenpeople.section/1',units:'m',axes:'X left, Y posterior, Z up',
            frame:'posed',pose:{angles_deg:{},support:'both',translation_m:[0,0,0]}});
        switch(fault){
          case 'swapped': packet.sections.reverse(); break;
          case 'missing': packet.sections.pop(); break;
          case 'id': source.id='other'; break;
          case 'model': source.model='other'; break;
          case 'basis': source.basis_sha256='other'; break;
          case 'posture': source.posture='squat'; break;
          case 'level': section.plane.origin_m[2]+=.02; break;
          case 'normal': section.plane.normal[2]=-1; break;
          case 'open': section.open_components=-1; break;
          case 'contour': ring.contour_m*=.7; break;
          case 'path': for (const point of ring.path_m) point[2]+=.02; break;
          case 'area': ring.area_m2*=.5; break;
          case 'bounds': ring.bounds_m[0][0]+=.002; break;
          case 'hull': ring.taut_m.pop(); break;
          case 'frame': source.frame='fitted_bind'; break;
          case 'units': source.units='mm'; break;
          case 'translation': source.pose.translation_m.pop(); break;
          case 'error': packet.error={message:'No section.'}; break;
          default: throw Error(fault);
        }
        send.call(self,packet,...args);
      };
    },{i,fault});
    await level.dispatchEvent('input');
    await page.waitForFunction(()=>document.getElementById('notice').textContent.startsWith('Slice unavailable.'));
    await unavailable();
    rejected[fault] = await page.locator('#notice').textContent();
  }
  await level.dispatchEvent('input');
  await ready();
  assert.equal(await reading(),original);
  assert.equal(await page.locator('#notice').textContent(),'');
  return rejected;
}

// Inspect a posed edit in its own renderer, then change the parent while
// the portrait is open. Neither a light change nor the shutter may refit it.
async function checkPortrait(page, name, {person,fit}, refit, style={}) {
  const {motion='still',hair='auto',tone='warm'}=style;
  const duration={still:0,wait:12,face:8}[motion];
  const opened = page.waitForEvent('popup');
  await page.click(style.motion?'#makePortrait':'#portrait');
  const tab = await opened;
  const narrow = !refit || duration>0;
  await tab.setViewportSize({width:narrow?320:744,height:narrow?704:736});
  const button = name=>tab.getByRole('button',{name,exact:true});
  const capture = async (suffix, light, photo=false)=>{
    await tab.waitForFunction(still=>window.studyError ||
      (still ? window.study?.first?.photograph : window.study?.live?.().frames>1),
      photo,{timeout:photo?300000:120000});
    const {first,portrait,seconds,error,overflow} = await tab.evaluate(()=>{
      const bar = document.querySelector('#bar');
      return {first:window.study?.first,portrait:window.study?.portrait,seconds:window.study?.duration,
        error:window.studyError,overflow:Math.max(bar.scrollWidth-bar.clientWidth,bar.scrollHeight-bar.clientHeight)};
    });
    assert(!error,error);
    assert.equal(overflow,0);
    assert.deepEqual(first.executed.missing,[]);
    assert(first.rust.initialized && first.cornea && !first.clay);
    assert.equal(first.setup,light);
    assert.equal(first.view,'face');
    assert.equal(portrait.id,person.id);
    assert.equal(portrait.face,person.request.face??0);
    assert.deepEqual(portrait.appearance,{hair,tone});
    assert.equal(portrait.motion,motion);
    assert.equal(seconds,duration);
    if (!duration) {
      assert(portrait.pose.angles_deg.converge>0);
      const [x,y,z] = first.optical.position, [a,b,c] = portrait.at_m;
      assert(Math.hypot(x-a,-z-b,y-c)<1e-6,'eyes must be aimed at the opening lens');
    }
    const file = 'portrait-'+name+suffix;
    const bytes = await tab.screenshot({path:path.join(out,file+'.png')});
    receipt.captures.push({file,sha256:sha(bytes),first,portrait});
  };
  const save = async (label, file)=>{
    const event = tab.waitForEvent('download',{timeout:60000});
    await button(label).click();
    const bytes = await readFile(await (await event).path());
    await writeFile(path.join(out,file),bytes,{flag:'wx'});
    receipt.downloads.push({file,length:bytes.length,sha256:sha(bytes)});
    return bytes;
  };
  try {
    const url = new URL(tab.url());
    assert.equal(url.pathname,'/portrait');
    assert.deepEqual([...url.searchParams.keys()].sort(),['a','e','light','live','preset','s','view']);
    await capture('','portrait');
    const bytes = await save('Save GLB','portrait-'+name+'.glb');
    const doc = JSON.parse(bytes.toString('utf8',20,20+bytes.readUInt32LE(12)));
    const extras = doc.asset.extras;
    assert.equal(extras.id,person.id);
    assert.equal(extras.model,fit.model);
    assert.equal(extras.shapeBasis,fit.basis_sha256);
    assert.match(extras.portrait,/^[0-9a-f]{64}$/);
    assert.deepEqual(extras.appearance,{hair,tone});
    assert.equal(extras.hair,hair==='auto' ? person.request.sex==='male'?'crop':'bob' : hair);
    assert.equal(doc.meshes.some(m=>m.name==='hair'),hair!=='none');
    const skin = doc.meshes.find(m=>m.name==='face').primitives[0];
    assert.equal(doc.materials[skin.material].name,'Epidermis');
    assert(skin.attributes.COLOR_0!==undefined);
    if (!duration) assert(!doc.animations?.length);
    else {
      const {source,fit_id,fps,samples,duration_s}=extras.playback;
      assert.deepEqual([source.name,fit_id,fps,duration_s],[motion,person.id,24,duration]);
      const [clip]=doc.animations;
      const targets=clip.channels.map(c=>doc.nodes[c.target.node].name);
      for (const key of ['Portrait / face_moving_left','Portrait / face_moving_right',
        ...motion==='wait'?['eye.L','eye.R','head']:['jaw']]) assert(targets.includes(key),key);
      const time=doc.accessors[clip.samplers[0].input];
      assert.equal(time.count,samples);
      assert(time.count>=duration*fps+1 && time.min[0]===0 && time.max[0]===duration);
      assert.equal(await tab.evaluate(()=>window.study.live().playing),false);
      await button('Play').click();
      await tab.waitForFunction(()=>window.study.live().shown.time>0);
      await button('Pause').click();
      const seek=async time=>{
        await tab.getByLabel('Time in seconds').evaluate((slider,t)=>{
          slider.valueAsNumber=t;
          slider.dispatchEvent(new Event('input'));
        },time);
        await tab.waitForFunction(t=>window.study.live().shown.time===t,time);
        assert.equal(await tab.locator('#bar output').textContent(),time.toFixed(2)+' s');
      };
      await seek(duration);
      await seek(2.5);
      await tab.setViewportSize({width:480,height:320});
      const before=await tab.evaluate(()=>window.study.live().frames);
      await tab.waitForFunction(n=>window.study.live().frames>=n+4,before);
      assert(await tab.locator('#bar').evaluate(n=>n.getBoundingClientRect().left>innerWidth*.7));
      await capture('-seek','portrait');
    }
    if (!refit) return;
    await refit();
    await tab.bringToFront();
    await tab.selectOption('[aria-label="Camera"]','orbit');
    await tab.locator('canvas').press('ArrowRight');
    await tab.waitForFunction(()=>window.study.live().shown.view==='orbit' && window.study.live().shown.azimuth===-5);
    await button('Front').click();
    await tab.waitForFunction(()=>window.study.live().shown.view==='face' && window.study.live().shown.azimuth===0);
    const changed = tab.waitForURL(u=>u.searchParams.get('light')==='window');
    await tab.selectOption('[aria-label="Light"]','window');
    await changed;
    await capture('-window','window');
    const other=duration?'portrait-'+name+'-relit.glb':'portrait-relit.glb';
    assert.equal(sha(await save('Save GLB',other)),sha(bytes));
    if (duration) assert.equal(await tab.evaluate(()=>window.study.live().shown.time),2.5);
    const taking = tab.waitForURL(u=>u.searchParams.has('photo'));
    await button('Photograph').click();
    await taking;
    await capture('-still','window',true);
    const png = await save('Save PNG',duration?'expression.png':'photograph.png');
    assert.equal(png.readUInt32BE(0),0x89504e47);
    assert.deepEqual([png.readUInt32BE(16),png.readUInt32BE(20)],duration?[480,320]:[744,736]);
    if (duration) {
      await button('Back to live').click();
      await tab.waitForURL(url=>!url.searchParams.has('photo'));
      await capture('-restored','window');
      assert.equal(await tab.evaluate(()=>window.study.live().shown.time),2.5);
    }
  } finally {
    await tab.close();
    await page.bringToFront();
  }
}

async function check(url) {
  const page = await browser.newPage({viewport:{width:1440,height:920},reducedMotion:'reduce'});
  const external = new Set();
  page.context().on('request', r => {
    if (/^https?:/.test(r.url()) && new URL(r.url()).origin!==url.origin) external.add(r.url());
  });
  page.context().on('console', msg => {
    if (msg.type()==='error') receipt.errors.push(msg.text());
    if (msg.type()==='warning') receipt.warnings.push(msg.text());
  });
  page.context().on('weberror', event => receipt.errors.push(event.error().message));
  const state = () => page.locator('#stage').getAttribute('data-state');
  const settle = async (expected='ready') => {
    await page.waitForFunction(()=>['error','ready'].includes(document.querySelector('#stage').dataset.state));
    assert.equal(await state(),expected,await page.locator('#status').textContent());
    assert.equal(await page.locator('#export').isEnabled(),expected==='ready');
    assert.equal(await page.locator('#portrait').isEnabled(),expected==='ready');
    assert.equal(await page.locator('#makePortrait').isEnabled(),expected==='ready');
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
    const {setup,lights,sky,exposure} = report.scene;
    assert.equal(setup,'window');
    assert.equal(report.scene.plaster,0xbcbcbc);
    assert.equal(report.scene.backdrop,0x0e1216);
    assert.equal(lights.length,2);
    assert(sky.above!==sky.below && sky.intensity>0 && sky.intensity<lights[0][1]);
    assert(exposure>0 && lights[0][1]*exposure<1,'check the window key against studio exposure');
    return report;
  }
  await page.goto(url.href);
  await settle();
  assert.equal((await page.request.get(new URL('/person',url).href)).status(),404);
  assert.equal((await page.request.get(new URL('/Cargo.toml',url).href)).status(),404);
  await capture('initial');
  assert(await page.locator('#support').isHidden());
  const first = await inspect('reference');
  await checkPortrait(page,'adult',first.models[0].info,async()=>{
    await page.click('#pin');
    await settle();
    await page.selectOption('#preset','woman');
    await settle();
  });
  const edited = await inspect('portrait-pair');
  assert.equal(edited.models[0].info.person.id,first.models[0].info.person.id);
  assert.notEqual(edited.models[1].info.person.id,first.models[0].info.person.id);
  await checkPortrait(page,'woman',edited.models[1].info);
  // A numbered face is part of a request. Styling and motion belong to
  // the portrait tab alone, even after a seek and another fit.
  const face = page.locator('#face');
  await page.locator('#portraitOptions summary').click();
  for (const input of ['','2.25','-1','4294967296']) {
    await face.fill(input);
    await settle('error');
    assert.match(await page.locator('#status').textContent(),/whole face/);
    for (const id of ['save','makePortrait','nextFace']) assert(await page.isDisabled('#'+id));
  }
  await face.fill('4294967295');
  await settle();
  assert(await page.isDisabled('#nextFace'));
  await page.click('#averageFace');
  await settle();
  assert.equal(await face.inputValue(),'0');
  await face.fill('255');
  await page.click('#nextFace');
  await settle();
  const numbered = (await inspect('numbered-fit')).models.at(-1).info;
  assert.equal(numbered.person.request.face,256);
  assert.notEqual(numbered.person.id,edited.models[1].info.person.id);
  const choose = async (hair,tone,motion)=>{
    await page.selectOption('#hair',hair);
    await page.selectOption('#tone',tone);
    await page.selectOption('#portraitAction',motion);
    return {hair,tone,motion};
  };
  const expressions = await choose('ponytail','brown','face');
  const bodyHash = sha(await download('export','numbered.glb'));
  await capture('expressions');
  const savedFace = JSON.parse(await download('save','numbered.json'));
  assert.deepEqual(savedFace,numbered.person.request);
  await checkPortrait(page,'expressions',numbered,async()=>{
    assert.equal(sha(await download('export','plain.glb')),bodyHash);
    await page.selectOption('#preset','adult');
    await settle();
    assert.equal(await face.inputValue(),'0');
    assert.equal(await page.inputValue('#hair'),'auto');
  },expressions);
  await face.fill('37');
  await settle();
  const glance = (await inspect('glance')).models.at(-1).info;
  assert.equal(glance.person.request.face,37);
  await checkPortrait(page,'glance',glance,null,await choose('coils','deep','wait'));
  await page.locator('#file').setInputFiles({name:'bad.json',mimeType:'application/json',
    buffer:Buffer.from(JSON.stringify({...savedFace,face:4294967296}))});
  await page.waitForFunction(()=>document.querySelector('#notice').textContent.includes('whole face'));
  assert.equal(await face.inputValue(),'37');
  await page.locator('#file').setInputFiles(path.join(out,'numbered.json'));
  await page.waitForFunction(()=>document.querySelector('#preset').value==='loaded');
  await settle();
  assert.deepEqual(await Promise.all(['face','hair','tone','portraitAction'].map(id=>page.inputValue('#'+id))),
    ['256','auto','warm','still']);
  assert.equal(sha(await download('export','numbered-reopened.glb')),bodyHash);
  await checkPortrait(page,'styled',numbered,null,await choose('none','light','still'));
  await page.locator('#portraitOptions summary').click();
  await page.click('#pin');
  await settle();
  await page.selectOption('#preset','adult');
  await settle();
  const region = side=>page.click('[data-region="'+side+'"]');
  const select = key=>page.click('[data-site="'+key+'"]');
  const sites = [];
  for (const side of ['torso','left','right']) {
    await region(side);
    const names = await page.locator('#measurements button').evaluateAll(
      list=>list.map(n=>n.dataset.site));
    assert.equal(names.length,side==='torso'?4:6);
    for (const name of names) {
      await select(name);
      await verifyPlot(page,first,name);
      sites.push(name);
    }
  }
  assert.equal(new Set(sites).size,16);
  assert.deepEqual([...sites].sort(),first.models[0].measures.sections.map(s=>s.name).sort());
  receipt.sites = sites;
  await select('right.wrist_m');
  await region('left');
  await verifyPlot(page,first,'left.wrist_m');
  await page.click('#locate');
  await settle();
  await verifyGuide(page,await inspect('wrist'),'left.wrist_m');
  await page.locator('#inspect').evaluate(n=>n.scrollTo(0,0));
  await capture('wrist');
  await page.click('#locate');
  assert.equal(await page.locator('#guides path').count(),0);
  await region('torso');
  await select('waist_m');
  await page.click('#locate');
  await page.selectOption('#action','clip/squat');
  await settle();
  assert.equal(await page.locator('#guides path').count(),0);
  assert.equal(await page.inputValue('#rate'),'24');
  const travel = [];
  for (const fps of [8,12,24,48]) {
    await page.selectOption('#rate',String(fps));
    await settle();
    const review = await inspect('support-'+fps);
    assert.equal(review.fps,fps);
    const bytes = await download('export','support-'+fps+'.glb');
    const gltf = JSON.parse(bytes.toString('utf8',20,20+bytes.readUInt32LE(12)));
    const sole = gltf.asset.extras.soleMotion;
    assert.deepEqual(sole,review.models[0].sole_motion);
    const sides = [sole.L,sole.R];
    assert(sides.every(s=>s.keys.samples===fps*2.5+1 && s.midpoints.samples===fps*2.5));
    const halfway = Math.max(...sides.map(s=>s.midpoints.peak_displacement_m));
    const lowest = Math.min(...sides.flatMap(s=>[s.midpoints.min_floor_m,s.keys.min_floor_m]));
    const cells = await page.locator('#support td').allTextContents();
    assert.equal(cells.length,4);
    assert.equal(cells[1],(1000*halfway).toFixed(3));
    assert.equal(cells[2],(1000*lowest).toFixed(3));
    assert.equal(await page.locator('#support .drift').isVisible(),fps===8);
    travel.push(halfway);
    if (fps===8) {
      const warning = await page.locator('#support .drift').textContent();
      assert(warning.includes(cells[1]+' mm shift'));
      assert(warning.includes((-1000*lowest).toFixed(3)+' mm below the floor'));
      await page.locator('#time').fill('1.25');
      await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='1.25 s');
      await page.locator('#inspect').evaluate(node=>node.scrollTo(0,0));
      await capture('support-8');
    }
  }
  assert(travel[0]>.002 && travel[2]<.002);
  assert(travel.slice(1).every((d,i)=>d<travel[i]));
  receipt.squat_shift_m = travel;
  await page.selectOption('#rate','24');
  await settle();
  receipt.squatMismatches = await squatPackets(page,settle);
  await page.selectOption('#action','pose/stand');
  await settle();
  assert.equal(await page.locator('#support td').count(),0);
  assert(await page.locator('#support').isHidden());
  await page.selectOption('#preset','muscular');
  await settle();
  const study = await inspect('muscular');
  const build = study.models.at(-1).info;
  assert.equal(build.person.request.muscularity,1);
  assert.equal(build.fit.muscle_source,'explicit');
  assert(Math.abs(build.fit.height_m-1.88)<1e-9);
  assert(Math.abs(build.fit.mass_proxy_kg-107)<1e-6);
  const [left,right] = build.fit.elbow_limits;
  const text = 'Elbow limit left '+left.max_deg.toFixed(1)+'°, right '+right.max_deg.toFixed(1)+'°';
  assert((await page.locator('#facts').textContent()).includes(text));
  await capture('muscular');
  await page.selectOption('#preset','short');
  await settle();
  await page.click('#pin');
  await settle();
  await page.selectOption('#preset','tall');
  await settle();
  await select('chest_m');
  await page.click('#locate');
  await settle();
  const paired = await inspect('chests');
  await verifyPlot(page,paired,'chest_m');
  await verifyGuide(page,paired,'chest_m');
  await page.locator('#inspect').evaluate(n=>n.scrollTo(0,0));
  await capture('chests');
  await region('right');
  await verifyPlot(page,paired,'right.wrist_m');
  await select('right.upper_arm_m');
  await verifyGuide(page,await inspect('arms'),'right.upper_arm_m');
  await region('torso');
  await verifyPlot(page,paired,'chest_m');
  await page.selectOption('#action','pose/stand');
  await settle();
  assert.equal(await page.locator('#guides path').count(),0);
  await page.click('#slice');
  await page.waitForSelector('#cuts li');
  assert.equal(await page.locator('#currentTape').getAttribute('d'),'');
  assert.equal(await page.locator('#referenceTape').getAttribute('d'),'');
  assert.equal(await page.locator('#tapeReadings tr').count(),0);
  await capture('torsos');
  const report = await inspect('torsos');
  assert(!('tape' in report));
  assert.equal(report.slice.fraction_of_standing_height,.6);
  assert.deepEqual(report.models.map(m=>m.info.person.request.height_m),[1.6,1.8796]);
  assert.deepEqual(report.models.map(m=>m.info.person.request.mass_kg),[100,55]);
  for (const {section,info,section_source:source} of report.models) {
    assert.equal(source.id,info.person.id);
    assert.equal(source.posture,'stand');
    assert.equal(source.model,info.fit.model);
    assert.equal(source.basis_sha256,info.fit.basis_sha256);
    assert(!('section' in source));
    assert.equal(section.rings.length,3);
    assert.equal(section.open_components,0);
    assert(Math.abs(section.plane.origin_m[2]-info.fit.height_m*.6)<1e-9);
    assert(section.rings.every(r=>r.path_m.every(p=>Math.abs(p[2]-section.plane.origin_m[2])<1e-9)));
  }
  receipt.sliceMismatches = await slicePackets(page);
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
  function handsInView({scene}) {
    const {camera,slots_m:slots,finger_bounds_m:hands} = scene;
    const half = camera.width * camera.span_m / (2*camera.height);
    const centre = camera.position_m[0];
    assert.equal(hands.length,slots.length);
    assert.equal(camera.zoom,1);
    for (const [i,[a,b]] of hands.entries()) {
      assert(b>a && a>centre-half+.04 && b<centre+half-.04,
        'The fingers of model '+i+' leave the comparison at '+camera.yaw+' degrees');
    }
    if (hands.length===2) assert(hands[0][1]<hands[1][0] && slots[0]<slots[1]);
  }
  const mid = await inspect('squat');
  handsInView(mid);
  assert(!('slice' in mid));
  assert(mid.models.every(m=>!('section' in m) && !('section_source' in m)));
  assert.equal(mid.fps,24);
  assert.equal(await page.locator('#support td').count(),8);
  assert(mid.models.every(r=>r.sole_motion.L.keys.samples===61));
  assert.equal(mid.scene.position,1.25);
  assert.equal(mid.scene.weights.length,2);
  for (const row of mid.scene.weights) {
    assert.equal(row.length,bends.length);
    assert(row.slice(0,4).every(x=>x>0));
    assert(row.every(x=>x>=0 && x<=1));
    assert(row.slice(4,8).every(x=>x>0));
    // At the bottom both arms reach forward 110 degrees, between the
    // 100 and 126 degree fits. The collarbones rise with the arm.
    const lift=(110-100)/(126-100);
    const shrug=(Math.hypot(110,8)-Math.hypot(100,6))/(Math.hypot(126,6)-Math.hypot(100,6));
    // Each elbow is bent just 8 degrees. Its bend correction is zero,
    // but the palm turns 78 degrees, shared between two forearm joints.
    const rad=Math.PI/180;
    const swing=Math.sin(39*rad)/Math.sin(40*rad);
    const arc=swing-(1-Math.cos(39*rad))/(1-Math.cos(40*rad));
    const roll=t=>[swing*t,swing*t,arc*t,arc*t];
    const expected=[1-lift,1-lift,lift,lift,1-shrug,1-shrug,shrug,shrug,0,0,
      ...roll(1-8/70),...roll(8/70)];
    assert.equal(row.slice(8).length,expected.length);
    row.slice(8).forEach((w,i)=>assert(Math.abs(w-expected[i])<1e-6,bends[8+i]));
  }
  await page.locator('#inspect').evaluate(node=>node.scrollTo(0,0));
  await capture('squat');
  const glb = await download('export','squat.glb');
  assert.equal(glb.toString('ascii',0,4),'glTF');
  assert.equal(glb.readUInt32LE(8),glb.length);
  const model = JSON.parse(glb.toString('utf8',20,20+glb.readUInt32LE(12)));
  assert.equal(model.asset.extras.id,mid.models[1].info.person.id);
  assert.equal(model.asset.extras.model,mid.models[1].info.fit.model);
  assert.equal(model.asset.extras.shapeBasis,mid.models[1].info.fit.basis_sha256);
  assert.deepEqual(model.asset.extras.soleMotion,mid.models[1].sole_motion);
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
  assert.equal(await page.locator('#support td').count(),0);
  assert.equal(await page.locator('#currentPath').getAttribute('d'),'');
  assert.equal(await page.locator('#currentTape').getAttribute('d'),'');
  assert.equal(await page.locator('#tapeReadings tr').count(),0);
  assert(await page.locator('#locate').isDisabled());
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
  await page.click('[data-angle="90"]');
  await page.locator('#time').fill('1.25');
  await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='1.25 s');
  const side = await inspect('squat-side');
  assert.equal(side.scene.position,1.25);
  assert.equal(side.scene.camera.yaw,90);
  handsInView(side);
  await capture('squat-side');
  await page.locator('#time').fill('0');
  await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='0.00 s');
  const start = await inspect('squat-start');
  assert.equal(start.scene.position,0);
  assert.notDeepEqual(start.scene.finger_bounds_m,side.scene.finger_bounds_m);
  assert.deepEqual(start.scene.camera,side.scene.camera);
  assert.deepEqual(start.scene.slots_m,side.scene.slots_m);
  await page.selectOption('#action','pose/squat');
  await settle();
  handsInView(await inspect('squat-pose'));
  await page.selectOption('#action','clip/walk');
  await settle();
  await page.click('[data-angle="90"]');
  await page.locator('#time').fill('2.2');
  await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='2.20 s');
  const stride = await inspect('walk');
  assert.equal(stride.fps,24);
  assert(await page.locator('#support').isHidden());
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
  await page.selectOption('#action','clip/squat');
  await settle();
  await page.selectOption('#rate','8');
  await settle();
  await page.locator('#support').evaluate(node=>node.scrollIntoView({block:'end'}));
  assert.equal(await page.locator('#support td').count(),4);
  await capture('mobile-sampling');
  // A delayed export at a previous rate must never replace the latest fit.
  await page.selectOption('#rate','12');
  await page.selectOption('#rate','48');
  await settle();
  assert.equal(await page.locator('#support .drift').count(),0);
  await page.click('[data-angle="90"]');
  await page.locator('#time').fill('1.25');
  await page.waitForFunction(()=>document.querySelector('#seconds').textContent==='1.25 s');
  const latest = await inspect('mobile-48');
  assert.equal(latest.scene.camera.yaw,90);
  assert.equal(latest.scene.position,1.25);
  handsInView(latest);
  assert.equal(latest.fps,48);
  assert.equal(latest.models[0].sole_motion.R.midpoints.samples,120);
  await page.setViewportSize({width:320,height:680});
  await page.locator('#support').evaluate(node=>node.scrollIntoView({block:'end'}));
  await capture('narrow-sampling');
  handsInView(await inspect('narrow-squat'));
  await page.click('#home');
  await page.selectOption('#action','clip/walk');
  await settle();
  const restored = await inspect('mobile-walk');
  assert.equal(restored.fps,24);
  assert(await page.locator('#support').isHidden());
  await region('left');
  await select('left.calf_m');
  await page.click('#locate');
  await settle();
  const mobile = await inspect('mobile-calf');
  await verifyPlot(page,mobile,'left.calf_m');
  await verifyGuide(page,mobile,'left.calf_m');
  await page.locator('#locate').evaluate(n=>n.scrollIntoView({block:'end'}));
  assert(await page.evaluate(()=>document.querySelector('#plot').getBoundingClientRect().top >=
    document.querySelector('#viewer').getBoundingClientRect().bottom));
  await capture('narrow-calf');
  receipt.injectedMissingTapes = await missingTapes(page,settle);
  receipt.rejected = await mismatches(page,settle);
  assert.equal(external.size,0);
  assert.deepEqual(receipt.errors,[]);
  const blocked = await browser.newPage();
  await blocked.addInitScript(()=>Object.defineProperty(navigator,'gpu',{value:undefined}));
  await blocked.goto(url.href);
  await blocked.waitForFunction(()=>document.querySelector('#stage').dataset.state==='error');
  assert.match(await blocked.locator('#status').textContent(),/WebGPU/);
  assert(await blocked.locator('#save').isDisabled());
  assert(await blocked.locator('#portrait').isDisabled());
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
