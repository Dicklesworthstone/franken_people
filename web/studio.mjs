// Direct FrankenThreeD browser route for camera-controlled construction checks.
import * as T from 'three/webgpu';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { evaluateSssActivation } from '/ingest/gpu_penner_sss.mjs';
import { createExposure } from '/exposure.mjs';
import { PORTRAIT, SENSITIVITY } from '/camera.mjs';
import { corneas as bindEyes, opticsInfo } from '/cornea.mjs';
import { bothSides, fineHair, strands } from '/fine_hair.mjs';
import { poseEnvelope } from '/envelope.mjs';
import { createStudio, foremost, illuminate, journey, reaches, rig, splitInspection, stage, stageDepth, surround } from '/scene.mjs';

const options = new URLSearchParams(location.search);
const status = document.querySelector('#status');
const canvas = document.querySelector('canvas');
const errors = [];
const q = (name, fallback) => options.has(name) ? Number(options.get(name)) : fallback;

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

/** What the last frame drew, from the renderer's own allocations. The preset only says what was asked for. */
function executed(renderer,scene,preset,staging,taken,gpuMs) {
  // A frame drawn wholly by the plain Three.js path has no enhanced record at all.
  const d=renderer._dispatcher?.entry(scene)?.lastDiagnostics
    ??{drawCalls:0,deformedMeshCount:0,shadowBytes:0,environmentBytes:0};
  let skinned=0, sun=!!taken, sky=false, scatters=false;
  scene.traverseVisible(node=>{
    skinned+=node.isSkinnedMesh?1:0;
    sun||=node.isDirectionalLight===true;
    sky||=node.isHemisphereLight===true&&node.intensity>0;
    scatters||=node.isMesh===true&&evaluateSssActivation(node.material,preset).active;
  });
  const asked=preset!=='parity';
  // Skin scattering and motion vectors exist only on the pipeline that owns the deformed vertices.
  const enhanced=skinned?d.deformedMeshCount===skinned:null;
  const timed=gpuMs!==0;
  const features={
    shadows:{requested:asked&&sun&&(!!taken||staging!=='none'),ran:timed&&d.shadowBytes>0},
    // The live studio is lit from all around by its own sky, other presets by a map of the renderer.
    environment:preset==='studio'&&!taken?{requested:true,ran:timed&&sky}:
      {requested:asked&&(renderer.info.f3d.visualPreset?.autoIbl??'none')!=='none',ran:timed&&d.environmentBytes>0},
    scattering:{requested:asked&&scatters,
      ran:timed&&scatters&&enhanced!==false&&!!renderer.info.f3d.visualPreset?.skinScattering
        &&(!taken||taken.spread.length>0)}
  };
  // What can be seen through is drawn in a pass of its own, after the rest and with the shadow maps of the rest. This record
  // is that of the last pass alone, and so is its number of draws. The maps know the casters of the whole picture.
  const maps=d.shadowStats?.csm3;
  const shadow=d.shadowStats?{...d.shadowStats,casters:d.shadowStats.casters||(maps?maps.dynamicCasterCount+maps.staticCasterCount:0)}:null;
  return {draws:d.drawCalls,skinnedMeshes:skinned,deformedMeshes:d.deformedMeshCount,enhanced,
    shadowBytes:d.shadowBytes,shadow,environmentBytes:d.environmentBytes,
    exposure:renderer.toneMappingExposure,gpuMs,features,
    missing:Object.keys(features).filter(k=>features[k].requested&&!features[k].ran)};
}

/** Light falls on everything, and everything that nobody can see through throws a shadow. */
function shade(root) {
  root.traverse(node=>{
    if(!node.isMesh)return;
    node.receiveShadow=true;
    node.castShadow=![node.material].flat().every(m=>m.transparent);
  });
}

async function fittedPortrait() {
  if (!window.opener || window.opener.closed) throw Error('Open the portrait from Body studio and keep the editor tab open.');
  status.textContent='Preparing the fitted portrait…';
  const {port1,port2}=new MessageChannel();
  let timer;
  try {
    const snapshot=await new Promise((resolve,reject)=>{
      port1.onmessage=event=>resolve(event.data);
      port1.onmessageerror=()=>reject(Error('Could not read the fitted portrait.'));
      // The editor can be closed or navigated away between the two tabs loading.
      timer=setTimeout(()=>reject(Error('Body studio did not respond. Open a new portrait from the editor.')),120000);
      window.opener.postMessage('read-portrait',location.origin,[port2]);
    });
    if (snapshot.error) throw Error(snapshot.error);
    status.textContent='Preparing the portrait lights…';
    return snapshot;
  } finally { clearTimeout(timer); port1.close(); }
}

