// Brows and lashes in the live view. A hair narrower than a pixel can wink in and out of sight as the camera moves.
// Keep one mesh with true widths for close study and one with wider, translucent hairs for the moving camera.
// A photograph sums many pictures and needs neither adjustment.
import * as T from 'three/webgpu';
import { eachHairTriangle } from './fibre.mjs';

/** For older meshes without a brow count, look for short hairs near the eyes. */
const SHORT = .02, NEAR = .05;
/** Hairs of a moving face are split into this many groups. The hairs of one group move nearly alike. */
const GROUPS = 48;

/** Light the strands of a hair mesh alike from both sides. Their normals point out of the skin, but the renderer turns them
 * round where it sees the back of a triangle. A strand seen from there would be black, and so would the outline of the head.
 * So each triangle gets a twin that faces the other way, and only fronts are drawn. */
export function bothSides({geometry, material}) {
  const {index} = geometry, all = [];
  eachHairTriangle(index, (i, j, k) => all.push(i, j, k, i, k, j));
  geometry.setIndex(all);
  material.side = T.FrontSide;
}

/** First and last step of each strand. Points 2j and 2j+1 are the two sides of step j, and triangles join steps j and j+1. */
export function strands(index, points) {
  const steps = points >> 1, next = new Uint8Array(steps), out = [];
  eachHairTriangle(index, (i, j, k) => {
    const low = Math.min(i, j, k) >> 1;
    if (Math.max(i, j, k) >> 1 === low + 1) next[low] = 1;
  });
  for (let j = 0, from = 0; j < steps; j++) if (!next[j]) {
    if (j > from) out.push([from, j]);
    from = j + 1;
  }
  return out;
}

/** The exporter writes scalp, brows, then lashes. Older mixed meshes predate the groom tag.
 * Count the six-step lashes from the end. A lid can omit a lash whose root did not land on skin.
 * For an acting face the scalp is separate, with zero brows. */
function firstFacialHair({userData: {part, groom, brows}, morphAttributes}, spans) {
  if (part !== 'hair' || brows === undefined) return null;
  if (!Number.isSafeInteger(brows) || brows < 0 || brows > spans.length) throw Error('Invalid brow count');
  if (groom && groom !== 'frankenpeople.groom/2') throw Error('Unknown scalp groom');
  const moving = morphAttributes.position?.length > 0;
  if (!moving && !brows) return spans.length;
  let first = spans.length;
  while (first && spans[first - 1][1] - spans[first - 1][0] === 5) first--;
  const start = first - brows;
  if (start < 0 || (moving && start)) throw Error('Unexpected strands before the brows');
  for (let i = start; i < first; i++) {
    const [from, to] = spans[i];
    if (to - from !== 4) throw Error('Unexpected brow strip');
  }
  return start;
}

/** The only bone that moves these points, or -1. */
function carrier({skeleton, geometry: {attributes: {skinIndex, skinWeight}}}, points) {
  const found = new Set();
  for (const i of points) for (let k = 0; k < 4; k++) if (skinWeight.getComponent(i, k) > 0) found.add(skinIndex.getComponent(i, k));
  const [only = -1] = found;
  return found.size === 1 && skeleton.bones[only] ? only : -1;
}

/** A group for each of `count` hairs, from the `size` numbers that say how each one moves. */
function alike(moves, size, count) {
  const far = (i, centre) => { let sum = 0; for (let n = 0; n < size; n++) sum += (moves[i * size + n] - centre[n]) ** 2; return sum; };
  const least = new Float64Array(count).fill(Infinity), group = new Uint8Array(count), centres = [];
  // Each new group starts at the hair that fits the groups so far least.
  for (let i = 0; centres.length < GROUPS && least[i] > 0; i = least.indexOf(least.reduce((m, v) => Math.max(m, v), 0))) {
    const centre = moves.slice(i * size, (i + 1) * size);
    for (let n = 0; n < count; n++) { const d = far(n, centre); if (d < least[n]) { least[n] = d; group[n] = centres.length; } }
    centres.push(centre);
  }
  for (let round = 0; round < 8; round++) {
    const total = new Float64Array(centres.length);
    centres.forEach(c => c.fill(0));
    for (let i = 0; i < count; i++) { total[group[i]]++; for (let n = 0; n < size; n++) centres[group[i]][n] += moves[i * size + n]; }
    centres.forEach((c, k) => { for (let n = 0; n < size; n++) c[n] /= total[k] || 1; });
    for (let i = 0; i < count; i++) {
      let best = Infinity;
      centres.forEach((c, k) => { if (!total[k]) return; const d = far(i, c); if (d < best) { best = d; group[i] = k; } });
    }
  }
  return group;
}

/** What a shape adds to the identity when these points follow it with one matrix: a least squares fit, which is held back
 * across directions in which the group is thinner than about a hundredth of a millimetre. */
