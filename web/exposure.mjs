// A photograph is a sum of light. Every frame here is an ordinary FrankenThreeD frame with one small
// lamp and its shadow map. Their average has lamps of real size, a lens of real width and clean hair.
import * as T from 'three/webgpu';
import { createGpuAnimationOutput } from '/ingest/animation_output.mjs';
import { createCoats, createSkin, createThrough } from '/skin.mjs';
import { createComb, createStrands } from '/fibre.mjs';
import { choose, reflectedCone, createTracer, eyeSamples, within } from '/bounce.mjs';
import { illuminateChart } from '/cornea.mjs';
import { createCamera, settings } from '/camera.mjs';
import { balance } from '/scene.mjs';

/** Frames are drawn this much darker so that a highlight passes the canvas unclipped. */
const HEADROOM = 256;
/** Distance of the sun and of the sky from the subject, in metres. */
const FAR = 12;
/** A camera's picture profile steepens the tones about middle grey by this power, half on each channel and half on
 * brightness alone. It adds a tenth to saturation and darkens the deepest shadows as film does, by y / (y + TOE). Above
 * KNEE its shoulder rolls highlights off, a third on each channel and two thirds on brightness alone, so that lit light
 * skin does not turn yellow. AgX, used before, took the ratio of red to green in lit skin from 1.9 to 1.4 and left it
 * the pale peach of a mannequin. Khronos PBR Neutral, used after it, takes up to 0.04 from every channel first, which
 * turned shade orange and brown hair gold. See docs/references.md. */
const CONTRAST = 1.35, SATURATION = 1.1, TOE = .006, KNEE = .45;
/** A camera sharpens its pictures in brightness alone, so edges gain no coloured fringe: each pixel moves away from the
 * mean of its neighbours, weighted by a Gaussian of 0.9 pixels, by this share of the difference in shown lightness. */
const SHARPEN = .6;
/** How far the shadow map stays clear of the surfaces in it, as a share of its depth. */
const BIAS = -1e-4;
/** The renderer lets a lamp grow no brighter than it is at this distance, in its own units. */
const NEAREST = .1;
/** Light from skin and floor changes little over this distance on skin, in metres. In a close-up less, a share of the picture. */
const EVEN = [.03, .05];
const SEARCH = 12;

/** A close view puts more incident rays on a small part of the scene.
 * For a few reflected lamps, one chance hit can otherwise stand for an
 * entire fold. Scale the search with the ratio of areas, bounded both
 * per lamp and in total. A wide shot keeps the ordinary search. */
export function proposals(count, close, radius) {
  const focus = Math.min(8, (radius / close) ** 2);
  return Math.max(SEARCH, Math.min(Math.ceil(SEARCH * focus), Math.ceil(4096 / count)));
}

/** The initial search traces candidate light paths before choosing
 * which ones to draw. In a wide portrait each hit in a small search can stand for a
 * whole ear. Aim for one ray per 7 mm square of the region in view,
 * bounded by the close-up search budget. Keep explicit control runs exact. */
export function reflectionRays(count, close, radius, search) {
  if (search !== undefined) return count * search;
  const area = Math.PI * (close / .007) ** 2;
  return Math.max(count * proposals(count, close, radius), Math.min(4096, Math.ceil(area)));
}

/** Points that fill a cube of any dimension evenly, however many are taken (Roberts, 2018). */
export function spread(dimensions) {
  let g = 2;
  for (let i = 0; i < 60; i++) g = (1 + g) ** (1 / (dimensions + 1));
  return n => Array.from({length: dimensions}, (_, d) => (0.5 + (n + 1) * g ** -(d + 1)) % 1);
}

// Uniform solid angle requires uniform height. A step close to three
// quarters of a turn leaves four bright spokes at portrait sample counts.
// Use a golden turn between bands. Visit the two poles in pairs, reversing
// each second pair so neither shutter time (also golden) nor pixel parity
// chooses the azimuth or hemisphere. An odd last frame gets the equator.
export function skyPoint(j, count) {
  const pair = Math.floor(j / 2);
  const band = (j + pair) % 2 ? count - 1 - pair : pair;
  return [(.5 + band * ((Math.sqrt(5) - 1) / 2)) % 1, (band + .5) / count];
}

/** Probe the visible surface from the centre of the lens. The last direct
 * frame left a subpixel, pixel-block and aperture offset in the projection, even
 * though its camera position was restored. Sampling with that offset makes
 * the reflected lamps depend on how many direct frames were drawn. */
export function receivers(camera, cast) {
  camera.clearViewOffset();
  const seen = [], glance = spread(2);
  for (let i = 0; i < 2048; i++) {
    const [x, y] = glance(i), to = new T.Vector3(2 * x - 1, 2 * y - 1, .5).unproject(camera);
    const hit = cast(camera.position, to.sub(camera.position).normalize());
    if (hit) seen.push(hit);
  }
  return seen;
}

/** Evenly spread points on a disc of radius one. */
export function disc(u, v) {
  const r = Math.sqrt(u), a = 2 * Math.PI * v;
  return [r * Math.cos(a), r * Math.sin(a)];
}

/** Give a lamp with four times the light twice the frames. Where a dim lamp throws a shadow it can be most of the
 * light there is. In proportion to its light it would get so few frames that every one shows as an outline. */
export function share(powers, count) {
  const total = powers.reduce((sum, p) => sum + Math.sqrt(p), 0);
  return powers.map(p => p > 0 ? Math.max(8, Math.round(count * Math.sqrt(p) / total)) : 0);
}

/** Estimate the part of a penumbra represented by one sample. The GPU's
 * blocker search narrows the filter at contact and opens it up to six
 * radii at a distance. Keep the core within two output pixels so a large
 * patch of sky cannot erase the light between the fingers. */
