"""Measure both lid shelves and their fluid boundaries through a delivered portrait clip.

Use the blink and gaze clips of study_gaze. Follow two fixed skin points at
every wet station, from the inner contact to the bank where lashes emerge.
Recover the rings and both addresses from the GLB without a producer table.
Use --resting for a single standing portrait of either young adult
example. Measure at the pupil in physical millimetres of this fit.
Overlap with the nominal iris is in chart mm. Check the photographs
too, since the painted edge is irregular.
"""
import argparse
from collections import Counter
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import struct

import numpy as np

import check_face as face
from check_face import need
import check_gaze as gaze
from check_lids import GLOBES, SKIN


STATIONS = 60
SIDES = 10
SWEEPS = ("tear_L", "film_L", "tear_R", "film_R")
# Probe the outer bank near the middle of the lash roots in the rest
# chart (the fans curve away from the fold at the outer corner). No index from the
# eyelash generator or knowledge of the posed opening is needed.
OFFSET = 0.9
LIMITS = dict(min_width_mm=1.5, max_width_mm=2.5, separation_mm=0.1, slip_mm=0.1)


def rings(points, faces):
    """Recover the two end caps, then walk the closed tube from nose to temple."""
    n = STATIONS * SIDES
    need(points.shape == (n, 3) and faces.shape == (2*n-4, 3), "incomplete wet boundary")
    need(np.isfinite(points).all() and faces.min() >= 0 and faces.max() < n, "invalid wet mesh")
    neighbors = [set() for _ in points]
    edges = Counter()
    for tri in faces:
        for i, j in zip(tri, np.roll(tri, 1), strict=True):
            neighbors[i].add(j)
            neighbors[j].add(i)
            edges[i, j] += 1
    need(all(i != j and count == edges[j, i] == 1 for (i, j), count in edges.items()),
         "open or folded seam in wet tube")
    caps = [i for i, cells in enumerate(neighbors) if len(cells) != 6]
    need(len(caps) == 2*SIDES, "invalid end caps")
    band = set(sorted(caps, key=lambda i: abs(points[i, 0]))[:SIDES])
    seen, rows = set(), []
    for _ in range(STATIONS):
        need(len(band) == SIDES and all(len(neighbors[i] & band) >= 2 for i in band),
             "disconnected wet section")
        rows.append(sorted(band))
        seen.update(band)
        band = set().union(*(neighbors[i] for i in band)) - seen
    need(not band and len(seen) == n and set(rows[-1]).issubset(caps), "missing end of wet sweep")
    return np.array(rows)


def surface(head, rest, side):
    """All triangles near one eye, including those drawn in distinct moving meshes."""
    centre = np.array([32.1 if side == "L" else -32.1, -81., 1688.3])
    offset, pieces = 0, []
    for name in head.skin:
        points = rest[name]
        faces = head.meshes[name].faces
        need(faces.min() >= 0 and faces.max() < len(points), "invalid skin indices")
        local = (np.abs(points - centre) < [18, 16, 12]).all(axis=1)
        pieces.append(faces[local[faces].any(axis=1)] + offset)
        offset += len(points)
    ids = np.vstack(pieces)
    need(len(ids), f"no skin around the {side} eye")
    return ids


def dot(a, b):
    return (a*b).sum(axis=-1)


def closest(point, triangles):
    """Compare each triangle's orthogonal projection and its three clamped edge projections."""
    a, b, c = triangles.transpose(1, 0, 2)
    normal = np.cross(b-a, c-a)
    denom = dot(normal, normal)
    need((denom > 0).all(), "collapsed lid triangle")
    u = dot(np.cross(point-a, c-a), normal) / denom
    v = dot(np.cross(b-a, point-a), normal) / denom
    weights = [np.column_stack([1-u-v, u, v])]
    for i in range(3):
        j = (i+1) % 3
        p = triangles[:, i]
        edge = triangles[:, j] - p
        t = np.clip(dot(point-p, edge)/dot(edge, edge), 0., 1.)
        row = np.zeros_like(weights[0])
        row[:, i], row[:, j] = 1.-t, t
        weights.append(row)
    w = np.stack(weights)
    d = (triangles[None] * w[..., None]).sum(axis=2) - point
    distance = dot(d, d)
    distance[(w < 0).any(axis=2)] = np.inf
    k, i = np.unravel_index(distance.argmin(), distance.shape)
    return i, w[k, i]


