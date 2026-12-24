"""Measure both lid shelves and their fluid boundaries through a delivered portrait clip.

Use the blink and gaze clips of study_gaze. Follow two fixed skin points at
every wet station, from the inner contact to the bank where lashes emerge.
Recover the rings and both addresses from the GLB without a producer table.
All reported lengths are physical millimetres of this fit.
"""
import argparse
from collections import Counter
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path

import numpy as np

import check_face as face
from check_face import need
import check_gaze as gaze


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


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--limits", action="store_true", help="expect the gaze-limits clip")
    parser.add_argument("paths", nargs="+", type=Path)
    args = parser.parse_args()
    clip = Path(__file__).with_name("gaze-limits.json" if args.limits else "lid-motion.json")
    failed = False
    for path in args.paths:
        try:
            result = report(path, clip)
            line = json.dumps(result, allow_nan=False)
        except (OSError, ValueError, KeyError, IndexError, face.Fault, np.linalg.LinAlgError) as e:
            result = dict(file=path.name, passed=False, failures=[str(e)])
            line = json.dumps(result)
        print(line, flush=True)
        failed |= not result["passed"]
    return int(failed)


if __name__ == "__main__":
    raise SystemExit(main())
