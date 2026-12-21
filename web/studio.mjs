// Direct FrankenThreeD browser route for camera-controlled construction checks.
import * as T from 'three/webgpu';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { createWebGPURendererClass } from '/ingest/three_renderer.mjs';

const options = new URLSearchParams(location.search);
const status = document.querySelector('#status');
const canvas = document.querySelector('canvas');
const errors = [];
const q = (name, fallback) => options.has(name) ? Number(options.get(name)) : fallback;

async function loadRustCore() {
  const mod = await import('/runtime/f3d_runtime.js');
  await mod.default();
  return mod;
}

// Direct OBJ construction inspection keeps Sculta's shared indices for smoothing.
function readConstruction(src) {
  const vertices = [], indices = [];
  const unit = src.includes('# metres,') || src.includes('coordinates in metres') ? 1 : .001;
  for (const line of src.split('\n')) {
    if (line.startsWith('v ')) {
      const [x,y,z] = line.slice(2).trim().split(/\s+/).map(Number);
      vertices.push(x*unit, z*unit, -y*unit);
    } else if (line.startsWith('f ')) {
      const row = line.slice(2).trim().split(/\s+/).map(w => +w.split('/')[0]-1);
      for (let i=2; i<row.length; i++) indices.push(row[0],row[i-1],row[i]);
    }
  }
  if (!vertices.length || !indices.length || !vertices.every(Number.isFinite) ||
      !indices.every(i => Number.isInteger(i) && i>=0 && i*3<vertices.length)) {
    throw Error('Expected a complete Sculta assembly OBJ.');
  }
  const geom = new T.BufferGeometry();
  geom.setAttribute('position',new T.Float32BufferAttribute(vertices,3));
  geom.setIndex(indices);
  geom.computeVertexNormals();
  return {scene:new T.Mesh(geom, new T.MeshStandardMaterial({color:0xa1b3ad, roughness:.61})),animations:[]};
}

async function boot() {
  if (!navigator.gpu || T.REVISION !== '186') throw Error('Requires WebGPU and the pinned Three.js r186.');
  const preset = options.get('preset') || 'studio';
  const Renderer = createWebGPURendererClass(T, {
    visualPreset:preset, forwardStudio:options.has('forward'),
    visualStaging:options.get('staging')??undefined,
    loadRustCore, requireRustWasm:true,
  });
  const renderer = new Renderer({canvas, antialias:true, alpha:false});
  await renderer.init();
  renderer.setSize(innerWidth,innerHeight,false);
  const device=renderer._device;
  if (!device || !renderer.info.f3d) throw Error('FrankenThreeD WebGPU unavailable.');
  device.addEventListener('uncapturederror', event => errors.push(event.error.message));
  device.lost.then(e => errors.push('Device lost '+e.message));
  const scene = new T.Scene();
  scene.background = new T.Color(0x303b42);
  const camera = new T.PerspectiveCamera(26,innerWidth/innerHeight,.008,30);
  const response=await fetch('/person');
  if (!response.ok) throw Error('Model read failed');
  const model=response.headers.get('content-type').includes('text/plain')
    ? readConstruction(await response.text())
    : await new GLTFLoader().parseAsync(await response.arrayBuffer(),'');
  scene.add(model.scene);
  const skinMaterials=new Set();
  model.scene.traverse(node=>{
    const material=node.material;
    const props=material?.userData;
    if (!props?.fpThicknessM || !material.isMeshPhysicalMaterial) return;
    material.thickness=props.fpThicknessM;
    material.attenuationDistance=props.fpAttenuationM;
    material.attenuationColor.fromArray(props.fpAttenuationColor);
    skinMaterials.add(material.name);
  });
  const mixer=new T.AnimationMixer(model.scene);
  const clip=model.animations[0];
  if (clip) mixer.clipAction(clip).setLoop(T.LoopOnce,1).play().clampWhenFinished=true;
  scene.add(new T.HemisphereLight(0xd6ecff,0xd5b99e,.53));
  function light(color,intensity,x,y,z,point=false) {
    const l=point?new T.PointLight(color,intensity):new T.DirectionalLight(color,intensity);
    l.position.set(x,y,z);scene.add(l);return l;
  }
  const setup=options.get('light')||'daylight';
  const box=new T.Box3().setFromObject(model.scene,true);
  const height=box.max.y-box.min.y;
  const focus=box.getCenter(new T.Vector3());
  const level=height<.6?focus.y+.04:box.max.y-.15;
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
  const views={
    body:[0,.50,0,1.13], face:[0,.934,.013,.194], eye:[.0177,.935,.05,.053],
    hand:[.239,.46,.018,.174], foot:[.056,.049,.032,.182],
    knee:[.054,.292,.008,.154], torso:[0,.702,0,.495], neck:[0,.839,0,.34]
  };
  const eye=model.scene.getObjectByName('eyeL')||model.scene.getObjectByName('eye.L');
  const other=model.scene.getObjectByName('eyeR')||model.scene.getObjectByName('eye.R');
  const vertex=node=>node.getWorldPosition(new T.Vector3());
  const reference=()=>eye&&other?vertex(eye).lerp(vertex(other),.5):new T.Vector3(0,1.6833,.0694);
  const mm=eye&&other?vertex(eye).distanceTo(vertex(other))/64.2:.001;
  const studies={
    portrait:[0,-2,-39,254], iris:[32,0,10,43], orbit:[0,0,12,133],
    ear:[74,-13,-87,94], mouth:[0,-67,29,74], nose:[0,-32,28,72], chin:[0,-87,5,120],
    brow:[30,12,10,54], close:[0,-24,6,184], bust:[0,-8,-20,320]
  };
  async function shot({view='body',azimuth=0,elevation=0,time=0,settle=3,scale=1}={}) {
    const study=Object.hasOwn(studies,view);
    if (!study&&!Object.hasOwn(views,view)) throw Error('No such view '+view);
    if (clip) mixer.setTime(time);
    const [x,y,z,size]=study?studies[view]:views[view];
    const c=study?reference().addScaledVector(new T.Vector3(x,y,z),mm):
      view==='body'?focus.clone():new T.Vector3(x*height,box.min.y+y*height,z*height);
    const d=size*(study?mm:height)*.5/Math.tan(camera.fov*Math.PI/360)*scale;
    const u=azimuth*Math.PI/180,v=elevation*Math.PI/180;
    camera.position.copy(c).add(new T.Vector3(d*Math.sin(u)*Math.cos(v),d*Math.sin(v),d*Math.cos(u)*Math.cos(v)));
    camera.lookAt(c);
    for(let i=0;i<settle;i++){
      await renderer.renderAsync(scene,camera);
      await renderer.waitForGPU();
      await new Promise(requestAnimationFrame);
    }
    if (errors.length) throw Error(errors.join('\n'));
    const info=renderer.info.f3d;
    return {view,time,preset,revision:T.REVISION,height,setup,lights,scatteringHints:[...skinMaterials],
      optical:{mm,focus:c.toArray(),position:camera.position.toArray(),fov:camera.fov},
      features:info.visualPreset, rust:info.rustCore, frame:renderer.info.render.frame,
      adapter:device.adapterInfo?.architecture,errors};
  }
  const first=await shot({view:options.get('view')||'body',azimuth:q('a',0),elevation:q('e',0),time:q('t',0),scale:q('s',1)});
  status.hidden=true;
  window.study={shot,first,duration:clip?.duration??0};
}

boot().catch(error=>{
  status.textContent=String(error?.stack??error);
  console.error(status.textContent);
  window.studyError=status.textContent;
});
