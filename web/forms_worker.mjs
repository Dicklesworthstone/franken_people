// The editor and CLI share one fit. Keep only the current and pinned bodies.
import init, {Model, capabilities} from './fp_wasm.js';

let moduleInfo;
let cache = new Map();

function failure(error) {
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
    return reply.section;
  });
  postMessage({cut, revision, sections});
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
          if (info.fit.basis_sha256 !== moduleInfo.basis_sha256 || info.person.id !== measures.id)
            throw Error('The measurements and the fitted surface disagree.');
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
    postMessage({revision, results, fps}, results.map(r => r.bytes.buffer));
  } finally {
    for (const [key, item] of cache) {
      if (!active.has(key)) item.model.free();
    }
    cache = active;
  }
}

try {
  await init();
  moduleInfo = JSON.parse(capabilities());
  if (!moduleInfo.section) throw Error('Rebuild fp-wasm with section support.');
  onmessage = event => {
    const {revision,cut} = event.data;
    try {
      if (cut) slice(event.data);
      else evaluate(event.data);
    } catch (error) { postMessage({revision,cut,error:failure(error)}); }
  };
  postMessage({ready:true, moduleInfo});
} catch (error) {
  postMessage({fatal:failure(error).message});
}