async function boot() {
  const viewing=options.has('live'),photo=q('photo',0);
  const interactive=viewing&&!photo;
  const portrait=location.pathname==='/portrait' ? await fittedPortrait() : null;
  const {renderer,device,preset}=await createStudio(canvas,options,message=>errors.push(message));
  const liveSampling=!photo&&preset!=='parity'&&(viewing||options.has('live-sampling'));
  function fitCanvas(){
    // Sample thin ribbons and the wet lid margins before the first turn. An
    // unbounded device pixel ratio would exhaust the attachments on a 5K screen.
    const density=liveSampling?
      Math.max(1,Math.min(2,Math.sqrt(3600000/(innerWidth*innerHeight)))):1;
    renderer.setSize(Math.round(innerWidth*density),Math.round(innerHeight*density),false);
  }
  fitCanvas();
  const scene = new T.Scene();
  scene.background = new T.Color(0x303b42);
  const camera = new T.PerspectiveCamera(26,innerWidth/innerHeight,.008,30);
  const response=portrait ? new Response(portrait.file) : await fetch('/person'+(q('i',0)||''));
  if (!response.ok) throw Error('Model read failed');
  const model=response.headers.get('content-type').includes('text/plain')
    ? readConstruction(await response.text())
    : await new GLTFLoader().parseAsync(await response.arrayBuffer(),'');
  if(portrait){
    const extras=model.asset.extras;
    const {motion,appearance}=portrait;
    if(!extras?.portrait || extras.id!==portrait.id || extras.model!==portrait.model ||
       extras.shapeBasis!==portrait.basis_sha256)
      throw Error('The portrait belongs to another fit.');
    if(!appearance || extras.appearance?.hair!==appearance.hair || extras.appearance?.tone!==appearance.tone ||
       (appearance.hair!=='auto' && extras.hair!==appearance.hair))
      throw Error('The portrait has a different appearance.');
    const duration=PORTRAIT.seconds[motion];
    const take=extras.playback;
    if(!Object.hasOwn(PORTRAIT.seconds,motion) || model.animations.length!==Number(duration>0) ||
       (duration ? model.animations[0].duration!==duration || take?.duration_s!==duration ||
        take.fit_id!==portrait.id || take.fps!==PORTRAIT.fps || take.source?.kind!=='named' ||
        take.source.name!==motion : take))
      throw Error('The portrait does not match the chosen action.');
  }
  foremost(model.scene);
  scene.add(model.scene);
  const skinMaterials=new Set(),skins=new Set();
  const corneaKey=options.has('cornea-key');
  let corneas=0;
  // Keep the same fit, joint tracks, lens and bounds as the coloured take.
  // Strand ribbons look like solid sheets under an opaque material.
  const clay=options.has('clay')?new T.MeshStandardMaterial({
    name:'Clay',color:0xa6a6a6,roughness:.78,vertexColors:true
  }):null;
  let hidden=0;
  model.scene.traverse(node=>{
    // Bounds are measured once in the bind pose. A body that walks away from them would vanish.
    if (node.isSkinnedMesh) node.frustumCulled=false;
    const material=node.material;
    // Round the fitted shares to floats before Three normalizes the influence
    // of each joint. Skinning and camera bounds then use the same numbers as
    // the float portrait. The hair has always used its own packed weights.
    if(node.isSkinnedMesh && model.asset?.generator==='FrankenPeople' &&
       model.asset.extras?.portrait && material?.name!=='Hair'){
      const w=node.geometry.attributes.skinWeight;
      if(w.normalized && w.array instanceof Uint16Array){
        const values=Float32Array.from(w.array,x=>x/65535);
        node.geometry.setAttribute('skinWeight',new T.BufferAttribute(values,w.itemSize));
        node.normalizeSkinWeights();
      }
    }
    if(corneaKey && material?.name==='Corneal film and sclera'){
      // Only the diffuse term is black. The authored surface, normals,
      // IOR, roughness, clearcoat and all occluders stay in the scene.
      material.color.setRGB(0,0,0);
      corneas++;
    }
    if(clay&&node.isMesh){
      if(material.name==='Hair'){node.visible=false;hidden++;}
      else {
        // Every draw has its own colour attribute, even when all draws
        // share one material. White also keeps the renderer's grain off.
        const white=new Float32Array(3*node.geometry.attributes.position.count).fill(1);
        node.geometry.setAttribute('color',new T.BufferAttribute(white,3));
        node.material=clay;
      }
      return;
    }
    // Photographs light hair by a model of their own.
    if(material?.name==='Hair'&&node.isMesh&&!photo)bothSides(node);
    const props=material?.userData;
    if (!props?.fpThicknessM || !material.isMeshPhysicalMaterial) return;
    material.thickness=props.fpThicknessM;
    material.attenuationDistance=props.fpAttenuationM;
    material.attenuationColor.fromArray(props.fpAttenuationColor);
    // Skin casts its near side, so the shadow map knows where light enters the body.
    // From its far side the live view draws a mesh of dots into the shadow of the head.
    material.shadowSide=T.FrontSide;
    skinMaterials.add(material.name);
    skins.add(material);
  });
  // A photograph sums many pictures and shows thin hair as it is. A single picture needs it a pixel wide.
  // The temporal presets start from one sample per pixel, even with renderer.antialias enabled.
  const samples=preset==='parity'||options.has('forward')?4:1;
  const brows=photo||clay||options.has('true-hair')?null:fineHair(model.scene,samples);
  let thinHair=null;
  const flat=options.has('flat-iris');
  const bounce=photo?q('bounce',0):0;
  const throughEyes=flat||clay||corneaKey?null:bindEyes(model,T,bounce>0);
  const surfaceDraws=splitInspection(model);
  const mixer=new T.AnimationMixer(model.scene);
  const clip=model.animations[0];
  const action=clip&&mixer.clipAction(clip).setLoop(T.LoopOnce,1).play();
  if(action)action.clampWhenFinished=true;
  function seek(time) {
    if(!action)return;
    // A clip that has reached its end stays paused, even when the time goes back.
    action.paused=false;
    mixer.setTime(time);
  }
  const box=new T.Box3().setFromObject(model.scene,true);
  const height=box.max.y-box.min.y;
  // Paired capture for the hair study. Set the bounds with every strand in place.
  let hiddenScalpStrands;
  if(options.has('hide-scalp-hair')){
    const scalp=[];
    model.scene.traverse(node=>{
      if(node.isSkinnedMesh&&node.visible&&node.material?.name==='Hair'&&node.geometry.index?.count)scalp.push(node);
    });
    const [mesh]=scalp,g=mesh?.geometry;
    if(viewing||!brows||height>=.6||scalp.length!==1||g.userData.part!=='hair'||
       g.userData.groom!=='frankenpeople.groom/2'||g.morphAttributes.position?.length)
      throw Error('Expected one fitted head with a separate scalp for --hide-scalp-hair');
    hiddenScalpStrands=strands(g.index,g.attributes.position.count).length;
    if(!hiddenScalpStrands)throw Error('No scalp strands to hide');
    mesh.visible=false;
  }
  const setup=options.get('light')||(interactive&&height<.6?'portrait':'daylight');
  if(setup==='portrait')scene.background.set(0x16181b);
  if(setup==='headshot')scene.background.set(0x0b0c0e);
  const focus=box.getCenter(new T.Vector3());
  const level=height<.6?focus.y+.04:box.max.y-.15;
  if(photo&&viewing)status.textContent='Exposing photograph…';
  const exposing=photo?await createExposure(renderer,canvas):null;
  exposing?.resize(innerWidth,innerHeight);
  let lights=photo?null:illuminate(scene,setup,level,preset==='studio');
  const views={
    body:[0,.50,0,1.13], face:[0,.934,.013,.194], eye:[.0177,.935,.05,.053],
    hand:[.239,.46,.018,.174], foot:[.056,.049,.032,.182],
    fingertip:[.24,.43,.02,.052], thumb:[.24,.45,.04,.044], toes:[.056,.01,.1,.082],
    shoulder:[0,0,0,.202], elbow:[0,0,0,.148],
    knee:[.054,.292,.008,.154], torso:[0,.702,0,.495], neck:[0,.839,0,.34]
  };
  // Loaders may strip the dot when sanitising animation track names.
  const joint=(name,side='L')=>model.scene.getObjectByName(name+'.'+side)
    ||model.scene.getObjectByName(name+side);
  const eye=joint('eye'),other=joint('eye','R');
  const fittedHead=height<.6&&eye&&other&&model.asset?.generator==='FrankenPeople';
  const vertex=node=>node.getWorldPosition(new T.Vector3());
  const reference=()=>eye&&other?vertex(eye).lerp(vertex(other),.5):new T.Vector3(0,1.6883,.0675);
  const mm=eye&&other?vertex(eye).distanceTo(vertex(other))/PORTRAIT.spacing:.001;
  // A standing wrist is substantially closer to the hip than a bind-pose
  // wrist. Follow the posed limb through the shot, including root travel.
  const targets={foot:joint('foot'),toes:joint('toe2-3')};
  // An explicit side always needs its own transform. Keep the fixed
  // fallback for unsuffixed hand and knee views of models without a rig.
  const anchors={hand:'finger3-1',thumb:'finger1-3',fingertip:'finger3-3',
    elbow:'lowerarm01',shoulder:'upperarm01',knee:'lowerleg01'};
  const tracking={};
  for(const [view,name] of Object.entries(anchors)){
    for(const side of ['L','R']){
      const key=view+'.'+side;
      views[key]=views[view];
      targets[key]=joint(name,side);
      tracking[key]=name+'.'+side;
    }
    targets[view]=targets[view+'.L'];
    tracking[view]=tracking[view+'.L'];
  }
  function limb(view) {
    const p=vertex(targets[view]);
    if(view==='foot'&&joint('toe2-1'))p.lerp(vertex(joint('toe2-1')),.56);
    return p;
  }
  const studies={
    portrait:PORTRAIT.frame, iris:[32,0,10,43], orbit:[0,0,12,133],
    ear:[74,-13,-87,94], mouth:[0,-67,29,74], nose:[0,-32,28,72], chin:[0,-87,5,120],
    brow:[30,12,10,54], close:[0,-24,6,184], bust:[0,-8,-20,320],
    planes:[0,-8,12,210], profile:[0,-8,-57,273], head:[0,-23,-51,328]
  };
  // The historical iris shot is centred in the authored head chart.
  // A named side follows its own eye pivot, including a turn of the
  // head. Keep the focus in front of the joint as the globe rotates.
  for(const side of ['L','R']){
    const key='iris.'+side;
    targets[key]=side==='L'?eye:other;
    tracking[key]='eye.'+side;
    studies[key]=[0,0,studies.iris[2],studies.iris[3]];
  }
  function studyFocus(view,x,y,z){
    const offset=new T.Vector3(x,y,z);
    const pivot=targets[view];
    if(!pivot)return reference().addScaledVector(offset,mm);
    const c=vertex(pivot);
    offset.applyQuaternion(pivot.parent.getWorldQuaternion(new T.Quaternion()));
    return c.addScaledVector(offset,mm);
  }
  // A walk leaves the origin, so whole-body views travel with it.
  const path=journey(clip);
  const turn=q('turn',0),rate=q('turn-rate',0);
  const whole=height>=.6&&options.get('stage')!=='off';
  let backdrop,bounds,still;
  if(photo){
    shade(model.scene);
    if(whole)backdrop=stage(scene,focus,box.min.y,height,path,0);
    exposing.bare(scene);
    bounds=box.getBoundingSphere(new T.Sphere());
    still={...rig(setup,whole?1.5*height:1,turn),count:photo,bounce,
      iso:options.has('camera')?q('camera',0)||SENSITIVITY[setup]:undefined,reach:whole?3*height+path.length():undefined};
    if(corneaKey){
      if(corneas!==2 || clay || still.bounce)throw Error('The key diagnostic needs both corneas and no bounce');
      still.lamps=still.lamps.slice(0,1);
      still.sky={...still.sky,lux:0};
    }
    // The glow from below stands in for light off a floor. This floor reflects by itself.
    if(backdrop && still.bounce)still.sky={...still.sky,below:0};
    lights=still.lamps;
  }else if(whole){
    // The renderer picks its own casters when a scene marks none, and would pick the backdrop too.
    const sun=scene.getObjectByProperty('isDirectionalLight',true);
    if(sun && options.get('staging')!=='none'){
      shade(model.scene);
      sun.castShadow=renderer.shadowMap.enabled=true;
    }
    backdrop=stage(scene,focus,box.min.y,height,path,preset==='studio'?0:undefined);
  }
  if(!photo&&preset==='studio')surround(scene,setup,whole);
  const travel=time=>path.clone().multiplyScalar(clip?Math.min(1,Math.max(0,time/clip.duration)):0);
  // Clips move arms and hips out of the bounds of the first pose. A head study has the joints of a whole
  // person, so ask where the drawn surface goes. Shadows for the feet would be too coarse for hair.
  if(photo&&clip){
    const parts=reaches(model.scene),p=new T.Vector3();
    for(let i=0;i<=16;i++){
      const time=i/16*clip.duration;
      seek(time);
      model.scene.updateMatrixWorld(true);
      for(const {bone,box} of parts)for(let k=0;k<8;k++){
        p.set(...['x','y','z'].map((axis,j)=>box[k>>j&1?'max':'min'][axis]));
        bounds.radius=Math.max(bounds.radius,p.applyMatrix4(bone.matrixWorld).sub(travel(time)).distanceTo(bounds.center));
      }
    }
  }
  // Measure the clip bounds on the original rig before separating the overlay.
  const envelope=preset==='parity'?null:poseEnvelope(T,model);
  /** Where the camera stands for one view of the person as they are posed now. */
  function framing({view='body',azimuth=0,elevation=0,scale=1,fov,roll=0,bodyFocusZM=focus.z,bodyMidline=false},time) {
    // The other views count from the soles, which a head study does not have.
    if(height<.6)view={face:'portrait',eye:'iris'}[view]??view;
    const study=Object.hasOwn(studies,view);
    if (!study&&!Object.hasOwn(views,view)) throw Error('No such view '+view);
    if (!study&&height<.6&&view!=='body') throw Error(`A head study has no ${view} to show`);
    if((view.includes('.')||view==='shoulder'||view==='elbow')&&!targets[view])
      throw Error('Missing joint for '+view);
    const [x,y,z,size]=study?studies[view]:views[view];
    const c=study?studyFocus(view,x,y,z):
      targets[view]?limb(view):
      // Forward arms change the depth of the box. Paired captures can
      // keep the standing depth without moving the mesh or the lights.
      (view==='body'?new T.Vector3(bodyMidline?0:focus.x,focus.y,bodyFocusZM):
        new T.Vector3(x*height,box.min.y+y*height,z*height)).add(travel(time));
    // A portrait is taken from 1.5 m. From half a metre every nose looks large and every ear small.
    fov??=view==='face'||view==='portrait'?Math.min(26,Math.atan(size*(study?mm:height)*scale/(2*PORTRAIT.distance))*360/Math.PI):26;
    return {c,d:size*(study?mm:height)*.5/Math.tan(fov*Math.PI/360)*scale,azimuth,elevation,fov,roll};
  }
  /** Pose the person and the camera. Between two keys the camera eases from one view to the next. */
  function place(keys,time,headFrame) {
    seek(time);
    envelope?.update(clip?time:0);
    const later=keys.findIndex(k=>k.time>time);
    const from=keys.at(later<0?-1:Math.max(0,later-1)),to=later>0?keys[later]:null;
    const at=framing(from,time),s=to?T.MathUtils.smoothstep(time,from.time,to.time):0;
    if(to){
      const end=framing(to,time),near=end.d/at.d,d=at.d*near**s;
      // The aim moves in step with the distance. What both views show then stays in the picture between them.
      at.c.lerp(end.c,Math.abs(near-1)<.001?s:(d-at.d)/(end.d-at.d));
      at.d=d;
      for(const k of ['azimuth','elevation','fov','roll'])at[k]+=(end[k]-at[k])*s;
    }
    const {c,d}=at;
    if(portrait){
      // Keep both ears (and both eyes in the eye study) on a phone.
      // Widen the field of view without moving the lens off the gaze target.
      const aspect=from.view==='orbit'?1:.75;
      if(camera.aspect<aspect)at.fov=360/Math.PI*Math.atan(Math.tan(at.fov*Math.PI/360)*aspect/camera.aspect);
    }
    camera.fov=at.fov;
    // The shadow maps are fitted to this range. A deep one would leave coarse shadows on a face.
    camera.near=headFrame?.nearM??Math.max(.008,d-1.2*height);
    camera.far=headFrame?.farM??(d+1.2*height+path.length());
    const u=at.azimuth*Math.PI/180,v=at.elevation*Math.PI/180;
    camera.position.copy(c).add(new T.Vector3(d*Math.sin(u)*Math.cos(v),d*Math.sin(v),d*Math.cos(u)*Math.cos(v)));
    camera.lookAt(c);
    camera.rotateZ(at.roll*Math.PI/180);
    camera.updateProjectionMatrix();
    if(backdrop){
      // FrankenThreeD treats the last 0.5% of this range as sky. Keep
      // the full visible wall, including bends between the corners, in
      // front of that band. Retain the margin for jitter and lens blur.
      camera.updateMatrixWorld();
      const depth=stageDepth(backdrop,camera);
      if(depth>camera.near)camera.far=1.02*depth;
      camera.updateProjectionMatrix();
    }
    return Object.assign(at,{from,to,s});
  }
  /** How far the skin in the middle of a view lies in front of the point the camera looks at. */
  const fronts=new Map();
  function front(key) {
    const id=JSON.stringify(key);
    if(!fronts.has(id)){
      const {d}=place([key],key.time),ray=new T.Raycaster(),solid=[];
      camera.updateMatrixWorld();
      model.scene.updateMatrixWorld(true);
      model.scene.traverse(node=>{
        if(node.isMesh && node.material.name!=='Hair' &&
            !(envelope && !node.visible && node.userData.fittedEnvelope))solid.push(node);
      });
      ray.setFromCamera(new T.Vector2(),camera);
      const hit=ray.intersectObjects(solid,false)[0];
      fronts.set(id,hit?d-hit.distance:0);
    }
    return fronts.get(id);
  }
  /** Pose person and camera, and return the distance at which the skin is sharp. */
  function focusing(keys,time) {
    const {d,from,to,s}=place(keys,time);
    return d-T.MathUtils.lerp(front(from),to?front(to):0,s);
  }
  /** One view, or one frame of a film along `keys`, whose shutter stays open for `open` seconds. */
  async function shot({time=0,settle=3,open=0,keys,headFrame,...one}={}) {
    if(headFrame){
      const head=keys?keys.length&&keys.every(key=>key.view==='head')&&headFrame.time===time:
        one.view==='head'&&time===0&&headFrame.time===undefined;
      if(viewing||!photo||open!==0||!head||!fittedHead)
        throw Error('Expected a fitted FrankenPeople head for --match-head');
    }
    keys??=[{...one,time}];
    if(photo)keys.forEach(front);
    // A haircut can move both clipping planes and the light volume. Keep the
    // measured height and camera of this model even when reusing the first rig.
    const {c,fov,roll,from:{view='body'}}=place(keys,time,headFrame);
    // A long exposure may move the camera. Record its pose at the frame time.
    const position=camera.position.toArray();
    // Keep the illuminated surface at the subject even when the lens
    // is focused elsewhere. A matched take can have different geometry.
    const subject=headFrame?.subjectM??headFrame?.sharpM??(photo?focusing(keys,time):undefined);
    const focusM=headFrame?.subjectM!==undefined?headFrame.sharpM:q('focus-m',undefined);
    const sharp=focusM??subject;
    // The command specifies a diameter in mm. The renderer samples a disc in metres.
    const lens=headFrame?.lensRadiusM??q('aperture-mm',7)*.0005,reachM=headFrame?.reachM??bounds?.radius;
    if(photo&&![lens,sharp].every(x=>x>0&&Number.isFinite(x)&&Number.isFinite(1/x)))
      throw Error('Expected a positive lens radius and focus distance');
    const aim=headFrame?new T.Vector3(...headFrame.aim):photo?bounds.center.clone().add(travel(time)):undefined;
    throughEyes?.(camera);
    // Record the centre of the shutter. Direct lighting follows the
    // same shutter samples as the lens, pose and camera. The sky stays put.
    const mid=turn+rate*(time+.5*open),sweep=rate*open;
    if(photo&&rate){
      if(![mid,sweep].every(Number.isFinite))throw Error('Lamp travel exceeds numeric range');
      lights=rig(setup,whole?1.5*height:1,mid%360).lamps.slice(0,still.lamps.length);
    }
    const taken=photo?await exposing.photograph({...still,lamps:lights,sweep:sweep*(Math.PI/180),scene,camera,skins:[...skins],lens,distance:subject,focusM,
      stage:whole&&keys.every(k=>(k.view??'body')==='body'),
      pose:open?s=>{const focus=focusing(keys,time+s*open);throughEyes?.(camera);return focus;}:undefined,
      // Each picture of a film has noise of its own, and always the same.
      aim,radius:reachM*1.05,seed:Math.round(time*1e5)}):undefined;
    thinHair=brows?.(camera,canvas.height)??null;
    for(let i=0;i<(photo?0:settle);i++){
      await renderer.renderAsync(scene,camera);
      await renderer.waitForGPU();
      await new Promise(requestAnimationFrame);
    }
    // Undefined when the adapter cannot time its passes.
    const gpuMs=photo?undefined:await renderer.resolveTimestampsAsync('render');
    if (errors.length) throw Error(errors.join('\n'));
    const info=renderer.info.f3d;
    return {taken,view,time,preset,envelope:envelope?.layers,revision:T.REVISION,height,setup,lights,surfaceDraws,scatteringHints:[...skinMaterials],
      // The summed photograph has its own exposure and sky. The live renderer's
      // preset alone cannot reproduce it.
      photograph:photo?{count:still.count,bounce:still.bounce,sky:still.sky,exposure:still.exposure,
        lensRadiusM:lens,reachM,aim:aim.toArray(),stage:whole,
        ...(rate?{turnDeg:mid,turnRateDegS:rate,sweepDeg:sweep}:{}),
        camera:taken.camera,diagnostic:corneaKey?'cornea-key':undefined}:undefined,
      // Which version of brows and lashes a live picture shows, and the width of a pixel at the eyes in metres.
      fineHair:thinHair,hiddenScalpStrands,
      cornea:throughEyes?opticsInfo:flat?{model:'flat-iris'}:undefined,
      headClipping:photo&&view==='head'&&fittedHead?
        {nearM:camera.near,farM:camera.far}:undefined,
      // The browser can shrink the canvas to the viewport when saving the picture.
      sampling:{mode:liveSampling?'live':'output',width:canvas.width,height:canvas.height,settle:photo?0:settle},
      clay:clay?{color:clay.color.getHexString(),roughness:clay.roughness,hidden}:null,
      optical:{mm,focus:c.toArray(),sharp,position,fov,roll,
        subjectM:focusM===undefined?undefined:subject,
        // Column-major, in exported Y-up space. A still exposure can
        // jitter the camera, so only report the direct camera here.
        tracking:!photo&&tracking[view]&&targets[view]&&keys.every(k=>k.view===view)?
          {joint:tracking[view],sampleTime:action?.time,view:camera.matrixWorldInverse.toArray(),
            projection:camera.projectionMatrix.toArray(),near:camera.near,far:camera.far}:undefined},
      requested:info.visualPreset, executed:executed(renderer,scene,preset,options.get('staging')??'full',taken,gpuMs),
      rust:info.rustCore, frame:renderer.info.render.frame,
      adapter:device.adapterInfo?.architecture,errors};
  }
  function controls(names) {
    const bar=document.querySelector('#bar');
    const button=(text,press,on)=>{
      const b=document.createElement('button');
      b.textContent=text;
      if(on!==undefined)b.setAttribute('aria-pressed',String(on));
      b.onclick=()=>press(b);
      bar.append(b);
      return b;
    };
    bar.hidden=false;
    const reopen=next=>{
      if(portrait&&(!window.opener||window.opener.closed)){
        // Leave the current tab and its download intact.
        status.hidden=false;
        status.textContent='Body studio is closed. Save this view here or open a new portrait from the editor.';
        return false;
      }
      location.replace('?'+next);
      return true;
    };
    // The photographic renderer uses a linear floating-point canvas and its
    // own shadow passes. Reopen the same source with its last displayed pose.
    const paused=({view,azimuth,elevation,scale,time})=>{
      const next=new URLSearchParams(options);
      for(const [key,value] of Object.entries({view,a:azimuth,e:elevation,s:scale,t:time,paused:1}))next.set(key,value);
      return next;
    };
    if(photo){
      button('Back to live',()=>{
        const next=paused(opening);
        for(const key of ['photo','bounce','turn','turn-rate','liveStaging'])next.delete(key);
        next.set('staging',options.get('liveStaging')||'full');
        reopen(next);
      });
      button('Save PNG',async()=>{
        try {
          const a=document.createElement('a');
          a.download=names[q('i',0)]+'-'+opening.view+'.png';
          a.href=URL.createObjectURL(await exposing.png(still.exposure));
          a.click();
          setTimeout(()=>URL.revokeObjectURL(a.href),30000);
        }catch(error){status.hidden=false;status.textContent=String(error);}
      }).className='primary';
      return;
    }
    const seen={...opening};
    if(seen.view==='hand.L')seen.view='hand';
    if(seen.view==='shoulder'||seen.view==='elbow'||(seen.view==='knee'&&targets.knee))seen.view+='.L';
    let time=opening.time,then=performance.now(),frames=0,shown=opening;
    let playing=!!clip?.duration&&!options.has('paused')&&!matchMedia('(prefers-reduced-motion: reduce)').matches;
    window.study.live=()=>({...seen,time,playing,frames,shown,
      pixels:[canvas.width,canvas.height],idle:renderer.info.f3d.idle,gi:renderer.info.f3d.visualPreset?.gi});
    if(portrait){
      bar.className=clip?'portrait moving':'portrait';
      const save=button('Save GLB',()=>{
        const a=document.createElement('a');
        a.href=URL.createObjectURL(portrait.file);
        const suffix=clip?'-'+portrait.motion:'';
        a.download='people-'+portrait.id.slice(4,14)+'-portrait'+suffix+'.glb';
        a.click();
        setTimeout(()=>URL.revokeObjectURL(a.href),30000);
      });
      save.className='save';
      save.title=clip?'Save the whole moving portrait':'Standing portrait, gaze fixed on the original front lens';
    } else names.forEach((name,i)=>button(name,()=>{
      const next=new URLSearchParams(options);
      next.set('i',i);
      next.set('a',seen.azimuth);
      next.set('e',seen.elevation);
      for(const key of ['view','s','t'])next.delete(key);
      location.search=next;
    },i===q('i',0)));
    let slider,clock;
    if(clip?.duration){
      const toggle=button(playing?'Pause':'Play',b=>{playing=!playing;b.textContent=playing?'Pause':'Play';});
      slider=document.createElement('input');
      Object.assign(slider,{type:'range',min:0,max:clip.duration,step:'any',value:time});
      slider.setAttribute('aria-label','Time in seconds');
      const pause=()=>{playing=false;toggle.textContent='Play';};
      // Taking hold of the moving handle changes no value, so it sends no input.
      slider.onpointerdown=pause;
      slider.oninput=()=>{
        // A range input can round the last glTF key when it writes a decimal. Compare at the key's precision.
        const seconds=slider.valueAsNumber;
        time=Math.fround(seconds)===clip.duration?clip.duration:seconds;
        pause();
      };
      clock=document.createElement('output');
      bar.append(slider,clock);
    }
    const menu=(label,choices,current,select)=>{
      const list=document.createElement('select');
      list.setAttribute('aria-label',label);
      for(const [key,text] of Object.entries(choices))list.add(new Option(text,key));
      list.value=current;
      list.onchange=()=>select(list.value);
      bar.append(list);
      return list;
    };
    const angles=height>=.6?{body:'Body',face:'Face',foot:'Foot'}:
      eye&&other?{head:'Head',body:'Bust',orbit:'Eyes',iris:'Iris',mouth:'Mouth',ear:'Ear'}:null;
    if(height>=.6){
      for(const name of Object.keys(anchors))for(const side of ['L','R']){
        const key=name+'.'+side;
        if(targets[key])angles[key==='hand.L'?'hand':key]=(side==='L'?'Left ':'Right ')+name;
      }
    }
    if(angles&&eye&&other){
      angles['iris.L']='Left iris';
      angles['iris.R']='Right iris';
    }
    const front=()=>Object.assign(seen,{view:'face',scale:1.25,azimuth:0,elevation:0});
    if(portrait){
      angles.face='Face';
      button('Front',()=>{
        front();
        cameras.value=seen.view;
      }).title=clip?'Return to the front camera':'Return to the lens the eyes are looking at';
    }
    const cameras=angles&&menu('Camera',angles,seen.view,view=>{
      if(portrait&&view==='face')front();
      else Object.assign(seen,{view,scale:1});
    });
    const setups={portrait:'Portrait',headshot:'Headshot',daylight:'Daylight',softbox:'Softbox',window:'Window',overcast:'Overcast',rim:'Rim'};
    const lights=menu('Light',setups,setup,light=>{
      const next=paused({...seen,time});
      next.set('light',light);
      if(playing)next.delete('paused');
      if(!reopen(next))lights.value=setup;
    });
    if(preset==='studio')button('Photograph',()=>{
      const next=paused(shown);
      next.set('light',setup);
      next.set('liveStaging',options.get('staging')||'full');
      next.set('staging','none');
      next.set('photo',96);
      next.set('bounce',48);
      reopen(next);
    }).className='primary';
    canvas.tabIndex=0;
    canvas.setAttribute('aria-label','Drag or use arrows to turn. Scroll or use plus and minus to zoom.');
    const tilt=degrees=>seen.elevation=T.MathUtils.clamp(seen.elevation+degrees,-10,80);
    const zoom=factor=>seen.scale=T.MathUtils.clamp(seen.scale*factor,.15,2);
    canvas.onkeydown=e=>{
      const turn={ArrowLeft:5,ArrowRight:-5};
      if(Object.hasOwn(turn,e.key))seen.azimuth+=turn[e.key];
      else if(e.key==='ArrowDown'||e.key==='ArrowUp')tilt(e.key==='ArrowUp'?5:-5);
      else if(['+','=','-'].includes(e.key))zoom(e.key==='-'?1.1:1/1.1);
      else return;
      e.preventDefault();
    };
    canvas.onpointerdown=e=>canvas.setPointerCapture(e.pointerId);
    canvas.onpointermove=e=>{
      if(!canvas.hasPointerCapture(e.pointerId))return;
      seen.azimuth-=e.movementX*.4;
      tilt(e.movementY*.3);
    };
    canvas.onwheel=e=>{
      e.preventDefault();
      zoom(Math.exp(e.deltaY*.0015));
    };
    canvas.style.touchAction='none';
    const resize=()=>{
      fitCanvas();
      camera.aspect=innerWidth/innerHeight;
    };
    addEventListener('resize',resize);
    if(camera.aspect!==innerWidth/innerHeight)resize();
    async function draw(now) {
      if(playing)time=(time+Math.min(.1,(now-then)/1000))%clip.duration;
      then=now;
      const rendered={...seen,time};
      place([rendered],time);
      throughEyes?.(camera);
      thinHair=brows?.(camera,canvas.height)??null;
      await renderer.renderAsync(scene,camera);
      if(errors.length)throw Error(errors.join('\n'));
      shown=rendered;
      if(slider){
        if(playing)slider.value=time;
        clock.value=shown.time.toFixed(2)+' s';
      }
      frames++;
      // The opening shot reads its timers. Playback also allocates a
      // query per draw. Resolve in batches before the pool fills, off
      // the animation path so the next frame need not wait for a readback.
      if(frames%120===0)renderer.resolveTimestampsAsync('render').catch(error=>errors.push(error.message));
      requestAnimationFrame(next);
    }
    const next=now=>draw(now).catch(error=>{
      window.studyError=String(error?.stack??error);
      status.hidden=false;
      status.textContent=window.studyError;
    });
    requestAnimationFrame(next);
  }
  const head=interactive&&height<.6&&eye&&other;
  const view=options.get('view')||(head?'head':'body');
  const opening={view,azimuth:q('a',interactive?(head?16:25):0),elevation:q('e',interactive?(head?1:4):0),
    scale:q('s',interactive&&view==='body'?1.09:1),time:q('t',0)};
  const first=await shot(opening);
  status.hidden=true;
  window.study={shot,first,duration:clip?.duration??0,read:exposing?.read};
  if(portrait){
    const {id,at,pose,face,motion,appearance}=portrait;
    window.study.portrait={id,at_m:at,pose,face,motion,appearance,hair:model.asset.extras.hair};
    document.title='FrankenPeople · '+({still:'Standing portrait',wait:'Wait and glance',face:'Expressions'})[motion];
  }
  if(viewing)controls(options.get('live').split('/'));
}

boot().catch(error=>{
  window.studyError=String(error?.stack??error);
  status.hidden=false;
  status.textContent=error?.message??window.studyError;
  console.error(window.studyError);
});
