import {createView} from './forms_view.mjs';

const el = id => document.getElementById(id);
const presets = {
  adult:{sex:'male',age_years:34,height_m:1.8034,mass_kg:83.91458845,legs:'long',body_fat_percent:12},
  woman:{sex:'female',age_years:26,height_m:1.65,mass_kg:60},
  short:{sex:'male',age_years:36,height_m:1.6,mass_kg:100,body_fat_percent:38},
  tall:{sex:'female',age_years:28,height_m:1.8796,mass_kg:55,body_fat_percent:18},
  muscular:{sex:'male',age_years:29,height_m:1.88,mass_kg:107,body_fat_percent:9,muscularity:1},
};
const dimensions = [
  ['height_m','Height','cm',120,230,.1,100],
  ['mass_kg','Mass','kg',30,220,.1],
  ['age_years','Age','years',18,100,1],
  ['body_fat_percent','Body fat','%',.5,75,.5,1,23],
  ['muscularity','Muscularity','',0,1,.01,1,.5],
];
const regions = ['shoulders','chest','waist','hips','torso','thigh','calf','arms','neck'];
const torso = [['neck','Neck'],['chest','Chest'],['waist','Waist'],['hips','Hips']];
const limb = [['upper_arm','Upper arm'],['forearm','Forearm'],['wrist','Wrist'],
              ['thigh','Thigh'],['calf','Calf'],['ankle','Ankle']];
const tapeSites = new Map(torso.map(([name])=>[name+'_m',null]));
for (const side of ['left','right'])
  for (const [name] of limb) tapeSites.set(side+'.'+name+'_m',side);
const missingTape = {
  open_contour:'The cut has an open contour.',
  no_enclosing_contour:'No loop encloses the measurement point.',
  multiple_enclosing_contours:'More than one loop encloses the measurement point.',
  chest_includes_arm:'The chest loop includes an upper arm.',
  upper_arm_axis_unavailable:'The cut misses an upper-arm axis.'
};
const controls = new Map();
const tables = new Map();
let request, baseline, worker, view, moduleInfo, revision = 0, pending = false;
let timer, queued, displayed, selected = 'waist_m', fatal = false;
let trunkSite = 'waist', limbSite = 'upper_arm', locating = false;
let slicing = false, cut = 0, cutting = false, sectionsShown;
const fmt = v => Number.isFinite(v) ? (v*100).toFixed(1) : '—';
const value = key => regions.includes(key) ? request.build[key]??0 : request[key];
const subjectName = p => [Number((100*p.height_m).toFixed(2))+' cm',Number(p.request.mass_kg.toFixed(2))+' kg'].join(' · ');
const notes = {
  uniform_density_mass_proxy: 'Mass uses a single density.',
  authored_sculta_sections: 'Surface built in Sculta.',
  estimated_hip_centers: 'Hip centers are estimated.',
  adult_section_form_not_population_calibrated: 'Adult shapes lack population calibration.',
  developmental_anatomy_unvalidated: 'Child proportions are unvalidated.',
  transverse_correction_changes_breadth_and_reach: 'The mass fit changes width and reach.',
  requested_composition_is_not_a_tissue_measurement: 'Fat and muscle inputs guide the shape.'
};

function enablePortrait(ready) {
  for (const id of ['portrait','makePortrait']) el(id).disabled = !ready || Boolean(makingPortrait);
}

function status(state, message = '') {
  el('stage').dataset.state = state;
  el('status').hidden = !message;
  el('status').classList.toggle('error', state==='error');
  el('status').textContent = message;
  for (const id of ['export','save','record','pin']) el(id).disabled = state!=='ready';
  enablePortrait(state==='ready');
  el('labels').hidden = state!=='ready' || !baseline;
  if (state !== 'ready') {
    el('time').disabled = el('play').disabled = true;
    el('pin').disabled = !baseline;
    displayed = undefined;
    updateMeasure();
    el('facts').textContent = el('notes').textContent = '';
  }
}

