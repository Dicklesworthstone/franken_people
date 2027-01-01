"""Measure both hands in a grip that closes and opens again.

blender -b --factory-startup --python-exit-code 4 -P scripts/check_fingers.py -- animation.glb
Use a whole person exported with finger-motion.json or fist-motion.json.
Pass --matte before the paths only for the neutral inspection surface,
which has no separate nail material. All positions are in glTF
coordinates, scaled to millimetres. These are geometric checks at the keys and
midpoints. They cannot establish a continuous collision bound or a contact force.
"""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_motion_surface import Export, intersections, motion_samples


def flexion(rotations):
    """Largest local rotation from the first key, and the return towards it."""
    rotations = np.asarray(rotations)
    if (rotations.ndim != 2 or rotations.shape[1] != 4 or len(rotations) < 3 or
            not np.isfinite(rotations).all()):
        raise ValueError("need three or more finite joint rotations")
    norm = np.linalg.norm(rotations, axis=1)
    if not np.allclose(norm, 1., rtol=1e-5, atol=1e-6):
        raise ValueError("expected unit quaternions")
    q = rotations / norm[:, None]
    # Both signs of a quaternion describe the same orientation.
    angle = 2 * np.degrees(np.arccos(np.clip(np.abs(q @ q[0]), 0., 1.)))
    peak = int(np.argmax(angle))
    return dict(peak_key=peak, change_deg=float(angle[peak]), end_deg=float(angle[-1]))


def paired_faces(faces, interior):
    """Two faces at every interior edge, in opposite winding order."""
    edges = np.concatenate([faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]])
    owners = np.tile(np.arange(len(faces)), 3)
    edge, back, counts = np.unique(np.sort(edges, axis=1), axis=0,
                                   return_inverse=True, return_counts=True)
    if np.any(counts > 2) or np.any(edge[:, 0] == edge[:, 1]):
        raise ValueError('nonmanifold hand')
    # A single neighbour is possible at the artificial cut across
    # the forearm. All faces touching a hand vertex were included.
    if interior[edge[counts == 1]].any():
        raise ValueError('open edge in hand')
    order = np.argsort(back.ravel(), kind='stable')
    last = np.cumsum(counts)[counts == 2] - 1
    a, b = order[last-1], order[last]
    if not np.array_equal(edges[a], edges[b, ::-1]):
        raise ValueError('inconsistent winding on hand')
    return edge[counts == 2], owners[a], owners[b]


def normals(points, faces):
    a, b, c = points[faces].transpose(1, 0, 2)
    n = np.cross(b-a, c-a)
    twice = np.linalg.norm(n, axis=1)
    if not np.isfinite(twice).all() or np.any(twice <= 0):
        raise ValueError('collapsed hand triangle')
    return n / twice[:, None], twice / 2


def diameter(traces, u, v, s, at):
    """Span in two directions of the line segments cut by one plane."""
    i, j = traces[(s[traces[:, 0]] <= at) & (s[traces[:, 1]] > at)].T
    if len(i) <= 8:
        raise ValueError('incomplete section')
    a = (at - s[i]) / (s[j] - s[i])
    width = [float(np.ptp(x[i] * (1-a) + x[j] * a)) for x in [u, v]]
    if not all(np.isfinite(d) and d > 0 for d in width):
        raise ValueError('collapsed section')
    return width


def field(joints, names, which):
    """Mark only triangles for which the exported hand has an influence."""
    return np.array([name.endswith('.' + which) and
                     name.startswith(('finger', 'metacarpal', 'wrist')) for name in names])[joints]


def turned_over(rest, posed, faces, turns, indices, weights):
    """Compare against the rest normal rotated with all three skin rows."""
    carried = np.einsum('ijklm,ijk,im->il', turns[indices[faces]], weights[faces], rest)
    return int(np.sum(np.einsum('ij,ij->i', carried, posed) <= 0))


def require_matte(doc):
    body, = [m for m in doc['meshes'] if m['name'] == 'body']
    primitive, = body['primitives']
    index = primitive.get('material')
    if type(index) is not int or not 0 <= index < len(doc['materials']):
        raise ValueError('expected an explicit inspection material')
    material = doc['materials'][index]
    if material.get('name') != 'Neutral anatomical inspection' or any(
            m['name'] == 'nails' for m in doc['meshes']):
        raise ValueError('expected one matte hand surface with no nail draw')


