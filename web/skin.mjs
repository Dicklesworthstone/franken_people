// Light that enters skin comes out again a little way off, red the farthest. So the edge of a shadow turns
// soft and red, and pores hardly show except in the shine. This spreads the light in a finished photograph.
// Light that skin gets from a surface nearby comes from few lamps, each with an edge of its own. That is evened out here too.
import * as T from 'three/webgpu';

/** How far red, green and blue spread, in metres: the d of Burley's profile. Light leaves 2.5 d away on average.
 * Found by scripts/skin_light.py, which walks photons through skin. */
export const SPREAD = [.51e-3, .23e-3, .18e-3];

/**
 * Two plain scenes with everything in `scene`, in whatever pose it takes. `colour` shows the skin's own colour
 * and nothing else. `place` has skin in red and green on black, and its fog takes the green away with distance.
 * What is not made of `skins` hides whatever lies behind it.
 */
export function createCoats(scene, skins) {
  // Only lit materials will do. FrankenThreeD draws unlit ones another way, and from then on it also draws
  // everything else that shares their vertices that way, without its shadows.
  const matte = options => new T.MeshStandardMaterial({roughness: 1, ...options});
  // The near wall of the studio shows only from inside. It must not hide the person here either.
  const covers = new Map();
  function cover(node) {
    const {side} = [node.material].flat()[0];
    if (!covers.has(side)) covers.set(side, matte({color: 0, fog: false, side}));
    return covers.get(side);
  }
  function twin(paint) {
    const root = new T.Scene(), coats = new Map(skins.map(m => [m, paint(m)]));
    root.background = new T.Color(0);
    // The renderer adds a studio of its own to a scene without light, and to one with more than this.
    root.add(new T.AmbientLight(0xffffff, .08));
    scene.traverse(node => {
      if (!node.isMesh) return;
      const mesh = new node.constructor(node.geometry, coats.get(node.material) ?? cover(node));
      if (node.isSkinnedMesh) {
        mesh.skeleton = node.skeleton;
        mesh.bindMode = node.bindMode;
        mesh.bindMatrix = node.bindMatrix;
        mesh.bindMatrixInverse = node.bindMatrixInverse;
      }
      mesh.morphTargetInfluences = node.morphTargetInfluences;
      mesh.matrixWorld = node.matrixWorld;
      mesh.matrixAutoUpdate = mesh.matrixWorldAutoUpdate = mesh.frustumCulled = false;
      mesh.visible = node.visible;
      root.add(mesh);
    });
    return root;
  }
  const colour = twin(m => matte({color: m.color, map: m.map, vertexColors: m.vertexColors, side: m.side}));
  const place = twin(m => matte({color: 0, emissive: new T.Color(1, 1, 0), side: m.side}));
  place.fog = new T.Fog(new T.Color(1, 0, 0));
  return {colour, place};
}