// A portrait is a snapshot. The tab can reload the same Blob when
// changing light or photographing it, even after the editor has refit.
// Nothing about the person travels through a URL or a server file.
const portraits = new WeakMap();
let makingPortrait;
function openPortrait() {
  if (!displayed || makingPortrait) return;
  const {person,fit} = displayed.active.info;
  const portraitId = person.id;
  const motion = el('portraitAction').value;
  const appearance = {hair:el('hair').value,tone:el('tone').value};
  const {model,basis_sha256} = fit;
  const tab = window.open('/portrait?preset=studio&live=Portrait&light=portrait&view=face&a=0&e=0&s=1.25');
  if (!tab) {
    el('notice').textContent = 'Allow the portrait tab to open and try again.';
    return;
  }
  el('notice').textContent = '';
  enablePortrait(false);
  const {port1,port2} = new MessageChannel();
  const snapshot = new Promise(resolve=>{
    const timer = setTimeout(()=>finish({error:'The model worker did not return the portrait.'}),120000);
    const finish = result=>{
      clearTimeout(timer);
      port1.close();
      makingPortrait = undefined;
      enablePortrait(displayed && !fatal);
      resolve(result);
    };
    makingPortrait = finish;
    port1.onmessageerror = ()=>finish({error:'Could not read this portrait.'});
    port1.onmessage = ({data})=>{
      if (!data || (!data.error && (data.id!==portraitId || !(data.file instanceof Blob) || !data.file.size)))
        return finish({error:'The returned portrait does not match this fit.'});
      finish({...data,model,basis_sha256,appearance,motion,face:person.request.face??0});
    };
    try { worker.postMessage({portraitId,appearance,motion},[port2]); }
    catch (error) { finish({error:error.message}); }
  });
  portraits.set(tab,snapshot);
}
window.addEventListener('message',async event=>{
  if (event.origin!==location.origin || event.data!=='read-portrait' || !event.ports.length) return;
  const [port] = event.ports;
  const snapshot = portraits.get(event.source);
  try { port.postMessage(snapshot ? await snapshot : {error:'Open a new portrait from Body studio.'}); }
  finally { port.close(); }
});

function breakView(message) {
  fatal = true;
  makingPortrait?.({error:message});
  view?.pause();
  status('error',message);
}

function clock({position,duration,playing}) {
  const active = duration>0 && Boolean(displayed);
  el('play').disabled = el('time').disabled = !active;
  el('time').max = duration || 2.5;
  el('time').value = position;
  el('seconds').textContent = position.toFixed(2)+' s';
  el('play').textContent = playing ? 'Ⅱ' : '▶';
  el('play').setAttribute('aria-label', playing ? 'Pause' : 'Play');
}

function pump() {
  if (!queued || !moduleInfo || pending || !view || fatal) return;
  pending = true;
  worker.postMessage(queued);
  queued = undefined;
}

function selectedRate(action) {
  return action==='clip/squat' ? Number(el('rate').value) : 24;
}

function fit(delay=0) {
  if (fatal) return;
  el('support').hidden = el('action').value!=='clip/squat';
  el('notice').textContent = '';
  clearTimeout(timer);
  revision++;
  queued = undefined;
  view?.pause();
  const face = el('face');
  el('faceTag').textContent = face.checkValidity() && face.valueAsNumber>0 ? '#'+face.valueAsNumber : '';
  el('nextFace').disabled = !face.checkValidity() || face.valueAsNumber===Number(face.max);
  if (!face.checkValidity()) return status('error','Use a whole face number from 0 to 4294967295.');
  const invalid = [...controls.values()].find(c => !c.number.disabled && !c.number.checkValidity());
  if (invalid) return status('error', invalid.name+' needs a value between '+invalid.number.min+' and '+invalid.number.max+'.');
  status('loading','Fitting surface…');
  timer = setTimeout(() => {
    const action = el('action').value;
    const fps = selectedRate(action);
    queued = {revision, requests:baseline ? [baseline,request] : [request], action, fps};
    pump();
  },delay);
}

// Use the same closure and plane checks as scripts/check_measurements.py.
// Lengths are in metres. A loop drawn in the wrong plane can have the right length.
function validPath(path,length,{normal,origin_m}) {
  if (!Number.isFinite(length) || length<=0 || !Array.isArray(path) || path.length<3) return false;
  let total = 0;
  let [a,b,c] = path.at(-1);
  for (const point of path) {
    if (point.length!==3 || !point.every(Number.isFinite)) return false;
    const [x,y,z] = point;
    const offset = (x-origin_m[0])*normal[0]+(y-origin_m[1])*normal[1]+(z-origin_m[2])*normal[2];
    if (!(Math.abs(offset)<1e-10)) return false;
    total += Math.hypot(x-a,y-b,z-c);
    a=x; b=y; c=z;
  }
  return Math.abs(total-length)<1e-10;
}

