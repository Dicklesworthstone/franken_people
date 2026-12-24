// Light on hair. A strand is a tilted-scale cylinder of coloured glass. Its surface sends back a white streak, light that
// passes through comes out behind it coloured, and light that turns round inside comes back as a second, coloured streak.
// After Marschner and others (2003), with the lobes of d'Eon and others (2011) and Chiang and others (2016), which keep
// the energy. Light that crosses many strands is left to a matte share of the hair's own colour.
import * as T from 'three/webgpu';

const degrees = Math.PI / 180;
export const HAIR = {
  /** Refraction of keratin. */
  eta: 1.55,
  /** Tilt of the scales, and width of the white streak along the strand. */
  tilt: 3 * degrees, along: 7.5 * degrees,
  /** Roughness around the strand, from 0 to 1. */
  around: .3,
  /** How far hairs stray from the direction of their ribbon when it is shorter or longer than these lengths. Judged by eye. */
  short: [.012, .03], stray: [22 * degrees, 8 * degrees],
  /** Share of its colour that a mass of hair gives back after many turns inside. Judged by eye. */
  matte: .6,
  /** Width of a real hair, as in `HAIR_MM` of `portrait/hair.rs`. */
  width: 7.5e-5
};

/** Absorption of one strand radius, from the colour of a mass of hair (fit by Chiang and others, 2016). */
export function absorption(colour, around = HAIR.around) {
  const b = around, k = 5.969 - .215 * b + 2.532 * b ** 2 - 10.73 * b ** 3 + 5.574 * b ** 4 + .245 * b ** 5;
  return colour.map(c => (Math.log(Math.max(c, 1e-4)) / k) ** 2);
}

/** Share of the light on a strand, square to it, that comes out behind. */
export function passing(sigma, eta = HAIR.eta, steps = 64) {
  return sigma.map(s => {
    let sum = 0;
    for (let k = 0; k < steps; k++) {
      const h = (k + .5) / steps, c = Math.sqrt(1 - h * h), t = Math.sqrt(1 - (h / eta) ** 2);
      const f = (((eta * c - t) / (eta * c + t)) ** 2 + ((c - eta * t) / (c + eta * t)) ** 2) / 2;
      sum += (1 - f) ** 2 * Math.exp(-2 * s * t) / steps;
    }
    return sum;
  });
}

/** How many real hairs light has to cross in a ribbon. Drawn ribbons stand for a bundle of hairs as deep as it is wide. */
export function bundle(geometry) {
  const p = geometry.attributes.position, wide = [], a = new T.Vector3(), b = new T.Vector3();
  for (let i = 0; i + 1 < p.count; i += 2 * 97) wide.push(a.fromBufferAttribute(p, i).distanceTo(b.fromBufferAttribute(p, i + 1)));
  return Math.max(1, Math.PI / 4 * wide.sort((x, y) => x - y)[wide.length >> 1] / HAIR.width);
}

/** How far the hairs of a ribbon stray from its direction, as a share of a right angle. Short hairs of brow and lash cross more. */
export function strays(geometry) {
  const p = geometry.attributes.position, index = geometry.index, steps = p.count >> 1, long = new Float32Array(steps), next = new Uint8Array(steps);
  const a = new T.Vector3(), b = new T.Vector3(), out = new Float32Array(3 * p.count);
  for (let t = 0; t < index.count; t += 3) {
    const v = [index.getX(t), index.getX(t + 1), index.getX(t + 2)], low = Math.min(...v) >> 1, high = Math.max(...v) >> 1;
    if (high === low + 1) next[low] = 1;
  }
  for (let j = 0, from = 0, sum = 0; j < steps; j++) {
    if (next[j]) { sum += a.fromBufferAttribute(p, 2 * j).distanceTo(b.fromBufferAttribute(p, 2 * j + 2)); continue; }
    long.fill(sum, from, j + 1);
    from = j + 1;
    sum = 0;
  }
  const [few, many] = HAIR.short, [wild, neat] = HAIR.stray;
  for (let i = 0; i < p.count; i++) {
    const s = Math.min(1, Math.max(0, (long[i >> 1] - few) / (many - few)));
    out[3 * i] = 1;
    out[3 * i + 1] = (wild + (neat - wild) * s) / (Math.PI / 2);
  }
  return out;
}

