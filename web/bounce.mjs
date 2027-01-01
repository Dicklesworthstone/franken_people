// Light that lands on skin, floor or wall goes on from there. This follows rays from the lamps to the places
// where they land. A photograph then puts a small matte lamp at each place (Keller, Instant Radiosity, 1997).
import * as T from 'three/webgpu';

const GROUP = 16;

/** Intersect the ray with the three slabs of a box before the closest hit so far. */
function intersects(bounds, offset, origin, inverse, far) {
  let near = 0;
  for (let a = 0; a < 3; a++) {
    const lo = bounds[offset + a] - origin[a], hi = bounds[offset + 3 + a] - origin[a];
    const inv = inverse[a];
    if (!Number.isFinite(inv)) {
      if (lo > 0 || hi < 0) return false;
      continue;
    }
    const s = lo * inv, t = hi * inv;
    near = Math.max(near, Math.min(s, t));
    far = Math.min(far, Math.max(s, t));
    if (near > far) return false;
  }
  return true;
}

/**
 * Vertices are already ordered along strips of skin. Box consecutive triangles, then
 * their neighbours. A miss skips a whole branch, a tie still goes to the earlier face.
 * Boxes are in visit order. For a leaf, the link stores the first index as -1 - i.
 */
function tree(at, index) {
  const count = Math.ceil(index.length / (3 * GROUP));
  // Each internal box has at least two children.
  const boxes = new Float32Array(12 * count), links = new Int32Array(2 * count);
  let size = 0;
  function box(begin, end) {
    const node = size++, offset = 6 * node;
    if (end - begin === 1) {
      const first = 3 * GROUP * begin, stop = Math.min(first + 3 * GROUP, index.length);
      links[node] = -1 - first;
      for (let a = 0; a < 3; a++) {
        let low = Infinity, high = -Infinity;
        for (let i = first; i < stop; i++) {
          const v = at[3 * index[i] + a];
          if (v < low) low = v;
          if (v > high) high = v;
        }
        boxes[offset + a] = low - 1e-6;
        boxes[offset + 3 + a] = high + 1e-6;
      }
      return;
    }
    const step = Math.ceil((end - begin) / 4);
    for (let b = begin; b < end; b += step) {
      const child = 6 * size;
      box(b, Math.min(b + step, end));
      for (let a = 0; a < 3; a++) {
        const low = boxes[child + a], high = boxes[child + a + 3];
        if (b === begin || low < boxes[offset + a]) boxes[offset + a] = low;
        if (b === begin || high > boxes[offset + a + 3]) boxes[offset + a + 3] = high;
      }
    }
    links[node] = size;
  }
  if (count) box(0, count);
  return {boxes, links, size};
}

/** Average colour of a texture, in linear light. */
function average(map) {
  if (!map?.image) return [1, 1, 1];
  const {data, width, height} = map.image, sum = [0, 0, 0], c = new T.Color();
  let pixels = data;
  if (!pixels) {
    const canvas = new OffscreenCanvas(64, 64), context = canvas.getContext('2d');
    context.drawImage(map.image, 0, 0, 64, 64);
    pixels = context.getImageData(0, 0, 64, 64).data;
  }
  const count = data ? width * height : 64 * 64;
  for (let i = 0; i < count; i++) {
    c.setRGB(pixels[4 * i] / 255, pixels[4 * i + 1] / 255, pixels[4 * i + 2] / 255, map.colorSpace || T.LinearSRGBColorSpace);
    c.toArray().forEach((v, k) => { sum[k] += v / count; });
  }
  return sum;
}

/**
 * Take every solid thing in `scene` that receives light, in the pose it has now.
 * Returns cast(from, along), which gives the first place that a ray meets from outside, or null:
 * the point, the normal of its triangle and the share of red, green and blue that it sends back.
 */