function validRing(ring,plane) {
  if (ring.intersections!==ring.path_m?.length || ring.tape_m>ring.contour_m+1e-10 ||
      !(Math.abs(Math.hypot(...plane.normal)-1)<1e-10) ||
      !validPath(ring.path_m,ring.contour_m,plane) || !validPath(ring.taut_m,ring.tape_m,plane)) return false;
  const [u,v,w] = plane.normal;
  const [ox,oy,oz] = plane.origin_m;
  let [a,b,c] = ring.path_m.at(-1);
  let area = 0;
  const lo = [a,b,c], hi = [a,b,c];
  for (const p of ring.path_m) {
    for (let i=0;i<3;i++) {
      lo[i]=Math.min(lo[i],p[i]);
      hi[i]=Math.max(hi[i],p[i]);
    }
    const [x,y,z] = p;
    // Signed area of the triangle with the plane origin, projected along its normal.
    area += u*((b-oy)*(z-oz)-(c-oz)*(y-oy))+
            v*((c-oz)*(x-ox)-(a-ox)*(z-oz))+
            w*((a-ox)*(y-oy)-(b-oy)*(x-ox));
    [a,b,c] = p;
  }
  if (typeof ring.contains_origin!=='boolean' || !Number.isFinite(ring.area_m2) || ring.area_m2<=0 ||
      !(Math.abs(Math.abs(area)/2-ring.area_m2)<1e-12) ||
      ![lo,hi].every((row,i)=>row.every((x,j)=>x===ring.bounds_m[i][j]))) return false;
  return supportsContour(ring.path_m,ring.taut_m,plane.normal);
}

// A missing corner of an almost straight tape can change its length by
// less than the round-off allowance. In a counterclockwise hull every
// contour point lies on or to the left of every directed tape edge.
function supportsContour(path,tape,[u,v,w]) {
  const skin = new Set(path.map(p=>p.join(',')));
  let [a,b,c] = tape.at(-1);
  for (const point of tape) {
    if (!skin.delete(point.join(','))) return false; // unsupported or repeated
    const x=point[0]-a, y=point[1]-b, z=point[2]-c;
    const i=v*z-w*y, j=w*x-u*z, k=u*y-v*x;
    const slack=1e-10*Math.hypot(i,j,k);
    for (const p of path) {
      if ((p[0]-a)*i+(p[1]-b)*j+(p[2]-c)*k < -slack) return false;
    }
    [a,b,c] = point;
  }
  return true;
}

function validTape({ring,reason,candidates,plane},value) {
  if (ring===null) return value===null && typeof reason==='string' && reason.length>0;
  return reason===null && candidates===1 && ring.contains_origin && value===ring.tape_m && validRing(ring,plane);
}

// Validate the received packet before presenting either fit or enabling downloads.
function verifyMeasures({info:{person,fit},measures:m}) {
  if (fit.basis_sha256!==moduleInfo.basis_sha256 || m.id!==person.id ||
      m.basis_sha256!==fit.basis_sha256 || m.model!==fit.model ||
      m.schema!=='frankenpeople.measurements/1' || m.posture!=='fitted_bind')
    throw Error('The measurements and the fitted surface disagree.');
  const limits = fit.elbow_limits;
  if (!Array.isArray(limits) || limits.length!==2 ||
      limits.some((entry,i)=>entry?.side!==['left','right'][i] ||
        !Number.isFinite(entry.max_deg) || !(entry.max_deg>0) ||
        !(entry.max_deg<=entry.compression_end?.contact_deg)))
    throw Error('Incomplete elbow limits for this fit.');
  const remaining = new Map(tapeSites);
  for (const section of m.sections) {
    const {name,side,method} = section;
    if (remaining.get(name)!==side || !remaining.delete(name) || method!=='convex_hull_of_enclosing_section')
      throw Error('Unexpected tape record for '+name+'.');
    if (!validTape(section,m.values[name]))
      throw Error('Incomplete tape record for '+name+'.');
  }
  if (remaining.size) throw Error('Missing tape record for '+remaining.keys().next().value+'.');
}