function follow(points, at, shape) {
  const middle = new T.Vector3(), p = new T.Vector3(), reach = .005;
  for (const i of points) middle.add(p.fromBufferAttribute(at, i));
  middle.divideScalar(points.length);
  const square = new Float64Array(16), mixed = new Float64Array(16);
  for (const i of points) {
    p.fromBufferAttribute(at, i).sub(middle);
    const h = [p.x, p.y, p.z, reach], d = [shape.getX(i), shape.getY(i), shape.getZ(i)];
    for (let c = 0; c < 4; c++) for (let r = 0; r < 4; r++) { square[4 * c + r] += h[r] * h[c]; if (r < 3) mixed[4 * c + r] += d[r] * h[c]; }
  }
  for (const n of [0, 5, 10]) square[n] += 1e-10 * points.length;
  const local = new T.Matrix4().set(1, 0, 0, -middle.x, 0, 1, 0, -middle.y, 0, 0, 1, -middle.z, 0, 0, 0, reach);
  return new T.Matrix4().fromArray(mixed).multiply(new T.Matrix4().fromArray(square).invert()).multiply(local);
}

/** Use four vertices across each step. Each of the three bands keeps the winding of the whole ribbon.
 * Interpolate the original positions too. The studio measures the bounds before the first draw. */
function profileGeometry(strip) {
  const result = new T.BufferGeometry();
  for (const name of ['position', 'normal', 'color']) {
    const source = strip.attributes[name], n = source.itemSize;
    const values = new Float32Array(2 * n * source.count);
    for (let i = 0, j = 0; i < source.count; i += 2, j += 4 * n) {
      for (let k = 0; k < n; k++) {
        const left = source.getComponent(i, k), right = source.getComponent(i + 1, k);
        values[j + k] = left;
        values[j + n + k] = (2 * left + right) / 3;
        values[j + 2 * n + k] = (left + 2 * right) / 3;
        values[j + 3 * n + k] = right;
      }
    }
    result.setAttribute(name, new T.BufferAttribute(values, n));
  }
  const indices = [], band = i => 4 * (i >> 1) + (i & 1);
  eachHairTriangle(strip.index, (i, j, k) => {
    const a = band(i), b = band(j), c = band(k);
    indices.push(a, b, c, a + 1, b + 1, c + 1, a + 2, b + 2, c + 2);
  });
  result.setIndex(indices);
  return result;
}

/** Widen a step about its centre. A pixel subtends a different width at each depth, even along one hair.
 * On the single-sample raster, convolve the strip with a pixel-wide box across its width.
 * Four staggered samples use a flat strip five quarters of a pixel wide. */
function widen(mesh, steps, samples) {
  const stride = samples === 1 ? 4 : 2, minimum = samples === 1 ? 1 : 1.25;
  const {position, normal, color} = mesh.geometry.attributes;
  const frame = new T.Matrix4(), row = new T.Vector4(), last = new T.Vector4(0, 0, 0, 0);
  let widest = 0;
  return (camera, pitch) => {
    mesh.updateWorldMatrix(true, false);
    const m = frame.multiplyMatrices(camera.matrixWorldInverse, mesh.matrixWorld).elements;
    // The depth row alone determines the width. Panning sideways needs no new upload.
    row.set(m[2], m[6], m[10], m[14]).multiplyScalar(-minimum * pitch);
    if (last.equals(row)) return widest;
    last.copy(row);
    widest = 0;
    for (let i = 0, j = 0; i < position.count; i += stride, j += 7) {
      const x = steps[j], y = steps[j + 1], z = steps[j + 2], width = steps[j + 3];
      const least = Math.max(0, row.x * x + row.y * y + row.z * z + row.w);
      widest = Math.max(widest, least);
      const dx = steps[j + 4] / 2, dy = steps[j + 5] / 2, dz = steps[j + 6] / 2;
      if (samples === 1) {
        // The overlap between a strand and a pixel falls linearly from the inner corners to zero.
        // The integral of this trapezoid is the original strand width, even at a tip.
        const outer = width + least, inner = Math.abs(width - least);
        const peak = least > 0 ? Math.min(1, width / least) : 1;
        // The two sides catch different light. Keep the mean square tilt of the original strip
        // (1/3 of the edge tilt squared). For the sloping fraction s of the area, integrating
        // alpha times squared tilt gives (2+s)t² + 2st + s = 2 at inner tilt t = 1 − 2 × fraction.
        const s = least > 0 ? Math.min(width, least) / Math.max(width, least) : 0;
        const fraction = s / (2 + s);
        const data = normal.array;
        for (let k = 3 * i; k < 3 * i + 3; k++) {
          const tilt = (data[k + 9] - data[k]) * fraction;
          data[k + 3] = data[k] + tilt;
          data[k + 6] = data[k + 9] - tilt;
        }
        position.setXYZ(i, x - dx * outer, y - dy * outer, z - dz * outer);
        position.setXYZ(i + 1, x - dx * inner, y - dy * inner, z - dz * inner);
        position.setXYZ(i + 2, x + dx * inner, y + dy * inner, z + dz * inner);
        position.setXYZ(i + 3, x + dx * outer, y + dy * outer, z + dz * outer);
        color.setW(i, 0);
        color.setW(i + 1, peak);
        color.setW(i + 2, peak);
        color.setW(i + 3, 0);
      } else {
        const drawn = Math.max(width, least), alpha = drawn > 0 ? width / drawn : 1;
        position.setXYZ(i, x - dx * drawn, y - dy * drawn, z - dz * drawn);
        position.setXYZ(i + 1, x + dx * drawn, y + dy * drawn, z + dz * drawn);
        color.setW(i, alpha);
        color.setW(i + 1, alpha);
      }
    }
    if (samples === 1) normal.needsUpdate = true;
    position.needsUpdate = color.needsUpdate = true;
    return widest;
  };
}

