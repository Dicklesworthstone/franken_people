// What a lens and a sensor do to light before the tone curve sees it. Everything is counted for a full-frame camera held
// so that the long side of its sensor lies along the height of the picture. Order: lens, then sensor. The light that went
// in stays as it was, so measurements never see any of this.

// Studio coordinates, relative to the midpoint between the eyes. Each
// study unit spans 1/64.2 of the fitted distance between the eye joints.
export const PORTRAIT = {frame:[0,-2,-39,254], distance:1.5, spacing:64.2,
  // Weight transfer needs at least nine seconds. The expression sequence lasts eight.
  fps:24, seconds:{still:0,wait:12,face:8}};

/** Location of the front portrait lens in body coordinates, in metres. */
export function portraitTarget(left, right) {
  const midpoint = left.map((v,i)=>(v+right[i])/2);
  const unit = Math.hypot(...left.map((v,i)=>v-right[i]))/PORTRAIT.spacing;
  const [x,y,z] = PORTRAIT.frame;
  return [midpoint[0]+unit*x,midpoint[1]-unit*z-PORTRAIT.distance,midpoint[2]+unit*y];
}

/** Height of the sensor along the picture, in millimetres. */
const FRAME_MM = 36;
/** Stripes that the lens and the sensor still show at half contrast, in line pairs per millimetre. */
const RESOLVED = 50;
/** Share of the light that lens and body scatter over the picture. Measured lenses give from under 1 to over 10 %, and up to
 * 1.5 % counts as very good (Veiling glare in photographic systems, Optical Engineering 21, 343, 1982). */
const GLARE = .015;
/** How the scattered light spreads. Talvala and others (2007) measured a steep fall around a bright spot and an even veil
 * far from it. The shares and widths here are a choice that has this form: [share, sigma as a share of the height]. */
const SPREAD = [[.25, .01], [.35, .05]], VEIL = .4;
/** Light that white paper sends to the sensor at ISO 100, in lux seconds. A sensor is full at 78 / ISO (ISO 12232), and
 * white paper stays half a stop below that. */
const WHITE = .78 / Math.SQRT2;
/** Photons on a square micrometre from one lux second at 555 nm, and the share of them that a sensor counts. Full-frame
 * cameras since 2015 count 51 to 64 % and add 1.0 to 1.3 electrons for each pixel (astropix.com, Sony cameras). */
const PHOTONS = 4090, COUNTED = .58;
/** Share of the sensor under red, green and blue filters. Then how much of white light they pass against green, a choice
 * near the factors that cameras balance daylight with. */
const SITES = [.25, .5, .25], ARRIVES = [.5, 1, .6];
/** Noise of the readout in electrons, for each sensor pixel of so many micrometres. */
const READ = 1.2, PIXEL_UM = 6;
/** Sensitivity that a photographer would set in each light. Lamps and sun give plenty, a window indoors does not. */
export const SENSITIVITY = {daylight: 100, softbox: 100, portrait: 100, headshot: 100, rim: 100, overcast: 200, window: 800};

/** Weights of a blur with this sigma in pixels, from the middle outwards. A pixel is already the mean over its square, so
 * a blur narrower than that only moves a little light to the next pixel. */
export function weights(sigma) {
  if (sigma < .6) return [1 - sigma ** 2, sigma ** 2 / 2];
  const half = Array.from({length: Math.ceil(4 * sigma) + 1}, (_, i) => Math.exp(-.5 * (i / sigma) ** 2));
  const total = 2 * half.reduce((a, b) => a + b, 0) - half[0];
  return half.map(w => w / total);
}

/** Contrast left in stripes of `f` cycles per pixel, by the square pixel and the blur. */
export function contrast(f, sigma) {
  const [middle, ...rest] = weights(sigma), x = Math.PI * f;
  return (x ? Math.sin(x) / x : 1) * rest.reduce((sum, w, i) => sum + 2 * w * Math.cos(2 * x * (i + 1)), middle);
}

/** The finest stripes that keep half their contrast, in cycles per pixel. Null where the pixels are the limit. */
export function resolution(sigma) {
  let low = 0, high = .5;
  if (contrast(high, sigma) > .5) return null;
  for (let i = 0; i < 40; i++) {
    const middle = (low + high) / 2;
    if (contrast(middle, sigma) > .5) low = middle; else high = middle;
  }
  return low;
}

