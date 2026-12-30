import * as T from 'three/webgpu';
import { createWebGPURendererClass } from '/ingest/three_renderer.mjs';
import { inspectThreeDeformation } from '/ingest/three_deformation_binding.mjs';

async function loadRustCore() {
  const mod = await import('/runtime/f3d_runtime.js');
  await mod.default();
  return mod;
}

export async function createStudio(canvas,options,onError) {
  if (!navigator.gpu || T.REVISION !== '186') throw Error('Requires WebGPU and the pinned Three.js r186.');
  const preset = options.get('preset') || 'studio';
  const photo = options.has('photo');
  const Renderer = createWebGPURendererClass(T, {
    visualPreset:preset, forwardStudio:photo||options.has('forward'), skinScattering:photo?'through':undefined,
    visualStaging:options.get('staging')??undefined,
    loadRustCore, requireRustWasm:true,
    // The studio brings its own sky. See `surround`.
    ...(preset==='studio'&&!photo?{autoIbl:'none'}:{}),
    // Long hair and a deep pose with several shape corrections pass the default 128 MiB.
    scene:{maxDeformationBytes:512*1024*1024},
  });
  const renderer = new Renderer({canvas, antialias:true, alpha:false, trackTimestamp:!photo,
    ...(photo?{outputType:T.HalfFloatType}:{})});
  await renderer.init();
  // As bright as a photograph from the same place. See `rig`.
  if (!photo && preset === 'studio') {
    renderer.toneMappingExposure = 2.4;
    // The nearest curve the live output offers to the photographs' own, which has no stage here. See exposure.mjs.
    renderer.toneMapping = T.NeutralToneMapping;
  }
  const device=renderer._device;
  if (!device || !renderer.info.f3d) throw Error('FrankenThreeD WebGPU unavailable.');
  device.addEventListener('uncapturederror', event => onError(event.error.message));
  device.lost.then(e => onError('Device lost '+e.message));
  return {renderer,device,preset};
}

/** Keep a contiguous run of source triangles. Compact every stream with the same
 * lookup, including the normal corrections. Boundary vertices can occur in both draws. */
function surfaceRange(source,first,end) {
  const geometry=new T.BufferGeometry();
  const map=new Int32Array(source.attributes.position.count).fill(-1);
  const vertices=[],indices=new Uint32Array(3*(end-first));
  for(let i=0;i<indices.length;i++){
    const v=source.index.getX(3*first+i);
    if(!Number.isInteger(v)||v<0||v>=map.length)throw Error('Fitted surface index outside the vertex stream');
    if(map[v]<0)map[v]=vertices.push(v)-1;
    indices[i]=map[v];
  }
  function gather(a) {
    if(a.isInterleavedBufferAttribute || a.count!==map.length)
      throw Error('Expected one tightly packed attribute per fitted vertex');
    const n=a.itemSize,data=new a.array.constructor(n*vertices.length);
    for(let i=0;i<vertices.length;i++){
      const start=n*vertices[i];
      for(let j=0;j<n;j++)data[n*i+j]=a.array[start+j];
    }
    const result=new T.BufferAttribute(data,n,a.normalized);
    result.name=a.name;
    return result;
  }
  geometry.setIndex(new T.BufferAttribute(indices,1));
  for(const [key,attribute] of Object.entries(source.attributes))geometry.setAttribute(key,gather(attribute));
  geometry.morphTargetsRelative=source.morphTargetsRelative;
  for(const [key,list] of Object.entries(source.morphAttributes))geometry.morphAttributes[key]=list.map(gather);
  geometry.userData.surface={firstTriangle:first,sourceVertices:Uint32Array.from(vertices)};
  return geometry;
}

/** Many shape corrections on a body can exceed the renderer's component limit for one mesh. It would then move the
 * whole scene to a path that keeps no light in the skin, or refuse it. Submit the same triangles as several draws
 * instead. Keep the GLB, joint palette and animation tracks intact. */
