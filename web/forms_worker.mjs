// The editor and CLI share one fit. Keep only the current and pinned bodies.
import init, {Model, capabilities} from './fp_wasm.js';
import {PORTRAIT, portraitTarget} from './camera.mjs';

let cache = new Map();

function failure(error) {
  if (error instanceof Error) return {code:'editor', message:error.message};
  try { return JSON.parse(error).error; }
  catch { return {code:'editor', message:String(error)}; }
}

function slice({cut, revision, pose, fraction, ids}) {
  const sections = ids.map(id => {
    const item = [...cache.values()].find(b => b.info.person.id===id);
    if (!item) throw Error('Refit the surface before sectioning.');
    const plane = {origin_m:[0,0,item.info.fit.height_m*fraction],normal:[0,0,1]};
    const reply = JSON.parse(item.model.section(pose, JSON.stringify(plane), true));
    if (reply.id!==id || reply.posture!==pose) throw Error('Unexpected section frame.');
    // Older bindings returned only the subject, posture and section.
    if ('schema' in reply) return reply;
    const {model,basis_sha256} = item.info.fit;
    return {model,basis_sha256,...reply};
  });
  postMessage({cut, revision, sections});
}

// Use the exact fit that was on screen when the portrait was requested.
// It may be the second of two fits. A movie or an inspection pose must
// never silently change the head pose of the studio portrait.
function portrait(id, appearance, motion) {
  const item = [...cache.values()].find(b => b.info.person.id===id);
  if (!item) throw Error('The fit changed. Open the portrait again.');
  if (!Object.hasOwn(PORTRAIT.seconds,motion)) throw Error('Unknown portrait action.');
  // Keep the cached models pristine even when assembly of the styled
  // portrait fails. The common default path needs no second fit.
  const custom = appearance.hair!==item.info.appearance.hair || appearance.tone!==item.info.appearance.tone;
  const model = custom ? new Model(JSON.stringify(item.info.person.request)) : item.model;
  try {
    if (custom) {
      if (typeof model.style!=='function') throw Error('Rebuild fp-wasm with appearance support.');
      model.style(JSON.stringify(appearance));
      const info = JSON.parse(model.inspect());
      if (info.person.id!==id || info.appearance.hair!==appearance.hair || info.appearance.tone!==appearance.tone)
        throw Error('The styled portrait does not match the chosen fit.');
    }
    const pack = bytes=>new Blob([bytes],{type:'model/gltf-binary'});
    if (motion!=='still') {
      if (typeof model.animate_portrait!=='function') throw Error('Rebuild fp-wasm with portrait animation support.');
      return {id,file:pack(model.animate_portrait(motion,PORTRAIT.seconds[motion],PORTRAIT.fps))};
    }
    if (typeof model.look_at!=='function' || typeof model.portrait!=='function')
      throw Error('Rebuild fp-wasm with portrait and gaze support.');
    const {units, landmarks} = JSON.parse(model.joints('stand'));
    const eyes = ['eye.L','eye.R'].map(name=>landmarks.find(p=>p.name===name)?.head_m);
    if (units!=='m' || !eyes.every(p=>p?.length===3 && p.every(Number.isFinite)))
      throw Error('Missing fitted eye joints for this portrait.');
    const at = portraitTarget(...eyes);
    const pose = model.look_at('stand',...at);
    return {id,at,pose:JSON.parse(pose),file:pack(model.portrait(pose))};
  } finally {
    if (custom) model.free();
  }
}

function evaluate({revision, requests, action, fps}) {
  const active = new Map();
  const [mode, name] = action.split('/');
  const results = [];
  try {
    for (const request of requests) {
      const key = JSON.stringify(request);
      let item = active.get(key) ?? cache.get(key);
      if (!item) {
        const model = new Model(key);
        try {
          const info = JSON.parse(model.inspect());
          const measures = JSON.parse(model.measure(true));
          item = {model, info, measures};
        } catch (error) {
          model.free();
          throw error;
        }
      }
      active.set(key, item);
      const {model, info, measures} = item;
      const bytes = mode === 'clip' ? model.animate(name, 2.5, fps) : model.pose(name);
      results.push({info, measures, bytes});
    }
    postMessage({revision, results, action, fps}, results.map(r => r.bytes.buffer));
  } finally {
    for (const [key, item] of cache) {
      if (!active.has(key)) item.model.free();
    }
    cache = active;
  }
}

try {
  await init();
  const moduleInfo = JSON.parse(capabilities());
  if (!moduleInfo.section) throw Error('Rebuild fp-wasm with section support.');
  onmessage = event => {
    const {revision,cut,portraitId} = event.data;
    if (portraitId!==undefined) {
      const [port] = event.ports;
      try { port.postMessage(portrait(portraitId,event.data.appearance,event.data.motion)); }
      catch (error) { port.postMessage({error:failure(error).message}); }
      finally { port.close(); }
      return;
    }
    try {
      if (cut) slice(event.data);
      else evaluate(event.data);
    } catch (error) { postMessage({revision,cut,error:failure(error)}); }
  };
  postMessage({ready:true, moduleInfo});
} catch (error) {
  postMessage({fatal:failure(error).message});
}
