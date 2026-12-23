"""Bound the closest hand pass on the exported skin, including between keys.

python3 scripts/check_swing.py walk.glb

Report Euclidean minima within 5 mm. This is a search radius, independent
of the walk test's signed gap in lateral cells. Use one synthetic animated
surface per GLB. Results describe these two patches in this clip only.
"""
import argparse
from copy import copy
from hashlib import sha256
import json
from pathlib import Path
import struct

import numpy as np

from arm_clearance import candidates
from check_juvenile import Chart
from check_motion_surface import Export
from sole_bounds import curvature


SEARCH_M = .005
RESOLUTION_M = .00001
GUARD_M = 1e-10  # Enlarge the set requiring subdivision near a comparison.


def patches(chart, sign):
    """Fixed source regions. Include every triangle incident on the cutoffs."""
    assert sign in (1, -1)
    x, _, z = chart.points_mm.T
    tags = chart.regions
    hand = ((np.char.startswith(tags, "digit") | ((tags == "arm") & (z < 1000.)))
            & (x*sign > 0.))
    wall = (np.isin(tags, ("leg", "body")) & (x*sign >= 0.) & (z < 1240.) & (z >= 300.))
    a, b = (np.flatnonzero(mask[chart.faces].any(axis=1)) for mask in (hand, wall))
    assert len(a) and len(b) and not np.intersect1d(chart.faces[a], chart.faces[b]).size, "invalid patches"
    return a, b


def subset(model, indices):
    """Evaluate the original skin and morph controls at selected vertices."""
    part = copy(model)
    part.vertices = model.vertices[indices]
    part.weights = model.weights[indices]
    part.indices = model.indices[indices]
    part.targets = [d[indices] for d in model.targets]
    return part


def dot(a, b):
    return np.einsum("ij,ij->i", a, b)


def nearest(a, b):
    """A pair of closest points per triangle pair for arrays of shape (n, 3, 3)."""
    distance2 = np.full(len(a), np.inf)
    first, second = np.empty_like(a[:, 0]), np.empty_like(b[:, 0])

    def consider(p, q, valid=True):
        delta = p-q
        norm2 = dot(delta, delta)
        take = valid & (norm2 < distance2)
        distance2[take] = norm2[take]
        if reverse:
            p, q = q, p
        first[take], second[take] = p[take], q[take]

    for source, target, reverse in ((a, b, False), (b, a, True)):
        x = target[:, 0]
        u, v = target[:, 1]-x, target[:, 2]-x
        normal = np.cross(u, v)
        size = dot(normal, normal)
        assert (size > 0.).all(), "degenerate candidate triangle"

        def inside(p):
            h = p-x
            s = dot(normal, np.cross(h, v))
            t = dot(normal, np.cross(u, h))
            return (s >= 0.) & (t >= 0.) & (s+t <= size)

        for i in range(3):
            p = source[:, i]
            edge = source[:, i-1]-p
            height = dot(p-x, normal)
            projected = p-(height/size)[:, None]*normal
            consider(p, projected, inside(projected))
            # A piercing edge can have both endpoints outside the face.
            slope = dot(normal, edge)
            t = np.divide(-height, slope, out=np.full_like(slope, -1.), where=slope != 0.)
            hit = p+t[:, None]*edge
            consider(hit, hit, (t >= 0.) & (t <= 1.) & inside(hit))

            for j in range(3):
                q = target[:, j]
                other = target[:, j-1]-q
                t = np.clip(dot(p-q, other)/dot(other, other), 0., 1.)
                consider(p, q+t[:, None]*other)
                if reverse:
                    continue
                # The remaining possibility is a connector perpendicular
                # to two edge interiors. Parallel edges need only endpoints.
                n = np.cross(edge, other)
                det = dot(n, n)
                divisor = np.where(det > 0., det, 1.)
                s = dot(np.cross(q-p, other), n)/divisor
                t = dot(np.cross(q-p, edge), n)/divisor
                take = (det > 0.) & (s >= 0.) & (s <= 1.) & (t >= 0.) & (t <= 1.)
                consider(p+s[:, None]*edge, q+t[:, None]*other, take)

    assert np.isfinite(distance2).all(), "unresolved face distance"
    return first, second