export function splitInspection(model) {
  if(model.asset?.generator!=='FrankenPeople')return;
  const meshes=[],draws=[];
  // `fineHair` draws brows and lashes itself and leaves a mesh without triangles behind.
  model.scene.traverse(node=>{if(node.isSkinnedMesh&&node.geometry.index?.count!==0)meshes.push(node);});
  /** What the renderer counts in a mesh, or its refusal if that is too much for one draw. */
  const inspect=node=>{
    try{return inspectThreeDeformation(node,{three:T,sourceAttributeCallbacks:false});}
    catch(error){if(error.code!=='THREE_DEFORMATION_LIMIT')throw error;return {refusal:error};}
  };
  for(const mesh of meshes){
    if(!inspect(mesh).refusal)continue;
    const source=mesh.geometry;
    if(!source.index || source.index.count%3 || source.groups.length || source.drawRange.start ||
        source.drawRange.count!==Infinity)throw Error('Expected one complete indexed fitted surface');
    const parts=[];
    const cut=(first,end)=>{
      const node=mesh.clone(false);
      node.geometry=surfaceRange(source,first,end);
      const counted=inspect(node);
      if(!counted.refusal){
        parts.push(node);
        draws.push({mesh:mesh.name,firstTriangle:first,triangles:end-first,vertices:counted.vertexCount,
          components:counted.components});
        return;
      }
      // Another limit than that of size, which no split can meet.
      if(end-first<2)throw counted.refusal;
      const middle=Math.floor((first+end)/2);
      cut(first,middle);
      cut(middle,end);
    };
    cut(0,source.index.count/3);
    mesh.geometry=parts[0].geometry;
    for(const [i,part] of parts.entries())if(i){
      part.name=mesh.name+'_part'+(i+1);
      // The mixer writes the original named track in place, including on backward seeks.
      part.morphTargetInfluences=mesh.morphTargetInfluences;
      mesh.parent.add(part);
    }
  }
  return draws.length?draws:undefined;
}

/** For each picture on the second coordinates of a mesh the renderer keeps a copy of them. The skin of a whole person
 * with a film of oil has four, and the copies pass its limit. So the coordinates that most pictures use come first. */
export function foremost(root) {
  const users=new Map(),shapes=new Map();
  root.traverse(({isMesh,material,geometry})=>{
    if(!isMesh||Array.isArray(material))return;
    users.set(material,(users.get(material)??new Set()).add(geometry));
    shapes.set(geometry,(shapes.get(geometry)??new Set()).add(material));
  });
  for(const [material,drawn] of users){
    const maps=Object.keys(material).filter(k=>material[k]?.isTexture),second=maps.filter(k=>material[k].channel===1);
    if(2*second.length<=maps.length||maps.some(k=>material[k].channel>1)||
      [...drawn].some(g=>!g.attributes.uv||!g.attributes.uv1||shapes.get(g).size>1))continue;
    for(const g of drawn){
      const {uv,uv1}=g.attributes;
      g.setAttribute('uv',uv1);
      g.setAttribute('uv1',uv);
    }
    for(const k of maps){
      // Another material may use the same picture.
      material[k]=material[k].clone();
      material[k].channel=1-material[k].channel;
    }
  }
}

/** For every joint that moves some of the drawn surface, a box around that surface in the frame of the joint. */
export function reaches(scene) {
  const parts=new Map(),p=new T.Vector3(),q=new T.Vector3();
  scene.traverseVisible(node=>{
    if(!node.isSkinnedMesh)return;
    const {position,skinIndex,skinWeight}=node.geometry.attributes,{bones,boneInverses}=node.skeleton;
    const into=boneInverses.map(m=>m.clone().multiply(node.bindMatrix));
    for(let i=0;i<position.count;i++){
      p.fromBufferAttribute(position,i);
      for(let k=0;k<4;k++){
        if(!skinWeight.getComponent(i,k))continue;
        const j=skinIndex.getComponent(i,k),bone=bones[j];
        if(!parts.has(bone))parts.set(bone,new T.Box3());
        parts.get(bone).expandByPoint(q.copy(p).applyMatrix4(into[j]));
      }
    }
  });
  return [...parts].map(([bone,box])=>({bone,box}));
}

/** Ground covered by a whole clip. A walk moves its camera along this at a steady speed.
 * A squat returns to where it began, so its camera and its planted feet stay still. */
export function journey(clip) {
  const p = clip?.tracks.find(track => track.name === 'pelvis.position')?.values;
  const end = p ? p.length-3 : 0;
  return p ? new T.Vector3(p[end]-p[0],0,p[end+2]-p[2]) : new T.Vector3();
}

/** The same setups for a photograph, with lamps of real size. `at` and `half` are in metres for a head
 * and grow with `scale` for a whole person. `turn` walks the lamps around them. `exposure` is the
 * camera's, set for the light on the face and not for the colour of the skin: lit light skin comes out about a
 * stop above middle grey, where the zone system puts it, and well below the shoulder of the tone curve. A stop
 * more than that washed every face out. These are a tenth below the exposures matched with Khronos PBR Neutral,
 * which took 0.04 from lit skin, about a sixth of a stop. See docs/references.md.
 * Sun and sky have colours of the CIE D series, 4850 K for the sun and 8500 to 10500 K for the sky. A few
 * percent more green in a sky turns skin in shade khaki. */
