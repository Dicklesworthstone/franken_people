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
const sections = [
  ['neck_m','Neck'],['chest_m','Chest'],['waist_m','Waist'],['hips_m','Hips'],
  ['left.thigh_m','Left thigh'],['left.calf_m','Left calf'],['left.upper_arm_m','L. upper arm']
];
const controls = new Map();
const tables = new Map();
let request, baseline, worker, view, revision = 0, ready = false, pending = false;
let timer, queued, displayed, selected = 'waist_m', fatal = false;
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

function status(state, message = '') {
  el('stage').dataset.state = state;
  el('status').hidden = !message;
  el('status').classList.toggle('error', state==='error');
  el('status').textContent = message;
  for (const id of ['export','save','record','pin']) el(id).disabled = state!=='ready';
  el('labels').hidden = state!=='ready' || !baseline;
  if (state !== 'ready') {
    el('time').disabled = el('play').disabled = true;
    el('pin').disabled = !baseline;
    displayed = undefined;
    updateMeasure();
    el('facts').textContent = el('notes').textContent = '';
  }
}

function breakView(message) {
  fatal = true;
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
  if (!queued || !ready || pending || !view || fatal) return;
  pending = true;
  worker.postMessage(queued);
  queued = undefined;
}

function fit(delay=0) {
  if (fatal) return;
  el('support').hidden = el('action').value!=='clip/squat';
  el('notice').textContent = '';
  clearTimeout(timer);
  revision++;
  queued = undefined;
  view?.pause();
  const invalid = [...controls.values()].find(c => !c.number.disabled && !c.number.checkValidity());
  if (invalid) return status('error', invalid.name+' needs a value between '+invalid.number.min+' and '+invalid.number.max+'.');
  status('loading','Fitting surface…');
  timer = setTimeout(() => {
    const action = el('action').value;
    const fps = action==='clip/squat' ? Number(el('rate').value) : 24;
    queued = {revision, requests:baseline ? [baseline,request] : [request], action, fps};
    pump();
  },delay);
}

