"""Check a neutral mouth on the skinned portrait, independently of the lip loft.

Run in Blender with --python-exit-code 4 -P scripts/check_mouth.py -- FILE.glb ...
A watertight surface can turn far enough inwards to expose enamel or a deep
slit. Sample the first skin hit from the front, from both neutral studio
cameras and from above. This checks projection, not contact pressure.
"""
import hashlib
import json
from math import radians, tan
from pathlib import Path
import sys

import numpy as np
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_motion_surface import Export

# Grid distances in mm on the reference head (eye spacing 64.2 mm).
X = np.arange(-28 * 4, 28 * 4 + 1) / 4
Y = np.arange(-4 * 24, 12 * 24 + 1) / 24
SPAN = 4 * 24
LIMIT = 5.


def rays(plane):
    """View directions through a grid in front of the central incisors."""
    for angle in (0, 12, 15, 18, 20):
        a = radians(angle)
        direction = np.array([0., -np.sin(a), -np.cos(a)])
        yield f'parallel_{angle}', np.broadcast_to(direction, plane.shape)
    # Match the unrolled, on-axis studio.mjs cameras in the head frame.
    for name, y, z, height in [('portrait', -2, -39, 254), ('close', -24, 6, 184)]:
        camera = [0., y, z + .5 * height / tan(radians(13.))]
        d = plane - camera
        yield name, d / np.linalg.norm(d, axis=2, keepdims=True)


def sample(plane, directions, skin, teeth, unit):
    depth = np.empty(plane.shape[:2])
    exposed = 0
    covered = 0
    # Start equally far from the sampling plane along every ray. Distance
    # from the optical centre would include the camera's field curvature.
    starts = plane - 30. * directions
    for i, j in np.ndindex(depth.shape):
        origin = tuple(starts[i, j])
        direction = tuple(directions[i, j])
        first = skin.ray_cast(origin, direction)[3]
        if first is None or not np.isfinite(first):
            raise ValueError('missing skin in the mouth window')
        depth[i, j] = first
        crown = teeth.ray_cast(origin, direction)[3]
        if crown is not None:
            covered += 1
            exposed += int(crown < first)
    if not covered:
        raise ValueError('missed both dental arches')

    # Compare to BOTH adjacent rolls. A sloping cheek recedes relative
    # to just one side. Take the nearest point within 4 mm above and below.
    front = np.lib.stride_tricks.sliding_window_view(depth, SPAN + 1, axis=1).min(axis=2)
    recess = depth[:, SPAN:-SPAN] - np.maximum(front[:, :-SPAN], front[:, SPAN:])
    deep = recess > LIMIT
    i, j = np.unravel_index(recess.argmax(), recess.shape)
    return dict(on_crowns=covered, visible=exposed, deep_columns=int(deep.any(axis=1).sum()),
                deep_rays=int(deep.sum()), max_recess_m=float(recess[i, j] * unit),
                x_from_midline_m=float(X[i] * unit), height_above_incisors_m=float(Y[j+SPAN] * unit))


def check(path):
    blob = path.read_bytes()
    model = Export(path, shared_meshes=('face',), blob=blob)
    world = model.transforms(0, 0.)
    rotation = world[103, :3, :3]
    if not np.allclose(rotation, world[104, :3, :3], rtol=0., atol=1.e-7):
        raise ValueError(f'{path.name} requires a neutral jaw')
    eyes = world[105:107, :3, 3]
    unit = np.linalg.norm(eyes[0] - eyes[1]) / 64.2
    if not .0003 < unit < .002:
        raise ValueError('implausible interocular spacing')

    def points(part):
        posed, _ = part.skin(0, 0.)
        return (posed - eyes.mean(axis=0)) @ rotation / unit

    skin = BVHTree.FromPolygons(points(model).tolist(), model.faces_list, all_triangles=True)
    vertices, triangles, incisors = [], [], []
    offset = 0
    for arch in ('upper', 'lower'):
        for number in (1, 2, 3, 4):
            for side in 'LR':
                name = f'{arch}_{number}_{side}'
                tooth = Export(path, shared_meshes=(name,), blob=blob)
                p = points(tooth)
                if arch == 'upper' and number == 1:
                    incisors.append(p)
                vertices.append(p)
                triangles.append(tooth.faces + offset)
                offset += len(p)
    teeth = BVHTree.FromPolygons(np.vstack(vertices).tolist(), np.vstack(triangles).tolist(),
                                 all_triangles=True)
    incisal = np.vstack(incisors)
    lo, hi = incisal.min(axis=0), incisal.max(axis=0)
    plane = np.empty((len(X), len(Y), 3))
    plane[:, :, 0] = (lo[0] + hi[0]) / 2 + X[:, None]
    plane[:, :, 1] = lo[1] + Y
    plane[:, :, 2] = hi[2] + 10.
    views = {name: sample(plane, directions, skin, teeth, unit) for name, directions in rays(plane)}
    ok = all(v['visible'] == 0 and v['deep_rays'] == 0 for v in views.values())
    print(json.dumps(dict(file=path.name, sha256=hashlib.sha256(blob).hexdigest(),
                          columns=len(X), rows=len(Y), unit_m=float(unit), limit_m=float(LIMIT * unit),
                          views=views, passed=ok), allow_nan=False), flush=True)
    return ok


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('enable assertions for GLB checks')
    files = sys.argv[sys.argv.index('--')+1:]
    failures = [name for name in files if not check(Path(name))]
    if not files or failures:
        raise ValueError(f'no input or invalid resting lip projections: {failures}')