def anterior(point, triangles):
    """First intersection in +Y, at the requested X and Z on the lash bank."""
    def det(u, v):
        return u[:, 0]*v[:, 2] - u[:, 2]*v[:, 0]

    a, b, c = triangles.transpose(1, 0, 2)
    denom = det(b-a, c-a)
    denom[denom == 0.] = np.nan
    u, v = det(point-a, c-a)/denom, det(b-a, point-a)/denom
    w = np.column_stack([1.-u-v, u, v])
    y = dot(w, triangles[:, :, 1])
    y[~(w >= 0.).all(axis=1)] = np.inf
    i = y.argmin()
    need(np.isfinite(y[i]), "no lash bank")
    return i, w[i]


@dataclass
class Attachment:
    indices: np.ndarray
    weights: np.ndarray

    def at(self, skin):
        return (skin[self.indices] * self.weights[..., None]).sum(axis=1)


def attach(centres, points, ids, outer=False):
    triangles = points[ids]
    lo, hi = triangles.min(axis=1), triangles.max(axis=1)
    reach = [0., np.inf, 0.] if outer else [1., 1., 1.]
    indices, weights = [], []
    for p in centres:
        candidates = np.flatnonzero(((lo <= p+reach) & (hi >= p-reach)).all(axis=1))
        need(len(candidates), "wet boundary detached from lid")
        i, w = (anterior if outer else closest)(p, triangles[candidates])
        indices.append(ids[candidates[i]])
        weights.append(w)
    return Attachment(np.array(indices), np.array(weights))


def metrics(inner, outer, wet, initial, scale):
    """Retain the most adverse station of every measurement for each sample."""
    def length(v):
        return np.linalg.norm(v, axis=1)*scale

    width = length(outer-inner)
    offset = wet-inner
    rows = {}
    for key, value in (("min_width_mm", width), ("max_width_mm", width),
                       ("separation_mm", length(offset)), ("slip_mm", length(offset-initial))):
        need(np.isfinite(value).all(), f"non-finite {key}")
        i = int(value.argmin() if key == "min_width_mm" else value.argmax())
        rows[key] = float(value[i])
        rows[key.removesuffix("_mm") + "_station"] = i
    return rows


def faults(row):
    for key, limit in LIMITS.items():
        if not np.isfinite(row[key]) or (row[key] < limit if key == "min_width_mm" else row[key] > limit):
            i = row[key.removesuffix("_mm") + "_station"]
            yield f"{key} {row[key]:.6f} at station {i}, limit {limit}"


def field(head, pose):
    return np.vstack([pose[n] for n in head.skin])


def report(path, clip):
    head = face.Head(path)
    head.names = [*head.skin, *SWEEPS]
    raw = clip.read_bytes()
    try:
        study = json.loads(raw)
    except ValueError as err:
        raise ValueError(f"invalid JSON in {clip}") from err
    need(study["easing"] == "linear", "expected linear study")
    keys = study["keys"]
    commands = {s: gaze.schedule(keys, s, head.times) for s in gaze.JOINT}
    rest = head.rest()
    base = field(head, rest)
    eyes = gaze.pivots(np.linalg.inv(head.bind))
    scale = float(np.linalg.norm(eyes[0]-eyes[1])*1000./64.2)
    need(0. < scale < np.inf, "invalid fitted millimetres")
    book = {}
    for name in SWEEPS:
        rows = rings(rest[name], head.meshes[name].faces)
        line = rest[name][rows].mean(axis=1)
        ids = surface(head, rest, name[-1])
        inside = attach(line, base, ids)
        up = 1. if name.startswith("film") else -1.
        outside = attach(line + [0., 0., up*OFFSET], base, ids, outer=True)
        book[name] = (rows, inside, outside, line - inside.at(base))
    samples, failures = [], []
    for i, time in enumerate(head.times):
        pose = head.pose(i)
        skin = field(head, pose)
        demand = {s: next(track) for s, track in commands.items()}
        for name, (rows, inside, outside, initial) in book.items():
            yaw, pitch, close, _ = demand[name[-1]]
            wet = pose[name][rows].mean(axis=1)
            result = metrics(inside.at(skin), outside.at(skin), wet, initial, scale)
            samples.append(dict(time_s=float(time), mesh=name, closure=close, pitch_rad=pitch,
                                yaw_rad=yaw, **result))
            failures.extend(f"{time:g}s {name} {msg}" for msg in faults(result))
    return dict(file=path.name, sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                clip=clip.name, clip_sha256=hashlib.sha256(raw).hexdigest(),
                source={k: head.extras[k] for k in ("id", "model", "shapeBasis", "portrait")},
                samples=len(head.times), stations_per_lid=STATIONS, wet_sweeps=list(SWEEPS),
                measurements=STATIONS*len(samples), limits=LIMITS, scale_mm=scale,
                bank_offset_reference_mm=OFFSET, frame="head", units="fitted mm",
                poses=samples, failures=failures, passed=not failures)


