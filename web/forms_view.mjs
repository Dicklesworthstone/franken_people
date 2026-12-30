import * as T from 'three/webgpu';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { mergeTargets, targetWeights } from './morphs.mjs';
import { createStudio, illuminate, journey, surround } from './scene.mjs';

const clamp = (value, low, high) => Math.min(high, Math.max(low, value));
const rad = Math.PI/180;

// Only the 2.5 s squat has a uniform grid at all four editor rates.
// Other movements can insert extra keys at phase boundaries.
function checkSquat(clip, fps, report, vertices) {
  const steps = 2.5*fps;
  if (![8,12,24,48].includes(fps) || !clip.tracks.length ||
      !clip.tracks.every(({times})=>times.length===steps+1 &&
        times.every((time,i)=>time===Math.fround(i/fps))))
    throw Error('Squat key times disagree with the selected rate.');
  // An unmeasured foot is explicitly null. Never infer zero travel.
  if (report==null) return;
  const phase = (s,count) => s?.samples===count &&
    [s.peak_displacement_m,s.peak_horizontal_m,s.peak_vertical_m].every(x=>Number.isFinite(x)&&x>=0) &&
    Number.isFinite(s.min_floor_m) && Number.isFinite(s.max_floor_m) && s.min_floor_m<=s.max_floor_m;
  if (report.kind!=='kinematic_before_f32_rounding' || report.travel_origin!=='first_key' ||
      report.bind_band_m!==.004 || ![report.L,report.R].every(s=>s===null ||
        (Number.isInteger(s?.vertices) && s.vertices>0 && s.vertices<=vertices &&
         phase(s.keys,steps+1) && phase(s.midpoints,steps))))
    throw Error('The sole measurements do not match the squat export.');
}

function release(row) {
  row.mixer?.stopAllAction();
  row.mixer?.uncacheRoot(row.root);
  row.root.removeFromParent();
  row.root.traverse(node => {
    node.geometry?.dispose();
    node.material?.dispose();
    node.skeleton?.dispose();
  });
}