async function receive({data}) {
  if (data.fatal) return breakView(data.fatal);
  if (data.ready) { moduleInfo=data.moduleInfo; pump(); return; }
  if (data.cut) {
    cutting = false;
    if (slicing && displayed) {
      if (data.cut!==cut || data.revision!==revision) requestCut();
      else {
        try {
          if (data.error) throw Error(data.error.message);
          showCut(data.sections);
        } catch (error) {
          el('notice').textContent = 'Slice unavailable. '+error.message;
        }
      }
    }
    return;
  }
  const current = () => !fatal && data.revision===revision;
  try {
    if (!current()) return;
    if (data.error) {
      return status('error',[data.error.message,data.error.hint].filter(Boolean).join(' '));
    }
    const action = el('action').value;
    const fps = selectedRate(action);
    if (data.action!==action || data.fps!==fps || data.results.length!==(baseline?2:1))
      throw Error('The returned fits do not match the selected pose, movement or rate.');
    const selected = baseline ? [baseline,request] : [request];
    for (const [i,result] of data.results.entries()) {
      verifyMeasures(result);
      if ((result.info.person.request.face??0)!==(selected[i].face??0))
        throw Error('The returned fit has a different face number.');
    }
    const result = data.results.at(-1);
    if (!await view.show(data.results,action,fps,current) || !current()) return;
    displayed = {action,results:data.results,active:result,fps};
    status('ready');
    const {fit,person} = result.info;
    el('facts').textContent = [
      fit.model, fit.vertices.toLocaleString('en-US')+' vertices', fit.joints+' joints',
      'Rest volume '+(1000*fit.volume_m3).toFixed(1)+' L',
      'Mass proxy '+fit.mass_proxy_kg.toFixed(2)+' kg at '+fit.density_assumption_kg_m3+' kg/m³',
      'Elbow limit '+fit.elbow_limits.map(l=>l.side+' '+l.max_deg.toFixed(1)+'°').join(', '),
      'Model ID '+person.id.slice(0,16)
    ].join(' · ');
    el('notes').textContent = fit.warnings.map(key => notes[key]??key.replaceAll('_',' ')).join(' ');
    if (request.muscularity==null) controls.get('muscularity').reflect(fit.muscle_control);
    updateMeasure();
    clock({...view.record(),playing:false});
  } catch (error) {
    if (current()) status('error',String(error));
  } finally { pending=false; pump(); }
}

function control(container, key, name, unit, min, max, step, scale=1, initial) {
  const div = document.createElement('div');
  div.className = 'control';
  // Label and limits come only from the registries above.
  div.innerHTML = '<div class="row"><label for="'+key+'">'+name+'<span class="unit">'+unit+'</span></label>'+
    (initial===undefined ? '' : '<label class="automatic"><input type="checkbox" aria-label="Automatic '+name+'">Auto</label>')+
    '<input type="number" id="'+key+'" min="'+min+'" max="'+max+'" step="any" required></div>'+
    '<input type="range" aria-label="'+name+' slider" min="'+min+'" max="'+max+'" step="'+step+'">';
  el(container).append(div);
  const number = el(key);
  const slider = div.querySelector('[type=range]');
  const auto = div.querySelector('[type=checkbox]');
  function reflect(defaultValue = initial) {
    const v = value(key);
    const disabled = v==null && Boolean(auto);
    if (auto) auto.checked = disabled;
    number.disabled = slider.disabled = disabled;
    const shown = Number(((v??defaultValue)*scale).toFixed(4));
    number.value = disabled && key==='body_fat_percent' ? '' : shown;
    number.placeholder = '—';
    slider.value = shown;
  }
  function edit(event) {
    if (event.currentTarget===slider) number.value = slider.value;
    else if (number.checkValidity()) slider.value = number.value;
    if (number.checkValidity()) {
      const obj = container==='regional' ? request.build : request;
      obj[key] = number.valueAsNumber / scale;
    }
    fit(85);
  }
  number.oninput = slider.oninput = edit;
  if (auto) auto.onchange = () => {
    request[key] = auto.checked ? null : slider.valueAsNumber / scale;
    reflect();
    fit();
  };
  controls.set(key,{name,number,reflect});
}

function reset() {
  const base = presets[el('preset').value];
  request = {legs:'average',build:{},...structuredClone(base)};
  el('sex').value = request.sex;
  el('legs').value = request.legs;
  el('face').value = request.face??0;
  for (const id of ['hair','tone','portraitAction']) el(id).selectedIndex = 0;
  for (const c of controls.values()) c.reflect();
  fit();
}

function makeTable(region) {
  const trunk = region==='torso';
  const site = name => (trunk ? '' : region+'.')+name+'_m';
  selected = site(trunk ? trunkSite : limbSite);
  for (const tab of document.querySelectorAll('#sites button'))
    tab.setAttribute('aria-pressed',String(tab.dataset.region===region));
  tables.clear();
  el('measurements').replaceChildren();
  for (const [name,label] of trunk ? torso : limb) {
    const key = site(name);
    const button = document.createElement('button');
    button.dataset.site = key;
    button.textContent = label;
    const current = document.createElement('span');
    const previous = document.createElement('span');
    previous.className = 'baseline';
    button.append(current,previous);
    button.onclick = () => {
      if (trunk) trunkSite = name;
      else limbSite = name;
      selected = key;
      updateMeasure();
    };
    el('measurements').append(button);
    const title = trunk ? label : (region==='left' ? 'Left ' : 'Right ')+label.toLowerCase();
    tables.set(key,{button,title,current,previous});
  }
  updateMeasure();
}

