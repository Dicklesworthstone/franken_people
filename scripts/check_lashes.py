"""Inspect the four lash rows against exported lid triangles.

Use --motion after -- for the separate moving attachment check.

Run with Blender and NumPy. The Sculta tear sweeps identify which margin
each row should follow. Surface depths come from the actual face draw.
"""
import hashlib
import json
from pathlib import Path
import sys

from mathutils.bvhtree import BVHTree
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check_motion_surface import Export, motion_samples


ROWS = (('film_L', 118), ('film_R', 118), ('tear_L', 64), ('tear_R', 64))
STATIONS = 6
STRANDS = sum(count for _, count in ROWS)
VERTICES = 2 * STATIONS * STRANDS


def facial_hair(meshes, *, moving=False):
    """Select the one triangle draw carrying brows followed by four lash rows.

    At rest they can share the scalp's hair draw. When morphs are exported
    they have their own brows draw, even in a still with no animation.
    A separate scalp strip carries no brows and can be absent entirely.
    """
    found = []
    for mesh in meshes:
        if mesh['name'] not in ('hair', 'brows'):
            continue
        for draw in mesh['primitives']:
            info = draw['extras']
            count = info['brows']
            if info['part'] != 'hair' or type(count) is not int or count < 0:
                raise ValueError('invalid brow count or hair part')
            if not count and mesh['name'] == 'hair':
                continue
            if not count or draw.get('mode', 4) != 4:
                raise ValueError('expected brow and lash triangles')
            if moving and mesh['name'] != 'brows':
                raise ValueError('expected moving brow and lash draw')
            found.append(draw)
    if len(found) != 1:
        raise ValueError('expected one brow and lash draw')
    return found[0]


def rigid_strips(model, primitive, strands, stations, following=(0, 0)):
    """Locate independent ribbons at the end of the head-bound hair draw."""
    tail_vertices, tail_indices = following
    attr = primitive['attributes']
    points = model.read(attr['POSITION'])
    end = len(points) - tail_vertices
    start = end - 2 * strands * stations
    assert start >= 0
    indices = model.read(primitive['indices']).reshape(-1)
    indices = indices[:len(indices) - tail_indices]
    first = start + np.arange(strands)[:, None] * (2 * stations)
    steps = first + np.arange(stations - 1) * 2
    pattern = steps[:, :, None] + [0, 1, 2, 2, 1, 3]
    assert np.array_equal(indices[-pattern.size:], pattern.ravel())
    assert (indices[:-pattern.size] < start).all()
    head, = (i for i in model.joints if model.nodes[i]['name'] == 'head')
    joints = model.read(attr['JOINTS_0'])
    weights = model.read(attr['WEIGHTS_0'])
    assert len(joints) == len(weights) == len(points)
    assert (joints[start:end] == [head, 0, 0, 0]).all()
    if model.doc['accessors'][attr['WEIGHTS_0']].get('normalized') is not True:
        raise ValueError('hair weights must be normalized')
    assert weights.dtype == np.uint16 and (weights[start:end] == [65535, 0, 0, 0]).all()
    ribbons = points[start:end].reshape(strands, stations, 2, 3)
    assert np.isfinite(ribbons).all()
    return ribbons


def strips(model, primitive):
    return rigid_strips(model, primitive, STRANDS, STATIONS)