class Hands:
    def __init__(self, glb, *, matte=False):
        if not __debug__:
            raise ValueError('run without -O to enable consistency checks')
        skin = Export(glb, shared_meshes=['body'])
        self.draws = [skin]
        self.matte = matte
        if matte:
            require_matte(skin.doc)
        else:
            if not any(m['name'] == 'nails' for m in skin.doc['meshes']):
                raise ValueError('missing nails. Use --matte only for the neutral inspection surface')
            nails = Export(glb, shared_meshes=['nails'], blob=skin.blob)
            if not (np.array_equal(skin.times, nails.times) and np.array_equal(skin.binds, nails.binds)):
                raise ValueError('different key times or rig on nails and hand')
            self.draws.append(nails)
        self.model = skin
        self.names = [skin.nodes[k]['name'] for k in skin.joints]
        self.rest = np.linalg.inv(skin.binds)[:, :3, 3] * 1000
        indices = np.vstack([part.indices for part in self.draws])
        weights = np.vstack([part.weights for part in self.draws])
        vertices = np.vstack([part.vertices for part in self.draws])
        faces = skin.faces if matte else np.vstack((skin.faces, nails.faces + len(skin.vertices)))
        selected = np.any((field(indices, self.names, 'L') | field(indices, self.names, 'R')) &
                          (weights > 0), axis=1)
        keep = selected[faces].any(axis=1)
        self.plate = (np.arange(len(faces)) >= len(skin.faces))[keep]
        used, local = np.unique(faces[keep].ravel(), return_inverse=True)
        # Texture islands and nail boundaries have duplicate vertices. Only
        # join exact position matches with the same rigging on both draws.
        p, first, shared = np.unique(vertices[used], axis=0, return_index=True, return_inverse=True)
        shared = shared.ravel()
        for values in (weights[used], indices[used]):
            if not np.array_equal(values, values[first][shared]):
                raise ValueError('a split vertex has two weights')
        self.used = used
        self.first = first
        self.shared = shared
        self.indices = indices[used[first]]
        self.weights = weights[used[first]]
        self.points = p * 1000
        self.faces = shared[local].reshape(-1, 3)
        self.triangles = self.faces.tolist()
        self.rest_normals, self.area = normals(self.points, self.faces)
        self.owner = np.array([self.owner_of(i) for i in range(len(self.names))])
        strongest = self.indices[np.arange(len(self.indices)), self.weights.argmax(axis=1)]
        self.regions = self.owner[strongest[self.faces]].reshape(-1, 3)
        self.regions = np.sort(self.regions, axis=1)[:, 1]
        self.bounds = {}
        self.motion = {}
        if not np.isfinite(skin.times).all() or len(skin.times) < 3 or np.any(np.diff(skin.times) <= 0):
            raise ValueError('need three or more increasing keys')
        self.digits = [self.section(side, digit) for side in 'LR' for digit in range(1, 6)]
        edge, a, b = paired_faces(self.faces, selected[used[first]])
        # Interior edges between the two knuckles on a finger, plus
        # half a phalanx either way. Leave out the nail and its rim.
        self.folds = {}
        for name, band in self.bounds.items():
            mask = (band[edge].all(axis=1) & (self.regions[a] == name) &
                    (self.regions[b] == name) & ~self.plate[a] & ~self.plate[b])
            if not mask.any():
                raise ValueError('missing joint band ' + name)
            self.folds[name] = a[mask], b[mask]
        # Check a web against its own transformed normals, independently
        # of changes in area. The thumb and wrist can carry it together.
        self.web = {}
        for side in 'LR':
            members = [self.names.index(n + '.' + side) for n in
                       ('wrist', 'finger1-1', 'finger1-2', 'finger1-3')]
            self.web[side] = np.flatnonzero(np.isin(strongest[self.faces], members).all(axis=1))
            if not len(self.web[side]):
                raise ValueError('no thumb web for ' + side)

    def owner_of(self, i):
        name = self.names[i]
        return name.split('.')[1] + (name[6] if name.startswith('finger') else 'p') if '.' in name else name

    def section(self, side, digit):
        name = side + str(digit)
        joints = [self.names.index(f'finger{digit}-{k}.{side}') for k in (1, 2, 3)]
        root, pip, dip = self.rest[joints]
        # Measure motion relative to the proximal segment. A rigid hand
        # waving at the wrist must not stand in for a flexing finger.
        rotations = self.model.channels.get((joints[1], 'rotation'))
        if rotations is None:
            raise ValueError('no rotation channel on ' + name)
        self.motion[name] = flexion(rotations)
        full = np.any(np.isin(self.indices, joints) & (self.weights > 0), axis=1)
        # The long axis of a straight digit, from the base to the second
        # joint. The thumb turns its nail towards the index side.
        along = dip - root
        length = np.linalg.norm(along)
        if not np.isfinite(length) or length <= 0 or not full.any():
            raise ValueError('missing shaft on ' + name)
        along /= length
        normal = np.array([.28, 0., .96]) if digit == 1 else np.array([1., 0., 0.])
        if side == 'R':
            normal[0] *= -1
        across = np.cross(along, normal)
        width = np.linalg.norm(across)
        if width <= 0:
            raise ValueError('missing transverse axis on ' + name)
        across /= width
        normal = np.cross(across, along)
        u, v, s = (self.points - root) @ across, (self.points - root) @ normal, (self.points - root) @ along
        end = s[full].max()
        if not 0 < length < end:
            raise ValueError('invalid shaft or missing tip on ' + name)
        nail = self.plate & (self.regions == name)
        if not self.matte:
            if not nail.any():
                raise ValueError('no nail for ' + name)
            plate = np.unique(self.faces[nail])
            nail_width = float(np.ptp(u[plate]))
            nail_length = float(np.ptp(s[plate]))
            if not (nail_width > 0 and nail_length > 0):
                raise ValueError('collapsed nail on ' + name)
        # Intersect the fitted triangles with transverse planes near the
        # shaft, pad and tip. Keep the distal part of this finger only.
        faces = self.faces[self.regions == name]
        cut = np.vstack((faces[:, [0, 1]], faces[:, [1, 2]], faces[:, [2, 0]]))
        joint = float(np.dot(pip - root, along))
        if not 0 < joint < length:
            raise ValueError('invalid middle joint on ' + name)
        span = length - joint
        self.bounds[name] = (s >= joint - .5*span) & (s <= length + .5*span)
        middle, pad, tip = (diameter(cut, u, v, s, station) for station in
                            [joint + .45*span, length + .56*(end-length), length + .90*(end-length)])
        data = dict(name=name, root_to_tip_mm=float(end), middle_mm=middle, pad_mm=pad, tip_mm=tip,
                    pad_to_middle=pad[0]/middle[0], tip_to_pad=tip[0]/pad[0])
        if not self.matte:
            data.update(nail_width_mm=nail_width, nail_length_mm=nail_length,
                        nail_to_pad=nail_width/pad[0], nail_to_tip_mm=float(end-s[plate].max()),
                        plate_mm2=float(self.area[nail].sum()), plate_faces=int(nail.sum()))
        return data

    def at(self, key, f):
        # Include every exported shape channel as well as joint motion.
        points = np.vstack([part.skin(key, f)[0] for part in self.draws])[self.used]
        p = points[self.first]
        if not np.array_equal(points, p[self.shared]):
            raise ValueError('split seam opens in motion')
        turns = (self.model.transforms(key, f) @ self.model.binds)[:, :3, :3]
        return p * 1000, turns

    def report(self, p, turns=None):
        n, area = normals(p, self.faces)
        ratio = area / self.area
        hits = intersections(p, self.triangles)
        pairs = Counter('/'.join(sorted([self.regions[i], self.regions[j]])) for i, j in hits)

        def fold(a, b):
            cos = np.einsum('ij,ij->i', n[a], n[b])
            return round(float(np.degrees(np.arccos(np.clip(cos.min(), -1., 1.)))), 3)

        reversed_web = {}
        for side, ids in self.web.items():
            reversed_web[side] = 0 if turns is None else turned_over(
                self.rest_normals[ids], n[ids], self.faces[ids], turns, self.indices, self.weights)
        peak = int(np.argmax(ratio))
        return dict(collisions=dict(pairs), count=len(hits), examples=hits[:6],
                    reversed_web=reversed_web,
                    fold_deg={k:fold(a, b) for k, (a, b) in self.folds.items()},
                    max_at_mm=self.points[self.faces[peak]].mean(0).round(3).tolist(),
                    min_area_ratio=float(ratio.min()), max_area_ratio=float(ratio.max()))