export function rig(setup,scale,turn=0) {
  const around=at=>new T.Vector3(...at).applyAxisAngle(T.Object3D.DEFAULT_UP,turn*Math.PI/180);
  const panel=(color,lux,at,half)=>({color,lux,at:around(at).multiplyScalar(scale).toArray(),half:half.map(v=>v*scale)});
  // The sun is half a degree wide.
  const sun=(color,lux,...at)=>{
    const away=around(at).setLength(12);
    return {color,lux,at:away.toArray(),half:[.056,.056],round:true};
  };
  const sky=(lux,above,below)=>({lux,above,below});
  return {
    daylight:{exposure:1.08,lamps:[sun(0xffe8c7,4.4,-3,3.7,3.9)],sky:sky(1.5,0xc6daff,0xc9b195)},
    window:{exposure:1.62,lamps:[panel(0xf4f7ff,4.6,[-1.05,.35,.75],[.5,.7])],sky:sky(.6,0xdfe8f2,0xd5c3ad)},
    // Keep the key's reflection above the pupils. A broad fill opens up
    // the sockets and a strip light separates the far temple.
    portrait:{exposure:.945,lamps:[panel(0xfff2e5,4.45,[-.94,.91,1.13],[.37,.3]),
      panel(0xeef4ff,1.32,[1.17,.34,.82],[.72,.78]),panel(0xfff3e5,2.7,[.7,.65,-1.18],[.29,.61])],
      sky:sky(.98,0xd9e7ff,0xc6aa93)},
    // The hair light hangs high behind. At the height of the head its reflection lay on the far cheek and
    // jaw as a white patch, because skin mirrors a lamp behind it like wet stone.
    softbox:{exposure:1.17,lamps:[panel(0xfff0e0,4.4,[-.75,.5,.95],[.45,.6]),panel(0xe6f1ff,.95,[1.3,.15,.9],[.6,.75]),
      panel(0xf6f5fa,2.6,[.5,1.3,-.9],[.4,.25])],sky:sky(.95,0xd6e5ff,0xd5b99e)},
    rim:{exposure:2.43,lamps:[panel(0xffdfb5,8,[-.8,.55,-.95],[.15,.6]),panel(0xd3dfff,6,[.95,.4,-.8],[.15,.6]),
      panel(0xd3dfff,1.1,[.3,.3,1.4],[.6,.6])],sky:sky(.35,0xd6e5ff,0xd5b99e)},
    overcast:{exposure:1.17,lamps:[panel(0xf4f7ff,2.6,[0,1.5,.35],[1.4,1.4])],sky:sky(2.6,0xeaf1fa,0xb9ab9a)},
    // A studio head shot: a tall softbox 1.3 m away, 30 degrees to one side of the face and 40 above, a broad low
    // fill from the other side and a narrow strip behind, before a dark backdrop. Fill and rim give about an eighth
    // and a seventh of the key, so the shadow side holds its shape.
    headshot:{exposure:.9,lamps:[panel(0xf3f7ff,4.45,[-.495,.884,.854],[.625,1.05]),
      panel(0xf3f7ff,.58,[1.611,.432,-.263],[1.8,1.2]),panel(0xf8fbff,.62,[.889,.584,-.854],[.15,.7])],
      sky:sky(.36,0xc9ccd2,0x9c9a97)}
  }[setup];
}

/** Gains on linear red, green and blue that make a grey card at the subject, facing `toward`, come out white, as a
 * photographer sets the white balance of a camera on such a card. Brightness stays, and the lamps keep their differences
 * from each other: a warm key still shows against a cool fill. Without it a warm studio turned all skin orange. */
export function balance({lamps,sky},toward=[0,0,1]) {
  const n=new T.Vector3(...toward).normalize(),mix=new T.Color(0,0,0);
  for(const {color,lux,at} of lamps)
    mix.add(new T.Color(color).multiplyScalar(lux*Math.max(0,new T.Vector3(...at).normalize().dot(n))));
  // A photograph gives the sky this weight against a lamp of the same lux. See `photograph` in exposure.mjs.
  mix.add(new T.Color(sky.above).lerp(new T.Color(sky.below),.5).multiplyScalar(1.6*sky.lux));
  const y=.2126*mix.r+.7152*mix.g+.0722*mix.b;
  return [y/mix.r,y/mix.g,y/mix.b];
}

/** Tint a live light's colours by `white`. FrankenThreeD takes no channel above 1, so a light that passes it grows
 * brighter instead. */
