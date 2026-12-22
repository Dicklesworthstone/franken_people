"""Locate rig-to-surface contacts and measure lateral gaps in a skinned GLB.

X is anatomical left. Compare points at the same height Y and depth Z.
The two patches are fixed in the source chart, before posing the mesh.
"""
from fractions import Fraction
from math import dist

import numpy as np


def contact_interval(triangle, start, end):
    """Clip a shaft to one triangle, retaining coplanar spans and endpoints.

    Return a pair of parameters on [0, 1], or None for a miss. Use integer
    coordinates in the finest binary unit among the five input points.
    A floating point separating-axis test can reject even an exact vertex
    contact when the segment ends there instead of starting there.
    """
    def sub(a, b):
        return a[0]-b[0], a[1]-b[1], a[2]-b[2]

    def dot(a, b):
        return a[0]*b[0]+a[1]*b[1]+a[2]*b[2]

    def cross(a, b):
        return (a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0])

    ratios = [[float(x).as_integer_ratio() for x in p] for p in (start, end, *triangle)]
    scale = max(d for row in ratios for _, d in row)
    origin, tip, a, b, c = (tuple(x*(scale//d) for x, d in row) for row in ratios)
    delta = sub(tip, origin)
    n = cross(sub(b, a), sub(c, a))
    if not any(n):
        raise ValueError("degenerate candidate face")
    plane, slope = dot(n, sub(a, origin)), dot(n, delta)
    if not min(0, slope) <= plane <= max(0, slope):
        return None
    # A transverse line has one candidate point. For a coplanar line
    # intersect the segment with the three inward half-spaces.
    if slope:
        lower = upper = Fraction(plane, slope)
    else:
        lower, upper = 0, 1
    for p, q in ((a, b), (b, c), (c, a)):
        inward = cross(n, sub(q, p))
        limit, step = dot(inward, sub(p, origin)), dot(inward, delta)
        if step > 0:
            lower = max(lower, Fraction(limit, step))
        elif step < 0:
            upper = min(upper, Fraction(limit, step))
        elif limit > 0:
            return None
        if lower > upper:
            return None
    return lower, upper


def axis_contacts(points, faces, start, end):
    """Distances along the shoulder-to-elbow line in metres, one per face."""
    length = dist(start, end)
    assert length > 0 and np.isfinite(length), "invalid arm segment"
    # Use comparisons only until disjoint boxes have been discarded.
    # Count faces, including those at the seam and around a shared edge.
    indices = np.arange(len(faces))
    for axis in np.argsort(np.abs(np.subtract(end, start))):
        lo, hi = sorted((start[axis], end[axis]))
        coordinates = points[faces[indices], axis]
        indices = indices[(coordinates.min(axis=1) <= hi) & (coordinates.max(axis=1) >= lo)]
        if not indices.size:
            break
    hits = []
    for index in indices.tolist():
        try:
            interval = contact_interval(points[faces[index]], start, end)
        except ValueError:
            # Keep a failure if the candidate triangle has no plane.
            hits.append(dict(face=index, kind="unresolved", from_shoulder_m=None))
            continue
        if interval is not None:
            lo, hi = interval
            hits.append(dict(face=index, kind="point" if lo == hi else "overlap",
                             from_shoulder_m=[float(lo)*length, float(hi)*length]))
    return dict(length_m=length, hits=hits)


def patches(chart, sign):
    """Keep the elbow and lower upper arm, away from their join to the trunk."""
    x, _, z = chart.points_mm.T
    along = z - .46*(abs(x)-187.)
    arm = ((chart.regions == "arm") & (sign*x > 0.) & (z < 1350.)
           & (974. <= along) & (along < 1345.))
    ribs = ((chart.regions == "body") & (sign*x > 65.)
            & (825. <= z) & (z < 1400.))
    return tuple(np.flatnonzero(mask[chart.faces].all(axis=1)) for mask in (arm, ribs))


def candidates(first, second, *, projected=False):
    """Overlap closed boxes. Only the lateral gap calculation drops X."""
    assert len(first) and len(second), "empty surface patch"
    a, b = first.min(axis=1), first.max(axis=1)
    c, d = second.min(axis=1), second.max(axis=1)
    order = np.argsort(c[:, 1], kind="stable")
    heights = c[order, 1]
    # The running maximum is monotone even if the tallest triangle comes first.
    start = np.searchsorted(np.maximum.accumulate(d[order, 1]), a[:, 1])
    end = np.searchsorted(heights, b[:, 1], side="right")
    pairs = []
    for offset in range(0, len(first), 256):
        block = slice(offset, offset+256)
        counts = end[block]-start[block]
        i = np.repeat(np.arange(offset, offset+len(counts)), counts)
        j = order[np.arange(len(i)) + np.repeat(end[block]-counts.cumsum(), counts)]
        keep = (a[i, 1] <= d[j, 1]) & (a[i, 2] <= d[j, 2]) & (b[i, 2] >= c[j, 2])
        if not projected:
            keep &= (a[i, 0] <= d[j, 0]) & (b[i, 0] >= c[j, 0])
        if first is second:
            keep &= i < j
        pairs.append(np.stack((i[keep], j[keep])))
    return np.concatenate(pairs, axis=1)


def self_contacts(points, faces, ids):
    """Non-adjacent triangles touching in one junction, including coplanar faces."""
    patch = faces[ids]
    triangles = points[patch]
    assert np.isfinite(triangles).all(), "nonfinite patch"
    i, j = candidates(triangles, triangles)
    distinct = (patch[i, :, None] != patch[j, None, :]).all(axis=(1, 2))
    i, j = i[distinct], j[distinct]
    a, b = triangles[i], triangles[j]
    origin = a[:, :1]
    a, b = a-origin, b-origin

    def overlaps(axis):
        p = np.einsum("ijk,ik->ij", a, axis)
        q = np.einsum("ijk,ik->ij", b, axis)
        return (p.max(axis=1) >= q.min(axis=1)) & (q.max(axis=1) >= p.min(axis=1))

    def edges(t):
        return t[:, 1]-t[:, 0], t[:, 2]-t[:, 1], t[:, 0]-t[:, 2]

    u, v = edges(a), edges(b)
    m, n = np.cross(u[0], u[1]), np.cross(v[0], v[1])
    touch = overlaps(m) & overlaps(n)
    for edge in u:
        for other in v:
            touch &= overlaps(np.cross(edge, other))
    # Two coplanar faces can separate across an edge in their own plane.
    for side, normal in ((u, m), (v, n)):
        for edge in side:
            touch &= overlaps(np.cross(normal, edge))
    return np.column_stack((ids[i[touch]], ids[j[touch]]))


def cross(a, b):
    return a[:, 1]*b[:, 2] - a[:, 2]*b[:, 1]


def clearance(points, faces, arm_ids, trunk_ids, sign):
    """Return the smallest signed gap and touching face pairs, in output face order.

    Across the projected overlap of two triangles, the difference in X is
    affine. Its extrema occur at projected vertices inside the other triangle
    or at intersections of projected edges. A pair touches precisely when the
    range of differences includes zero. A negative minimum alone only establishes
    reversed lateral ordering, which can occur even between disjoint triangles.
    """
    assert sign in (-1, 1)
    arm, trunk = points[faces[arm_ids]], points[faces[trunk_ids]]
    assert np.isfinite(arm).all() and np.isfinite(trunk).all(), "nonfinite arm or trunk"
    i, j = candidates(arm, trunk, projected=True)
    sleeve = arm[i].transpose(1, 0, 2)
    wall = trunk[j].transpose(1, 0, 2)
    lo = np.full(len(i), np.inf)
    hi = -lo

    def accumulate(use, dx):
        distance = sign*dx
        np.minimum(lo, distance, out=lo, where=use)
        np.maximum(hi, distance, out=hi, where=use)

    def vertices_in_triangle(vertices, triangle, direction):
        a, b, c = triangle
        u, v = b-a, c-a
        det = cross(u, v)
        nonzero = det != 0.
        divisor = np.where(nonzero, det, 1.)
        for vertex in vertices:
            q = vertex-a
            s, t = cross(q, v)/divisor, cross(u, q)/divisor
            inside = nonzero & (s >= 0.) & (t >= 0.) & (s+t <= 1.)
            accumulate(inside, direction*(q[:, 0]-s*u[:, 0]-t*v[:, 0]))
        return nonzero

    projects_wall = vertices_in_triangle(sleeve, wall, 1.)
    projects_sleeve = vertices_in_triangle(wall, sleeve, -1.)
    # An exactly edge-on pair may have collinear projections. Do not treat
    # an unmeasured interval as positive clearance.
    assert (projects_wall | projects_sleeve).all(), "both arm and trunk triangles project edge-on"
    for k, a in enumerate(sleeve):
        u = sleeve[k-1]-a
        for h, b in enumerate(wall):
            v, q = wall[h-1]-b, b-a
            det = cross(u, v)
            divisor = np.where(det != 0., det, 1.)
            s, t = cross(q, v)/divisor, cross(q, u)/divisor
            inside = (det != 0.) & (s >= 0.) & (s <= 1.) & (t >= 0.) & (t <= 1.)
            accumulate(inside, s*u[:, 0]-t*v[:, 0]-q[:, 0])
    valid = lo <= hi
    assert valid.any(), "arm and trunk do not overlap in height and depth"
    pairs = np.column_stack((arm_ids[i], trunk_ids[j]))
    contacts = pairs[(lo <= 0.) & (hi >= 0.)]
    return dict(gap_m=float(lo.min()), faces=pairs[lo.argmin()].tolist(),
                projected_pairs=int(valid.sum())), contacts


class SurfaceWindows:
    """Same armpit and pelvis windows as the adjacent-face angle study."""

    def __init__(self, chart):
        self.faces = chart.faces
        self.sides = {side: (sign, *patches(chart, sign))
                      for side, sign in (("left", 1), ("right", -1))}
        self.junctions = {name: np.unique(chart.adjacent[mask])
                          for name, mask in chart.windows.items()}

    def measure(self, points, pose):
        windows, gaps, pairs = {}, {}, set()

        def record(key, hits):
            # The lateral patch can overlap an armpit window. Count the
            # same two triangles only once per pose in the combined total.
            windows[key] = dict(count=len(hits), examples=hits[:4].tolist())
            pairs.update(tuple(sorted(pair)) for pair in hits.tolist())

        for key, ids in self.junctions.items():
            record(key, self_contacts(points, self.faces, ids))
        if pose in ("stand", "calipers"):
            for side, (sign, arm, ribs) in self.sides.items():
                gaps[side], hits = clearance(points, self.faces, arm, ribs, sign)
                record(side, hits)
        return dict(contact_pairs=len(pairs), windows=windows, lateral=gaps,
                    clear=not pairs and all(row["gap_m"] > 0. for row in gaps.values()))
