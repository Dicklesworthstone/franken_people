// A photograph is a sum of light. Every frame here is an ordinary FrankenThreeD frame with one small
// lamp and its shadow map. Their average has lamps of real size, a lens of real width and clean hair.
import * as T from 'three/webgpu';
import { createGpuAnimationOutput } from '/ingest/animation_output.mjs';
import { createCoats, createSkin } from '/skin.mjs';

/** Frames are drawn this much darker so that a highlight passes the canvas unclipped. */
const HEADROOM = 256;
/** Distance of the sun and of the sky from the subject, in metres. */
const FAR = 12;

/** Points that fill a cube of any dimension evenly, however many are taken (Roberts, 2018). */
export function spread(dimensions) {
  let g = 2;
  for (let i = 0; i < 60; i++) g = (1 + g) ** (1 / (dimensions + 1));
  return n => Array.from({length: dimensions}, (_, d) => (0.5 + (n + 1) * g ** -(d + 1)) % 1);
}

/** Evenly spread points on a disc of radius one. */
export function disc(u, v) {
  const r = Math.sqrt(u), a = 2 * Math.PI * v;
  return [r * Math.cos(a), r * Math.sin(a)];
}

/** Give each lamp frames in proportion to its light, and a dim one still enough for a smooth shadow. */
export function share(powers, count) {
  const total = powers.reduce((a, b) => a + b, 0);
  return powers.map(p => p > 0 ? Math.max(8, Math.round(count * p / total)) : 0);
}

/** Roughness of a surface whose highlight also covers a piece of lamp with this angular radius. */
export function widened(roughness, radius) {
  return Math.min(1, Math.hypot(roughness ** 2, radius) ** .5);
}