// Both paths use the same orthonormal axes in the cut plane. Comparing
// the projected x and y coordinates alone would shorten oblique limb cuts.
function contours(section) {
  if (!section?.ring) return {skin:[],tape:[]};
  const {normal:n,origin_m:origin} = section.plane;
  const cross = ([x,y,z],[u,v,w]) => [y*w-z*v,z*u-x*w,x*v-y*u];
  const dot = (v,u) => v[0]*u[0]+v[1]*u[1]+v[2]*u[2];
  const lateral = cross(Math.abs(n[1])<.9 ? [0,1,0] : [0,0,1],n);
  const size = Math.hypot(...lateral);
  const right = lateral.map(x => x/size);
  const back = cross(n,right);
  const project = point => {
    const delta = point.map((x,i) => (x-origin[i])*1000);
    return [dot(right,delta),dot(back,delta)];
  };
  return {skin:[section.ring.path_m.map(project)],tape:[section.ring.taut_m.map(project)]};
}

function showTape(current,prior) {
  const site = row => row?.measures.sections.find(s => s.name===selected);
  const editing = site(current), pinned = site(prior);
  const a = contours(editing), b = contours(pinned);
  plot([a.skin,b.skin,a.tape,b.tape]);
  const title = tables.get(selected).title;
  const available = Boolean(editing?.ring || pinned?.ring);
  el('sectionName').textContent = title+(available ? ' · 5 cm grid' : '');
  const missing = [];
  el('tapeReadings').replaceChildren();
  for (const [label,entry] of [['Editing',editing],['Pinned',pinned]]) {
    if (!entry) continue;
    const tr = el('tapeReadings').insertRow();
    if (label==='Pinned') tr.className = 'baseline';
    const name = document.createElement('th');
    name.scope = 'row';
    name.textContent = label;
    tr.append(name);
    for (const length of [entry.ring?.contour_m,entry.ring?.tape_m])
      tr.insertCell().textContent = fmt(length);
    if (!entry.ring)
      missing.push(label+' · '+(missingTape[entry.reason] ?? 'This tape is unavailable.'));
  }
  el('tapeMissing').hidden = !missing.length;
  el('tapeMissing').textContent = missing.join(' ');
  const reference = displayed?.action==='pose/fitted_bind';
  const showing = available && locating && reference;
  el('locate').disabled = !available;
  el('locate').textContent = showing ? 'Hide tape on body' :
    reference ? 'Show tape on body' : 'Show tape in reference pose';
  if (showing) {
    // Keep the slot of a missing tape. The other loop must stay on its wearer.
    view.guide(displayed.results.map(row => {
      const ring = site(row)?.ring;
      return ring ? [ring.taut_m] : [];
    }));
  }
}

function soleReadings(current,prior) {
  const panel = el('soleReadings');
  panel.replaceChildren();
  if (displayed?.action!=='clip/squat') return;
  const columns = prior ? [current,prior] : [current];
  const values = columns.map(({sole_motion:report})=>{
    if (!report?.L || !report.R) return;
    const keys = [report.L.keys,report.R.keys], mid = [report.L.midpoints,report.R.midpoints];
    const all = [...keys,...mid];
    const peak = rows => Math.max(...rows.map(s=>s.peak_displacement_m));
    return [peak(keys),peak(mid),Math.min(...all.map(s=>s.min_floor_m)),Math.max(...all.map(s=>s.max_floor_m))];
  });
  if (values.every(v=>!v)) {
    panel.textContent = 'Sole measurements unavailable for this export.';
    return;
  }
  const table = document.createElement('table');
  const row = (name,cells,header=false) => {
    const tr = table.insertRow();
    const label = document.createElement('th');
    label.scope = 'row';
    label.textContent = name;
    tr.append(label);
    cells.forEach((text,i)=>{
      const cell = document.createElement(header?'th':'td');
      if (header) cell.scope = 'col';
      if (i) cell.className = 'baseline';
      cell.textContent = text;
      tr.append(cell);
    });
  };
  row('Soles · mm',['Editing','Pinned'].slice(0,columns.length),true);
  const mm = v=>v!==0 && Math.abs(v)<.0000005 ? '≈0' : (v*1000).toFixed(3);
  ['Shift at keys','Between keys','Floor min','Floor max'].forEach((name,i)=>row(name,values.map(v=>v?mm(v[i]):'—')));
  panel.append(table);
  values.forEach((summary,i)=>{
    const which = columns.length===1 ? '' : (i?'Pinned · ':'Editing · ');
    if (!summary) {
      const note = document.createElement('p');
      note.textContent = which+'Sole measurements unavailable for this export.';
      panel.append(note);
      return;
    }
    const [a,b,lo,hi] = summary;
    const faults = [];
    if (Math.max(a,b)>=.002) faults.push(mm(Math.max(a,b))+' mm shift');
    if (lo<-.0015) faults.push(mm(-lo)+' mm below the floor');
    if (hi>.0015) faults.push(mm(hi)+' mm above the floor');
    if (!faults.length) return;
    const warning = document.createElement('p');
    warning.className = 'drift';
    const action = displayed.fps<48 ? ' Try a higher rate.' : ' Check the pose and fit.';
    warning.textContent = which+faults.join(' · ')+'.'+action;
    panel.append(warning);
  });
}