function tint(light,white,...colors) {
  for(const color of colors)color.multiply(white);
  const most=Math.max(...colors.flatMap(c=>[c.r,c.g,c.b]));
  if(most>1){for(const color of colors)color.multiplyScalar(1/most);light.intensity*=most;}
  return light;
}

// The live view lights with point lamps and one sky where a photograph has sized lamps and light that bounces. These
// scale its lamps and the sky's light in shade so that the face of a person comes out as in the photograph
// (face:20:2, lightness at the 5th and 50th percentile, within 2 under every setup).
const LIVE={daylight:[.76,.6],window:[.26,.48],portrait:[.66,1.35],softbox:[.38,.62],rim:[.36,1.12],overcast:[.9,.07],headshot:[.74,4.6]};

/** Light from everywhere for the live view: the sky of the photograph, and below it what the floor of the
 * stage sends back, or the glow of the photograph where no floor stands. The renderer's own surroundings are
 * the lamps of another studio. They shone from below the chin and into the armpits. */
export function surround(scene,setup,stands) {
  const {exposure,lamps,sky}=rig(setup,1);
  const above=new T.Color(sky.above),below=new T.Color(sky.below);
  if(stands){
    below.copy(above);
    for(const {color,lux,at} of lamps)
      below.add(new T.Color(color).multiplyScalar(lux/sky.lux*Math.max(0,at[1]/Math.hypot(...at))));
    below.multiply(new T.Color(FLOOR));
  }
  // Skin in shade comes out as bright as in a photograph with this share.
  const light=new T.HemisphereLight(0,0,.19*exposure*sky.lux*LIVE[setup][1]);
  light.color.copy(above);
  light.groundColor.copy(below);
  tint(light,new T.Color().setRGB(...balance(rig(setup,1))),light.color,light.groundColor);
  scene.add(light);
}

export function illuminate(scene,setup,level,surrounded) {
  // More than this fills every shadow, and the body looks flat.
  if(!surrounded)scene.add(new T.HemisphereLight(0xd6e5ff,0xd5b99e,.25));
  function light(color,intensity,x,y,z,point=false) {
    const l=point?new T.PointLight(color,intensity):new T.DirectionalLight(color,intensity);
    l.position.set(x,y,z);scene.add(l);return l;
  }
  // Only the first of these casts a shadow. Another from behind would shine through the body onto every edge.
  const lights={
    daylight:[[0xffe8c7,2.35,-3,3.7,3.9]],
    window:[[0xfff1dc,2.42,-3.25,2.35,4.2],[0xccdbff,.44,4,1,2]],
    portrait:[[0xfff2e5,1.81,-.94,.91,1.13],[0xeef4ff,.76,1.17,.34,.82],
      [0xfff3e5,1.48,.7,.65,-1.18],[0xfff8ef,.54,-.29,level+.34,1.19,true]],
    softbox:[[0xffeddc,1.1,-.71,level+.46,.86,true],[0xffebd7,.95,-.53,level+.18,.81,true],
      [0xfff6eb,.93,-.23,level+.55,.82,true],[0xe3f3ff,.75,.93,level+.14,.52,true],
      [0xffebd7,.21,.27,level-.48,.56,true],[0xe3edff,1.86,.38,level+.59,-.62,true]],
    rim:[[0xd3dfff,.85,2,1.5,5],[0xffdfb5,4,-3,4,-2],[0xfff0eb,.64,-3,2,3]],
    overcast:[[0xfff8f3,1.42,2,2,4],[0xd6e2ff,1.22,-3,2.5,3]],
    // The photograph's lamps from their centres, as bright as the portrait's are for their own.
    headshot:[[0xf3f7ff,1.81,-.495,.884,.854],[0xf3f7ff,.33,1.611,.432,-.263],[0xf8fbff,.34,.889,.584,-.854]]
  }[setup];
  // In the studio the lamps follow the photograph's exposure, as the sky in surround() does. They were matched to it
  // at these exposures.
  const matched={daylight:1.98,window:2.88,portrait:2.34,softbox:2.16,rim:2.43,overcast:2.34,headshot:2.34}[setup];
  const dim=surrounded?rig(setup,1).exposure/matched*LIVE[setup][0]:1;
  const placed=lights.map(([color,intensity,...at])=>[color,intensity*dim,...at]);
  // The photograph's white balance. See `balance`.
  const white=new T.Color().setRGB(...(surrounded?balance(rig(setup,1)):[1,1,1]));
  // The receipt holds the lights as they were drawn.
  return placed.map(args=>{
    const l=light(...args);
    tint(l,white,l.color);
    return [l.color.getHex(),l.intensity,...args.slice(2)];
  });
}