export function shadowRadius(angular, radius, mapSize, pixel) {
  const texel = 2 * radius / mapSize;
  // At a separation of one tenth of the casting radius a point source
  // leaves a visible second edge on the ground. Clamp very wide searches
  // on the 2048 map to 48 texels (four times the radius).
  return Math.max(1, Math.min(12, 2 * pixel / texel, .1 * radius * angular / (6 * texel)));
}

/** Roughness of a surface whose highlight also covers a piece of lamp with this angular radius. */
export function widened(roughness, radius) {
  return Math.min(1, Math.hypot(roughness ** 2, radius) ** .5);
}

// A glTF oil map carries roughness in green. Widen the product with the
// material factor, including where it is already one. The red and blue
// channels may carry occlusion and metalness. The source stays untouched.
function oil(map, factor) {
  const {width, height} = map.image;
  let source = map.image.data;
  if (!source) {
    const ctx = new OffscreenCanvas(width, height).getContext('2d');
    ctx.drawImage(map.image, 0, 0);
    source = ctx.getImageData(0, 0, width, height).data;
  }
  if (map.format !== T.RGBAFormat || map.type !== T.UnsignedByteType || source.length !== width * height * 4)
    throw Error('The studio needs an RGBA8 roughness map');
  const data = new Uint8Array(source), filtered = new T.DataTexture(data, width, height);
  for (const key of ['channel', 'wrapS', 'wrapT', 'magFilter', 'minFilter', 'anisotropy', 'generateMipmaps',
    'flipY', 'rotation', 'matrixAutoUpdate']) filtered[key] = map[key];
  for (const key of ['offset', 'repeat', 'center', 'matrix']) filtered[key].copy(map[key]);
  return {
    at(radius) {
      const table = Uint8Array.from({length: 256}, (_, i) => Math.round(255 * widened(factor * i / 255, radius)));
      for (let i = 1; i < data.length; i += 4) data[i] = table[source[i]];
      filtered.needsUpdate = true;
      return filtered;
    },
    dispose() { filtered.dispose(); }
  };
}

/** Time the whole exposure on the device clock. The span includes
 * intervals when the queue waits for the CPU, e.g. tracing reflected rays.
 * Two markers suffice no matter how many separate draws the lamps need. */
export function exposureClock(device) {
  if (!device.features.has('timestamp-query')) return null;
  const querySet = device.createQuerySet({type: 'timestamp', count: 2});
  const resolved = device.createBuffer({size: 16, usage: GPUBufferUsage.QUERY_RESOLVE | GPUBufferUsage.COPY_SRC});
  const read = device.createBuffer({size: 16, usage: GPUBufferUsage.COPY_DST | GPUBufferUsage.MAP_READ});
  // Metal drops compute passes with no dispatch, including their timestamps.
  const marker = device.createComputePipeline({layout: 'auto', compute: {
    module: device.createShaderModule({code: '@compute @workgroup_size(1) fn mark() {}'}), entryPoint: 'mark'}});
  function stamp(encoder, index) {
    const pass = encoder.beginComputePass({timestampWrites: {querySet, endOfPassWriteIndex: index}});
    pass.setPipeline(marker);
    pass.dispatchWorkgroups(1);
    pass.end();
  }
  return {
    begin(encoder) {
      stamp(encoder, 0);
    },
    async end() {
      const encoder = device.createCommandEncoder();
      stamp(encoder, 1);
      encoder.resolveQuerySet(querySet, 0, 2, resolved, 0);
      encoder.copyBufferToBuffer(resolved, 0, read, 0, 16);
      device.queue.submit([encoder.finish()]);
      await read.mapAsync(GPUMapMode.READ);
      try {
        const [start, stop] = new BigUint64Array(read.getMappedRange());
        return start && stop >= start ? Number(stop - start) / 1e6 : undefined;
      } finally { read.unmap(); }
    },
  };
}