/** Root to tip at every point of the ribbons in `geometry`, which hold two points for each step of a strand. */
export function tangents(geometry) {
  const p = geometry.attributes.position, index = geometry.index, n = p.count, out = new Float32Array(3 * n);
  const a = new T.Vector3(), b = new T.Vector3();
  // Every triangle joins steps k and k+1. Points 2j and 2j+1 are the two sides of step j.
  for (let t = 0; t < index.count; t += 3) {
    const v = [index.getX(t), index.getX(t + 1), index.getX(t + 2)], low = Math.min(...v) >> 1, high = Math.max(...v) >> 1;
    if (low === high) continue;
    a.fromBufferAttribute(p, 2 * low);
    b.fromBufferAttribute(p, 2 * high).sub(a);
    if (b.lengthSq() < 1e-16) continue;
    b.normalize();
    for (const i of [2 * low, 2 * low + 1, 2 * high, 2 * high + 1]) for (let k = 0; k < 3; k++) out[3 * i + k] += b.getComponent(k);
  }
  for (let i = 0; i < n; i++) {
    a.fromArray(out, 3 * i);
    if (a.lengthSq() < 1e-12) a.set(0, 1, 0);
    a.normalize().toArray(out, 3 * i);
  }
  return out;
}

/** The strands of a scene, drawn once with their direction as a colour and once in white, for the light that reaches them. */
export function createStrands(scene) {
  const matte = options => new T.MeshLambertMaterial({vertexColors: true, ...options});
  const hair = [], bodies = [], ways = new T.Scene(), covers = new Map();
  ways.background = new T.Color(0);
  // Faces of a ribbon show whichever side is near, and a renderer turns the normals of a back side. Draw both as fronts.
  function both(index) {
    const old = index.array, out = new Uint32Array(2 * old.length);
    out.set(old);
    for (let i = 0; i < old.length; i += 3) out.set([old[i], old[i + 2], old[i + 1]], old.length + i);
    return new T.BufferAttribute(out, 1);
  }
  function twin(node, geometry, material) {
    const mesh = new node.constructor(geometry, material);
    if (node.isSkinnedMesh) {
      mesh.skeleton = node.skeleton;
      mesh.bindMode = node.bindMode;
      mesh.bindMatrix = node.bindMatrix;
      mesh.bindMatrixInverse = node.bindMatrixInverse;
    }
    mesh.morphTargetInfluences = node.morphTargetInfluences;
    mesh.matrixWorld = node.matrixWorld;
    mesh.matrixAutoUpdate = mesh.matrixWorldAutoUpdate = mesh.frustumCulled = false;
    return mesh;
  }
  function strands(geometry, normal, colour) {
    const g = new T.BufferGeometry(), n = geometry.attributes.position.count;
    for (const key of ['position', 'skinIndex', 'skinWeight']) if (geometry.attributes[key]) g.setAttribute(key, geometry.attributes[key]);
    if (geometry.morphAttributes.position) {
      g.morphAttributes.position = geometry.morphAttributes.position;
      g.morphTargetsRelative = geometry.morphTargetsRelative;
    }
    g.setAttribute('normal', new T.BufferAttribute(normal, 3));
    g.setAttribute('color', new T.BufferAttribute(colour ?? new Float32Array(3 * n).fill(1), 3));
    g.setIndex(both(geometry.index));
    return g;
  }
  scene.traverseVisible(node => {
    if (!node.isMesh) return;
    if ([node.material].flat()[0]?.name === 'Hair') {
      const way = tangents(node.geometry);
      ways.add(twin(node, strands(node.geometry, way), matte({color: 0xffffff})));
      const plain = strands(node.geometry, new Float32Array(way.length), strays(node.geometry));
      // The joint that carries most of the hair.
      let main = 0;
      if (node.isSkinnedMesh) {
        const count = new Map(), {skinIndex} = node.geometry.attributes;
        for (let i = 0; i < skinIndex.count; i += 97) count.set(skinIndex.getX(i), (count.get(skinIndex.getX(i)) ?? 0) + 1);
        main = [...count].sort((a, b) => b[1] - a[1])[0][0];
      }
      hair.push({node, plain, main});
    } else {
      const {side} = [node.material].flat()[0];
      if (!covers.has(side)) {
        covers.set(side, matte({color: 0, vertexColors: false, side}));
        covers.get(side).shadowSide = T.FrontSide;
      }
      ways.add(twin(node, node.geometry, covers.get(side)));
      bodies.push([node, covers.get(side)]);
    }
  });
  for (const [color, ...axis] of [[0xff0000, 1, 0, 0], [0x00ff00, 0, 1, 0], [0x0000ff, 0, 0, 1]]) {
    const sky = new T.HemisphereLight(color, 0, Math.PI);
    sky.position.set(...axis);
    ways.add(sky);
  }
  // The renderer keeps the normals it was given, and takes seconds for a scene that it has not drawn before. So the white
  // strands face along an axis, in a scene for each of the six directions, made when the first lamp needs it.
  function whites(k) {
    const white = new T.Scene();
    white.background = new T.Color(0);
    for (const {node, plain} of hair) {
      const g = new T.BufferGeometry(), normal = new Float32Array(3 * plain.attributes.position.count);
      for (const key of Object.keys(plain.attributes)) g.setAttribute(key, plain.attributes[key]);
      for (let i = k >> 1; i < normal.length; i += 3) normal[i] = k % 2 ? -1 : 1;
      g.setAttribute('normal', new T.BufferAttribute(normal, 3));
      g.setIndex(plain.index);
      g.morphAttributes = plain.morphAttributes;
      g.morphTargetsRelative = plain.morphTargetsRelative;
      const mesh = twin(node, g, matte({color: new T.Color(1, 1, 0), emissive: new T.Color(0, 0, 1)}));
      mesh.castShadow = mesh.receiveShadow = true;
      white.add(mesh);
    }
    for (const [node, cover] of bodies) {
      const body = twin(node, node.geometry, cover);
      body.castShadow = node.castShadow;
      white.add(body);
    }
    return white;
  }
  const turn = new T.Matrix4(), way = new T.Vector3(), made = new Map();
  /** The white strands that face a lamp in the direction `to`, and the way they face. A scene in use is good enough up to 66 degrees. */
  function face(to) {
    const {node, main} = hair[0];
    turn.copy(node.matrixWorld);
    if (node.isSkinnedMesh) turn.multiplyMatrices(node.skeleton.bones[main].matrixWorld, node.skeleton.boneInverses[main]);
    const ways = [0, 1, 2, 3, 4, 5].map(k => {
      way.set(0, 0, 0).setComponent(k >> 1, k % 2 ? -1 : 1).transformDirection(turn);
      return {k, way: way.clone(), d: way.dot(to)};
    }).sort((a, b) => b.d - a.d);
    const {k, way: facing} = ways.find(({k, d}) => d > .4 && made.has(k)) ?? ways[0];
    if (!made.has(k)) made.set(k, whites(k));
    return {white: made.get(k), facing};
  }
  const colour = [0, 0, 0];
  let count = 0;
  for (const {node} of hair) {
    const c = node.geometry.attributes.color;
    if (!c) continue;
    for (let i = 0; i < c.count; i += 11, count++) { colour[0] += c.getX(i); colour[1] += c.getY(i); colour[2] += c.getZ(i); }
  }
  const mean = colour.map(c => c / Math.max(count, 1)), sigma = absorption(mean), through = passing(sigma);
  const deep = Math.max(1, ...hair.map(({node}) => bundle(node.geometry)));
  // The streaks take up to 13 percent of the light and the way through takes its share. The matte part gets no more than is left.
  const matted = mean.map((c, i) => Math.min(HAIR.matte, Math.max(0, .87 - through[i] ** deep) / Math.max(c, 1e-4)));
  return {hair, ways, face, matted: new T.Color(...matted), light: {deep, sigma, rest: through.map(a => a ** (deep - 1))}};
}

