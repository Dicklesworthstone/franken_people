import * as T from 'three/webgpu';
import { createWebGPURendererClass } from '/ingest/three_renderer.mjs';

async function loadRustCore() {
  const mod = await import('/runtime/f3d_runtime.js');
  await mod.default();
  return mod;
}

export async function createStudio(canvas,options,onError) {
  if (!navigator.gpu || T.REVISION !== '186') throw Error('Requires WebGPU and the pinned Three.js r186.');
  const preset = options.get('preset') || 'studio';
  const Renderer = createWebGPURendererClass(T, {
    visualPreset:preset, forwardStudio:options.has('forward'),
    visualStaging:options.get('staging')??undefined,
    loadRustCore, requireRustWasm:true,
  });
  const renderer = new Renderer({canvas, antialias:true, alpha:false});
  await renderer.init();
  const device=renderer._device;
  if (!device || !renderer.info.f3d) throw Error('FrankenThreeD WebGPU unavailable.');
  device.addEventListener('uncapturederror', event => onError(event.error.message));
  device.lost.then(e => onError('Device lost '+e.message));
  return {renderer,device,preset};
}

/** Ground covered by a whole clip. A walk moves its camera along this at a steady speed.
 * A squat returns to where it began, so its camera and its planted feet stay still. */
export function journey(clip) {
  const p = clip?.tracks.find(track => track.name === 'pelvis.position')?.values;
  const end = p ? p.length-3 : 0;
  return p ? new T.Vector3(p[end]-p[0],0,p[end+2]-p[2]) : new T.Vector3();
}

export function illuminate(scene,setup,level) {
  scene.add(new T.HemisphereLight(0xd6ecff,0xd5b99e,.53));
  function light(color,intensity,x,y,z,point=false) {
    const l=point?new T.PointLight(color,intensity):new T.DirectionalLight(color,intensity);
    l.position.set(x,y,z);scene.add(l);return l;
  }
  const lights={
    daylight:[[0xffe2c7,2.35,-3,3.7,3.9],[0xc6e2ff,1.72,2.5,2,-2.8]],
    window:[[0xfff1dc,2.42,-3.25,2.35,4.2],[0xccdbff,.44,4,1,2],[0xd7eeff,1.6,2,3,-3]],
    softbox:[[0xffeddc,1.1,-.71,level+.46,.86,true],[0xffebd7,.95,-.53,level+.18,.81,true],
      [0xfff6eb,.93,-.23,level+.55,.82,true],[0xe3f3ff,.75,.93,level+.14,.52,true],
      [0xffebd7,.21,.27,level-.48,.56,true],[0xe3edff,1.86,.38,level+.59,-.62,true]],
    rim:[[0xd3dfff,.85,2,1.5,5],[0xffdfb5,4,-3,4,-2],[0xfff0eb,.64,-3,2,3]],
    overcast:[[0xfff8f3,1.42,2,2,4],[0xd6e2ff,1.22,-3,2.5,3],[0xf4f7ff,1.6,4,2,-4]]
  }[setup];
  for (const args of lights) light(...args);
  return lights;
}