def centerline(model, sweep):
    """Recover the 60 ten-point rings even when vertices follow draw order."""
    points = model.read(sweep['attributes']['POSITION'])
    assert points.shape == (600, 3) and np.isfinite(points).all()
    faces = model.read(sweep['indices']).reshape(-1, 3)
    assert faces.shape == (1196, 3) and faces.max() < len(points)
    neighbors = [set() for _ in points]
    for a, b, c in faces:
        neighbors[a].update((b, c))
        neighbors[b].update((c, a))
        neighbors[c].update((a, b))
    # Interior stations have six neighbours per vertex. Only the two
    # capped rings have other valences. Start at the medial cap.
    ends = [i for i, row in enumerate(neighbors) if len(row) != 6]
    assert len(ends) == 20
    first = sorted(ends, key=lambda i: abs(points[i, 0]))[:10]
    assert set().union(*(neighbors[i] for i in first)).intersection(ends) == set(first)
    seen = set()
    row = set(first)
    centers = []
    for _ in range(60):
        assert len(row) == 10
        centers.append(points[sorted(row)].mean(axis=0))
        seen.update(row)
        row = set().union(*(neighbors[i] for i in row)) - seen
    assert not row and len(seen) == len(points)
    return np.array(centers)


def probe(skin, ribbons, span):
    """Check the root, the emergence segment and both exposed edges, in mm."""
    center = ribbons.mean(axis=2)
    edge = ribbons[:, :, 1] - ribbons[:, :, 0]
    width = np.linalg.norm(edge, axis=2)
    twist = (edge[:, 1:] * edge[:, :-1]).sum(axis=2) <= 0
    taper = (np.diff(width, axis=1) < 0).all(axis=1) & (width[:, -1] > 0)

    def clearance(p):
        point = skin.ray_cast((p[0], p[1], 300.), (0., 0., -1.), 600.)[0]
        assert point is not None
        return p[2] - point[2]

    depths = np.array([[clearance(p) for p in strand] for strand in center])
    # A positive clearance at both ends can hide a crossing between stations.
    # Trace each segment after emergence on the centreline and on both edges.
    def hit(a, b):
        axis = b - a
        return skin.ray_cast(a, axis, float(np.linalg.norm(axis)))[0]

    def reenters(row):
        return any(hit(a, b) is not None for a, b in zip(row[1:-1], row[2:], strict=True))

    def emerges_once(strand):
        # Trace the first segment both ways. First and last hits must
        # coincide within the float precision of the ray test in mm.
        a, b = strand[:2]
        first, last = hit(a, b), hit(b, a)
        return first is not None and last is not None and (first - last).length < 0.001

    covered = []
    for strand, (left, right) in zip(center, ribbons.transpose(0, 2, 1, 3), strict=True):
        paths = (strand, left, right)
        covered.append(any(clearance(line[1]) <= 0 or reenters(line) for line in paths))
    return depths, dict(
        reversed=int(twist.any(axis=1).sum()), blunt=int((~taper).sum()),
        emergence=sum(not emerges_once(row) for row in center),
        detached=int((depths[:, 0] >= 0).sum()),
        too_deep=int((-depths[:, 0] > span / 64).sum()),
        buried=int((depths[:, -1] <= 0).sum()),
        hidden=int((depths[:, 1:] <= 0).any(axis=1).sum()), crossings=sum(covered))


def measure(skin, name, rim, ribbons):
    # glTF +Y is up and +Z faces the camera. Measure in millimetres near the eye.
    side = 1 if name.endswith('_L') else -1
    up = 1 if name.startswith('film_') else -1
    lateral = side * rim[:, 0]
    assert np.all(np.diff(lateral) > 0)
    center = ribbons.mean(axis=2)
    roots = center[:, 0]
    x = roots[:, 0] * side
    height = up * (roots[:, 1] - np.interp(x, lateral, rim[:, 1]))
    # Keep roots in the narrow strip just outside their own margin. Use
    # the width of that fitted margin so the strip scales with the eye.
    span = lateral[-1] - lateral[0]
    missing = ((x <= lateral[0]) | (x >= lateral[-1]) |
               (height <= 0) | (height > span / 16))
    depths, counts = probe(skin, ribbons, span)
    counts.update(wrong_margin=int(missing.sum()), unordered=int((np.diff(x) <= 0).sum()),
                  folded=int((np.diff(center[:, :, 2], axis=1) <= 0).any(axis=1).sum()))
    return dict(lid=name, strands=len(roots), failures=counts,
                embed_mm=[float(-depths[:, 0].max()), float(-depths[:, 0].min())],
                min_tip_clearance_mm=float(depths[:, -1].min()), passed=not any(counts.values()))