/** How much of the light on a strand leaves it towards the eye, in WGSL. All angles from the plane across the strand. */
export const lobes = /* wgsl */`
  const PI = 3.14159265;
  fn log_bessel(x: f32) -> f32 {
    if (x > 12.0) { return x + 0.5 * (-log(2.0 * PI) - log(x) + 1.0 / (8.0 * x)); }
    var sum = 1.0; var term = 1.0;
    for (var i = 1; i < 12; i++) { term *= x * x / (4.0 * f32(i * i)); sum += term; }
    return log(sum);
  }
  /** Spread along the strand. Its integral over all directions is one. */
  fn along(si: f32, ci: f32, so: f32, co: f32, v: f32) -> f32 {
    let a = ci * co / v; let b = si * so / v;
    if (v <= 0.1) { return exp(log_bessel(a) - b - 1.0 / v + 0.6931 + log(1.0 / (2.0 * v))); }
    return exp(log_bessel(a) - b) / (sinh(1.0 / v) * 2.0 * v);
  }
  /** Spread around the strand, a logistic curve cut off at half a turn. */
  fn around(x: f32, s: f32) -> f32 {
    let e = exp(-abs(x) / s); let cut = 1.0 / (1.0 + exp(-PI / s));
    return e / (s * (1.0 + e) * (1.0 + e)) / (2.0 * cut - 1.0);
  }
  fn fresnel(c: f32, eta: f32) -> f32 {
    let s2 = (1.0 - c * c) / (eta * eta);
    let t = sqrt(max(0.0, 1.0 - s2));
    let a = (eta * c - t) / (eta * c + t); let b = (c - eta * t) / (c + eta * t);
    return 0.5 * (a * a + b * b);
  }
  /** Share of the hairs that stray by \`stray\` radians which others do not hide, seen at a slant (Walter and others, 2007). */
  fn clear(s: f32, c: f32, stray: f32) -> f32 {
    let a = c / max(abs(s) * tan(stray) * 1.41421, 1e-4);
    if (a > 1.6) { return 1.0; }
    return (3.535 * a + 2.181 * a * a) / (1.0 + 2.276 * a + 2.577 * a * a);
  }
  /** Light leaving a strand along \`eye\` for light of strength one from \`lamp\`. \`way\` runs from root to tip. */
  fn fibre(way: vec3f, eye: vec3f, lamp: vec3f, sigma: vec3f, eta: f32, tilt: f32, v: f32, s: f32, rest: vec3f, deep: f32, stray: f32) -> vec3f {
    let so = clamp(dot(way, eye), -0.9999, 0.9999); let co = sqrt(1.0 - so * so);
    let si = clamp(dot(way, lamp), -0.9999, 0.9999); let ci = sqrt(1.0 - si * si);
    let phi = acos(clamp(dot(eye - so * way, lamp - si * way) / (co * ci), -1.0, 1.0));
    let bent = sqrt(eta * eta - so * so) / co;
    let ct = sqrt(1.0 - so * so / (eta * eta));
    var n = array<vec3f, 4>(vec3f(0.0), vec3f(0.0), vec3f(0.0), vec3f(0.0));
    const STEPS = 24;
    for (var k = 0; k < STEPS; k++) {
      // Rays that meet the strand at different heights across it.
      let h = (f32(k) + 0.5) / f32(STEPS) * 2.0 - 1.0;
      let go = asin(h); let gt = asin(h / bent);
      let through = exp(-sigma * 2.0 * cos(gt) / ct);
      let f = fresnel(co * cos(go), eta);
      var share = array<vec3f, 4>(vec3f(f), (1.0 - f) * (1.0 - f) * through, vec3f(0.0), vec3f(0.0));
      share[2] = share[1] * through * f;
      share[3] = share[2] * f * through / (1.0 - through * f);
      for (var p = 0; p < 3; p++) {
        var x = phi - (2.0 * f32(p) * gt - 2.0 * go + f32(p) * PI);
        x -= 2.0 * PI * round(x / (2.0 * PI));
        n[p] += share[p] * around(x, select(s, s * sqrt(deep), p == 1)) / f32(STEPS);
      }
      n[3] += share[3] / (2.0 * PI) / f32(STEPS);
    }
    // Hairs that lie side by side shade each other. What one throws sideways or back meets the next, except at the edge.
    let open = mix(1.0 / deep, 1.0, smoothstep(-0.35, 0.35, cos(phi))) * clear(so, co, stray) * clear(si, ci, stray);
    // The scales lean their faces to the root. That moves the white streak to the root and the others to the tip.
    let c2 = cos(2.0 * tilt); let s2 = sin(2.0 * tilt); let c1 = cos(tilt); let s1 = sin(tilt);
    let c4 = cos(4.0 * tilt); let s4 = sin(4.0 * tilt);
    return open * n[0] * along(si, ci, so * c2 + co * s2, abs(co * c2 - so * s2), v)
      + n[1] * rest * along(si, ci, so * c1 - co * s1, abs(co * c1 + so * s1), v / 4.0 * deep)
      + open * n[2] * along(si, ci, so * c4 - co * s4, abs(co * c4 + so * s4), 4.0 * v)
      + n[3] * along(si, ci, so, co, 4.0 * v);
  }`;