export async function createExposure(renderer, canvas) {
  const device = renderer._device, format = navigator.gpu.getPreferredCanvasFormat();
  const clock = exposureClock(device);
  const screen = document.createElement('canvas'), context = screen.getContext('webgpu');
  screen.style.cssText = 'position:fixed;inset:0;width:100%;height:100%';
  canvas.after(screen);
  context.configure({device, format, alphaMode: 'opaque'});
  // `show` applies the whole tone curve. The output only exposes, clips and dithers.
  const output = await createGpuAnimationOutput(device,
    {format, toneMapping: 'linear', dither: 'blue-noise-triangular', outputAlpha: 'opaque'});

  // The canvas only carries linear light to the sum.
  renderer.toneMapping = T.LinearToneMapping;
  renderer.toneMappingExposure = 1 / HEADROOM;
  renderer.outputColorSpace = T.LinearSRGBColorSpace;
  renderer.shadowMap.enabled = true;

  const module = device.createShaderModule({code: /* wgsl */`
    struct Info { weight: f32, width: u32, white: vec3f }
    @group(0) @binding(0) var frame: texture_2d<f32>;
    @group(0) @binding(1) var<storage, read_write> sum: array<vec4f>;
    @group(0) @binding(2) var<uniform> info: Info;
    @group(0) @binding(3) var image: texture_storage_2d<rgba16float, write>;
    @compute @workgroup_size(8, 8) fn add(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= textureDimensions(frame))) { return; }
      sum[p.y * info.width + p.x] += vec4f(textureLoad(frame, p.xy, 0).rgb * info.weight, 0.0);
    }
    fn shoulder(x: vec3f) -> vec3f {
      let t = (x - ${KNEE.toFixed(4)}) / ${(1 - KNEE).toFixed(4)};
      return select(${KNEE.toFixed(4)} + ${(1 - KNEE).toFixed(4)} * t * (1.0 + t / 41.6) / (1.0 + t), x, x <= vec3f(${KNEE.toFixed(4)}));
    }
    // The light of a pixel as shown, before the output encodes it. Neighbours beyond the border repeat the edge.
    fn tone(i: i32, j: i32) -> vec3f {
      let q = clamp(vec2i(i, j), vec2i(0), vec2i(textureDimensions(image)) - 1);
      let e = sum[u32(q.y) * info.width + u32(q.x)].rgb * info.weight * info.white;
      let Y = max(dot(e, vec3f(.2126, .7152, .0722)), 1e-6);
      let u = .18 * pow(max(e, vec3f(0.0)) / .18, vec3f(${CONTRAST.toFixed(4)}));
      let uy = .18 * pow(Y / .18, ${CONTRAST.toFixed(4)});
      var k = .5 * u + .5 * e * uy / Y;
      let y = dot(k, vec3f(.2126, .7152, .0722));
      k = max(mix(vec3f(y), k, ${SATURATION.toFixed(4)}), vec3f(0.0));
      let ky = max(dot(k, vec3f(.2126, .7152, .0722)), 1e-6);
      let rolled = .35 * shoulder(k) + .65 * k * shoulder(vec3f(ky)).x / ky;
      return rolled * (ky / (ky + ${TOE.toFixed(4)}));
    }
    fn encoded(v: vec3f) -> vec3f {
      let c = clamp(v, vec3f(0.0), vec3f(1.0));
      return select(1.055 * pow(c, vec3f(1.0 / 2.4)) - .055, 12.92 * c, c <= vec3f(.0031308));
    }
    fn decoded(v: vec3f) -> vec3f {
      let c = clamp(v, vec3f(0.0), vec3f(1.0));
      return select(pow((c + .055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(.04045));
    }
    fn lightness(x: i32, y: i32) -> f32 { return dot(encoded(tone(x, y)), vec3f(.2126, .7152, .0722)); }
    // For \`show\` the weight is the exposure, which the tone curve applies after it.
    @compute @workgroup_size(8, 8) fn show(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= textureDimensions(image))) { return; }
      let x = i32(p.x);
      let y = i32(p.y);
      let k = exp(-.5 / .81);
      let kk = k * k;
      let shown = encoded(tone(x, y));
      let around = (dot(shown, vec3f(.2126, .7152, .0722))
        + k * (lightness(x + 1, y) + lightness(x - 1, y) + lightness(x, y + 1) + lightness(x, y - 1))
        + kk * (lightness(x + 1, y + 1) + lightness(x - 1, y + 1) + lightness(x + 1, y - 1) + lightness(x - 1, y - 1)))
        / (1.0 + 4.0 * k + 4.0 * kk);
      let lift = ${SHARPEN.toFixed(4)} * (dot(shown, vec3f(.2126, .7152, .0722)) - around);
      textureStore(image, p.xy, vec4f(decoded(shown + lift) / info.weight, 1.0));
    }`});
  const join = device.createComputePipeline({layout: 'auto', compute: {entryPoint: 'join', module: device.createShaderModule({code: /* wgsl */`
    @group(0) @binding(0) var<storage, read> more: array<vec4f>;
    @group(0) @binding(1) var<storage, read_write> sum: array<vec4f>;
    @compute @workgroup_size(256) fn join(@builtin(global_invocation_id) p: vec3u) {
      if (p.x < arrayLength(&sum)) { sum[p.x] += more[p.x]; }
    }`})}});
  const entry = (binding, kind) => ({binding, visibility: GPUShaderStage.COMPUTE, ...kind});
  const layout = device.createBindGroupLayout({entries: [entry(0, {texture: {sampleType: 'unfilterable-float'}}),
    entry(1, {buffer: {type: 'storage'}}), entry(2, {buffer: {type: 'uniform'}}),
    entry(3, {storageTexture: {format: 'rgba16float'}})]});
  const pipelineLayout = device.createPipelineLayout({bindGroupLayouts: [layout]});
  const [add, show] = ['add', 'show'].map(entryPoint =>
    device.createComputePipeline({layout: pipelineLayout, compute: {module, entryPoint}}));
  const info = device.createBuffer({size: 32, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST});

  const spot = new T.SpotLight();
  spot.castShadow = true;
  spot.shadow.mapSize.set(2048, 2048);
  spot.shadow.bias = BIAS;
  const spreadLight = createSkin(device), addThrough = createThrough(device), comb = createComb(device, HEADROOM);
  const record = createCamera(device);
  // All light in `sum`. The rest is for skin: light without its own colour, that colour, where it is and where it faces.
  // `glow` and `gloss` are the parts of the first two that came by way of another surface.
  let frame, image, sum, shine, colour, place, facing, glow, gloss, groups, coats, strands;

  const mattes = new WeakMap(), occluders = new WeakMap();
  /** The same material without any shine. Materials of other kinds stay as they are. */
  function matte(m, pool = mattes) {
    if (!m?.isMeshStandardMaterial) return m;
    if (!pool.has(m)) pool.set(m, new T.MeshLambertMaterial());
    const plain = pool.get(m);
    for (const key of ['map', 'normalMap', 'vertexColors', 'side', 'shadowSide', 'transparent', 'opacity', 'alphaTest',
      'depthWrite', 'visible']) plain[key] = m[key];
    plain.color.copy(m.color);
    plain.normalScale.copy(m.normalScale);
    return plain;
  }

  function clear(width, height) {
    if (frame?.width !== width || frame.height !== height) {
      for (const old of [frame, image, sum, shine, colour, place, facing, glow, gloss]) old?.destroy();
      [screen.width, screen.height] = [width, height];
      const texture = usage => device.createTexture({size: [width, height], format: 'rgba16float',
        usage: usage | GPUTextureUsage.TEXTURE_BINDING});
      frame = texture(GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT);
      // The final photograph is written after all lamp samples. Reuse its
      // texture for a single paired measurement during the exposure.
      image = texture(GPUTextureUsage.STORAGE_BINDING | GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT);
      const buffers = [sum, shine, colour, place, facing, glow, gloss] = Array.from({length: 7}, () => device.createBuffer({size: 16 * width * height,
        usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST | GPUBufferUsage.COPY_SRC}));
      groups = new Map(buffers.map(buffer => [buffer, device.createBindGroup({layout, entries: [frame.createView(),
        {buffer}, {buffer: info}, image.createView()].map((resource, binding) => ({binding, resource}))})]));
    }
    const encoder = device.createCommandEncoder();
    clock?.begin(encoder);
    for (const buffer of groups.keys()) encoder.clearBuffer(buffer);
    device.queue.submit([encoder.finish()]);
  }

  /** Add one buffer to another. */
  function pour(from, into) {
    const encoder = device.createCommandEncoder(), pass = encoder.beginComputePass();
    pass.setPipeline(join);
    pass.setBindGroup(0, device.createBindGroup({layout: join.getBindGroupLayout(0),
      entries: [from, into].map((buffer, binding) => ({binding, resource: {buffer}}))}));
    pass.dispatchWorkgroups(Math.ceil(into.size / 16 / 256));
    pass.end();
    device.queue.submit([encoder.finish()]);
  }

  function run(pipeline, buffer, weight, white = [1, 1, 1]) {
    const data = new DataView(new ArrayBuffer(32));
    data.setFloat32(0, weight, true);
    data.setUint32(4, frame.width, true);
    white.forEach((gain, k) => data.setFloat32(16 + 4 * k, gain, true));
    device.queue.writeBuffer(info, 0, data);
    const encoder = device.createCommandEncoder(), pass = encoder.beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, groups.get(buffer));
    pass.dispatchWorkgroups(Math.ceil(frame.width / 8), Math.ceil(frame.height / 8));
    pass.end();
    device.queue.submit([encoder.finish()]);
  }

  /**
   * Expose one photograph and show it over the canvas.
   * `aim` and `radius` bound everything that casts a shadow, `reach` everything that is lit.
   * Lamps are {at, half, lux, color, round}: centre from `aim` and half extents in metres, facing `aim`,
   * and the light they give there. The sky is {lux, above, below}: the light on level ground and
   * the colours over and under the horizon. `lens` is the radius of the aperture, `distance` the subject depth.
   * `pose(s)` puts scene and camera where they are at moment s of an open shutter, from 0 to 1, and returns the subject depth.
   * The lens focuses there unless a fixed distance in metres, `focusM`, is specified.
   * Light spreads inside the materials in `skins`, which takes a second set of frames.
   * `lamps` stand at mid-exposure. `sweep` is their travel in radians over the shutter.
   * Reflected light uses one pose and one lamp rig at mid-exposure.
   * With `stage` the camera sees the cast shadow as well as the person.
   * With `iso` the picture is finished as a camera of that sensitivity does. `seed` picks its noise.
   * `bounce` more frames hold light that has been reflected once. Each has a lamp where a ray from one of the others landed.
   */
  async function photograph({scene, camera, aim, radius, reach = radius, lamps, sky, count, lens = 0, distance = 1, focusM,
    pose, exposure = 1, stage = false, sweep = 0, skins = [], bounce = 0, search, iso, seed = 0}) {
    const began = performance.now(), width = canvas.width - 1, height = canvas.height - 2;
    // Each sky point can project a complete silhouette on the wall. Use
    // its full source power from kindle in a body view, and give each
    // hemisphere at least the same eight samples as a panel.
    const allocate = weight => share([...lamps.map(l => l.lux), sky.lux * weight], count);
    let frames = allocate(1.6);
    if (stage && sky.lux) {
      const wide = allocate(4);
      // When both allocations hit the sky minimum, leave the panels
      // their full share. Otherwise let the sky take more of the budget.
      if (wide.at(-1) >= 16) frames = wide;
      frames[lamps.length] = Math.max(16, 2 * Math.ceil(frames.at(-1) / 2));
    }
    let draws = 0;
    const shadowPitchM = frames.map(() => null);
    const shadows = Array(frames.length).fill(null);
    const background = scene.background, black = new T.Color(0);
    const home = new T.Vector3(), across = new T.Vector3(), up = new T.Vector3();
    const eye = spread(4), lamp = spread(2), instant = spread(1);
    scene.add(spot, spot.target);
    spot.target.position.copy(aim);
    // A frame cut short skips the renderer's screen-space contact shadows. Their noise never averages out,
    // and every shadow here is real.
    renderer.setScissor(0, 0, width + 1, height + 1);
    renderer.setScissorTest(true);
    clear(width, height);

    /** Add frame n to some sums, each of its own scene. Every frame looks through another point of the lens.
     * `zoom` draws a larger world from farther away, which gives the same picture. */
    async function expose(n, weight, takes, zoom = 1) {
      if (pose) distance = pose(instant(n)[0]);
      scene.updateMatrixWorld();
      camera.updateMatrixWorld();
      home.copy(camera.position);
      across.setFromMatrixColumn(camera.matrixWorld, 0);
      up.setFromMatrixColumn(camera.matrixWorld, 1);
      const pixels = height / (2 * (focusM ?? distance) * Math.tan(camera.fov * Math.PI / 360));
      const [a, b, e, f] = eye(n), [u, v] = disc(e, f);
      camera.position.copy(home).addScaledVector(across, u * lens).addScaledVector(up, v * lens);
      // Shift the picture so that whatever is in focus stays put, then by part of a pixel. The GPU shades hair
      // in blocks of two by two pixels, which would show as a pattern of dots, so move the blocks as well.
      const right = n & 1, down = n >> 1 & 1;
      camera.setViewOffset(width, height, a - .5 - u * lens * pixels - right, b - .5 + v * lens * pixels - down,
        canvas.width, canvas.height);
      const {near, far} = camera, {normalBias} = spot.shadow;
      if (zoom !== 1) {
        scene.scale.setScalar(zoom);
        scene.updateMatrixWorld(true);
        camera.position.multiplyScalar(zoom);
        [camera.near, camera.far] = [near * zoom, far * zoom];
        spot.shadow.camera.near *= zoom;
        spot.shadow.camera.far *= zoom;
        spot.shadow.normalBias *= zoom;
        camera.updateProjectionMatrix();
      }
      camera.updateMatrixWorld();
      for (const [buffer, what, change, through] of takes) {
        change?.();
        // Lamps and bones are brought up to date once in each frame that the renderer counts, and it counts only
        // those of its animation loop. Without this, many lamps in a row would share the cone of the first.
        renderer._nodes.nodeFrame.update();
        await renderer.renderAsync(what, camera);
        draws++;
        device.queue.copyExternalImageToTexture({source: canvas, origin: [right, down]}, {texture: ['store', 'ways'].includes(through) ? image : frame, colorSpace: 'srgb'},
          [width, height]);
        if (buffer) run(add, buffer, weight);
        // The globe shares pixels with skin but must not diffuse through it.
        if (through === 'eye') run(add, gloss, weight);
        if (through === 'comb') comb({ways: image, lit: frame, sum, shine, camera, lamp: spot.position, weight, pitch, distance, ...tress});
        if (through === 'add') addThrough({frame, transmitted: image, place, facing, sum, camera, lamp: spot.position, weight, pitch, near: haze[0], far: haze[1]});
      }
      if (zoom !== 1) {
        scene.scale.setScalar(1);
        // The next picture measures its distances in this scene.
        scene.updateMatrixWorld(true);
        [camera.near, camera.far] = [near, far];
        spot.shadow.normalBias = normalBias;
      }
      camera.position.copy(home);
      if (n % 8 === 7) await renderer.waitForGPU();
    }

    const own = skins.map(m => ({m, color: m.color.clone(), through: m.attenuationColor.clone()}));
    const bright = () => { for (const {m, color} of own) { m.color.copy(color); m.attenuationColor.set(0); } };
    // Black skin that still lets light through.
    const backlit = () => { for (const {m, through} of own) { m.color.set(0); m.attenuationColor.copy(through); } };
    const restore = () => { for (const {m, color, through} of own) { m.color.copy(color); m.attenuationColor.copy(through); } };
    const dull = () => { for (const {m} of own) { m.color.set(0); m.attenuationColor.set(0); } };
    const takes = own.length ? [[sum, scene, bright], [shine, scene, dull]] : [[sum, scene]];
    // What black skin shows with light from behind and not without it has come through.
    const behind = own.length ? [[sum, scene, bright], [null, scene, backlit, 'store'], [shine, scene, dull, 'add']] : takes;
    /** Whether the lamp may be behind something that the camera sees. */
    const back = () => {
      const lamp = spot.position.clone().sub(aim), eye = camera.position.clone().sub(aim);
      const wide = v => Math.asin(Math.min(1, radius / v.length()));
      return lamp.angleTo(eye) > Math.PI / 2 - wide(lamp) - wide(eye);
    };
    const pitch = 2 * Math.tan(camera.fov * Math.PI / 360) / height, deep = Math.max(.1, .75 * pitch * height * distance);
    const near = distance - .8 * deep, far = distance + 1.2 * deep, haze = [near, far], plain = Math.min(count, 128);
    if (own.length) {
      coats ??= createCoats(scene, skins);
      Object.assign(coats.place.fog, {near, far});
      renderer.toneMappingExposure = 1;
      for (let i = 0; i < plain; i++) await expose(i, 1 / plain, [[colour, coats.colour], [place, coats.place], [facing, coats.facing]]);
      renderer.toneMappingExposure = 1 / HEADROOM;
    }
    /** Put the lamp at one point of a source. Sky points use the same two coordinates for turn and height. */
    function kindle(source, s, t, angle = 0) {
      if (source) {
        const centre = new T.Vector3(...source.at);
        if (angle) centre.applyAxisAngle(T.Object3D.DEFAULT_UP, angle);
        const back = centre.clone().normalize();
        const side = new T.Vector3(0, 1, 0).cross(back).normalize(), top = back.clone().cross(side);
        const [x, y] = source.round ? disc(s, t) : [2 * s - 1, 2 * t - 1];
        spot.position.copy(aim).add(centre).addScaledVector(side, x * source.half[0]).addScaledVector(top, y * source.half[1]);
        spot.color.set(source.color);
        // A flat lamp shines less to the side.
        const slant = centre.length() / spot.position.distanceTo(aim);
        spot.intensity = source.lux * centre.lengthSq() * slant;
      } else {
        const y = 1 - 2 * t, r = Math.sqrt(1 - y * y), turn = 2 * Math.PI * s;
        spot.position.set(r * Math.cos(turn), y, r * Math.sin(turn)).multiplyScalar(FAR).add(aim);
        spot.color.set(y > 0 ? sky.above : sky.below);
        spot.intensity = 4 * sky.lux * FAR * FAR;
      }
      // The cone lights everything. The shadow map covers only what can throw a shadow.
      const d = spot.position.distanceTo(aim), half = size => Math.asin(Math.min(.99, size / d));
      spot.angle = Math.min(1.5, half(reach) * 1.02);
      spot.shadow.focus = Math.min(1, half(radius) * 1.02 / spot.angle);
      spot.shadow.camera.near = Math.max(.01, d - radius);
      spot.shadow.camera.far = d + reach;
      // One and a half cells of the map, so that a surface which casts its near side does not shade itself.
      spot.shadow.normalBias = 3 * radius / spot.shadow.mapSize.x;
    }

    /** Follow rays from the lamps to where they land and light the scene from there. Starts with frame `first`. */
    async function reflect(first) {
      // The renderer reflects light by itself in a room of flat panels. Do not count that light twice.
      if (renderer.info.f3d.visualPreset?.surfaceLight) return {frames: 0, rays: 0, lost: 0, room: true};
      if (pose) distance = pose(.5);
      scene.updateMatrixWorld();
      camera.updateMatrixWorld();
      // The last frame has left the skin without its colour, and black skin reflects nothing.
      bright();
      const eyes = own.length ? coats.eyes : null;
      const cast = createTracer(scene, eyes?.cells), chance = spread(8), area = cosine => 2 * Math.PI * (1 - cosine);
      const view = camera.getWorldDirection(new T.Vector3()).multiplyScalar(distance).add(camera.position);
      const close = Math.min(.75 * pitch * height * distance, radius);
      const sources = [...lamps, null], light = sources.map(l => l ? l.lux : 4 * sky.lux);
      const total = light.reduce((a, b) => a + b, 0), landed = [];
      let rays = 0, covered = 0;
      // Many rays pass the person by. They count, but need no frame.
      const target = reflectionRays(bounce, close, radius, search);
      while (rays < target) {
        const [s, t, u, v, pick, edge, turn, keep] = chance(rays++);
        let k = 0, left = pick * total;
        while (k < sources.length - 1 && left >= light[k]) left -= light[k++];
        if (!light[k]) continue;
        kindle(sources[k], s, t);
        // Light from close by matters most. So aim at circles around what the picture shows, each twice as wide
        // as the last, and at everything that the lamp lights. A ray counts for all the circles that hold it.
        const from = spot.position, wide = Math.cos(spot.angle), axis = aim.clone().sub(from).normalize();
        const ahead = view.clone().sub(from), away = ahead.length(), rings = [];
        ahead.normalize();
        for (let r = close; r < .99 * away; r *= 2) {
          const cosine = Math.sqrt(1 - (r / away) ** 2);
          if (cosine <= wide) break;
          rings.push(cosine);
        }
        const chosen = Math.floor(left / light[k] * (rings.length + 1));
        const along = chosen < rings.length ? within(ahead, rings[chosen], u, v) : within(axis, wide, u, v);
        if (along.dot(axis) < wide) continue;
        const density = rings.reduce((sum, c) => sum + (along.dot(ahead) >= c) / area(c), 1 / area(wide)) / (rings.length + 1);
        const hit = cast(from, along);
        if (!hit || Math.max(...hit.share) <= 0) continue;
        const power = spot.intensity * total / light[k] / density / Math.PI;
        const color = spot.color.toArray().map((c, i) => c * hit.share[i]), at = hit.point.addScaledVector(hit.normal, 1e-3);
        // Each ray stands for a piece of the surface.
        const piece = hit.distance ** 2 / density / Math.max(.05, -along.dot(hit.normal));
        covered += piece;
        const {beam, gain} = reflectedCone(edge);
        landed.push({at, normal: hit.normal, color, power: gain * power, beam, piece, keep, ahead: [turn, s]});
      }
      // Ask what the picture shows, and give most lamps to the places that matter there.
      const seen = receivers(camera, cast);
      const halfWidth = piece => .5 * Math.sqrt(piece / rays);
      // A lamp near a receiver can win a slot on almost every pass.
      // Its odds then reflect that one receiver, even though the lamp
      // still represents a patch of the wider surface. Keep at least
      // half the average spacing there, up to the width of the filter.
      const spacing = Math.sqrt(covered / (rays * bounce));
      const pitchM = Math.min(EVEN[0], EVEN[1] * pitch * height * distance);
      const footprint = bounce < landed.length ? Math.min(pitchM, .5 * spacing) : 0;
      const NEAR_PATCH = .003;
      const reached = piece => Math.max(NEAR_PATCH, footprint, halfWidth(piece));
      const kept = choose(landed.map(l => ({at: l.at, normal: l.normal, color: l.color.map(c => l.power * c),
        halfWidth: halfWidth(l.piece), limit: Math.max(NEAR_PATCH, halfWidth(l.piece)), footprint, keep: l.keep, beam: l.beam})), seen, bounce).map(({index, odds, tint}) => {
        const l = landed[index], hue = l.color.map((c, i) => c * tint[i]);
        // The renderer takes no colour above 1.
        const top = Math.max(...hue) || 1;
        return {...l, power: l.power * top / odds, piece: l.piece / odds, color: hue.map(c => c / top)};
      });
      // A lamp cannot stand for a piece of surface to things nearer than half its width, so there it grows no brighter.
      // Count the light that this takes away.
      let sent = 0, lost = 0;
      for (const l of kept) {
        l.limit = reached(l.piece);
        // One more ray finds what lies ahead of the piece.
        const [turn, s] = l.ahead;
        l.ahead = cast(l.at, within(l.normal, 0, 1 - Math.sqrt(1 - turn), s))?.distance ?? Infinity;
        const light = l.power * Math.max(...l.color);
        sent += light;
        lost += light * Math.max(0, 1 - (l.ahead / l.limit) ** 2);
      }
      let eyeLight;
      if (eyes?.cells.size && total > 0) {
        // Same lamps, colours and intensity law as the forward paths.
        // The hit sends back its incident light times albedo / pi.
        function illuminate(hit, x, y, select, sum) {
          let k = 0, left = select * total;
          while (k < light.length - 1 && left >= light[k]) left -= light[k++];
          if (!light[k]) return;
          kindle(sources[k], x, y);
          const to = spot.position.clone().sub(hit.point), range = to.length();
          const cosine = to.normalize().dot(hit.normal);
          if (cosine <= 0 || (cast(hit.point, to)?.distance ?? Infinity) < range) return;
          // The forward lamps cannot get brighter inside 3 mm.
          // A cosine ray already includes the inverse square law in
          // the solid angle of its hit. Bound it in the same units.
          const falloff = Math.min(1, (hit.distance / NEAR_PATCH) ** 2);
          const gain = falloff * spot.intensity * cosine * total / (light[k] * range * range * Math.PI);
          const {r, g, b} = spot.color;
          sum[0] += gain * hit.share[0] * r;
          sum[1] += gain * hit.share[1] * g;
          sum[2] += gain * hit.share[2] * b;
        }
        const sample = spread(5);
        const paths = Math.min(384, Math.max(32, Math.round(96 * Math.sqrt(bounce / 20))));
        const charts = new Map();
        let sites = 0, rimSites = 0, clippedChannels = 0;
        for (const [node, eye] of eyes.cells) {
          const lit = eyeSamples(eye, camera, cast, sample, paths, illuminate);
          if (eye.radius) rimSites += lit.length;
          eye.active = lit.length > 0;
          charts.set(node, lit);
          sites += lit.length;
        }
        if (sites) {
          for (const [node, lit] of charts) clippedChannels += illuminateChart(eyes.cells.get(node), lit);
        }
        // Keep the lamp exposure even for unlit material. At unit
        // exposure the studio applies a gain to a dark picture.
        renderer.toneMappingExposure = 1 / HEADROOM;
        const draws = sites ? Math.min(count, 12) : 0;
        for (let i = 0; i < draws; i++) {
          await expose(i, HEADROOM / draws, [[glow, eyes.image, null, 'eye']]);
        }
        eyeLight = {sites, rimSites, paths, draws, clippedChannels};
      }
      // One lamp stands for a wide area, and in anything glossy it would show as a dot. So only matte light counts.
      // FrankenThreeD keeps the shine at grazing angles even where `specularIntensity` is 0. So change the materials.
      // The shadow map of a lamp so near does not show how thick a part is. Matte materials let nothing through either.
      const worn = [];
      scene.background = black;
      scene.traverse(o => {
        if (![o.material].flat().some(m => m?.isMeshStandardMaterial)) return;
        worn.push([o, o.material]);
        // The two eyes can share a material even when only one is in frame.
        // Save the black occluder separately so preparing the second one
        // cannot re-enable forward light on the first.
        if (eyeLight?.sites && eyes.cells.get(o)?.active) {
          o.material = matte(o.material, occluders);
          o.material.color.set(0);
        } else {
          o.material = Array.isArray(o.material) ? o.material.map(m => matte(m)) : matte(o.material);
        }
      });
      const lit = () => { for (const {m, color} of own) matte(m).color.copy(color); };
      const unlit = () => { for (const {m} of own) matte(m).color.set(0); };
      // Hair and eyes reflect too. A pixel that they share with skin must know which light is theirs.
      const both = own.length ? [[glow, scene, lit], [gloss, scene, unlit]] : [[sum, scene]];
      for (const [j, {at, normal, color, power, beam, limit}] of kept.entries()) {
        const zoom = NEAREST / limit;
        spot.position.copy(at);
        spot.target.position.copy(at).add(normal);
        spot.color.setRGB(...color);
        spot.intensity = power * zoom * zoom;
        // Together these soft cones shine with the cosine of the angle from the normal, as a matte surface does.
        const [outer, inner] = beam.map(Math.acos);
        spot.angle = outer;
        spot.penumbra = Math.max(0, 1 - inner / spot.angle);
        Object.assign(spot.shadow, {focus: 1, normalBias: 1e-3});
        Object.assign(spot.shadow.camera, {near: 2e-3, far: 2 * reach});
        // Nothing gets brighter than white paper as near as the limit. Draw the frame so dark that this still fits.
        const dim = Math.max(HEADROOM, power * Math.max(...color) / limit ** 2 / Math.PI);
        renderer.toneMappingExposure = 1 / dim;
        await expose(first + j, dim / rays, both, zoom);
      }
      renderer.toneMappingExposure = 1 / HEADROOM;
      for (const [o, material] of worn) o.material = material;
      spot.penumbra = 0;
      bright();
      spot.target.position.copy(aim);
      return {frames: kept.length, eyeLight, rays, landed: landed.length, lost: sent ? lost / sent : 0};
    }

    // Each lamp sample stands for a piece of a window or of the sky. A wet eye or grazing skin would
    // mirror it as a dot. Every sample of one lamp has the same angular area, so filter once per lamp.
    const glossy = new Map();
    scene.traverse(o => {
      for (const m of [o.material].flat()) if (m?.isMeshStandardMaterial && !glossy.has(m)) {
        const {roughness, clearcoatRoughness, roughnessMap} = m;
        const maps = roughnessMap ? ['roughnessMap', 'metalnessMap', 'aoMap'].filter(k => m[k] === roughnessMap) : [];
        glossy.set(m, {roughness, clearcoatRoughness, roughnessMap, maps});
      }
    });
    // Strands get their own light from `comb`. In the other frames they only give back what many of them share.
    strands ??= createStrands(scene);
    const tress = {...strands.light}, dressed = strands.hair.map(({node}) => [node, node.material]);
    for (const [node, m] of dressed) {
      node.material = matte(m);
      node.material.color.copy(m.color).multiply(strands.matted);
    }
    /** Light every piece of every lamp and draw it as frame n. */
    async function everyPiece(size, draw) {
      let n = 0;
      for (const [k, mine] of frames.entries()) {
        if (!mine) continue;
        const source = lamps[k], [w, h] = source ? source.half : [];
        const solid = source ? (source.round ? Math.PI : 4) * w * h / new T.Vector3(...source.at).lengthSq() : 4 * Math.PI;
        const angular = Math.sqrt(solid / (mine * Math.PI));
        if (stage) {
          // The strand pass revisits exactly the same lights.
          shadows[k] ??= shadowRadius(angular, radius, spot.shadow.mapSize.x, pitch * distance);
          spot.shadow.radius = shadows[k];
        }
        size(1.4 * angular, source);
        for (let j = 0; j < mine; j++, n++) {
          const [s, t] = source ? lamp(j) : skyPoint(j, mine);
          kindle(source, s, t, sweep ? (instant(n)[0] - .5) * sweep : 0);
          // Linear pitch of a direct shadow map at the plane of the
          // target. The lamp samples can be at different distances.
          const step = 2 * spot.position.distanceTo(aim) * Math.tan(spot.angle * spot.shadow.focus) / spot.shadow.mapSize.x;
          const range = shadowPitchM[k] ??= [step, step];
          range[0] = Math.min(range[0], step);
          range[1] = Math.max(range[1], step);
          await draw(n, HEADROOM / mine);
        }
      }
      return n;
    }
    let n;
    try {
      n = await everyPiece((piece, source) => {
        for (const [m, saved] of glossy) {
          const {roughness, clearcoatRoughness, roughnessMap, maps} = saved;
          if (roughnessMap) {
            saved.oil ??= oil(roughnessMap, roughness);
            const map = saved.oil.at(piece);
            for (const k of maps) m[k] = map;
            m.roughness = 1;
          } else m.roughness = widened(roughness, piece);
          if (clearcoatRoughness !== undefined) m.clearcoatRoughness = widened(clearcoatRoughness, piece);
        }
        // The room itself is seen once, with the sky.
        scene.background = source ? black : background;
      }, (n, weight) => expose(n, weight, back() ? behind : takes));
      if (dressed.length) await everyPiece(piece => { tress.piece = piece; }, (n, weight) => {
        const {white} = strands, {near, far} = spot.shadow.camera, d = spot.position.distanceTo(aim);
        tress.light = spot.color.toArray();
        spot.color.setRGB(1, 1, 1);
        // The same step out of a surface's own shadow, but towards the lamp. A strand has no side that faces it.
        spot.shadow.bias = -spot.shadow.normalBias * near * far / (far - near) / d ** 2;
        spot.shadow.normalBias = 0;
        white.add(spot, spot.target);
        return expose(n, weight, [[null, strands.ways, () => { renderer.toneMappingExposure = 1; }, 'ways'], [null, white, () => { renderer.toneMappingExposure = 1 / HEADROOM; }, 'comb']]);
      });
    } finally {
      spot.shadow.bias = BIAS;
      spot.shadow.radius = 1;
      for (const [m, saved] of glossy) {
        m.roughness = saved.roughness;
        if (saved.clearcoatRoughness !== undefined) m.clearcoatRoughness = saved.clearcoatRoughness;
        for (const k of saved.maps) m[k] = saved.roughnessMap;
        saved.oil?.dispose();
      }
      restore();
      renderer.toneMappingExposure = 1 / HEADROOM;
      for (const [node, m] of dressed) node.material = m;
      scene.add(spot, spot.target);
      scene.background = background;
    }
    const reflected = bounce ? await reflect(n) : undefined;
    if (own.length) {
      restore();
      const skin = {colour, place, width, height, pitch, near, far};
      if (reflected?.frames || reflected?.eyeLight?.draws) {
        spreadLight({light: glow, shine: gloss, ...skin, reach: Math.min(EVEN[0], EVEN[1] * pitch * height * distance)});
        pour(glow, sum);
        pour(gloss, shine);
      }
      spreadLight({light: sum, shine, ...skin});
    }
    renderer.setScissorTest(false);
    scene.remove(spot, spot.target);
    scene.background = background;
    camera.clearViewOffset();
    camera.updateMatrixWorld();
    const taken = iso ? settings({height, fov: camera.fov, aperture: lens, iso}) : null;
    // The light that was measured stays in `sum`. The other sums are free by now.
    if (taken) record({light: sum, spare: [colour, glow, gloss], width, height, fov: camera.fov, exposure, seed, camera: taken});
    // White balanced on a grey card that faces the camera. See `balance` in scene.mjs.
    const white = balance({lamps, sky}, camera.position.clone().sub(aim).toArray());
    run(show, taken ? colour : sum, exposure, white);

    output.render({source: image, target: context.getCurrentTexture(), exposure});
    const gpuSpanMs = await clock?.end();
    await renderer.waitForGPU();
    return {frames, draws, gpuSpanMs, shadowPitchM, shadowMapSize: spot.shadow.mapSize.x,
      shadowRadiiTexels: stage ? shadows : undefined, reflected, camera: taken, white, spread: own.map(({m}) => m.name), seconds: (performance.now() - began) / 1000};
  }

  /** The light in the last photograph before lens, sensor and tone curve: red, green, blue and a zero for each pixel.
   * With `recorded` it is what the camera made of it, for a photograph that was taken with `iso`. */
  async function read(recorded = false) {
    const copy = device.createBuffer({size: sum.size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST});
    const encoder = device.createCommandEncoder();
    encoder.copyBufferToBuffer(recorded ? colour : sum, 0, copy, 0, sum.size);
    device.queue.submit([encoder.finish()]);
    await copy.mapAsync(GPUMapMode.READ);
    const light = new Float32Array(copy.getMappedRange().slice(0));
    copy.destroy();
    return light;
  }

  /** Set the size of the picture in pixels. The canvas has a column and two rows to spare. */
  function resize(width, height) { renderer.setSize(width + 1, height + 2, false); }

  /** FrankenThreeD draws a grain of its own on materials without maps or vertex colours. White ones keep them plain. */
  function bare(root) {
    root.traverse(({geometry, material}) => {
      if (!material?.isMeshStandardMaterial || material.map || material.vertexColors) return;
      geometry.setAttribute('color', new T.BufferAttribute(new Float32Array(3 * geometry.attributes.position.count).fill(1), 3));
      material.vertexColors = true;
      material.needsUpdate = true;
    });
  }

  // WebGPU retires the presented texture. Present the finished sum again when
  // saving, without exposing another frame or including the viewer controls.
  function png(exposure) {
    output.render({source: image, target: context.getCurrentTexture(), exposure});
    return new Promise((resolve,reject)=>screen.toBlob(blob=>{
      if(blob) resolve(blob);
      else reject(Error('Could not encode the photograph'));
    },'image/png'));
  }

  return {photograph, read, resize, bare, png};
}