export function createTracer(scene, eyes) {
  const parts = [], p = new T.Vector3();
  // A mesh can stop receiving shadows between frames. Never leave
  // its last pose available to the reflection pass.
  if (eyes) for (const eye of eyes.values()) eye.at = null;
  scene.updateMatrixWorld(true);
  scene.traverse(mesh => {
    const m = mesh.material;
    // Strands are too thin to hit fairly, and a clear film passes light on.
    if (!mesh.isMesh || !mesh.receiveShadow || !m?.color || m.transparent || m.name === 'Hair') return;
    const {position, color} = mesh.geometry.attributes, at = new Float32Array(3 * position.count);
    for (let i = 0; i < position.count; i++) mesh.getVertexPosition(i, p).applyMatrix4(mesh.matrixWorld).toArray(at, 3 * i);
    const index = mesh.geometry.index?.array ?? Uint32Array.from({length: position.count}, (_, i) => i);
    const map = average(m.map), tint = m.color.toArray().map((v, k) => v * map[k]);
    // Share this snapshot with the receivers on a moving eye.
    const site = eyes?.get(mesh);
    if (site) Object.assign(site, {at, index});
    parts.push({at, index, ...tree(at, index), tint, color: m.vertexColors ? color : null, both: m.side === T.DoubleSide});
  });

  return function cast(from, along) {
    const o = from.toArray(), d = along.toArray(), over = d.map(v => 1 / v);
    let best = Infinity, hit = null;
    for (const part of parts) {
      const {at, index, boxes, links, size, both} = part;
      for (let b = 0; b < size;) {
        const link = links[b];
        if (!intersects(boxes, 6 * b, o, over, best)) {
          b = link < 0 ? b + 1 : link;
          continue;
        }
        b++;
        if (link >= 0) continue;
        const first = -1 - link, stop = Math.min(first + 3 * GROUP, index.length);
        for (let i = first; i < stop; i += 3) {
          const A = 3 * index[i], B = 3 * index[i + 1], C = 3 * index[i + 2];
          const ux = at[B] - at[A], uy = at[B + 1] - at[A + 1], uz = at[B + 2] - at[A + 2];
          const vx = at[C] - at[A], vy = at[C + 1] - at[A + 1], vz = at[C + 2] - at[A + 2];
          const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
          const facing = nx * d[0] + ny * d[1] + nz * d[2];
          // The side that is not drawn lets light through, as it does in the picture.
          if (facing === 0 || (facing > 0 && !both)) continue;
          const x = o[0] - at[A], y = o[1] - at[A + 1], z = o[2] - at[A + 2];
          const t = -(nx * x + ny * y + nz * z) / facing;
          if (!(t > 1e-5) || t >= best) continue;
          const qx = y * d[2] - z * d[1], qy = z * d[0] - x * d[2], qz = x * d[1] - y * d[0];
          const r = (vx * qx + vy * qy + vz * qz) / -facing, s = (ux * qx + uy * qy + uz * qz) / facing;
          if (r < 0 || s < 0 || r + s > 1) continue;
          best = t;
          hit = {part, i, r, s, normal: [nx, ny, nz], turn: facing > 0 ? -1 : 1};
        }
      }
    }
    if (!hit) return null;
    const {part: {index, color, tint}, i, r, s} = hit;
    const share = tint.map((v, k) => {
      if (!color) return v;
      const [a, b, c] = [0, 1, 2].map(j => color.getComponent(index[i + j], k));
      return v * (a + r * (b - a) + s * (c - a));
    });
    return {point: from.clone().addScaledVector(along, best), distance: best, share,
      normal: new T.Vector3(...hit.normal).normalize().multiplyScalar(hit.turn)};
  };
}

/**
 * Choose which of many places get a lamp. Most rays land on floor and wall, far from the skin that the picture shows.
 * There a few lamps do, but close to it each one draws its own edge. So a place comes up as often as it adds to the
 * error of the picture, judged at the points in `seen`, and carries the light of those left out for it.
 * The starting estimate is importance resampling (Talbot and others, 2005). Then fit those lamps to the
 * sampled receivers before occlusion. This last step trades unbiasedness for a less noisy approximation.
 *
 * Every place has {at, normal, color, limit, keep}: its light in red, green and blue, the distance below which it grows
 * no brighter, and a number from 0 to 1 that stays with its ray. Optional `halfWidth` is the radius of the
 * patch before imposing that minimum distance. Optional `footprint` puts a lower bound on that
 * radius when fitting the retained lamps. Optional `beam` holds the cosines at the outer and
 * inner edge of the projected cone. Keeping the number with the ray helps a lamp stay put as a film moves on
 * a little. Returns {index, odds, tint} for about `count` of them. Divide the light by the odds and multiply it by the
 * tint. Correct each colour for its total contribution to the sampled points, relative to the light at each point.
 */