export function createSkin(device) {
  const module = device.createShaderModule({code: /* wgsl */`
    struct View { size: vec2u, pitch: f32, near: f32, far: f32, reach: f32 }
    @group(0) @binding(0) var<uniform> view: View;
    @group(0) @binding(1) var<storage, read> light: array<vec4f>;
    @group(0) @binding(2) var<storage, read> shine: array<vec4f>;
    @group(0) @binding(3) var<storage, read> colour: array<vec4f>;
    @group(0) @binding(4) var<storage, read> place: array<vec4f>;
    @group(0) @binding(5) var<storage, read_write> result: array<vec4f>;
    const SAMPLES = 480;
    const d = vec3f(${SPREAD.map(v => v * 1e3).join()});

    /** Distance from the camera in millimetres, from the green that linear fog has left. */
    fn away(i: u32) -> f32 {
      let fog = 1.0 - clamp(place[i].y / place[i].x, 0.0, 1.0);
      return 1e3 * mix(view.near, view.far, 0.5 - sin(asin(1.0 - 2.0 * fog) / 3.0));
    }
    /** Burley's profile without its constant factor. */
    fn profile(r: f32) -> vec3f { return (exp(-r / d) + exp(-r / (3.0 * d))) / (d * max(r, 1e-4)); }

    @compute @workgroup_size(8, 8) fn spread(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= view.size)) { return; }
      let i = p.y * view.size.x + p.x;
      if (place[i].x < 1e-3) { result[i] = light[i]; return; }
      let z = away(i);
      let pitch = view.pitch * z;
      let turn = 6.2831853 * fract(52.9829189 * fract(dot(vec2f(p.xy), vec2f(0.06711056, 0.00583715))));
      var lit = vec3f(0.0);
      var skin = vec3f(0.0);
      for (var k = 0; k < SAMPLES; k++) {
        // One radius in three follows each colour, by inverting the share of light inside it.
        let u = 1.0 - (f32(k / 3) + 0.5) / f32(SAMPLES / 3);
        let g = pow(1.0 + 4.0 * u * (2.0 * u + sqrt(1.0 + 4.0 * u * u)), 1.0 / 3.0);
        let r = 3.0 * d[k % 3] * log((1.0 + g + 1.0 / g) / (4.0 * u));
        let angle = 2.3999632 * f32(k) + turn;
        let q = vec2i(floor(vec2f(p.xy) + 0.5 + r / pitch * vec2f(cos(angle), sin(angle))));
        if (any(q < vec2i(0)) || any(q >= vec2i(view.size))) { continue; }
        let j = u32(q.y) * view.size.x + u32(q.x);
        if (place[j].x < 1e-3) { continue; }
        // Skin that is near in the picture but not in depth is far away through the body.
        let weight = profile(length(vec2f(r, away(j) - z))) / dot(profile(r), vec3f(1.0 / 3.0));
        lit += weight * (light[j].rgb - shine[j].rgb);
        skin += weight * colour[j].rgb;
      }
      result[i] = vec4f(shine[i].rgb + colour[i].rgb * lit / max(skin, vec3f(1e-9)), 0.0);
    }

    /** How fast the skin at p falls away along one side of the picture, from the neighbour nearer in depth. */
    fn slope(p: vec2i, step: vec2i, z: f32, pitch: f32) -> f32 {
      var least = 1e9;
      var found = 0.0;
      for (var s = -1; s <= 1; s += 2) {
        let q = p + s * step;
        if (any(q < vec2i(0)) || any(q >= vec2i(view.size))) { continue; }
        let j = u32(q.y) * view.size.x + u32(q.x);
        if (place[j].x < 1e-3) { continue; }
        let fall = away(j) - z;
        if (abs(fall) < least) { least = abs(fall); found = f32(s) * fall / (f32(step.x + step.y) * pitch); }
      }
      return found;
    }
    /** The mean light on the skin around each point, before the skin gives it its colour. */
    @compute @workgroup_size(8, 8) fn even(@builtin(global_invocation_id) p: vec3u) {
      if (any(p.xy >= view.size)) { return; }
      let i = p.y * view.size.x + p.x;
      if (place[i].x < 1e-3) { result[i] = light[i]; return; }
      let z = away(i);
      let pitch = view.pitch * z;
      // The haze is coarse, so measure the slope over some millimetres.
      let far = clamp(i32(8.0 / pitch), 2, 64);
      let tilt = vec2f(slope(vec2i(p.xy), vec2i(far, 0), z, pitch), slope(vec2i(p.xy), vec2i(0, far), z, pitch));
      let turn = 6.2831853 * fract(52.9829189 * fract(dot(vec2f(p.xy), vec2f(0.06711056, 0.00583715))));
      var lit = vec3f(0.0);
      var skin = vec3f(0.0);
      for (var k = 0; k < SAMPLES; k++) {
        let r = view.reach * sqrt(-2.0 * log(1.0 - (f32(k) + 0.5) / f32(SAMPLES)));
        let angle = 2.3999632 * f32(k) + turn;
        let to = r * vec2f(cos(angle), sin(angle));
        let q = vec2i(floor(vec2f(p.xy) + 0.5 + to / pitch));
        if (any(q < vec2i(0)) || any(q >= vec2i(view.size))) { continue; }
        let j = u32(q.y) * view.size.x + u32(q.x);
        if (place[j].x < 1e-3) { continue; }
        // Skin that leaves the plane of this place faces another way or belongs to another part of the body.
        let off = (away(j) - z - dot(tilt, to)) / (0.3 * view.reach);
        let weight = exp(-0.5 * off * off);
        lit += weight * (light[j].rgb - shine[j].rgb);
        skin += weight * colour[j].rgb;
      }
      result[i] = vec4f(shine[i].rgb + colour[i].rgb * lit / max(skin, vec3f(1e-9)), 0.0);
    }`});
  const [spread, even] = ['spread', 'even'].map(entryPoint =>
    device.createComputePipeline({layout: 'auto', compute: {module, entryPoint}}));
  const view = device.createBuffer({size: 24, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST});

  /**
   * Spread the light that is not `shine` and leave the sum in `light`. All four buffers hold one vec4f for a pixel.
   * `pitch` is the width of a pixel at a distance of one metre, `near` and `far` are the ends of the haze.
   * With a `reach` in metres, take the mean light within about that distance on the same piece of skin instead.
   */
  return function spreadLight({light, shine, colour, place, width, height, pitch, near, far, reach = 0}) {
    const data = new DataView(new ArrayBuffer(24));
    data.setUint32(0, width, true);
    data.setUint32(4, height, true);
    const pipeline = reach ? even : spread;
    [pitch, near, far, 1e3 * reach].forEach((v, i) => data.setFloat32(8 + 4 * i, v, true));
    device.queue.writeBuffer(view, 0, data);
    const result = device.createBuffer({size: light.size, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_SRC});
    const encoder = device.createCommandEncoder(), pass = encoder.beginComputePass();
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, device.createBindGroup({layout: pipeline.getBindGroupLayout(0),
      entries: [view, light, shine, colour, place, result].map((buffer, binding) => ({binding, resource: {buffer}}))}));
    pass.dispatchWorkgroups(Math.ceil(width / 8), Math.ceil(height / 8));
    pass.end();
    encoder.copyBufferToBuffer(result, 0, light, 0, light.size);
    device.queue.submit([encoder.finish()]);
    result.destroy();
  };
}