// Both models rotate about their own vertical axes, with a shared metric frustum.
// Reuse the camera, lights and renderer between fits.
export async function createView(canvas, onError, onTime) {
  const options = new URLSearchParams(location.search);
  const {renderer, device, preset} = await createStudio(canvas, options, onError);
  const scene = new T.Scene();
  scene.background = new T.Color(preset==='studio' ? 0x0e1216 : 0x28383f);
  const setup = options.get('light') || 'window';
  // The shared studio exposure assumes the balanced lamps and sky.
  // This view has no floor or wall to light the underside of the model.
  const studio = preset==='studio';
  const lights = illuminate(scene, setup, 1.63, studio);
  if (studio) surround(scene,setup,false);
  const sky = scene.children.find(node=>node.isHemisphereLight);
  // Neutral plaster reflects half the incident light in linear RGB.
  // Tint only the loaded study mesh. Downloads reuse the original bytes.
  const plaster = studio ? 0xbcbcbc : null;
  const camera = new T.OrthographicCamera(-1, 1, 1, -1, 0.05, 14);
  const loader = new GLTFLoader();
  const guides = document.getElementById('guides');
  let loops = [];
  function projectGuides() {
    if (!loops.length) return;
    camera.updateMatrixWorld();
    guides.setAttribute('viewBox',[0,0,width,height].join(' '));
    const point = new T.Vector3();
    for (const {row, paths, path} of loops) {
      row.root.updateMatrixWorld();
      path.setAttribute('d',paths.map(points => 'M'+points.map(([x,y,z]) => {
        point.set(x,z,-y).applyMatrix4(row.root.matrixWorld).project(camera);
        return [(point.x+1)*width/2,(1-point.y)*height/2].join(',');
      }).join('L')+'Z').join(' '));
    }
  }
  const events = new AbortController();
  const listen = (node, type, fn) => node.addEventListener(type, fn, {signal:events.signal});
  const reduced = matchMedia('(prefers-reduced-motion: reduce)');
  const views = document.querySelectorAll('[data-angle]');
  let rows = [], width = 1, height = 1, span = 2.32, pitch = 0, yaw = 0, zoom = 1;
  let offsetX = 0, offsetY = 0, distance = 0, spacing = 0, sweep = 0;
  let last = 0, frame = 0, dirty = false, rendering = false, dead = false;
  let duration = 0, playing = false, position = 0, pending;
  let presentation;
  const wake = () => {
    if (!dead && !frame && !rendering && !document.hidden) frame = requestAnimationFrame(draw);
  };
  const invalidate = () => { dirty = true; wake(); };

  function resize() {
    const w = canvas.clientWidth, h = canvas.clientHeight;
    if (!w || !h || (Math.abs(width-w)<2 && Math.abs(height-h)<2)) return;
    width = w;
    height = h;
    renderer.setPixelRatio(Math.min(devicePixelRatio,1.5));
    renderer.setSize(width,height,false);
    invalidate();
  }

  function compose() {
    const aspect = width / height;
    const maxHeight = Math.max(1.9,...rows.map(row => row.height));
    // Keep the whole reach in frame even at an oblique view. The
    // hands occupy more room on one side of the body than the other.
    const c = Math.cos(yaw*rad), s = Math.sin(yaw*rad);
    let left = -distance/2, right = distance/2;
    for (const row of rows) for (const hand of row.reach) {
      const u = hand.x*c - hand.z*s;
      // Allow for the end of the finger past the joint and a border.
      const pad = .05*row.height;
      left = Math.min(left,u-pad);
      right = Math.max(right,u+pad);
    }
    spacing = rows.length === 2 ? right-left : 0;
    const extent = spacing + right-left;
    span = Math.max(2.32, maxHeight*(height<420 ? 1.35 : 1.2), extent/aspect)/zoom;
    const centre = offsetX + (left+right)/2;
    const half = span/2;
    camera.left = -half*aspect;
    camera.right = half*aspect;
    camera.top = half;
    camera.bottom = -half;
    const level = maxHeight/2 + offsetY + (rows.length===2 ? .009 : .03)*span;
    camera.position.set(centre,level+5*Math.sin(pitch*rad),5*Math.cos(pitch*rad));
    camera.lookAt(centre,level,0);
    camera.updateProjectionMatrix();
    for (const [index, row] of rows.entries()) {
      row.root.rotation.y = -yaw*rad;
      // Someone who walks stays on their own turntable while the floor moves under them.
      const gone = row.path.clone().multiplyScalar(duration ? position/duration : 0).applyEuler(row.root.rotation);
      row.root.position.set((index ? spacing/2 : -spacing/2)-gone.x,0,-gone.z);
    }
    projectGuides();
    for (const button of views) {
      const diff = Math.abs((yaw-Number(button.dataset.angle))%360);
      button.setAttribute('aria-pressed', String(Math.min(diff,360-diff)<0.5 && Math.abs(pitch)<0.5));
    }
  }

  function seek(t) {
    position = clamp(t,0,duration);
    for (const row of rows) {
      if (!row.mixer) continue;
      row.action.paused = false;
      row.mixer.setTime(position);
    }
    onTime({position,duration,playing});
    invalidate();
  }

  function pause() {
    playing = false;
    last = 0;
    onTime({position,duration,playing});
  }

  async function draw(now) {
    frame = 0;
    if (dead || document.hidden) return;
    rendering = true;
    const dt = last ? Math.min(.1,(now-last)/1000) : 0;
    last = now;
    try {
      if (pending) {
        if (rows.length) {
          rows.forEach(release);
          rows = [];
          // FrankenThreeD retires unused deformation buffers when the next
          // scene is prepared. Compile the empty scene without presenting it
          // so two successive comparisons never need four bodies at once.
          await renderer.compileAsync(scene,camera);
          if (dead) return;
        }
        rows = pending.rows;
        distance = pending.distance;
        duration = rows[0].clip?.duration ?? 0;
        rows.forEach(row => scene.add(row.root));
        pending = undefined;
        seek(position);
      }
      if (playing) {
        if (position+dt>=duration) pause();
        seek(position+dt);
      }
      if (Math.abs(sweep)>.02) {
        yaw += sweep*dt;
        sweep *= Math.exp(-9*dt);
        dirty = true;
      }
      if (dirty && rows.length) {
        dirty = false;
        compose();
        await renderer.renderAsync(scene,camera);
        await renderer.waitForGPU();
        if (presentation && !pending) {
          presentation.resolve(true);
          presentation = undefined;
        }
      }
    } catch (error) {
      playing = false;
      presentation?.reject(error);
      presentation = undefined;
      onError(error.message);
    } finally {
      rendering = false;
      if (playing || dirty && rows.length || pending || Math.abs(sweep)>.02) wake();
      else last = 0;
    }
  }

  async function show(results, action, fps, current) {
    const incoming = [];
    try {
      for (const result of results) {
        const {info, bytes} = result;
        const model = await loader.parseAsync(bytes.buffer,'');
        const root = model.scene;
        const clip = model.animations[0];
        root.traverse(node => {
          if (!node.isSkinnedMesh) return;
          mergeTargets(node,clip);
          if (plaster!==null) node.material.color.setHex(plaster);
        });
        const mixer = clip && new T.AnimationMixer(root);
        const playback = mixer?.clipAction(clip).setLoop(T.LoopOnce,1).play();
        if (playback) playback.clampWhenFinished = true;
        // A stride reaches outside the bounds that were measured in the bind pose.
        root.traverse(node => { if (node.isSkinnedMesh) node.frustumCulled = false; });
        const row = {root, clip, mixer, action:playback, path:journey(clip), height:info.fit.height_m,
          fingers:[], reach:[]};
        incoming.push(row);
        if (action==='pose/squat' || action==='clip/squat') {
          // Both hands extend at the bottom. Measure that pose once,
          // before the model is placed on its turntable. Reframing at
          // each tick would make the view zoom in and out with the squat.
          mixer?.setTime(clip.duration/2);
          root.updateMatrixWorld();
          root.traverse(n => {
            if (n.name?.startsWith('finger')) row.fingers.push(n);
          });
          if (!row.fingers.length) throw Error('Missing finger joints in squat.');
          row.reach = row.fingers.map(n => n.getWorldPosition(new T.Vector3()));
        }
        if (action.startsWith('clip/') !== Boolean(clip)) throw Error('Missing or unexpected movement.');
        // Reuse the actual exported GLB. Evaluating the pose solver again at
        // a half step could silently reapply a planted-foot constraint.
        const extras = model.asset.extras;
        if (extras?.id!==info.person.id || extras.model!==info.fit.model ||
            extras.shapeBasis!==info.fit.basis_sha256)
          throw Error('The displayed surface belongs to another fit.');
        if (action==='clip/squat') checkSquat(clip,fps,extras.soleMotion,info.fit.vertices);
        if (clip) result.sole_motion = extras.soleMotion;
      }
    } catch (error) {
      incoming.forEach(release);
      throw error;
    }
    if (!current() || dead) {
      incoming.forEach(release);
      return false;
    }
    const h = Math.max(...incoming.map(row => row.height));
    const wide = ['pose/a-pose','pose/reach','clip/reach','clip/wave','clip/violin','clip/walk'].includes(action);
    pending = {rows:incoming,distance:Math.max(1.04,h*(wide ? .84 : .56))};
    return new Promise((resolve,reject) => {
      presentation = {resolve,reject};
      invalidate();
    });
  }

  function orient(angle = 0) {
    zoom = 1;
    pitch = offsetX = offsetY = sweep = 0;
    yaw = Number(angle);
    invalidate();
  }

  for (const button of views) listen(button,'click',() => orient(button.dataset.angle));
  listen(document.querySelector('#home'),'click',() => orient());
  const zoomTo = value => { zoom = clamp(value,.6,7); invalidate(); };
  const pointers = new Map();
  let gesture, tap = 0;
  function snapshot() {
    const [a,b] = pointers.values();
    if (!a) return undefined;
    const x = b ? (a.clientX+b.clientX)/2 : a.clientX;
    const y = b ? (a.clientY+b.clientY)/2 : a.clientY;
    const gap = b ? Math.hypot(a.clientX-b.clientX,a.clientY-b.clientY) : 0;
    return {x,y,gap,yaw,pitch,zoom,offsetX,offsetY,span};
  }
  let velocity = 0;
  listen(canvas,'pointerdown', e => {
    if (e.button>1) return;
    canvas.setPointerCapture(e.pointerId);
    pointers.set(e.pointerId,e);
    sweep = velocity = 0;
    gesture = snapshot();
    if (pointers.size>1) tap = 0;
  });
  listen(canvas,'pointermove', e => {
    const before = pointers.get(e.pointerId);
    if (!before) return;
    pointers.set(e.pointerId,e);
    const point = snapshot();
    const dx = point.x-gesture.x, dy = point.y-gesture.y;
    if (pointers.size>1 || e.shiftKey || e.buttons===4) {
      if (gesture.gap>0) zoomTo(gesture.zoom*point.gap/gesture.gap);
      offsetX = gesture.offsetX-dx*gesture.span/height;
      offsetY = gesture.offsetY+dy*gesture.span/height;
      velocity = 0;
    } else {
      yaw = gesture.yaw-dx*.48;
      pitch = clamp(gesture.pitch+dy*.31,-65,65);
      velocity = clamp((before.clientX-e.clientX)*480/Math.max(8,e.timeStamp-before.timeStamp),-240,240);
    }
    invalidate();
  });
  function endPointer(e) {
    const before = pointers.get(e.pointerId);
    if (!before) return;
    const single = pointers.size===1 && e.type==='pointerup';
    pointers.delete(e.pointerId);
    if (single && Math.hypot(e.clientX-gesture.x,e.clientY-gesture.y)<5) {
      if (tap && e.timeStamp-tap<310) { orient(); tap=0; }
      else tap = e.timeStamp;
    } else if (single && e.timeStamp-before.timeStamp<60 && !reduced.matches) {
      sweep = velocity;
      invalidate();
    }
    gesture = snapshot();
    velocity = 0;
  }
  for (const type of ['pointerup','pointercancel','lostpointercapture']) listen(canvas,type,endPointer);
  canvas.addEventListener('wheel', e => {
    e.preventDefault();
    zoomTo(zoom*Math.exp(-.0014*e.deltaY));
  },{passive:false,signal:events.signal});
  listen(canvas,'keydown', e => {
    switch(e.key) {
      case 'Home': orient(); break;
      case 'ArrowRight': yaw+=10; break;
      case 'ArrowLeft': yaw-=10; break;
      case 'ArrowDown': pitch = Math.max(-65,pitch-5); break;
      case 'ArrowUp': pitch = Math.min(65,pitch+5); break;
      case '+': case '=': zoomTo(zoom*1.12); break;
      case '-': zoomTo(zoom/1.12); break;
      default:return;
    }
    e.preventDefault();
    sweep = 0;
    invalidate();
  });
  listen(document,'visibilitychange',() => {
    last = 0;
    if (document.hidden) {
      cancelAnimationFrame(frame);
      frame = 0;
    } else invalidate();
  });
  const observer = new ResizeObserver(resize);
  observer.observe(canvas);
  resize();
  return {
    show, pause, seek, orient,
    guide(pathsByModel) {
      guides.replaceChildren();
      loops = [];
      pathsByModel.forEach((paths,i) => {
        if (!paths.length) return;
        const path = document.createElementNS(guides.namespaceURI,'path');
        if (i!==pathsByModel.length-1) path.classList.add('ref');
        guides.append(path);
        loops.push({paths,row:rows[i],path});
      });
      projectGuides();
    },
    toggle() {
      if (!duration || playing) return pause();
      playing = true;
      seek(position===duration ? 0 : position);
    },
    record() {
      const info = renderer.info.f3d;
      const weights = [];
      for (const row of rows) row.root.traverse(n => {
        if (n.isSkinnedMesh) weights.push(targetWeights(n));
      });
      return {preset,setup,lights,revision:T.REVISION,adapter:device.adapterInfo?.architecture,
        exposure:renderer.toneMappingExposure,plaster,backdrop:scene.background.getHex(),
        sky:{above:sky.color.getHex(),below:sky.groundColor.getHex(),intensity:sky.intensity},
        visual:info.visualPreset, rust:info.rustCore, frame:renderer.info.render.frame,
        camera:{yaw,pitch,span_m:span,position_m:camera.position.toArray(),width,height,zoom},
        position,duration,weights,
        travel_m:rows.map(row => duration ? row.path.length()*position/duration : 0),
        slots_m:rows.map((_,index) => index ? spacing/2 : -spacing/2),
        finger_bounds_m:rows.map(row => {
          if (!row.fingers.length) return null;
          const x = row.fingers.map(n => n.getWorldPosition(new T.Vector3()).x);
          return [Math.min(...x), Math.max(...x)];
        }),
        pelvis_m:rows.map(row => row.root.getObjectByName('pelvis').getWorldPosition(new T.Vector3()).toArray())};
    },
    dispose() {
      dead = true;
      events.abort();
      cancelAnimationFrame(frame);
      observer.disconnect();
      presentation?.resolve(false);
      pending?.rows.forEach(release);
      rows.forEach(release);
      renderer.dispose();
    }
  };
}