/** `headroom` is how much darker than the light it stands for the drawing of the white strands is. */
export function createComb(device, headroom) {
  const pipeline = device.createComputePipeline({layout: 'auto', compute: {entryPoint: 'comb', module: device.createShaderModule({code: /* wgsl */`
    ${lobes}
    struct View { eye: vec3f, pitch: f32, right: vec3f, distance: f32, up: vec3f, eta: f32, ahead: vec3f, tilt: f32,
      lamp: vec3f, along: f32, light: vec3f, around: f32, sigma: vec3f, deep: f32, facing: vec3f, pad: f32, rest: vec3f, pad2: f32 }
    @group(0) @binding(0) var<uniform> view: View;
    @group(0) @binding(1) var ways: texture_2d<f32>;
    @group(0) @binding(2) var lit: texture_2d<f32>;
    @group(0) @binding(3) var<storage, read_write> sum: array<vec4f>;
    @group(0) @binding(4) var<storage, read_write> shine: array<vec4f>;
    @compute @workgroup_size(8, 8) fn comb(@builtin(global_invocation_id) p: vec3u) {
      let size = textureDimensions(lit);
      if (any(p.xy >= size)) { return; }
      let seen = textureLoad(lit, p.xy, 0).rgb;
      let cover = seen.b * ${headroom.toFixed(1)};
      if (cover < 0.02 || seen.r <= 0.0) { return; }
      let turned = 2.0 * textureLoad(ways, p.xy, 0).rgb / cover - 1.0;
      if (dot(turned, turned) < 1e-3) { return; }
      let off = (vec2f(p.xy) + 0.5 - 0.5 * vec2f(size)) * view.pitch;
      let ray = view.ahead + off.x * view.right - off.y * view.up;
      let at = view.eye + view.distance * ray;
      let to = normalize(view.lamp - at);
      let stray = seen.g / seen.r * PI / 2.0;
      let f = fibre(normalize(turned), -normalize(ray), to, view.sigma, view.eta, view.tilt, view.along + stray * stray, view.around, view.rest, view.deep, stray);
      let light = vec4f(seen.r / max(dot(view.facing, to), 0.1) * PI * f * view.light, 0.0);
      // Light that skin must not spread, where a strand lies over it.
      sum[p.y * size.x + p.x] += light;
      shine[p.y * size.x + p.x] += light;
    }`})}});
  const view = device.createBuffer({size: 144, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST});
  const eye = new T.Vector3(), right = new T.Vector3(), up = new T.Vector3(), back = new T.Vector3();
  /** Add the light of one lamp. `piece` is the angular radius of the piece of lamp that it stands for. */
  return function comb({ways, lit, sum, shine, camera, lamp, light, weight, pitch, distance, sigma, piece, facing, rest, deep}) {
    camera.matrixWorld.extractBasis(right, up, back);
    eye.setFromMatrixPosition(camera.matrixWorld);
    device.queue.writeBuffer(view, 0, new Float32Array([...eye, pitch, ...right, distance, ...up, HAIR.eta, ...back.negate(), HAIR.tilt,
      ...lamp, HAIR.along ** 2 + piece ** 2 / 2, ...light.map(c => c * weight), .1 + .15 * HAIR.around, ...sigma, deep, ...facing, 0, ...rest, 0]));
    const encoder = device.createCommandEncoder(), pass = encoder.beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, device.createBindGroup({layout: pipeline.getBindGroupLayout(0),
      entries: [{buffer: view}, ways.createView(), lit.createView(), {buffer: sum}, {buffer: shine}].map((resource, binding) => ({binding, resource}))}));
    pass.dispatchWorkgroups(Math.ceil(lit.width / 8), Math.ceil(lit.height / 8));
    pass.end();
    device.queue.submit([encoder.finish()]);
  };
}