export async function createExposure(renderer, canvas) {
  const device = renderer._device, format = navigator.gpu.getPreferredCanvasFormat();
  const screen = document.createElement('canvas'), context = screen.getContext('webgpu');
  screen.style.cssText = 'position:fixed;inset:0;width:100%;height:100%';
  canvas.after(screen);
  context.configure({device, format, alphaMode: 'opaque'});
  const output = await createGpuAnimationOutput(device,
    {format, toneMapping: 'agx', dither: 'blue-noise-triangular', outputAlpha: 'opaque'});

  // The canvas only carries linear light to the sum. `output` applies the tone curve to the average.
  renderer.toneMapping = T.LinearToneMapping;
  renderer.toneMappingExposure = 1 / HEADROOM;
  renderer.outputColorSpace = T.LinearSRGBColorSpace;
  renderer.shadowMap.enabled = true;

  const module = device.createShaderModule({code: /* wgsl */`
    struct Info { weight: f32, width: u32 }
    @group(0) @binding(0) var frame: texture_2d<f32>;
    @group(0) @binding(1) var<storage, read_write> sum: array<vec4f>;
    @group(0) @binding(2) var<uniform> info: Info;
    @group(0) @binding(3) var image: texture_storage_2d<rgba16float, write>;
    @compute @workgroup_size(8, 8) fn add(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= textureDimensions(frame))) { return; }
      sum[p.y * info.width + p.x] += vec4f(textureLoad(frame, p.xy, 0).rgb * info.weight, 0.0);
    }
    @compute @workgroup_size(8, 8) fn show(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= textureDimensions(image))) { return; }
      textureStore(image, p.xy, vec4f(sum[p.y * info.width + p.x].rgb, 1.0));
    }`});
  const entry = (binding, kind) => ({binding, visibility: GPUShaderStage.COMPUTE, ...kind});
  const layout = device.createBindGroupLayout({entries: [entry(0, {texture: {sampleType: 'unfilterable-float'}}),
    entry(1, {buffer: {type: 'storage'}}), entry(2, {buffer: {type: 'uniform'}}),
    entry(3, {storageTexture: {format: 'rgba16float'}})]});
  const pipelineLayout = device.createPipelineLayout({bindGroupLayouts: [layout]});
  const [add, show] = ['add', 'show'].map(entryPoint =>
    device.createComputePipeline({layout: pipelineLayout, compute: {module, entryPoint}}));
  const info = device.createBuffer({size: 8, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST});

  const spot = new T.SpotLight();
  spot.castShadow = true;
  spot.shadow.mapSize.set(2048, 2048);
  spot.shadow.bias = -1e-4;
  const spreadLight = createSkin(device);
  // All light in `sum`. The rest is for skin: light without its own colour, that colour, and where it is.
  let frame, image, sum, shine, colour, place, groups, coats;

  function clear(width, height) {
    if (frame?.width !== width || frame.height !== height) {
      for (const old of [frame, image, sum, shine, colour, place]) old?.destroy();
      [screen.width, screen.height] = [width, height];
      const texture = usage => device.createTexture({size: [width, height], format: 'rgba16float',
        usage: usage | GPUTextureUsage.TEXTURE_BINDING});
      frame = texture(GPUTextureUsage.COPY_DST | GPUTextureUsage.RENDER_ATTACHMENT);
      image = texture(GPUTextureUsage.STORAGE_BINDING);
      const buffers = [sum, shine, colour, place] = Array.from({length: 4}, () => device.createBuffer({size: 16 * width * height,
        usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST | GPUBufferUsage.COPY_SRC}));
      groups = new Map(buffers.map(buffer => [buffer, device.createBindGroup({layout, entries: [frame.createView(),
        {buffer}, {buffer: info}, image.createView()].map((resource, binding) => ({binding, resource}))})]));
    }
    const encoder = device.createCommandEncoder();
    for (const buffer of groups.keys()) encoder.clearBuffer(buffer);
    device.queue.submit([encoder.finish()]);
  }

  function run(pipeline, buffer, weight) {
    const data = new DataView(new ArrayBuffer(8));
    data.setFloat32(0, weight, true);
    data.setUint32(4, frame.width, true);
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
   * the colours over and under the horizon. `lens` is the radius of the aperture, `distance` its focus.
   * `pose(s)` puts scene and camera where they are at moment s of an open shutter, from 0 to 1, and returns the focus.
   * Light spreads inside the materials in `skins`, which takes a second set of frames.
   */
  async function photograph({scene, camera, aim, radius, reach = radius, lamps, sky, count, lens = 0, distance = 1,
    pose, exposure = 1, skins = []}) {
    const began = performance.now(), width = canvas.width - 1, height = canvas.height - 2;
    const frames = share([...lamps.map(l => l.lux), sky.lux * 1.6], count);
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

    /** Add frame n to some sums, each of its own scene. Every frame looks through another point of the lens. */
    async function expose(n, weight, takes) {
      if (pose) distance = pose(instant(n)[0]);
      scene.updateMatrixWorld();
      camera.updateMatrixWorld();
      home.copy(camera.position);
      across.setFromMatrixColumn(camera.matrixWorld, 0);
      up.setFromMatrixColumn(camera.matrixWorld, 1);
      const pixels = height / (2 * distance * Math.tan(camera.fov * Math.PI / 360));
      const [a, b, e, f] = eye(n), [u, v] = disc(e, f);
      camera.position.copy(home).addScaledVector(across, u * lens).addScaledVector(up, v * lens);
      // Shift the picture so that whatever is in focus stays put, then by part of a pixel. The GPU shades hair
      // in blocks of two by two pixels, which would show as a pattern of dots, so move the blocks as well.
      const right = n & 1, down = n >> 1 & 1;
      camera.setViewOffset(width, height, a - .5 - u * lens * pixels - right, b - .5 + v * lens * pixels - down,
        canvas.width, canvas.height);
      camera.updateMatrixWorld();
      for (const [buffer, what, change] of takes) {
        change?.();
        await renderer.renderAsync(what, camera);
        device.queue.copyExternalImageToTexture({source: canvas, origin: [right, down]}, {texture: frame, colorSpace: 'srgb'},
          [width, height]);
        run(add, buffer, weight);
      }
      camera.position.copy(home);
      if (n % 8 === 7) await renderer.waitForGPU();
    }

    const own = skins.map(m => ({m, color: m.color.clone(), through: m.attenuationColor.clone()}));
    const bright = () => { for (const {m, color, through} of own) { m.color.copy(color); m.attenuationColor.copy(through); } };
    const dull = () => { for (const {m} of own) { m.color.set(0); m.attenuationColor.set(0); } };
    const takes = own.length ? [[sum, scene, bright], [shine, scene, dull]] : [[sum, scene]];
    // Each frame's lamp stands for a piece of a window or of the sky. A wet eye would mirror it as a dot,
    // so highlights are widened to the size of that piece.
    const glossy = new Map();
    scene.traverse(o => {
      for (const m of [o.material].flat()) if (m?.isMeshStandardMaterial && !m.roughnessMap)
        glossy.set(m, [m.roughness, m.clearcoatRoughness]);
    });
    const widen = piece => {
      for (const [m, own] of glossy) {
        const [base, coat] = own.map(r => r === undefined ? r : widened(r, piece));
        m.roughness = base;
        if (coat !== undefined) m.clearcoatRoughness = coat;
      }
    };
    const pitch = 2 * Math.tan(camera.fov * Math.PI / 360) / height, deep = Math.max(.1, .75 * pitch * height * distance);
    const near = distance - .8 * deep, far = distance + 1.2 * deep, plain = Math.min(count, 128);
    if (own.length) {
      coats ??= createCoats(scene, skins);
      Object.assign(coats.place.fog, {near, far});
      renderer.toneMappingExposure = 1;
      for (let i = 0; i < plain; i++) await expose(i, 1 / plain, [[colour, coats.colour], [place, coats.place]]);
      renderer.toneMappingExposure = 1 / HEADROOM;
    }
    let n = 0;
    for (const [k, mine] of frames.entries()) for (let j = 0; j < mine; j++, n++) {
      const [s, t] = lamp(j), source = lamps[k];
      if (source) {
        const centre = new T.Vector3(...source.at), back = centre.clone().normalize();
        const side = new T.Vector3(0, 1, 0).cross(back).normalize(), top = back.clone().cross(side);
        const [x, y] = source.round ? disc(s, t) : [2 * s - 1, 2 * t - 1];
        spot.position.copy(aim).add(centre).addScaledVector(side, x * source.half[0]).addScaledVector(top, y * source.half[1]);
        spot.color.set(source.color);
        // A flat lamp shines less to the side.
        const slant = centre.length() / spot.position.distanceTo(aim);
        spot.intensity = source.lux * centre.lengthSq() * slant;
      } else {
        const y = 1 - 2 * (j + .5) / mine, r = Math.sqrt(1 - y * y), turn = 2 * Math.PI * s;
        spot.position.set(r * Math.cos(turn), y, r * Math.sin(turn)).multiplyScalar(FAR).add(aim);
        spot.color.set(y > 0 ? sky.above : sky.below);
        spot.intensity = 4 * sky.lux * FAR * FAR;
      }
      const [w, h] = source ? source.half : [];
      const solid = source ? (source.round ? Math.PI : 4) * w * h / new T.Vector3(...source.at).lengthSq() : 4 * Math.PI;
      widen(1.4 * Math.sqrt(solid / (mine * Math.PI)));
      // The room itself is seen once, with the sky.
      scene.background = source ? black : background;
      // The cone lights everything. The shadow map covers only what can throw a shadow.
      const d = spot.position.distanceTo(aim), half = size => Math.asin(Math.min(.99, size / d));
      spot.angle = Math.min(1.5, half(reach) * 1.02);
      spot.shadow.focus = Math.min(1, half(radius) * 1.02 / spot.angle);
      spot.shadow.camera.near = Math.max(.01, d - radius);
      spot.shadow.camera.far = d + reach;
      // One and a half cells of the map, so that a surface which casts its near side does not shade itself.
      spot.shadow.normalBias = 3 * radius / spot.shadow.mapSize.x;
      await expose(n, HEADROOM / mine, takes);
    }
    if (own.length) {
      bright();
      spreadLight({light: sum, shine, colour, place, width, height, pitch, near, far});
    }
    widen(0);
    renderer.setScissorTest(false);
    scene.remove(spot, spot.target);
    scene.background = background;
    camera.clearViewOffset();
    camera.updateMatrixWorld();
    run(show, sum, 1);

    output.render({source: image, target: context.getCurrentTexture(), exposure});
    await renderer.waitForGPU();
    return {frames, spread: own.map(({m}) => m.name), seconds: (performance.now() - began) / 1000};
  }

  /** The light in the last photograph before the tone curve: red, green, blue and a zero for each pixel. */
  async function read() {
    const copy = device.createBuffer({size: sum.size, usage: GPUBufferUsage.MAP_READ | GPUBufferUsage.COPY_DST});
    const encoder = device.createCommandEncoder();
    encoder.copyBufferToBuffer(sum, 0, copy, 0, sum.size);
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

  return {photograph, read, resize, bare};
}
