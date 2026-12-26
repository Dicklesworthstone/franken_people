// Brows and lashes in the live view. A hair narrower than a pixel is either drawn as a whole dot or missed, and in motion
// the dots crawl. So the live view keeps several versions of these hairs. In each, no hair is narrower than a given width,
// and what lies behind shows through it, so that it hides as much as before. The view shows the version whose narrowest
// hair is about a pixel wide. A photograph sums many pictures and needs none of this.
import * as T from 'three/webgpu';

/** Narrowest hair of each version in metres. The first keeps the true widths. */
export const WIDTHS = [0, 2e-4, 3e-4, 4.5e-4, 7e-4, 1.1e-3, 1.7e-3];
/** Hairs up to this length whose root lies this close to the middle of an eye are lashes or belong to a brow. */
const SHORT = .02, NEAR = .05;

/** First and last step of each strand. Points 2j and 2j+1 are the two sides of step j, and triangles join steps j and j+1. */
export function strands(index, points) {
  const steps = points >> 1, next = new Uint8Array(steps), out = [];
  for (let t = 0; t < index.count; t += 3) {
    const v = [index.getX(t), index.getX(t + 1), index.getX(t + 2)];
    const low = Math.min(...v) >> 1;
    if (Math.max(...v) >> 1 === low + 1) next[low] = 1;
  }
  for (let j = 0, from = 0; j < steps; j++) if (!next[j]) {
    if (j > from) out.push([from, j]);
    from = j + 1;
  }
  return out;
}

/** The only bone that moves these points, or -1. */
function carrier({skeleton, geometry: {attributes: {skinIndex, skinWeight}}}, points) {
  const found = new Set();
  for (const i of points) for (let k = 0; k < 4; k++) if (skinWeight.getComponent(i, k) > 0) found.add(skinIndex.getComponent(i, k));
  const [only = -1] = found;
  return found.size === 1 && skeleton.bones[only] ? only : -1;
}

/** Split brows and lashes off the hair of `root`. Gives a function that shows the version for a camera and a picture height
 * in pixels, or nothing when there is no such hair. Call it before the scene is first drawn.
 *
 * The renderer spreads light in skin only while no moving skin or hair in the scene can be seen through. A mesh that hangs
 * on one bone does not count. So hairs that follow several bones or change shape stay as they are. */
export function fineHair(root) {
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
  const versions = WIDTHS.map(() => []), a = new T.Vector3(), b = new T.Vector3(), c = new T.Vector3();
  let count = 0, middle;
  for (const node of hair) {
    const g = node.geometry, {position: at, normal, color: paint} = g.attributes, used = new Uint8Array(at.count);
    if (g.morphAttributes.position?.length) continue;
    let fine = 0;
    for (const [from, to] of strands(g.index, at.count)) {
      if (!inside(a.fromBufferAttribute(at, 2 * from))) continue;
      let long = 0;
      for (let j = from; j < to && long <= SHORT; j++) long += a.fromBufferAttribute(at, 2 * j).distanceTo(b.fromBufferAttribute(at, 2 * j + 2));
      if (long > SHORT) continue;
      fine++;
      used.fill(1, 2 * from, 2 * to + 2);
    }
    const keep = [], place = new Map();
    used.forEach((u, i) => { if (u) { place.set(i, keep.length); keep.push(i); } });
    const bone = fine && node.isSkinnedMesh ? carrier(node, keep) : 0;
    if (!fine || bone < 0) continue;
    count += fine;
    const [parent, move] = node.isSkinnedMesh ?
      [node.skeleton.bones[bone], node.skeleton.boneInverses[bone].clone().multiply(node.bindMatrix)] : [node.parent, node.matrix.clone()];
    const turn = new T.Matrix3().getNormalMatrix(move), split = [[], []];
    for (let t = 0; t < g.index.count; t++) { const i = g.index.getX(t); split[used[i]].push(used[i] ? place.get(i) : i); }
    g.setIndex(split[0]);
    node.visible = split[0].length > 0;
    const [own] = [node.material].flat(), thin = own.clone();
    thin.transparent = true;
    thin.depthWrite = false;
    middle ??= {parent, at: eyes.reduce((sum, e) => sum.add(e), new T.Vector3()).divideScalar(eyes.length).applyMatrix4(move)};
    WIDTHS.forEach((least, k) => {
      const position = new Float32Array(3 * keep.length), facing = position.slice(), colour = new Float32Array(4 * keep.length);
      for (let i = 0; i < keep.length; i += 2) {
        a.fromBufferAttribute(at, keep[i]).applyMatrix4(move);
        b.fromBufferAttribute(at, keep[i + 1]).applyMatrix4(move);
        const width = a.distanceTo(b), drawn = Math.max(width, least);
        // A tip runs out to a point. It keeps the direction of the step before it and gets fainter instead.
        if (width > 1e-6) c.copy(b).sub(a).divideScalar(width);
        if (drawn > width) {
          a.add(b).multiplyScalar(.5).addScaledVector(c, -drawn / 2);
          b.copy(a).addScaledVector(c, drawn);
        }
        a.toArray(position, 3 * i);
        b.toArray(position, 3 * i + 3);
        for (const e of [i, i + 1]) colour.set([...paint ? [paint.getX(keep[e]), paint.getY(keep[e]), paint.getZ(keep[e])] : [1, 1, 1], drawn > 0 ? width / drawn : 1], 4 * e);
      }
      keep.forEach((i, e) => a.fromBufferAttribute(normal, i).applyMatrix3(turn).normalize().toArray(facing, 3 * e));
      const small = new T.BufferGeometry();
      small.setAttribute('position', new T.BufferAttribute(position, 3));
      small.setAttribute('normal', new T.BufferAttribute(facing, 3));
      small.setAttribute('color', new T.BufferAttribute(colour, 4));
      small.setIndex(split[1]);
      const mesh = new T.Mesh(small, k ? thin : own);
      mesh.name = `${node.name} fine ${k}`;
      mesh.frustumCulled = mesh.visible = false;
      parent.add(mesh);
      versions[k].push(mesh);
    });
  }
  if (!count) return null;
  let shown = -1;
  /** How wide a pixel is at the eyes decides. */
  return function pick(camera, pixels) {
    middle.parent.updateWorldMatrix(true, false);
    camera.updateMatrixWorld();
    const deep = -a.copy(middle.at).applyMatrix4(middle.parent.matrixWorld).applyMatrix4(camera.matrixWorldInverse).z;
    const pixel = 2 * Math.max(deep, camera.near) * Math.tan(camera.fov * Math.PI / 360) / pixels;
    let k = WIDTHS.findIndex((w, n) => n > 0 && w >= pixel);
    if (k < 0) k = WIDTHS.length - 1;
    // Closer than this every hair is wider than a pixel by itself.
    if (pixel < 6e-5) k = 0;
    if (k !== shown) versions.forEach((list, n) => list.forEach(mesh => { mesh.visible = n === k; }));
    shown = k;
    return {version: k, pixel, width: WIDTHS[k], strands: count};
  };
}
