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

function lightingOf(r,time){
  const p=r?.photograph,e=r?.executed;
  need(r?.view==='head'&&r.time===time&&r.preset==='studio'&&r.setup==='portrait'&&!r.clay&&
    positive(r.height)&&r.height<.6&&p?.stage===false&&p.camera===null&&!p.diagnostic,
    'expected colour head stills or frames at the recorded time in portrait light, without a sensor effect');
  need(r.errors?.length===0&&e?.enhanced&&e.missing?.length===0&&
    e.features?.shadows?.ran&&e.features?.scattering?.ran&&r.rust?.initialized,
    'incomplete head render');
  need(vector(p.aim)&&positive(p.reachM)&&positive(p.lensRadiusM)&&positive(p.exposure)&&
    p.sky&&r.lights?.length&&Number.isInteger(p.count)&&p.count>=16&&p.count<=16384&&
    Number.isInteger(p.bounce)&&p.bounce>=0&&p.bounce<=16384,'invalid exposure or light bounds');
  const c=r.optical;
  need(positive(c?.mm)&&positive(c.sharp)&&(c.subjectM===undefined||positive(c.subjectM))&&vector(c.focus)&&vector(c.position)&&
    positive(c.fov)&&c.fov>=1&&c.fov<=120&&Number.isFinite(c.roll),'invalid optical settings');
  const planes=r.headClipping;
  need(positive(planes?.nearM)&&positive(planes.farM)&&planes.nearM<c.sharp&&c.sharp<planes.farM,
    'expected recorded clipping planes around the focus distance. Capture the original head with this studio');
  return {lights:r.lights,photograph:p};
}

function headKey(shot,file){
  const reason='invalid head shot at '+file;
  need(shot?.view==='head'&&Number.isFinite(shot.time)&&shot.time>=0,reason);
  const {view,azimuth,elevation,time,scale,roll,fov}=shot;
  const spec={view,azimuth,elevation,time,scale,roll};
  if(fov!==undefined)spec.fov=fov;
  need(same(spec,shot)&&[azimuth,elevation,roll].every(Number.isFinite)&&positive(scale)&&
    (fov===undefined||Number.isFinite(fov)&&fov>=1&&fov<=120),reason);
  return spec;
}

// A single set of clipping planes and a sharp distance can describe a
// frame at one instant. An open shutter would need every sub-exposure.
function filmKeys(film,count){
  const {fps,shutter,start,end,keys}=film;
  need(shutter===0&&Number.isFinite(fps)&&fps>=1&&fps<=240&&
    Number.isFinite(start)&&Number.isFinite(end)&&start>=0&&end>start&&
    count>=2&&film.count===count&&count===Math.round((end-start)*fps)&&
    Array.isArray(keys)&&keys.length,'expected an original capture of a complete head film with --shutter 0');
  const views=keys.map((key,i)=>headKey(key,'film key '+i));
  need(views[0].time===start&&(views.length===1||views.at(-1).time===end)&&
    views.every((v,i)=>!i||v.time>views[i-1].time),'invalid head film key times');
  return views;
}

/** Reuse the portrait rig at the exact frame times of one original take. */
export function headPlan(record){
  need(record&&typeof record==='object','missing capture data');
  const {shots,viewport,hashes,film}=record;
  need(!record.matchedHead&&record.warnings?.length===0&&Array.isArray(shots)&&shots.length,
    'expected an original capture.json with successful shots');
  need(/^[a-f0-9]{64}$/.test(hashes?.['/person'])&&[viewport?.width,viewport?.height].every(n=>Number.isSafeInteger(n)&&n>0),
    'missing source model or invalid viewport');
  const views=film?filmKeys(film,shots.length):[],frames=[];
  const first=shots[0]?.result,lighting=lightingOf(first,film?film.start:0);
  const {count,bounce,aim,reachM,lensRadiusM}=first.photograph;
  const options={shots:'head',light:'portrait',width:String(viewport.width),height:String(viewport.height),
    photo:String(count),bounce:String(bounce)};
  if(film)Object.assign(options,{film:String(film.fps),shutter:'0'});
  for(const [i,entry]of shots.entries()){
    const {file,sha256,shot,result}=entry??{};
    const name=film?String(i).padStart(5,'0')+'.png':String(i).padStart(3,'0')+'-head.png';
    need(file===name&&/^[a-f0-9]{64}$/.test(sha256),'unexpected photograph at index '+i);
    const time=film?film.start+i/film.fps:0;
    need(same(lightingOf(result,time),lighting)&&first.height===result.height,'inconsistent lighting or height at '+file);
    if(film){
      need(same(shot,{time,open:0}),'invalid head film frame at '+file);
    }else{
      const spec=headKey(shot,file);
      need(spec.time===0&&spec.roll===result.optical.roll&&
        (spec.fov===undefined||spec.fov===result.optical.fov),'invalid head shot at '+file);
      views.push(spec);
    }
    const {nearM,farM}=result.headClipping;
    const {sharp,subjectM}=result.optical;
    need((subjectM===undefined)===(first.optical.subjectM===undefined)&&
      (subjectM===undefined||sharp===first.optical.sharp),'inconsistent focus mode or fixed distance at '+file);
    const frame={nearM,farM,aim,reachM,lensRadiusM,sharpM:sharp};
    if(subjectM!==undefined)frame.subjectM=subjectM;
    if(film)frame.time=time;
    frames.push(frame);
  }
  return {
    views,frames,options,
    reference:{modelSha256:hashes['/person'],heightM:first.height},
    checkFilm(actual,duration){
      need(film&&Number.isFinite(duration)&&duration>=film.end&&actual.start===film.start&&actual.end===film.end&&
        actual.fps===film.fps&&actual.count===film.count&&actual.shutter===0&&same(actual.keys,film.keys),
        'head film timing or camera keys changed');
    },
    check(i,actual){
      // Compare the values that go into capture.json. The browser may also return undefined fields.
      const clean=captureJSON(JSON.stringify(actual));
      need(same(lightingOf(clean,frames[i].time??0),lighting),'lighting or exposure changed at '+shots[i].file);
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