def swept_boxes(a, b, reach):
    """Candidates from both endpoints of every chord, with its error in reach."""
    al, ah = a.min(axis=1)-reach, a.max(axis=1)+reach
    bl, bh = b.min(axis=1), b.max(axis=1)
    i, j = np.arange(len(a)), np.arange(len(b))
    # Trim to the box of the other patch before comparing individual faces.
    for _ in range(3):
        i = i[(al[i] <= bh[j].max(axis=0)).all(axis=1) & (ah[i] >= bl[j].min(axis=0)).all(axis=1)]
        if not len(i):
            return i, i
        j = j[(bl[j] <= ah[i].max(axis=0)).all(axis=1) & (bh[j] >= al[i].min(axis=0)).all(axis=1)]
        if not len(j):
            return j, j
    x, y = candidates(np.stack((al[i], ah[i]), axis=1), np.stack((bl[j], bh[j]), axis=1))
    return i[x], j[y]


def undecided(a, b, reach):
    """Test one separating direction per pair over a complete time interval.

    Use the connector at the chord midpoint only to choose a direction.
    Every difference of projected vertex positions is affine on the chord.
    If all nine differences exceed reach at both ends, the whole interval
    is separated. A poor axis can cost a subdivision but cannot prove a gap.
    """
    x, y = (a[0]+a[1])*.5, (b[0]+b[1])*.5

    def has_area(faces):
        area = np.cross(faces[:, 1]-faces[:, 0], faces[:, 2]-faces[:, 0])
        return dot(area, area) > 0.

    # A half turn can collapse the straight chord of a perfectly good
    # moving triangle. Leave that pair undecided and sample the actual arc.
    valid = has_area(x) & has_area(y)
    axis = np.zeros_like(x[:, 0])
    if valid.any():
        p, q = nearest(x[valid], y[valid])
        size = np.linalg.norm(p-q, axis=1)
        axis[valid] = (p-q)/np.where(size > 0., size, 1.)[:, None]

    def gap(hand, leg):
        left = np.einsum("ijk,ik->ij", hand, axis).min(axis=1)
        right = np.einsum("ijk,ik->ij", leg, axis).max(axis=1)
        return left-right

    return np.flatnonzero(np.minimum(gap(a[0], b[0]), gap(a[1], b[1])) <= reach)


def body_point(point):
    x, y, z = point
    return [x, -z, y]