export function choose(places, seen, count) {
  const bright = places.map(p => Math.max(...p.color));
  const given = (i, {point, normal: facing}, limit = places[i].limit) => {
    const {at, normal, beam} = places[i], light = bright[i];
    const x = point.x - at.x, y = point.y - at.y, z = point.z - at.z, square = x * x + y * y + z * z;
    const out = x * normal.x + y * normal.y + z * normal.z, into = -(x * facing.x + y * facing.y + z * facing.z);
    if (out <= 0 || into <= 0) return 0;
    const fall = light * into / Math.max(square, limit * limit);
    if (!beam) return fall * out / square;
    // A cosine describes the average over many cones. This ray has
    // already chosen its cone. Do not spend a near lamp on a receiver
    // which that particular cone will miss, even without occlusion.
    const d = Math.sqrt(square), cos = out / d;
    if (cos <= beam[0]) return 0;
    if (cos >= beam[1]) return fall / d;
    const t = (cos - beam[0]) / (beam[1] - beam[0]);
    return fall / d * t * t * (3 - 2 * t);
  };
  // The eye sees ratios. So an error counts against the light that its point gets from all places.
  const total = list => list.reduce((a, b) => a + b, 0);
  // Sum each lamp’s fraction of the light at the visible points. Keep a
  // column and the totals instead of a dense places × points matrix.
  const worth = new Float64Array(places.length), square = new Float64Array(places.length);
  const light = new Float64Array(seen.length), got = new Float64Array(places.length);
  for (let k = 0; k < seen.length; k++) {
    let lit = 0;
    for (let i = 0; i < places.length; i++) {
      got[i] = given(i, seen[k]);
      lit += got[i];
    }
    if (!lit) continue;
    light[k] = lit;
    for (let i = 0; i < places.length; i++) {
      const r = got[i] / lit;
      worth[i] += r;
      square[i] += r * got[i];
    }
  }
  // A broad fill and a small bright spot can have the same average
  // share. Give equal weight to that share and to the lamp's norm
  // across points, weighted by the inverse of the local illumination.
  const strength = square.map(Math.sqrt), normSum = total(strength) || 1;
  const near = total(worth) || 1, all = total(bright) || 1;
  // The points are only samples. So a fifth of the lamps goes by light alone.
  const wish = places.map((_, i) => .4 * (worth[i] / near + strength[i] / normSum)
    + .2 * bright[i] / all);
  // Nothing can come up more often than always. Share what that leaves over among the rest.
  let scale = places.length > count ? count : Infinity;
  for (let i = 0; i < 50 && scale < Infinity; i++) {
    const got = total(wish.map(w => Math.min(1, scale * w)));
    if (got >= count * (1 - 1e-9)) break;
    scale *= count / got;
  }
  const kept = places.map((p, index) => ({index, odds: scale < Infinity ? Math.min(1, scale * wish[index]) : 1}))
    .filter(({index, odds}) => places[index].keep < odds);
  // The proposal alone gives the right light on average across many
  // draws. Fit this particular draw to the light seen by the camera.
  // A rare lamp represents a larger patch once retained. Use that
  // patch's larger near limit for the estimate too. Keep one row per
  // lamp when they fit in 2 MiB, otherwise regenerate the same rows.
  const power = kept.map(() => 1);
  const covered = kept.map(({index, odds}) => worth[index] / odds);
  if (count < places.length && kept.length && seen.length) {
    const row = new Float64Array(seen.length), residual = new Float64Array(seen.length).fill(-1);
    const store = kept.length * row.byteLength <= 2 * 1024 * 1024;
    const fill = ({index, odds}) => {
      const {limit, halfWidth = 0, footprint = 0} = places[index];
      const reach = Math.max(limit, footprint, halfWidth / Math.sqrt(odds));
      for (let k = 0; k < row.length; k++) {
        row[k] = light[k] ? given(index, seen[k], reach) / light[k] / odds : 0;
      }
      return row;
    };
    const basis = kept.map((lamp, i) => {
      fill(lamp);
      let norm = 0;
      covered[i] = 0;
      for (let k = 0; k < row.length; k++) {
        residual[k] += row[k];
        covered[i] += row[k];
        norm += row[k] * row[k];
      }
      return {cache: store ? row.slice() : null, norm};
    });
    // Bounded coordinate descent on squared relative error. Penalize
    // departures from the sampled power, particularly for a lamp which
    // may be serving a surface we did not happen to sample.
    for (let sweep = 0; sweep < 6; sweep++) {
      for (let i = 0; i < kept.length; i++) {
        const {cache, norm} = basis[i];
        if (!norm) continue;
        const field = cache ?? fill(kept[i]);
        const penalty = .02 * norm + .01;
        let slope = penalty * (power[i] - 1);
        for (let k = 0; k < field.length; k++) slope += field[k] * residual[k];
        const next = Math.min(3, Math.max(.1, power[i] - slope / (norm + penalty)));
        for (let k = 0; k < field.length; k++) residual[k] += (next - power[i]) * field[k];
        power[i] = next;
      }
    }
  }
  const tint = [0, 1, 2].map(c => {
    const hue = i => bright[i] && places[i].color[c] / bright[i];
    const aimed = total(places.map((_, i) => worth[i] * hue(i)));
    const sent = total(kept.map(({index}, i) => power[i] * covered[i] * hue(index)));
    const factor = aimed / sent;
    return Number.isFinite(factor) ? factor : 1;
  });
  return kept.map((k, i) => ({...k, tint: tint.map(v => v * power[i])}));
}