/** Split brows and lashes off the hair of `root`. Gives a function that shows the version for a camera and a picture height
 * in pixels, or nothing when there is no such hair. Call it before the scene is first drawn.
 *
 * The renderer spreads light in skin only while no moving skin or hair in the scene can be seen through. A mesh that hangs
 * on one bone does not count. So hairs that change shape with a face are split into groups that move alike, and each group
 * follows the face with one matrix. Hairs that follow several bones stay as they are. */
export function fineHair(root, samples = 4) {
  if (samples !== 1 && samples !== 4) throw Error('Expected one or four samples per pixel');
  const hair = [], eyes = [];
  root.updateMatrixWorld(true);
  root.traverse(node => {
    if (!node.isMesh) return;
    const name = [node.material].flat()[0]?.name;
    if (name === 'Hair') hair.push(node);
    else if (name === 'Corneal film and sclera') {
      node.geometry.computeBoundingBox();
      eyes.push(node.geometry.boundingBox.getCenter(new T.Vector3()));
    }
  });
  if (!hair.length || !eyes.length) return null;
  const inside = p => eyes.some(e => e.distanceTo(p) < NEAR);
  const versions = [[], []], resize = [], moving = [], a = new T.Vector3(), b = new T.Vector3(), c = new T.Vector3();
  let count = 0, middle;
  for (const node of hair) {
    const g = node.geometry, {position: at, normal, color: paint} = g.attributes, used = new Uint8Array(at.count);
    const shapes = (g.morphAttributes.position ?? []).map((shape, slot) => ({shape, slot}))
      .filter(({shape}) => shape.array.some(v => v !== 0));
    if (shapes.length && !g.morphTargetsRelative) continue;
    const spans = strands(g.index, at.count), start = firstFacialHair(g, spans), fine = [];
    for (let i = start ?? 0; i < spans.length; i++) {
      const [from, to] = spans[i];
      if (start === null) {
        if (!inside(a.fromBufferAttribute(at, 2 * from))) continue;
        let long = 0;
        for (let j = from; j < to && long <= SHORT; j++) long += a.fromBufferAttribute(at, 2 * j).distanceTo(b.fromBufferAttribute(at, 2 * j + 2));
        if (long > SHORT) continue;
      }
      fine.push([from, to]);
      used.fill(1, 2 * from, 2 * to + 2);
    }
    const all = [];
    used.forEach((u, i) => { if (u) all.push(i); });
    const bone = fine.length && node.isSkinnedMesh ? carrier(node, all) : 0;
    if (!fine.length || bone < 0) continue;
    count += fine.length;
    const [parent, move] = node.isSkinnedMesh ?
      [node.skeleton.bones[bone], node.skeleton.boneInverses[bone].clone().multiply(node.bindMatrix)] : [node.parent, node.matrix.clone()];
    // Root and tip of a hair under each shape say how it moves. Where it is counts a little too.
    const size = 6 * shapes.length + 3, moves = new Float64Array(size * fine.length);
    if (shapes.length) fine.forEach(([from, to], n) => {
      shapes.forEach(({shape}, k) => [from, to].forEach((j, end) => a.fromBufferAttribute(shape, 2 * j).toArray(moves, n * size + 6 * k + 3 * end)));
      a.fromBufferAttribute(at, 2 * from).multiplyScalar(.05).toArray(moves, n * size + size - 3);
    });
    const group = shapes.length ? alike(moves, size, fine.length) : new Uint8Array(fine.length);
    const member = new Int16Array(at.count).fill(-1), parts = Array.from({length: Math.max(...group) + 1}, () => ({keep: [], index: []}));
    const place = new Uint32Array(at.count), rest = [];
    fine.forEach(([from, to], n) => {
      const {keep} = parts[group[n]];
      for (let i = 2 * from; i < 2 * to + 2; i++) { member[i] = group[n]; place[i] = keep.length; keep.push(i); }
    });
    eachHairTriangle(g.index, (i, j, k) => {
      if (member[i] < 0) rest.push(i, j, k);
      else parts[member[i]].index.push(place[i], place[j], place[k]);
    });
    g.setIndex(rest);
    node.visible = rest.length > 0;
    const turn = new T.Matrix3().getNormalMatrix(move), back = move.clone().invert();
    const [own] = [node.material].flat(), thin = own.clone();
    thin.transparent = true;
    thin.depthWrite = false;
    middle ??= {parent, at: eyes.reduce((sum, e) => sum.add(e), new T.Vector3()).divideScalar(eyes.length).applyMatrix4(move)};
    for (const {keep, index} of parts) if (keep.length) {
      const position = new Float32Array(3 * keep.length), facing = position.slice(), colour = new Float32Array(4 * keep.length);
      // Centre, true width and direction of each pair of vertices. Rebuild from these after every camera move.
      const steps = new Float64Array(7 * keep.length / 2);
      for (let i = 0, j = 0; i < keep.length; i += 2, j += 7) {
        a.fromBufferAttribute(at, keep[i]).applyMatrix4(move).toArray(position, 3 * i);
        b.fromBufferAttribute(at, keep[i + 1]).applyMatrix4(move).toArray(position, 3 * i + 3);
        const width = a.distanceTo(b);
        // A tip can run out to a point. Keep the direction of the step before it and let its alpha vanish.
        if (width > 1e-6) c.copy(b).sub(a).divideScalar(width);
        a.add(b).multiplyScalar(.5).toArray(steps, j);
        steps[j + 3] = width;
        c.toArray(steps, j + 4);
      }
      keep.forEach((i, e) => {
        a.fromBufferAttribute(normal, i).applyMatrix3(turn).normalize().toArray(facing, 3 * e);
        colour.set(paint ? [paint.getX(i), paint.getY(i), paint.getZ(i), 1] : [1, 1, 1, 1], 4 * e);
      });
      const small = new T.BufferGeometry();
      small.setAttribute('position', new T.BufferAttribute(position, 3));
      small.setAttribute('normal', new T.BufferAttribute(facing, 3));
      small.setAttribute('color', new T.BufferAttribute(colour, 4));
      small.setIndex(index);
      const meshes = [new T.Mesh(small, own), new T.Mesh(samples === 1 ? profileGeometry(small) : small.clone(), thin)];
      meshes.forEach((mesh, k) => {
        mesh.name = `${node.name} fine ${k}`;
        mesh.frustumCulled = mesh.visible = false;
        parent.add(mesh);
        versions[k].push(mesh);
      });
      resize.push(widen(meshes[1], steps, samples));
      if (!shapes.length) continue;
      // The studio measures bounds before the first draw. Include the parent's pose even for hidden copies.
      meshes.forEach(mesh => { mesh.matrixAutoUpdate = false; mesh.matrixWorldNeedsUpdate = true; });
      moving.push({node, meshes, move, back, steps: shapes.map(({shape, slot}) => ({slot, step: follow(keep, at, shape)}))});
    }
  }
  if (!count) return null;
  let shown = -1;
  const sum = new T.Matrix4();
  /** How wide a pixel is at the eyes decides. */
  return function pick(camera, pixels) {
    middle.parent.updateWorldMatrix(true, false);
    camera.updateMatrixWorld();
    const deep = -a.copy(middle.at).applyMatrix4(middle.parent.matrixWorld).applyMatrix4(camera.matrixWorldInverse).z;
    const pitch = 2 / (pixels * camera.projectionMatrix.elements[5]);
    const pixel = Math.max(deep, camera.near) * pitch;
    const k = pixel < 6e-5 ? 0 : 1;
    if (k !== shown) versions.forEach((list, n) => list.forEach(mesh => { mesh.visible = n === k; }));
    shown = k;
    for (const {node, meshes, move, back, steps} of moving) {
      sum.identity();
      for (const {slot, step} of steps) {
        const weight = node.morphTargetInfluences?.[slot] ?? 0;
        if (weight) step.elements.forEach((v, n) => { sum.elements[n] += weight * v; });
      }
      const mesh = meshes[k];
      mesh.matrix.copy(move).multiply(sum).multiply(back);
      mesh.matrixWorldNeedsUpdate = true;
    }
    let width = 0;
    if (k) for (const update of resize) width = Math.max(width, update(camera, pitch));
    return {version: k, pixel, width, strands: count, samples};
  };
}