# Study target for the two examples, distinct from the population spread.
# Rana et al., table 3, https://pmc.ncbi.nlm.nih.gov/articles/PMC10371930/
LOWER_MM = (5.4, 5.8)
STEP_MM = 0.01
HALF = 900
IRIS_MM = 11.7  # nominal diameter on the 32 mm iris chart


def joint_frames(nodes, joints):
    """Rigid transforms in skin order, even when the head turns."""
    parent = {}
    for i, node in enumerate(nodes):
        for child in node.get("children", []):
            need(child not in parent, "more than one parent")
            parent[child] = i
    world = {}
    for i in joints:
        chain = []
        while i is not None and i not in world:
            need(0 <= i < len(nodes) and i not in chain, "invalid joint hierarchy")
            chain.append(i)
            i = parent.get(i)
        frame = np.eye(4) if i is None else world[i]
        for j in reversed(chain):
            node = nodes[j]
            need("matrix" not in node and "scale" not in node, "expected a rigid rig")
            turn = node.get("rotation", [0, 0, 0, 1])
            need(abs(np.linalg.norm(turn) - 1.) < 1e-5, "invalid joint rotation")
            frame = frame @ face.matrix(turn, node.get("translation", [0, 0, 0]))
            world[j] = frame
    return np.array([world[i] for i in joints])


def resting_parts(file):
    """Apply the delivered morphs and skinning, then remove the head pose."""
    doc = file.doc
    need(not doc.get("animations"), "expected one resting pose")
    nodes, skin = doc["nodes"], doc["skins"][0]
    world = joint_frames(nodes, skin["joints"])
    head = world[face.HEAD]
    need(nodes[skin["joints"][face.HEAD]]["name"] == "head", "missing head frame")
    bind = file.table(skin["inverseBindMatrices"]).astype(float).reshape(-1, 4, 4).transpose(0, 2, 1)
    need(bind.shape == world.shape, "invalid inverse binds")
    joints = world @ bind
    parts = {}
    for node in nodes:
        if "mesh" not in node:
            continue
        mesh = doc["meshes"][node["mesh"]]
        name = mesh["name"]
        if name not in (*SKIN, *GLOBES, *SWEEPS):
            continue
        need(node.get("skin") == 0 and name not in parts, f"invalid skin on {name}")
        model = face.Mesh(file, node["mesh"])
        weights = node.get("weights", model.strengths)
        need(len(weights) == len(model.shapes) and np.isfinite(weights).all(),
             f"invalid weights on {name}")
        p = (model.at(weights, joints) - head[:3, 3]) @ head[:3, :3]
        need(np.isfinite(p).all(), f"invalid posed coordinates on {name}")
        uv = None
        if name in GLOBES:
            uv = file.table(mesh["primitives"][0]["attributes"]["TEXCOORD_0"])
            need(uv.shape == (len(p), 2) and np.isfinite(uv).all(), "invalid iris map")
        parts[name] = (p[:, [0, 2, 1]] * [1000., -1000., 1000.], model.faces, uv)
    need(set(parts) & set(SKIN) in ({"face"}, set(SKIN)), "incomplete face")
    return parts


def interval(visible):
    """Upper and lower margin distances from the pupil in fitted mm."""
    rows, = np.nonzero(visible)
    need(visible[HALF] and rows[0] > 0 and rows[-1] < len(visible) - 1, "missing iris or lid")
    need(rows[-1] - rows[0] + 1 == len(rows), "divided opening")
    return (int(rows[-1]) - HALF) * STEP_MM, (HALF - int(rows[0])) * STEP_MM