function updateMeasure() {
  const current = displayed?.active;
  const prior = baseline && displayed?.results[0];
  soleReadings(current,prior);
  el('currentLabel').textContent = current ? 'Editing · '+subjectName(current.info.person) : 'Editing';
  el('pinLabel').hidden = !prior;
  if (prior) el('pinLabel').textContent = 'Pinned · '+subjectName(prior.info.person);
  for (const [key,t] of tables) {
    t.button.setAttribute('aria-pressed', String(key===selected));
    t.current.textContent = fmt(current?.measures.values[key]);
    t.previous.textContent = prior ? fmt(prior.measures.values[key]) : '';
    const label = value => value==='—' ? 'unavailable' : value+' cm';
    t.button.setAttribute('aria-label',t.title+', editing '+label(t.current.textContent)+
      (prior ? ', pinned '+label(t.previous.textContent) : ''));
  }
  el('depths').textContent = '';
  el('cuts').replaceChildren();
  view?.guide([]);
  sectionsShown = undefined;
  el('record').disabled = !displayed || slicing;
  if (slicing) {
    el('tapeReadings').replaceChildren();
    el('tapeMissing').textContent = '';
    el('locate').disabled = true;
    plot([[],[]]);
    el('sectionName').textContent = '';
    requestCut();
    return;
  }
  showTape(current,prior);
}

function requestCut() {
  cut++;
  if (cutting || !displayed || !slicing) return;
  el('notice').textContent = '';
  const pose = displayed.action.split('/')[1];
  const ids = displayed.results.map(r => r.info.person.id);
  cutting = true;
  worker.postMessage({revision, cut, pose, fraction:el('level').valueAsNumber/100, ids});
}

function resolvedPose(pose) {
  const angles = pose?.angles_deg;
  return angles && typeof angles==='object' && !Array.isArray(angles) &&
    Object.values(angles).every(Number.isFinite) &&
    Array.isArray(pose.translation_m) && pose.translation_m.length===3 &&
    pose.translation_m.every(Number.isFinite) &&
    ['both','left','right','free','turnout'].includes(pose.support) &&
    (pose.rotation_xyzw===undefined || (Array.isArray(pose.rotation_xyzw) &&
      pose.rotation_xyzw.length===4 && pose.rotation_xyzw.every(Number.isFinite)));
}