def bound(model, ids, *, max_depth=13, search_m=SEARCH_M):
    """Enclose the global minimum in the search radius on one side."""
    a, b = (model.faces[index] for index in ids)
    keep, inverse = np.unique(np.concatenate((a, b)).ravel(), return_inverse=True)
    aa, bb = np.split(inverse.reshape(-1, 3), [len(a)])
    skin = subset(model, keep)
    # Distance can change by the sum of the two deviations from the chord.
    rate = sum(curvature(subset(model, np.unique(f)), morphs=True) for f in (a, b))
    counts = dict(key_intervals=len(rate), candidate_pairs=0, subdivisions=0, depth=0, unresolved=0)
    best = None

    def radius():
        return search_m if best is None else max(0., best["distance_m"]-RESOLUTION_M)

    def observe(k, t, i, j, hand, leg):
        nonlocal best
        p, q = nearest(hand, leg)
        distances = np.linalg.norm(p-q, axis=1)
        n = distances.argmin()
        d = float(distances[n])
        if d <= search_m and (best is None or d < best["distance_m"]):
            time = model.times[k]+t*(model.times[k+1]-model.times[k])
            best = dict(distance_m=d, key=k, fraction=t, time_s=float(time),
                        faces=[int(ids[0][i[n]]), int(ids[1][j[n]])],
                        hand_m=body_point(p[n]), leg_or_trunk_m=body_point(q[n]))

    def visit(k, left, right, i, j, p, q, depth):
        if radius() == 0.:
            return
        counts["depth"] = max(counts["depth"], depth)
        reach = radius()+rate[k]*(right-left)**2/8+GUARD_M
        pick = undecided(p, q, reach)
        if not len(pick):
            return
        if depth >= max_depth:
            counts["unresolved"] += len(pick)
            return
        counts["subdivisions"] += 1
        i, j = i[pick], j[pick]
        mid = (left+right)*.5
        # Only the surviving triangles need a new evaluation of the skin.
        vertices, index = np.unique(np.concatenate((a[i], b[j])).ravel(), return_inverse=True)
        points, _ = subset(model, vertices).skin(k, mid)
        pm, qm = np.split(points[index].reshape(-1, 3, 3), 2)
        observe(k, mid, i, j, pm, qm)
        visit(k, left, mid, i, j, (p[0][pick], pm), (q[0][pick], qm), depth+1)
        visit(k, mid, right, i, j, (pm, p[1][pick]), (qm, q[1][pick]), depth+1)

    first, _ = skin.skin(0, 0.)
    for k, limit in enumerate(rate):
        last, _ = skin.skin(k+1, 0.)
        # Subtract a common linear translation for the broad phase only.
        # This preserves distances at each time and leaves curvature unchanged.
        end = last-(last.mean(axis=0)-first.mean(axis=0))
        reach = radius()+limit/8+GUARD_M
        rows, cols = swept_boxes(np.concatenate((first[aa], end[aa]), axis=1),
                                 np.concatenate((first[bb], end[bb]), axis=1), reach)
        counts["candidate_pairs"] += len(rows)
        for start in range(0, len(rows), 4096):
            i, j = rows[start:start+4096], cols[start:start+4096]
            p = first[aa[i]], last[aa[i]]
            q = first[bb[j]], last[bb[j]]
            observe(k, 0., i, j, p[0], q[0])
            observe(k, 1., i, j, p[1], q[1])
            visit(k, 0., 1., i, j, p, q, 0)
        first = last
    lower = 0. if counts["unresolved"] else radius()
    upper = best["distance_m"] if best is not None else None
    return dict(hand_faces=len(a), leg_or_trunk_faces=len(b), counts=counts,
                lower_m=lower, upper_m=upper, closest_sample=best)


def measure(model, chart, *, search_m=SEARCH_M):
    assert np.isfinite(search_m) and search_m > 0., "invalid search radius"
    meta = model.doc["asset"]["extras"]
    assert meta["shapeBasis"] == chart.digest and np.array_equal(model.faces, chart.faces), "wrong chart"
    assert len(model.vertices) == len(chart.points_mm), "wrong vertex count"
    assert meta["motion"] == "kinematic" and len(model.doc.get("animations", [])) == 1, "expected one clip"
    assert (len(model.times) > 1 and np.isfinite(model.times).all()
            and (np.diff(model.times) > 0.).all()), "invalid key times"
    assert not any("weights" in node for node in model.nodes), "unexpected node morph weights"
    assert all(np.isfinite(keys).all() for keys in model.channels.values()), "nonfinite control"
    assert meta["id"] and meta["model"], "missing identity"
    sides = {name:bound(model, patches(chart, sign), search_m=search_m)
             for name, sign in (("left", 1), ("right", -1))}
    for side in sides.values():
        sample = side["closest_sample"]
        if sample:
            sample["source_regions"] = [np.unique(chart.regions[chart.faces[i]]).tolist()
                                        for i in sample["faces"]]
    return dict(id=meta["id"], model=meta["model"], basis_sha256=chart.digest,
                sha256=sha256(model.blob).hexdigest(), axes="X left, Y posterior, Z up",
                start_s=float(model.times[0]), end_s=float(model.times[-1]),
                search_m=search_m, resolution_m=RESOLUTION_M, guard_m=GUARD_M, sides=sides,
                qualification="Numerical surface distance on the exported clip. No directed rounding.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--solid", type=Path, default=Path(__file__).resolve().parents[1]/"assets/body.fpsolid")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with Python assertions enabled")
    chart = Chart(args.solid)
    failed = False
    for path in args.files:
        try:
            row = measure(Export(path), chart)
            failed |= any(not side["lower_m"] for side in row["sides"].values())
        except (AssertionError, IndexError, KeyError, ValueError, OSError, struct.error) as error:
            row = dict(error=str(error) or type(error).__name__)
            failed = True
        print(json.dumps(dict(file=path.name, **row), allow_nan=False), flush=True)
    raise SystemExit(int(failed))


if __name__ == "__main__":
    main()