def failures_in(motion, bind, samples):
    failures = []
    for digit, move in motion.items():
        # The study needs a substantial bend followed by a release on
        # each digit. This tests the coverage of the clip.
        if move['change_deg'] < 10 or move['end_deg'] > move['change_deg'] / 2:
            failures.append([digit, 'expected flexion and release at the middle joint', move])
    for index, frame in enumerate([bind, *samples]):
        where = 'bind' if index == 0 else str(frame['seconds']) + ' s'
        if frame['count']:
            failures.append([where, 'crossing triangles', frame['count']])
        if any(frame['reversed_web'].values()):
            failures.append([where, 'reversed triangles', frame['reversed_web']])
    return failures


def study(path, *, matte=False):
    q = Hands(path, matte=matte)
    bind = q.report(q.points)
    samples = [dict(key=i, fraction=f, seconds=t, **q.report(*q.at(i, f)))
               for i, f, t in motion_samples(q.model.times, 'hand')]
    failures = failures_in(q.motion, bind, samples)
    return dict(path=path.name, matte=matte, sha256=hashlib.sha256(q.model.blob).hexdigest(),
                vertices=len(q.points), triangles=len(q.faces), bind=bind,
                digits=q.digits, motion=q.motion, poses=samples, passed=not failures, failures=failures)


if __name__ == '__main__':
    passed = True
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--matte', action='store_true', help='require a neutral inspection surface')
    parser.add_argument('paths', nargs='+', type=Path)
    args = parser.parse_args(sys.argv[sys.argv.index('--') + 1:] if '--' in sys.argv else [])
    for path in args.paths:
        data = study(path, matte=args.matte)
        print(json.dumps(data, allow_nan=False), flush=True)
        passed &= data['passed']
    if not passed:
        raise SystemExit(1)