def resting_eye(parts, side):
    globe, faces, uv = parts["globe_" + side]
    poles = globe[(uv == 0.5).all(axis=1)]
    need(poles.shape == (2, 3), "expected two poles on the iris chart")
    front, back = poles[np.argsort(poles[:, 1])]
    dx, dy, dz = back - front
    angle = float(np.degrees(np.arctan2(np.hypot(dx, dz), dy)))
    need(dy > 0 and angle <= 0.5, "expected gaze straight ahead")
    x, _, z = front
    height = HALF * STEP_MM
    rays = ((x - .3, z - height), (x + .3, z + height), (.1, STEP_MM))

    def depth(name):
        return face.foremost(*parts[name][:2], *rays)

    skin = np.minimum.reduce([depth(k) for k in SKIN if k in parts])
    need(np.isfinite(skin).all(), "incomplete opening")
    lines, depths, _, shape, (ids, bary) = face.crossings(globe, faces, 1, *rays)
    lens = np.full(shape, np.inf)
    np.minimum.at(lens.ravel(), lines, depths)
    wet = np.minimum.reduce([lens, depth("tear_" + side), depth("film_" + side)])
    # Read through the pupil. Require the six neighbouring columns to be
    # continuous as well, so a pinhole cannot stand in for the opening.
    columns = [interval(row) for row in wet < skin]
    middle = len(columns) // 2
    upper, lower = columns[middle]
    visible = lens < skin
    exposed = [interval(row)[1] for row in visible]
    # The foremost cornea hit on the lowest visible ray in each column
    # carries an iris UV. Its physical radius varies with head size.
    last = np.arange(shape[0]) * shape[1] + np.argmax(visible, axis=1)
    hit = np.searchsorted(lines, last)
    at = np.einsum("ij,ijk->ik", bary[hit], uv[faces[ids[hit]]])
    overlap = float(IRIS_MM / 2 - np.linalg.norm(at - .5, axis=1).max() * 32.)
    return dict(side=side, tilt_deg=angle, upper_mm=upper, lower_mm=lower,
                globe_lower_mm=exposed[middle], overlap_chart_mm=overlap,
                passed=LOWER_MM[0] <= lower <= LOWER_MM[1] and overlap >= 0.)


def resting_report(path):
    file = face.File(path)
    parts = resting_parts(file)
    eyes = [resting_eye(parts, side) for side in "LR"]
    failures = []
    for eye in eyes:
        if not LOWER_MM[0] <= eye["lower_mm"] <= LOWER_MM[1]:
            failures.append(f"{eye['side']} lower margin {eye['lower_mm']:.2f} mm outside {LOWER_MM}")
        if eye["overlap_chart_mm"] < 0.:
            failures.append(f"{eye['side']} nominal iris edge above lower lid")
    extras = file.doc["asset"]["extras"]
    return dict(file=path.name, sha256=hashlib.sha256(file.data).hexdigest(),
                source={k: extras[k] for k in ("id", "model", "shapeBasis", "portrait")},
                frame="head", units="fitted mm", lower_range_mm=LOWER_MM,
                step_mm=STEP_MM, iris_diameter_chart_mm=IRIS_MM, eyes=eyes,
                failures=failures, passed=not failures)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--resting", action="store_true", help="measure a static adult looking ahead")
    mode.add_argument("--limits", action="store_true", help="expect the gaze-limits clip")
    mode.add_argument("--follow", action="store_true", help="expect the lid-follow clip")
    parser.add_argument("paths", nargs="+", type=Path)
    args = parser.parse_args()
    name = "gaze-limits.json" if args.limits else "lid-motion.json"
    clip = Path(__file__).with_name("lid-follow.json" if args.follow else name)
    failed = False
    for path in args.paths:
        try:
            result = resting_report(path) if args.resting else report(path, clip)
            line = json.dumps(result, allow_nan=False)
        except (OSError, ValueError, KeyError, IndexError, TypeError, struct.error,
                face.Fault, np.linalg.LinAlgError) as e:
            result = dict(file=path.name, passed=False, failures=[str(e)])
            line = json.dumps(result)
        print(line, flush=True)
        failed |= not result["passed"]
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