function showCut(reports) {
  const fraction = el('level').valueAsNumber/100;
  const posture = displayed.action.split('/')[1];
  if (reports.length!==displayed.results.length) throw Error('Missing fit.');
  const cuts = reports.map((report,i)=>{
    const {id,model,basis_sha256,posture:label,section} = report;
    const {person,fit} = displayed.results[i].info;
    if (person.id!==id || fit.model!==model || fit.basis_sha256!==basis_sha256 || label!==posture)
      throw Error('Check the fit and pose.');
    if ('schema' in report || 'pose' in report || 'frame' in report || 'axes' in report || 'units' in report) {
      const bind = posture==='fitted_bind';
      if (report.schema!=='frankenpeople.section/1' || report.units!=='m' ||
          report.axes!=='X left, Y posterior, Z up' || report.frame!==(bind?'fitted_bind':'posed') ||
          (bind ? report.pose!==null : !resolvedPose(report.pose)))
        throw Error('Incorrect section frame.');
    }
    const {origin_m:p,normal:n} = section.plane;
    if (p.length!==3 || p[0]!==0 || p[1]!==0 || p[2]!==fit.height_m*fraction ||
        n.length!==3 || n[0]!==0 || n[1]!==0 || n[2]!==1)
      throw Error('Incorrect section plane.');
    if (!Number.isSafeInteger(section.open_components) || section.open_components<0 ||
        !section.rings.every(r=>validRing(r,section.plane)))
      throw Error('Invalid section path.');
    return section;
  });
  view.guide(cuts.map(section => section.rings.map(ring => ring.path_m)));
  const paths = cuts.map(section => section.rings.map(r => r.path_m.map(([x,y])=>[x*1000,y*1000])));
  plot([paths.at(-1),baseline ? paths[0] : []]);
  el('sectionName').textContent = 'Horizontal section · 5 cm grid';
  const summaries = [];
  el('cuts').replaceChildren();
  for (let i=cuts.length-1;i>=0;i--) {
    const section = cuts[i];
    const label = i===cuts.length-1 ? 'Editing' : 'Pinned';
    summaries.push(label+' '+fmt(section.plane.origin_m[2])+' cm');
    const heading = document.createElement('h3');
    const list = document.createElement('ul');
    const n = section.rings.length;
    heading.textContent = label+' · '+n+(n===1 ? ' loop' : ' loops');
    el('cuts').append(heading,list);
    for (const r of section.rings) {
      const item = document.createElement('li');
      item.textContent = fmt(r.contour_m)+' cm contour · '+(r.area_m2*1e4).toFixed(1)+' cm²';
      list.append(item);
    }
    if (section.open_components) {
      const warning = document.createElement('p');
      warning.textContent = section.open_components+' open paths excluded. Move the plane slightly.';
      el('cuts').append(warning);
    }
  }
  el('depths').textContent = summaries.join(' / ');
  sectionsShown = {reports,fraction};
  el('record').disabled = false;
}

function plot(paths) {
  el('plot').classList.toggle('tapes',!slicing);
  let factor = slicing ? 1 : .25;
  paths.flat(2).forEach(([x,y]) => { factor=Math.max(factor,Math.abs(x)/257,Math.abs(y)/163); });
  factor = Math.ceil(factor*10)/10;
  el('plot').setAttribute('viewBox',[-270*factor,-175*factor,540*factor,350*factor].join(' '));
  for (const [index,id] of ['currentPath','referencePath','currentTape','referenceTape'].entries()) {
    const lines = paths[index] ?? [];
    el(id).setAttribute('d',lines.map(line=>'M'+line.map(p=>p.join(',')).join('L')+'Z').join(' '));
  }
}

function mode(slice) {
  slicing = slice;
  el('notice').textContent = '';
  if (slice) locating = false;
  el('tapePanel').hidden = el('tapeNote').hidden = slice;
  el('cutPanel').hidden = el('cutNote').hidden = !slice;
  el('slice').setAttribute('aria-pressed',String(slice));
  el('tapes').setAttribute('aria-pressed',String(!slice));
  if (slice && el('action').value.startsWith('clip/')) {
    el('action').value='pose/fitted_bind';
    view?.seek(0);
    fit();
  } else updateMeasure();
}

function download(content,format,name) {
  const url = URL.createObjectURL(new Blob([content],{type:format}));
  const a = document.createElement('a');
  a.href=url;
  a.download=name;
  a.click();
  setTimeout(()=>URL.revokeObjectURL(url),10000);
}

function save(kind) {
  if (!displayed || (kind==='record' && slicing && !sectionsShown)) return;
  const {active,action,results} = displayed;
  const name = 'people-'+active.info.person.id.slice(4,14);
  if (kind==='export') return download(active.bytes,'model/gltf-binary',name+'-'+action.split('/')[1]+'.glb');
  const report = kind==='save' ? active.info.person.request : {
    action,fps:action.startsWith('clip/')?displayed.fps:undefined,scene:view.record(),
    tape:slicing ? undefined : {name:selected,posture:'fitted_bind',
      on_body:locating && action==='pose/fitted_bind' && !el('locate').disabled},
    slice:slicing ? {fraction_of_standing_height:sectionsShown.fraction} : undefined,
    models:results.map(({info,measures,sole_motion},i)=>{
      const {section,...source} = sectionsShown?.reports[i] ?? {};
      return {info,measures,sole_motion,section,section_source:section ? source : undefined};
    })
  };
  download(JSON.stringify(report,null,2)+'\n','application/json',name+(kind==='record'?'-inspection':'')+'.json');
}