// A lamp with a hard edge would draw that edge on whatever it lights. So its light fades from an angle with cosine c
// to one with cosine SOFT * c. This is how often each c must come up for the mean of many such lamps to be a cosine,
// which is how a matte surface shines. It follows from setting that mean equal to a cosine.
const SOFT = 3;
const edges = (() => {
  const k = 1 / ((SOFT ** 2 - 1) / 2 - SOFT * Math.log(SOFT)), size = 1024, sums = [0];
  for (let i = 0; i < size; i++) {
    const c = (i + .5) / size, v = SOFT * c, e = 1 - c;
    const value = (SOFT + 1) * (v - 1) - (v * v - 1) / 2 - SOFT * Math.log(v);
    const slope = SOFT * (SOFT + 1 - v - SOFT / v), bend = SOFT ** 2 * (SOFT / v ** 2 - 1);
    sums.push(sums[i] + k * (v < 1 ? (SOFT - 1) ** 3 : e * e * bend + 2 * e * slope + 2 * value) / 6 / size);
  }
  return sums;
})();

/** Cosines of the outer and inner edge of one soft cone. Even numbers `t` from 0 to 1 give cones that add up to a cosine. */
export function cone(t) {
  const size = edges.length - 1, mark = t * edges[size];
  let low = 0, high = size;
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (edges[middle] <= mark) low = middle; else high = middle;
  }
  const outer = (low + (mark - edges[low]) / (edges[high] - edges[low])) / size;
  return [outer, Math.min(1, SOFT * outer)];
}

/** Cosines of the cone we can actually project. Clamp the inner edge
 * too. This raw projection can lose its penumbra when cropped. */
export function projectedCone(edge) {
  const [outer, inner] = cone(edge);
  const rim = Math.max(Math.cos(1.5), Math.min(Math.cos(.02), outer));
  return [rim, Math.max(rim, inner)];
}

/** A shadow map clips both edges of a wide cone to the same angle.
 * Keep the original ratio of their cosines when the outer edge moves.
 * The integral of smoothstep over its ramp is half the ramp width.
 * Thus a cone with edge cosines a and b subtends π(2 − a − b) weighted
 * steradians. Preserve this power in both the estimate and the draw. */