def check(path, *, blob=None):
    model = Export(path, shared_meshes=['face'], blob=blob)
    meshes = {m['name']: m for m in model.doc['meshes']}
    hair = facial_hair(model.doc['meshes'])
    ribbons = strips(model, hair)
    origin = model.vertices.mean(axis=0)
    points = (model.vertices - origin) * 1000
    skin = BVHTree.FromPolygons(points.tolist(), model.faces_list, all_triangles=True)
    rows, start = [], 0
    for name, count in ROWS:
        sweep, = meshes[name]['primitives']
        rim = centerline(model, sweep)
        row = ribbons[start:start + count]
        rows.append(measure(skin, name, (rim - origin) * 1000, (row - origin) * 1000))
        start += count
    passed = all(row['passed'] for row in rows)
    print(json.dumps(dict(file=path.name, sha256=hashlib.sha256(model.blob).hexdigest(),
                          rows=rows, strands=start, passed=passed), allow_nan=False), flush=True)
    return passed


def check_motion(path):
    """Check the moving face and independent ribbons at keys and halfway between."""
    blob = path.read_bytes()
    face = Export(path, shared_meshes=['face'], blob=blob)
    brows = Export(path, shared_meshes=['brows'], blob=blob)
    assert len(face.times) > 1 and np.array_equal(face.times, brows.times)
    draw = facial_hair(brows.doc['meshes'], moving=True)
    strips(brows, draw)
    head, = (i for i in face.joints if face.nodes[i]['name'] == 'head')
    meshes = {m['name']: m for m in face.doc['meshes']}
    spans = {}
    for name, _ in ROWS:
        sweep, = meshes[name]['primitives']
        rim = centerline(face, sweep)
        spans[name] = abs(rim[-1, 0] - rim[0, 0]) * 1000
    issues = []
    sample_times = []
    for i, fraction, t in motion_samples(face.times, "lash row"):
        sample_times.append(t)
        # Recover millimetres in the head frame, even when the clip turns it.
        frame = face.transforms(i, fraction)[head]

        def local(part):
            points, _ = part.skin(i, fraction)
            return (points - frame[:3, 3]) @ frame[:3, :3] * 1000

        ribbons = local(brows)[-VERTICES:].reshape(STRANDS, STATIONS, 2, 3)
        # The depth probes run parallel to local Z. Include every face
        # whose projection can touch an edge of any of these ribbons.
        points = local(face)
        near = np.ones(len(face.faces), dtype=bool)
        for axis in range(2):
            bound = ribbons[..., axis]
            tri = points[:, axis][face.faces]
            near &= (tri.min(1) <= bound.max()) & (tri.max(1) >= bound.min())
        skin = BVHTree.FromPolygons(points.tolist(), face.faces[near].tolist(), all_triangles=True)
        start = 0
        for name, count in ROWS:
            row = ribbons[start:start + count]
            start += count
            _, counts = probe(skin, row, spans[name])
            if any(counts.values()):
                issues.append(dict(sample=i, fraction=fraction, time_s=t, lid=name, **counts))
    print(json.dumps(dict(file=path.name, sha256=hashlib.sha256(blob).hexdigest(),
                          keys=len(face.times), samples=len(sample_times), times_s=sample_times,
                          strands=STRANDS, failures=issues,
                          passed=not issues), allow_nan=False), flush=True)
    return not issues


if __name__ == '__main__':
    if not __debug__:
        raise RuntimeError('enable assertions for GLB checks')
    files = sys.argv[sys.argv.index('--') + 1:]
    run = check
    if files[:1] == ['--motion']:
        run, files = check_motion, files[1:]
    failures = [name for name in files if not run(Path(name))]
    if not files or failures:
        raise ValueError(f'no input or invalid lash geometry: {failures}')