const FLOOR=0x6f777b;
/** A floor that curves up into a wall on every side, so that people stand on something and darken it.
 * It faces inwards only: the camera looks through the near side. It follows the whole path of a walk. */
export function stage(scene,{x,z},floor,height,path,glow=0x1d2123) {
  const reach=1.12*height,bend=.42*height,sides=48;
  const profile=[[0,0],[.25,0],[.5,0]].map(([r])=>[r*reach,0,0,1]);
  for(let i=0;i<=10;i++){
    const a=i*Math.PI/20;
    profile.push([reach-bend+bend*Math.sin(a),bend-bend*Math.cos(a),-Math.sin(a),Math.cos(a)]);
  }
  // A low camera aimed at a palm or chin can look over the top of
  // the wall. Roll the wall over the length of the walk. Like the
  // floor, the ceiling is visible only from inside and casts no shadow.
  const top=2.4*height;
  for(let i=0;i<=10;i++){
    const a=i*Math.PI/20;
    profile.push([reach-bend+bend*Math.cos(a),top+bend*Math.sin(a),-Math.cos(a),-Math.sin(a)]);
  }
  for(const r of [.5,.25,0])profile.push([r*reach,top+bend,0,-1]);
  const forward=path.lengthSq()>0?path.clone().normalize():new T.Vector3(0,0,1);
  const start=Math.atan2(forward.x,forward.z)-Math.PI/2;
  const position=[],normal=[],index=[];
  // Half the columns turn about the end of the path and half about its start.
  const columns=Array.from({length:sides+2},(_,i)=>i<=sides/2?[i,1]:[i-1,0]);
  for(const [step,end] of columns) {
    const u=start+step*2*Math.PI/sides,dx=Math.sin(u),dz=Math.cos(u);
    for(const [r,y,across,up] of profile) {
      position.push(x+end*path.x+r*dx,floor+y,z+end*path.z+r*dz);
      normal.push(across*dx,up,across*dz);
    }
  }
  const rows=profile.length;
  for(let c=0;c<columns.length;c++) for(let r=0;r+1<rows;r++) {
    const a=c*rows+r,b=((c+1)%columns.length)*rows+r;
    index.push(a,a+1,b,b,a+1,b+1);
  }
  const shape=new T.BufferGeometry();
  shape.setAttribute('position',new T.Float32BufferAttribute(position,3));
  shape.setAttribute('normal',new T.Float32BufferAttribute(normal,3));
  shape.setIndex(index);
  const mesh=new T.Mesh(shape,new T.MeshStandardMaterial({name:'Backdrop',color:FLOOR,roughness:.93,
    emissive:glow}));
  mesh.receiveShadow=true;
  scene.add(mesh);
  return mesh;
}

/** Farthest visible point of the indexed studio wall in camera metres.
 * A few rays miss the far side of a bend. Bounding the entire room instead
 * would spend the shadow range on parts of the walk outside a close-up.
 * Clip against the four sides only. The far plane itself is what we seek.
 * In a perspective projection w is depth, before the homogeneous divide.
 */
export function stageDepth(mesh,camera) {
  const matrix=new T.Matrix4().multiplyMatrices(camera.projectionMatrix,camera.matrixWorldInverse)
    .multiply(mesh.matrixWorld);
  const {attributes:{position},index}=mesh.geometry;
  const points=[];
  let far=0;
  for(let i=0;i<position.count;i++){
    const p=new T.Vector4(position.getX(i),position.getY(i),position.getZ(i),1).applyMatrix4(matrix);
    if(p.w>far&&Math.abs(p.x)<=p.w&&Math.abs(p.y)<=p.w)far=p.w;
    points.push(p);
  }
  // A maximum can also fall on a clipped edge or at a viewport corner
  // inside a triangle. Only cut faces which can still extend the range.
  for(let i=0;i<index.count;i+=3){
    const a=points[index.getX(i)],b=points[index.getX(i+1)],c=points[index.getX(i+2)];
    if(Math.max(a.w,b.w,c.w)<=far)continue;
    let polygon=[a,b,c];
    for(const side of SIDES){
      if(!polygon.length)break;
      const inside=[];
      let from=polygon.at(-1),d=side(from);
      for(const to of polygon){
        const e=side(to);
        if((d<0)!==(e<0))inside.push(new T.Vector4().lerpVectors(from,to,d/(d-e)));
        if(e>=0)inside.push(to);
        from=to;
        d=e;
      }
      polygon=inside;
    }
    for(const p of polygon)far=Math.max(far,p.w);
  }
  return far;
}

const SIDES=[p=>p.w+p.x,p=>p.w-p.x,p=>p.w+p.y,p=>p.w-p.y];
