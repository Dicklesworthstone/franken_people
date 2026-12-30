"""Measure each hand against both legs and the trunk, and the legs against each other.

Use the plain animated surface from people animate --motion walk. Distances
are in metres on the exported skin. Use --between for numerical bounds
on disjoint patches over the interpolated clip. Neither mode measures pressure.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct

import numpy as np

from check_swing import Chart, Export, GUARD_M, RESOLUTION_M, bound, dot, nearest, patches


class Patch:
    """Keep the faces together by location at rest. Refit the boxes at every pose."""

    def __init__(self, chart, ids):
        # Equal halves allow NumPy to refit a whole level at a time.
        # Repeating a face for padding leaves the minimum unchanged.
        assert len(ids), 'empty surface patch'
        n = 1 << (len(ids)-1).bit_length()
        order = ids[np.arange(n)*len(ids)//n]
        centres = chart.points_mm[chart.faces[order]].mean(axis=1)
        rows = np.arange(n)[None, :]
        while rows.shape[1] > 1:
            cloud = centres[rows]
            axis = np.ptp(cloud, axis=1).argmax(axis=1)
            values = cloud[np.arange(len(rows)), :, axis]
            rows = np.take_along_axis(rows, np.argsort(values, axis=1, kind="stable"), axis=1)
            rows = rows.reshape(len(rows)*2, -1)
        self.ids = order[rows.ravel()]
        self.triangles = chart.faces[self.ids]

    def bounds(self, p):
        a, b, c = (p[i] for i in self.triangles.T)
        lo = np.minimum(a, np.minimum(b, c))
        hi = np.maximum(a, np.maximum(b, c))
        levels = [(lo, hi, a)]
        while len(lo) > 1:
            lo = np.minimum(lo[::2], lo[1::2])
            hi = np.maximum(hi[::2], hi[1::2])
            a = a[::2]
            levels.append((lo, hi, a))
        return levels[::-1]


def candidates(first, second, *, touch=False):
    """Pair closest faces or find one closest face per site in the first level."""
    n = len(first[0][0])
    best = np.full(n, 0. if touch else np.inf)
    i = np.arange(n)
    j = np.zeros(n, dtype=int)
    for level in range(1, max(len(first), len(second))):
        if level < len(first):
            i = np.column_stack((2*i, 2*i+1)).ravel()
            j = j.repeat(2)
        if level < len(second):
            i = i.repeat(2)
            j = np.column_stack((2*j, 2*j+1)).ravel()
        a, b, x = first[min(level, len(first)-1)]
        c, d, y = second[min(level, len(second)-1)]
        # Each pair of representatives gives an attainable upper bound.
        # The gaps along the three axes bound every pair in these boxes.
        gap = np.maximum(0., np.maximum(a[i]-d[j], c[j]-b[i]))
        delta = x[i]-y[j]
        if len(first) == 1:
            np.minimum.at(best, i, dot(delta, delta))
            limit = best[i]
        else:
            best[0] = min(best[0], dot(delta, delta).min())
            limit = best[0]
        keep = dot(gap, gap) <= (np.sqrt(limit)+GUARD_M)**2
        i, j = i[keep], j[keep]
    return i, j


def separation(p, first, second):
    a, b = first[0], second[0]
    i, j = candidates(first[1], second[1])
    # Box corners often overlap for oblique triangles. A gap projected
    # on any axis is also a lower bound. Use one vertex on each face
    # to set both a trial direction and an attainable upper bound.
    x, y = p[a.triangles[i]], p[b.triangles[j]]
    axis = y[:, 0]-x[:, 0]
    length = np.linalg.norm(axis, axis=1)
    high = np.einsum("ijk,ik->ij", x, axis).max(axis=1)
    low = np.einsum("ijk,ik->ij", y, axis).min(axis=1)
    keep = low-high <= (length.min()+GUARD_M)*length
    i, j = i[keep], j[keep]
    x, y = nearest(x[keep], y[keep])
    gap = dot(x-y, x-y)
    k = gap.argmin()
    return dict(distance_m=float(np.sqrt(gap[k])), faces=[int(a.ids[i[k]]), int(b.ids[j[k]])])


def signed(sites, p, wall):
    """Distance to the trunk or legs. Sign by local outward normal, negative inward."""
    patch, boxes = wall
    i, j = candidates([(sites, sites, sites)], boxes)
    target = p[patch.triangles[j]]
    a, b, c = target.transpose(1, 0, 2)
    normal = np.cross(b-a, c-a)
    area = np.linalg.norm(normal, axis=1)
    assert (area > 0.).all(), "degenerate wall triangle"
    normal /= area[:, None]
    point = sites[i]
    height = dot(point-a, normal)
    side = np.ones(len(point), dtype=bool)
    edge = np.full(len(point), np.inf)
    for x, y in ((a, b), (b, c), (c, a)):
        direction, offset = y-x, point-x
        side &= dot(normal, np.cross(direction, offset)) >= 0.
        t = np.clip(dot(offset, direction)/dot(direction, direction), 0., 1.)
        gap = offset-t[:, None]*direction
        edge = np.minimum(edge, dot(gap, gap))
    distance = np.where(side, abs(height), np.sqrt(edge))
    # Pick the incident plane for the closest point. A shared edge or
    # vertex can be tied. Use all tied outward normals for the sign.
    result = []
    for site in range(len(sites)):
        idx = np.flatnonzero(i == site)
        closest = distance[idx].min()
        tied = idx[distance[idx] <= closest+GUARD_M]
        result.append(float(np.copysign(closest, height[tied].sum())))
    return result


def seam_contacts(points, wall, join):
    """Do non-neighbouring faces cross at the continuous inner-thigh seam?"""
    patch, boxes = wall
    tri = points[join.triangles]
    bounds = [(tri.min(axis=1), tri.max(axis=1), tri[:, 0])]
    i, j = candidates(bounds, boxes, touch=True)
    a, b = join.triangles[i], patch.triangles[j]
    separate = (a[:, :, None] != b[:, None, :]).all(axis=(1, 2))
    if not separate.any():
        return []
    i, j = i[separate], j[separate]
    x, y = nearest(tri[i], points[patch.triangles[j]])
    hit = dot(x-y, x-y) <= GUARD_M**2
    pairs = np.column_stack((join.ids[i[hit]], patch.ids[j[hit]]))
    return np.unique(np.sort(pairs, axis=1), axis=0).tolist()


def landmarks(m, chart, sign):
    """Five tips on the distal axes and a point over the centre of the palm."""
    suffix = ".L" if sign > 0 else ".R"
    heads = {m.nodes[i]["name"][:-2]: frame[:3, 3] for i, frame in enumerate(np.linalg.inv(m.binds))
             if m.nodes[i]["name"].endswith(suffix)}
    side = chart.points_mm[:, 0]*sign > 0.
    sites = {}
    for digit, name in enumerate(("thumb", "index", "middle", "ring", "little")):
        base = f"finger{digit+1}-"
        end = heads[base+"3"]-heads[base+"2"]
        ids = np.flatnonzero(side & (chart.regions == f"digit{digit}"))
        sites[name] = int(ids[(m.vertices[ids]@end).argmax()])
    # Use the same frame as Body::hand_axes. Find the skin on the palm
    # above the midpoint from the wrist to the middle knuckle.
    wrist = heads["wrist"]
    along = heads["finger3-1"]-wrist
    palm = -sign*np.cross(along, heads["finger5-1"]-heads["finger2-1"])
    aim = wrist+.5*along
    ids = np.flatnonzero(side & (chart.regions == "arm") & (chart.points_mm[:, 2] < 1000.))
    offset = m.vertices[ids]-aim
    keep = ((offset@palm) > 0.) & (np.linalg.norm(offset, axis=1) < .5*np.linalg.norm(along))
    axes = offset[keep] - ((offset[keep]@palm)/(palm@palm))[:, None]*palm
    sites["palm"] = int(ids[keep][dot(axes, axes).argmin()])
    return sites


SIDES = (("left", 1), ("right", -1))


def surface(chart):
    x = chart.points_mm[:, 0]
    leg = (chart.regions == "leg")[chart.faces].any(axis=1)
    body = (chart.regions == "body")[chart.faces].any(axis=1)
    groups = dict(wall=Patch(chart, np.flatnonzero(leg | body)))
    between = leg.copy()
    for side, sign in SIDES:
        hand, _ = patches(chart, sign)
        groups[side] = Patch(chart, hand)
        # Omit the strip joining the two thighs across the midline.
        separate = (sign*x[chart.faces] > 0.).all(axis=1)
        groups[side+"_leg"] = Patch(chart, np.flatnonzero(leg & separate))
        between &= ~separate
    return groups, Patch(chart, np.flatnonzero(between))


def inspect(points, surface, sites):
    groups, join = surface
    frame = {name: (patch, patch.bounds(points)) for name, patch in groups.items()}
    values = signed(points[[k for side in sites.values() for k in side.values()]], points, frame["wall"])
    row = dict(thighs=separation(points, frame["left_leg"], frame["right_leg"]))
    for side, _ in SIDES:
        record = separation(points, frame[side], frame["wall"])
        record["sites_m"] = dict(zip(sites[side], values[:6], strict=True))
        values = values[6:]
        row[side] = record
    row["seam_contacts"] = seam_contacts(points, frame["wall"], join)
    return row


def validate(m, chart):
    meta = m.doc["asset"]["extras"]
    assert meta["shapeBasis"] == chart.digest and np.array_equal(m.faces, chart.faces), "wrong chart"
    assert len(m.vertices) == len(chart.points_mm), "wrong vertex count"
    assert meta["motion"] == "kinematic" and len(m.doc.get("animations", [])) == 1, "expected one clip"
    assert len(m.times) > 1 and np.isfinite(m.times).all() and (np.diff(m.times) > 0.).all(), "invalid times"
    assert not any("weights" in node for node in m.nodes), "unexpected node weights"
    playback = meta["playback"]
    assert (len(m.times) == playback["samples"] and m.times[0] == 0.
            and np.float32(playback["duration_s"]) == m.times[-1]), "incomplete walk"
    # The exporter omits constant channels. Require the links that
    # actually swing. A missing arm must not pass as a stationary hand.
    units = ("upperleg01", "lowerleg01", "upperarm01", "lowerarm01", "wrist")
    names = {m.nodes[k]["name"] for k, action in m.channels if action == "rotation"}
    for end in (".L", ".R"):
        assert all(part+end in names for part in units), "missing swing channel"
    for (_, action), values in m.channels.items():
        assert len(values) == len(m.times) and np.isfinite(values).all(), "invalid control"
        if action == "rotation":
            assert (abs(np.linalg.norm(values, axis=1)-1.) < 1e-6).all(), "invalid rotation"


def measure(m, chart, groups):
    validate(m, chart)
    meta = m.doc["asset"]["extras"]
    sites = {side: landmarks(m, chart, sign) for side, sign in SIDES}
    records = []
    for key, time in enumerate(m.times):
        points, _ = m.skin(key, 0.)
        frame = inspect(points, groups, sites)
        records.append(dict(key=key, at_s=float(time), **frame))
    minima = {part: min(row[part]["distance_m"] for row in records) for part in ("thighs", "left", "right")}
    for side, _ in SIDES:
        minima[side+"_sites"] = min(min(row[side]["sites_m"].values()) for row in records)
    clear = all(v > GUARD_M for v in minima.values()) and not any(r["seam_contacts"] for r in records)
    return dict(id=meta["id"], model=meta["model"], basis_sha256=chart.digest,
                sha256=sha256(m.blob).hexdigest(), vertices=sites, minimum_m=minima,
                keys=records, passed=clear, guard_m=GUARD_M)


def swept(m, chart, groups):
    """Enclose the minimum on the two disjoint leg patches and on each hand.

    A finite search radius is enough to prove separation. Adjacent triangles
    on the joining strip share vertices, so keep that check at the keys.
    """
    validate(m, chart)
    parts, _ = groups
    distances = {}
    for name, first, second, radius in (
        ("thighs", "left_leg", "right_leg", .001),
        ("left", "left", "wall", .005),
        ("right", "right", "wall", .005),
    ):
        ids = [np.unique(parts[k].ids) for k in (first, second)]
        values = bound(m, ids, search_m=radius)
        # check_swing names the first patch "hand". For the thigh
        # comparison both points are on legs.
        point = values["closest_sample"]
        if point is not None:
            point["points_m"] = [point.pop("hand_m"), point.pop("leg_or_trunk_m")]
        counts = [values.pop("hand_faces"), values.pop("leg_or_trunk_faces")]
        distances[name] = dict(patches=[first, second], faces=counts, search_m=radius, **values)
    meta = m.doc["asset"]["extras"]
    return dict(id=meta["id"], model=meta["model"], basis_sha256=chart.digest,
                sha256=sha256(m.blob).hexdigest(), intervals=distances,
                axes="X left, Y posterior, Z up", guard_m=GUARD_M, resolution_m=RESOLUTION_M,
                passed=all(v["lower_m"] > GUARD_M for v in distances.values()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--between", action="store_true", help="measure intervals instead of keys")
    parser.add_argument("--solid", type=Path, default=Path(__file__).resolve().parents[1]/"assets/body.fpsolid")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with Python assertions enabled")
    chart = Chart(args.solid)
    groups = surface(chart)
    inspect_clip = swept if args.between else measure
    failed = False
    for path in args.files:
        try:
            row = inspect_clip(Export(path), chart, groups)
        except (AssertionError, IndexError, KeyError, TypeError, ValueError, OSError, struct.error, np.linalg.LinAlgError) as error:
            row = dict(passed=False, error=str(error) or type(error).__name__)
        print(json.dumps(dict(file=path.name, **row), allow_nan=False), flush=True)
        failed |= not row["passed"]
    raise SystemExit(int(failed))


if __name__ == "__main__":
    main()
