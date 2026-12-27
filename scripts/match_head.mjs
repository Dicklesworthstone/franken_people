/** Replay a set of studio head photographs. Keep the measured size of each GLB separate
 * from the bounds used for shadow depth, light placement and focus in the paired take. */
import {createHash} from 'node:crypto';
import {readFile} from 'node:fs/promises';
import path from 'node:path';
import {isDeepStrictEqual as same} from 'node:util';

const png=Buffer.from('89504e470d0a1a0a0000000d49484452','hex');
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');
const positive=x=>Number.isFinite(x)&&x>0;
const vector=a=>Array.isArray(a)&&a.length===3&&a.every(Number.isFinite);
function need(ok,reason){
  if(!ok)throw Error('--match-head: '+reason);
}

function captureJSON(bytes){
  try {
    return JSON.parse(bytes);
  }catch(cause){
    throw Error('--match-head: invalid capture JSON',{cause});
  }
}

function lightingOf(r){
  const p=r?.photograph,e=r?.executed;
  need(r?.view==='head'&&r.time===0&&r.preset==='studio'&&r.setup==='portrait'&&!r.clay&&
    positive(r.height)&&r.height<.6&&p?.stage===false&&p.camera===null&&!p.diagnostic,
    'expected colour head stills at time zero in portrait light, without a sensor effect');
  need(r.errors?.length===0&&e?.enhanced&&e.missing?.length===0&&
    e.features?.shadows?.ran&&e.features?.scattering?.ran&&r.rust?.initialized,
    'incomplete head render');
  need(vector(p.aim)&&positive(p.reachM)&&positive(p.lensRadiusM)&&positive(p.exposure)&&
    p.sky&&r.lights?.length&&Number.isInteger(p.count)&&p.count>=16&&p.count<=16384&&
    Number.isInteger(p.bounce)&&p.bounce>=0&&p.bounce<=16384,'invalid exposure or light bounds');
  const c=r.optical;
  need(positive(c?.mm)&&positive(c.sharp)&&vector(c.focus)&&vector(c.position)&&
    positive(c.fov)&&c.fov>=1&&c.fov<=120&&Number.isFinite(c.roll),'invalid optical settings');
  const planes=r.headClipping;
  need(positive(planes?.nearM)&&positive(planes.farM)&&planes.nearM<c.sharp&&c.sharp<planes.farM,
    'expected recorded clipping planes around the focus distance. Capture the original head with this studio');
  return {lights:r.lights,photograph:p};
}

/** Only head stills with the same capture settings can share a rig. */
export function headPlan(record){
  need(record&&typeof record==='object','missing capture data');
  const {shots,viewport,hashes}=record;
  need(!record.film&&!record.matchedHead&&record.warnings?.length===0&&Array.isArray(shots)&&shots.length,
    'expected an original capture.json with successful stills');
  need(/^[a-f0-9]{64}$/.test(hashes?.['/person'])&&[viewport?.width,viewport?.height].every(n=>Number.isSafeInteger(n)&&n>0),
    'missing source model or invalid viewport');
  const first=shots[0]?.result,lighting=lightingOf(first);
  const {count,bounce,aim,reachM}=first.photograph;
  const views=[],frames=[];
  for(const [i,entry]of shots.entries()){
    const {file,sha256,shot,result}=entry??{};
    need(file===String(i).padStart(3,'0')+'-head.png'&&/^[a-f0-9]{64}$/.test(sha256),'unexpected photograph at index '+i);
    need(same(lightingOf(result),lighting)&&first.height===result.height,'inconsistent lighting or height at '+file);
    need(shot&&shot.view==='head'&&shot.time===0,'invalid head shot at '+file);
    const {view,azimuth,elevation,time,scale,roll,fov}=shot;
    const spec={view,azimuth,elevation,time,scale,roll};
    if(fov!==undefined)spec.fov=fov;
    need(same(spec,shot)&&[azimuth,elevation,roll].every(Number.isFinite)&&
      positive(scale)&&roll===result.optical.roll&&(fov===undefined||fov===result.optical.fov),'invalid head shot at '+file);
    views.push(spec);
    const {nearM,farM}=result.headClipping;
    frames.push({nearM,farM,aim,reachM,sharpM:result.optical.sharp});
  }
  return {
    views,frames,
    options:{shots:'head',light:'portrait',width:String(viewport.width),height:String(viewport.height),
      photo:String(count),bounce:String(bounce)},
    reference:{modelSha256:hashes['/person'],heightM:first.height},
    check(i,actual){
      // Compare the values that go into capture.json. The browser may also return undefined fields.
      const clean=captureJSON(JSON.stringify(actual));
      need(same(lightingOf(clean),lighting),'lighting or exposure changed at '+shots[i].file);
      need(same(clean.headClipping,shots[i].result.headClipping)&&same(clean.optical,shots[i].result.optical),
        'camera or fit changed at '+shots[i].file);
    }
  };
}

export async function matchHead(options,model){
  const file=options['match-head'];
  need(file&&options.capture&&/\.glb$/i.test(model)&&options.preset==='studio'&&options.stage==='on'&&
    Object.keys(options).every(k=>['match-head','capture','preset','stage','linear'].includes(k)),
    'use MODEL.glb --capture NEW_DIR --match-head FIRST/capture.json, optionally with --linear');
  const bytes=await readFile(file),record=captureJSON(bytes);
  const plan=headPlan(record);
  for(const shot of record.shots){
    const image=await readFile(path.join(path.dirname(file),shot.file));
    need(sha(image)===shot.sha256,'changed source photograph '+shot.file);
    need(image.length>=24&&image.subarray(0,16).equals(png),'invalid source PNG '+shot.file);
    need(image.readUInt32BE(16)===record.viewport.width&&image.readUInt32BE(20)===record.viewport.height,
      'viewport differs from '+shot.file);
  }
  plan.reference.captureSha256=sha(bytes);
  return plan;
}