export function reflectedCone(edge) {
  const beam = projectedCone(edge);
  const [outer] = beam;
  if (outer > Math.cos(1.5) && outer < Math.cos(.02)) return {beam, gain: 1};
  const [a, b] = cone(edge), inner = Math.min(1, SOFT * outer);
  return {beam: [outer, inner], gain: (2 - a - b) / (2 - outer - inner)};
}

/** A direction inside a cone about `axis`, spread evenly over its solid angle. */
export function within(axis, cosine, u, v) {
  const y = 1 - u * (1 - cosine), r = Math.sqrt(Math.max(0, 1 - y * y)), a = 2 * Math.PI * v;
  const side = new T.Vector3(...(Math.abs(axis.y) < .9 ? [0, 1, 0] : [1, 0, 0])).cross(axis).normalize();
  return axis.clone().multiplyScalar(y).addScaledVector(side, r * Math.cos(a))
    .addScaledVector(axis.clone().cross(side), r * Math.sin(a));
}

/** Irradiance divided by pi on the visible side of the globe and its wet margins.
 * A forward sample can stand in for a large patch of skin a few mm
 * from the eye. A single hit then dominates a turn. Instead start on
 * the receiver and look for nearby surfaces in cosine-weighted directions.
 * Work on the same posed triangles that cast() uses for shadows. */
export function eyeSamples({at, index, uv}, camera, cast, sample, paths, illuminate) {
  if (!at) return [];
  // The paired chart can be outside the view on a tight close-up.
  // Only skip a whole surface beyond one plane. Allow a wide margin
  // for the lens, jitter and shutter. Do not trim a partly visible eye.
  if (camera.isPerspectiveCamera) {
    const p = new T.Vector3();
    const slope = 2 * Math.tan(camera.fov * Math.PI / 360);
    let outside = 31;
    for (let i = 0; outside && i < at.length; i += 3) {
      p.fromArray(at, i).applyMatrix4(camera.matrixWorldInverse);
      const h = -p.z * slope, w = h * camera.aspect;
      outside &= (p.z >= 0 ? 16 : 0) | (p.x < -w ? 8 : 0) | (p.x > w ? 4 : 0)
        | (p.y < -h ? 2 : 0) | (p.y > h ? 1 : 0);
    }
    if (outside) return [];
  }
  const normals = new Float32Array(at.length);
  const a = new T.Vector3(), b = new T.Vector3(), p = new T.Vector3();
  for (let i = 0; i < index.length; i += 3) {
    p.fromArray(at, 3 * index[i]);
    a.fromArray(at, 3 * index[i + 1]).sub(p);
    b.fromArray(at, 3 * index[i + 2]).sub(p);
    a.cross(b);
    for (let j = i; j < i + 3; j++) {
      const k = 3 * index[j];
      normals[k] += a.x;
      normals[k + 1] += a.y;
      normals[k + 2] += a.z;
    }
  }
  const sites = [];
  // Follow material sites rather than screen pixels. Keep the same
  // sequence at each as lids and bones move, even when another is hidden.
  for (let i = 0; i < uv.count; i += 7) {
    p.fromArray(at, 3 * i);
    a.fromArray(normals, 3 * i).normalize();
    b.subVectors(p, camera.position);
    if (a.dot(b) >= 0) continue;
    // Test from outside. A cast starting under the lid can pass
    // through its back face. Allow 60 microns at a shared vertex.
    const near = b.length() - .00006;
    if ((cast(camera.position, b.normalize())?.distance ?? Infinity) < near) continue;
    const sum = [0, 0, 0];
    for (let j = 0; j < paths; j++) {
      const [u, v, x, y, select] = sample(8192 * i + j);
      const hit = cast(p, within(a, 0, 1 - Math.sqrt(u), v));
      if (hit) illuminate(hit, x, y, select, sum);
    }
    sites.push([uv.getX(i), uv.getY(i), ...sum.map(c => c / paths)]);
  }
  return sites;
}