async function openRequest() {
  const file = el('file').files[0];
  if (!file) return;
  el('file').value = '';
  try {
    if (file.size>1048576) throw Error('Select an adult request JSON smaller than 1 MiB.');
    const obj = JSON.parse(await file.text());
    if (!['male','female'].includes(obj?.sex) || !['average','long','short'].includes(obj.legs??'average') ||
        !['height_m','mass_kg','age_years'].every(k=>Number.isFinite(obj[k])) ||
        !['body_fat_percent','muscularity'].every(k=>obj[k]==null || Number.isFinite(obj[k])) ||
        (obj.build!==undefined && (!obj.build || typeof obj.build!=='object' || Array.isArray(obj.build) ||
          !Object.entries(obj.build).every(([k,v])=>regions.includes(k) && Number.isFinite(v)))))
      throw Error('Choose a request with a base, height, age and mass.');
    if (obj.face!==undefined && (!Number.isInteger(obj.face) || obj.face<0 || obj.face>Number(el('face').max)))
      throw Error('Use a whole face number from 0 to 4294967295.');
    presets.loaded=obj;
    el('preset').querySelector('[value=loaded]').hidden=false;
    el('preset').value='loaded';
    reset();
  } catch (error) {
    el('notice').textContent = 'Could not open file. '+error.message;
  }
}

function focusMode() {
  el('focus').setAttribute('aria-pressed',String(document.body.classList.toggle('focus')));
}

async function boot() {
  for (const args of dimensions) control('dimensions',...args);
  for (const key of regions) control('regional',key,key[0].toUpperCase()+key.slice(1),'',-1,1,.01);
  makeTable('torso');
  for (const tab of document.querySelectorAll('#sites button'))
    tab.onclick = () => makeTable(tab.dataset.region);
  el('locate').onclick = () => {
    if (!displayed) return;
    if (displayed.action==='pose/fitted_bind') {
      locating = !locating;
      updateMeasure();
    } else {
      locating = true;
      el('action').value = 'pose/fitted_bind';
      view.seek(0);
      fit();
    }
  };
  el('portrait').onclick = el('makePortrait').onclick = openPortrait;
  const face = el('face');
  face.oninput = () => {
    if (face.checkValidity()) request.face = face.valueAsNumber;
    fit(85);
  };
  el('nextFace').onclick = () => { face.stepUp(); face.oninput(); };
  el('averageFace').onclick = () => { face.value = 0; face.oninput(); };
  el('preset').onchange = el('reset').onclick = reset;
  for (const id of ['sex','legs']) el(id).onchange = () => { request[id]=el(id).value; fit(); };
  el('action').onchange = () => {
    locating = false;
    if (el('action').value.startsWith('clip/')) mode(false);
    view?.seek(0);
    fit();
  };
  el('rate').onchange = () => fit();
  el('slice').onclick = () => mode(true);
  el('tapes').onclick = () => mode(false);
  el('level').oninput = () => {
    el('percent').textContent=el('level').value+'%';
    updateMeasure();
  };
  el('pin').onclick = () => {
    baseline = baseline ? undefined : structuredClone(displayed.active.info.person.request);
    el('pin').textContent = baseline ? 'Unpin' : 'Pin current';
    fit();
  };
  el('play').onclick = () => view.toggle();
  el('time').oninput = () => {
    const target = el('time').valueAsNumber;
    view.pause();
    view.seek(target);
  };
  el('focus').onclick = focusMode;
  window.addEventListener('keydown', e => {
    if (e.key==='Escape' && document.body.classList.contains('focus')) focusMode();
    if (e.target.tagName==='CANVAS' && e.key==='f') focusMode();
  });
  el('open').onclick = () => el('file').click();
  el('file').onchange = openRequest;
  for (const kind of ['save','export','record']) el(kind).onclick = () => save(kind);
  const pair = new URLSearchParams(location.search).get('pair')?.split(',');
  if (pair?.length===2 && pair.every(name=>Object.hasOwn(presets,name))) {
    baseline = presets[pair[0]];
    el('pin').textContent = 'Unpin';
    el('preset').value = pair[1];
  }
  reset();
  worker = new Worker('./forms_worker.mjs',{type:'module'});
  worker.onmessage = receive;
  worker.onerror = event => breakView(event.message || 'Cannot start the model worker.');
  view = await createView(document.querySelector('canvas'),breakView,clock);
  pump();
  window.addEventListener('pagehide',event => {
    if (!event.persisted) { worker.terminate(); view.dispose(); }
  });
}

boot().catch(error=>breakView(String(error)));