/** All that the passes need, from the picture and the camera: lengths in pixels, light in units of white paper. */
export function settings({height, fov, aperture, iso, resolved = RESOLVED, glare = GLARE}) {
  const pixelUm = FRAME_MM * 1000 / height, area = pixelUm ** 2;
  const focalMm = FRAME_MM / 2 / Math.tan(fov * Math.PI / 360);
  const electrons = SITES.map((s, i) => s * ARRIVES[i] * area * COUNTED * PHOTONS * WHITE * 100 / iso);
  // A Gaussian passes half the contrast at sqrt(ln 2 / 2) / (pi sigma).
  const blurPx = Math.sqrt(Math.LN2 / 2) / Math.PI / resolved * 1000 / pixelUm;
  return {
    iso, glare, focalMm, fNumber: aperture ? focalMm / (2000 * aperture) : null, pixelUm, blurPx,
    resolution: resolution(blurPx),
    // Variance = slope * light + floor.
    slope: electrons.map(e => 1 / e),
    floor: electrons.map((e, i) => SITES[i] * area / PIXEL_UM ** 2 * READ ** 2 / e ** 2)
  };
}

export function createCamera(device) {
  const module = device.createShaderModule({code: /* wgsl */`
    struct Info { size: vec2u, along: vec2u, reach: i32, share: f32, seed: u32, tangent: f32,
      slope: vec4f, dark: vec4f, exposure: f32 }
    @group(0) @binding(0) var<storage, read> source: array<vec4f>;
    @group(0) @binding(1) var<storage, read_write> into: array<vec4f>;
    @group(0) @binding(2) var<uniform> info: Info;
    @group(0) @binding(3) var<storage, read> weights: array<f32>;

    fn at(p: vec2i) -> vec4f {
      // Mirror at the border. What leaves the picture there comes back, as if the scene went on.
      let size = vec2i(info.size);
      var q = p % (2 * size);
      q = select(q, q + 2 * size, q < vec2i(0));
      q = select(q, 2 * size - 1 - q, q >= size);
      return source[u32(q.y) * info.size.x + u32(q.x)];
    }
    /** One direction of a blur. */
    @compute @workgroup_size(8, 8) fn blur(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= info.size)) { return; }
      var total = vec4f(0.0);
      for (var i = -info.reach; i <= info.reach; i++) {
        total += weights[abs(i)] * at(vec2i(p.xy) + i * vec2i(info.along));
      }
      into[p.y * info.size.x + p.x] = total;
    }
    /** Every row becomes its mean, or with along.y every column. */
    @compute @workgroup_size(64) fn even(@builtin(global_invocation_id) p: vec3u) {
      let row = info.along.x == 1u;
      if (p.x >= select(info.size.x, info.size.y, row)) { return; }
      let count = select(info.size.y, info.size.x, row);
      let first = select(p.x, p.x * info.size.x, row);
      let stride = select(info.size.x, 1u, row);
      var total = vec4f(0.0);
      for (var i = 0u; i < count; i++) { total += source[first + i * stride]; }
      for (var i = 0u; i < count; i++) { into[first + i * stride] = total / f32(count); }
    }
    /** Add a share of one picture to another. */
    @compute @workgroup_size(8, 8) fn pour(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= info.size)) { return; }
      let i = p.y * info.size.x + p.x;
      into[i] += info.share * source[i];
    }

    /** Four numbers from 0 to 1 that look random (pcg4d, Jarzynski and Olano 2020). */
    fn chance(v: vec4u) -> vec4f {
      var q = v * 1664525u + 1013904223u;
      q.x += q.y * q.w; q.y += q.z * q.x; q.z += q.x * q.y; q.w += q.y * q.z;
      q ^= q >> vec4u(16u);
      q.x += q.y * q.w; q.y += q.z * q.x; q.z += q.x * q.y; q.w += q.y * q.z;
      return (vec4f(q >> vec4u(8u)) + 0.5) / 16777216.0;
    }
    /** Less light towards the corners, then the noise of counted light and of the readout. */
    @compute @workgroup_size(8, 8) fn sense(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= info.size)) { return; }
      let i = p.y * info.size.x + p.x;
      let off = (2.0 * vec2f(p.xy) + 1.0 - vec2f(info.size)) / f32(info.size.y) * info.tangent;
      let slant = 1.0 / (1.0 + dot(off, off));
      let light = max(source[i].rgb, vec3f(0.0)) * slant * slant * info.exposure;
      let a = chance(vec4u(p.xy, info.seed, 1u));
      let b = chance(vec4u(p.xy, info.seed, 2u));
      let normal = sqrt(-2.0 * log(a.xyz)) * cos(6.2831853 * b.xyz);
      into[i] = vec4f((light + normal * sqrt(info.slope.rgb * light + info.dark.rgb)) / info.exposure, 0.0);
    }`});
  const entry = (binding, type) => ({binding, visibility: GPUShaderStage.COMPUTE, buffer: {type}});
  const layout = device.createBindGroupLayout({entries: [entry(0, 'read-only-storage'), entry(1, 'storage'),
    entry(2, 'uniform'), entry(3, 'read-only-storage')]});
  const pipelineLayout = device.createPipelineLayout({bindGroupLayouts: [layout]});
  const pipelines = Object.fromEntries(['blur', 'even', 'pour', 'sense'].map(entryPoint =>
    [entryPoint, device.createComputePipeline({layout: pipelineLayout, compute: {module, entryPoint}})]));
  const info = device.createBuffer({size: 80, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST});
  const most = 4096, table = device.createBuffer({size: 4 * most, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST});

  /** Take the picture in `light` with the camera from `settings`. The result is in the first of three `spare` buffers. */
  return function take({light, spare: [out, one, two], width, height, fov, exposure, seed, camera}) {
    const {slope, floor, glare, blurPx} = camera;
    function run(what, source, into, {along = [1, 0], sigma, share = 1} = {}) {
      const steps = sigma === undefined ? [1] : weights(sigma), data = new DataView(new ArrayBuffer(80));
      if (steps.length > most) throw Error('The picture is too large for this blur');
      [width, height, ...along].forEach((v, i) => data.setUint32(4 * i, v, true));
      data.setInt32(16, steps.length - 1, true);
      data.setFloat32(20, share, true);
      data.setUint32(24, seed >>> 0, true);
      data.setFloat32(28, Math.tan(fov * Math.PI / 360), true);
      slope.forEach((v, i) => data.setFloat32(32 + 4 * i, v, true));
      floor.forEach((v, i) => data.setFloat32(48 + 4 * i, v, true));
      data.setFloat32(64, exposure, true);
      device.queue.writeBuffer(info, 0, data);
      device.queue.writeBuffer(table, 0, new Float32Array(steps));
      const encoder = device.createCommandEncoder(), pass = encoder.beginComputePass();
      pass.setPipeline(pipelines[what]);
      pass.setBindGroup(0, device.createBindGroup({layout,
        entries: [source, into, info, table].map((buffer, binding) => ({binding, resource: {buffer}}))}));
      if (what === 'even') pass.dispatchWorkgroups(Math.ceil((along[0] ? height : width) / 64));
      else pass.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
      pass.end();
      device.queue.submit([encoder.finish()]);
    }
    function empty(buffer) {
      const encoder = device.createCommandEncoder();
      encoder.clearBuffer(buffer);
      device.queue.submit([encoder.finish()]);
    }
    /** Add a share of the light to the result, blurred. */
    function soften(sigma, share) {
      run('blur', light, one, {sigma});
      run('blur', one, two, {sigma, along: [0, 1]});
      run('pour', two, out, {share});
    }
    // The lens. Light that is scattered is missing where it was going.
    empty(out);
    soften(blurPx, 1 - glare);
    for (const [share, sigma] of SPREAD) soften(sigma * height, glare * share);
    run('even', light, one);
    run('even', one, two, {along: [0, 1]});
    run('pour', two, out, {share: glare * VEIL});
    // The sensor.
    run('sense', out, one);
    empty(out);
    run('pour', one, out);
  };
}