async function receive({data}) {
  if (data.fatal) return breakView(data.fatal);
  if (data.ready) { ready=true; pump(); return; }
  if (data.cut) {
    cutting = false;
    if (slicing && displayed) {
      if (data.cut!==cut || data.revision!==revision) requestCut();
      else if (data.error) el('notice').textContent = data.error.message;
      else showCut(data.sections);
    }
    return;
  }
  const current = () => !fatal && data.revision===revision;
  try {
    if (!current()) return;
    if (data.error) {
      return status('error',[data.error.message,data.error.hint].filter(Boolean).join(' '));
    }
    const result = data.results.at(-1);
    const action = el('action').value;
    if (!await view.show(data.results,action,current) || !current()) return;
    displayed = {action,results:data.results,active:result,fps:data.fps};
    status('ready');
    const {fit,person} = result.info;
    el('facts').textContent = [
      fit.model, fit.vertices.toLocaleString('en-US')+' vertices', fit.joints+' joints',
      'Rest volume '+(1000*fit.volume_m3).toFixed(1)+' L',
      'Mass proxy '+fit.mass_proxy_kg.toFixed(2)+' kg at '+fit.density_assumption_kg_m3+' kg/m³',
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
  for (const c of controls.values()) c.reflect();
  fit();
}

function makeTable() {
  for (const [key,label] of sections) {
    const button = document.createElement('button');
    button.textContent = label;
    const current = document.createElement('span');
    const previous = document.createElement('span');
    previous.className = 'baseline';
    button.append(current,previous);
    button.onclick = () => { selected=key; updateMeasure(); };
    el('measurements').append(button);
    tables.set(key,{button,label,current,previous});
  }
}

// Express each surface loop relative to the plane's own origin. For oblique
// limbs project onto the plane to keep distances in millimetres.
function contour(row) {
  const section = row?.measures.sections.find(s => s.name===selected);
  if (!section?.ring?.path_m) return [];
  const {normal:n,origin_m:origin} = section.plane;
  const cross = ([x,y,z],[u,v,w]) => [y*w-z*v,z*u-x*w,x*v-y*u];
  const dot = (v,u) => v[0]*u[0]+v[1]*u[1]+v[2]*u[2];
  const lateral = cross(Math.abs(n[1])<.9 ? [0,1,0] : [0,0,1],n);
  const size = Math.hypot(...lateral);
  const right = lateral.map(x => x/size);
  const back = cross(n,right);
  return section.ring.path_m.map(point => {
    const delta = point.map((x,i) => (x-origin[i])*1000);
    return [dot(right,delta),dot(back,delta)];
  });
}

function soleReadings(current,prior) {
  const panel = el('soleReadings');
  panel.replaceChildren();
  if (displayed?.action!=='clip/squat') return;
  const columns = prior ? [current,prior] : [current];
  const values = columns.map(({sole_motion:report})=>{
    if (report?.kind!=='kinematic_before_f32_rounding' || report.travel_origin!=='first_key') return;
    if (![report.L,report.R].every(s=>Number.isInteger(s?.vertices) && s.vertices>0)) return;
    const keys = [report.L.keys,report.R.keys], mid = [report.L.midpoints,report.R.midpoints];
    const all = [...keys,...mid];
    if (!all.every(s=>Number.isInteger(s?.samples) && s.samples>0 &&
      [s.peak_displacement_m,s.min_floor_m,s.max_floor_m].every(Number.isFinite) &&
      s.peak_displacement_m>=0 && s.min_floor_m<=s.max_floor_m)) return;
    const peak = rows => Math.max(...rows.map(s=>s.peak_displacement_m));
    return [peak(keys),peak(mid),Math.min(...all.map(s=>s.min_floor_m)),Math.max(...all.map(s=>s.max_floor_m))];
  });
  if (values.some(v=>!v)) {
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
  ['Shift at keys','Between keys','Floor min','Floor max'].forEach((name,i)=>row(name,values.map(v=>mm(v[i]))));
  panel.append(table);
  values.forEach(([a,b,lo,hi],i)=>{
    const faults = [];
    if (Math.max(a,b)>=.002) faults.push(mm(Math.max(a,b))+' mm shift');
    if (lo<-.0015) faults.push(mm(-lo)+' mm below the floor');
    if (hi>.0015) faults.push(mm(hi)+' mm above the floor');
    if (!faults.length) return;
    const warning = document.createElement('p');
    warning.className = 'drift';
    const which = columns.length===1 ? '' : (i?'Pinned · ':'Editing · ');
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
    t.button.title = current?.measures.sections.find(s => s.name===key)?.reason ?? '';
  }
  el('depths').textContent = '';
  el('cuts').replaceChildren();
  view?.guide([]);
  sectionsShown = undefined;
  if (slicing) {
    plot([[],[]]);
    el('sectionName').textContent = '';
    requestCut();
    return;
  }
  const paths = [contour(current),contour(prior)];
  plot(paths);
  el('sectionName').textContent = tables.get(selected).label+
    (paths[0].length ? ' · 5 cm grid' : current ? ' · no unique section' : '');
}

function requestCut() {
  cut++;
  if (cutting || !displayed || !slicing) return;
  const pose = displayed.action.split('/')[1];
  const ids = displayed.results.map(r => r.info.person.id);
  cutting = true;
  worker.postMessage({revision, cut, pose, fraction:el('level').valueAsNumber/100, ids});
}

function showCut(cuts) {
  sectionsShown = cuts;
  view.guide(cuts);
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
}

function plot(paths) {
  if (!slicing) paths = paths.map(path => path.length ? [path] : []);
  let factor = 1;
  paths.flat(2).forEach(([x,y]) => { factor=Math.max(factor,Math.abs(x)/257,Math.abs(y)/163); });
  factor = Math.ceil(factor*10)/10;
  el('plot').setAttribute('viewBox',[-270*factor,-175*factor,540*factor,350*factor].join(' '));
  for (const [index,id] of ['currentPath','referencePath'].entries()) {
    const lines = paths[index];
    el(id).setAttribute('d',lines.map(line=>'M'+line.map(p=>p.join(',')).join('L')+'Z').join(' '));
  }
}

function mode(slice) {
  slicing = slice;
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
  if (!displayed) return;
  const {active,action,results} = displayed;
  const name = 'people-'+active.info.person.id.slice(4,14);
  if (kind==='export') return download(active.bytes,'model/gltf-binary',name+'-'+action.split('/')[1]+'.glb');
  const report = kind==='save' ? active.info.person.request : {
    action,fps:action.startsWith('clip/')?displayed.fps:undefined,scene:view.record(),
    models:results.map(({info,measures,sole_motion},i)=>({info,measures,sole_motion,section:sectionsShown?.[i]}))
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
  makeTable();
  el('preset').onchange = el('reset').onclick = reset;
  for (const id of ['sex','legs']) el(id).onchange = () => { request[id]=el(id).value; fit(); };
  el('action').onchange = () => {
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
