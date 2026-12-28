"""Trace the brows against the fitted face in a neutral FrankenPeople portrait.

Use Blender with NumPy. Check actual triangle, joint and weight streams in
the GLB. The authored brow ribbons have five stations between scalp and lash
strips. A strand may curve back toward the skin after it emerges.
"""
import hashlib
import json
from pathlib import Path
import sys

from mathutils.bvhtree import BVHTree
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_lashes import (Export, STATIONS, STRANDS, VERTICES, centerline, facial_hair,
                          probe, rigid_strips, strips)


BROW_STATIONS = 5


def brows(model, primitive):
    # The count varies with the surface area of this particular fit, and the file states it.
    # Short scalp hair can have as many stations, so the stations alone do not tell them apart.
    # Each quad advances two vertices. The next strip skips its tip.
    strips(model, primitive)
    indices = model.read(primitive['indices']).reshape(-1, 6)
    first = np.r_[0, np.flatnonzero(np.diff(indices[:, 0]) != 2) + 1, len(indices)]
    lengths = np.diff(first) + 1
    assert (lengths[-STRANDS:] == STATIONS).all()
    before = lengths[:-STRANDS]
    count = primitive['extras']['brows']
    assert count > 0 and (before[-count:] == BROW_STATIONS).all()
    return rigid_strips(model, primitive, count, BROW_STATIONS,
                        following=(VERTICES, STRANDS * (STATIONS - 1) * 6))


def check(path, *, blob=None):
    model = Export(path, shared_meshes=['face'], blob=blob)
    meshes = {m['name']: m for m in model.doc['meshes']}
    hair = facial_hair(model.doc['meshes'])
    origin = model.vertices.mean(axis=0)
    points = (model.vertices - origin) * 1000
    skin = BVHTree.FromPolygons(points.tolist(), model.faces_list, all_triangles=True)
    ribbons = (brows(model, hair) - origin) * 1000
    roots = ribbons[:, 0].mean(axis=1)
    rows = []
    for side, sign in [('L', 1), ('R', -1)]:
        sweep, = meshes['film_' + side]['primitives']
        rim = (centerline(model, sweep) - origin) * 1000
        lateral = sign * rim[:, 0]
        assert (np.diff(lateral) > 0).all()
        span = lateral[-1] - lateral[0]
        selected = roots[:, 0] * sign > 0
        assert selected.any()
        x = sign * roots[selected, 0]
        height = roots[selected, 1] - np.interp(x, lateral, rim[:, 1])
        misplaced = ((height <= 0) | (height >= span) |
                     (x <= lateral[0] - span / 2) | (x >= lateral[-1] + span / 2))
        depths, counts = probe(skin, ribbons[selected], span)
        counts.update(wrong_margin=int(misplaced.sum()))
        rows.append(dict(side=side, strands=len(x), failures=counts,
                         embed_mm=[float(-depths[:, 0].max()), float(-depths[:, 0].min())],
                         min_clearance_mm=float(depths[:, 1:].min()), passed=not any(counts.values())))
    assert sum(row['strands'] for row in rows) == len(roots)
    passed = all(row['passed'] for row in rows)
    print(json.dumps(dict(file=path.name, sha256=hashlib.sha256(model.blob).hexdigest(),
                          rows=rows, strands=len(roots), passed=passed), allow_nan=False), flush=True)
    return passed


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('enable assertions for GLB checks')
    files = sys.argv[sys.argv.index('--') + 1:]
    failures = [name for name in files if not check(Path(name))]
    if not files or failures:
        raise ValueError(f'no input or invalid brow geometry: {failures}')
