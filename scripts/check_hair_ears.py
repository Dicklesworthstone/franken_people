"""Check both faces of every scalp ribbon for proper crossings of a fitted pinna.

All positions are delivered glTF millimetres in one frame. A crossing requires
an edge to straddle a face plane. Tangencies and coplanar overlap are separate.
"""
import numpy as np
from scipy.spatial import cKDTree

from triangle_gap import dot, squared


def ear_indices(model):
    """Export concatenates the three draws in this order, each with its own points."""
    offsets = {}
    start = 0
    for name in ("face", "pinna_L", "pinna_R"):
        mesh, = [m for m in model.doc["meshes"] if m["name"] == name]
        draw, = mesh["primitives"]
        size = model.doc["accessors"][draw["indices"]]["count"] // 3
        if size == 0:
            raise ValueError(f"empty {name}")
        if name != "face":
            offsets[name] = model.faces[start:start + size]
        start += size
    if start != len(model.faces):
        raise ValueError("unexpected skin sections")
    return offsets


def exact_hit(edges, face):
    """Classify with integers on a common grid. Only the witness is rounded."""
    # Every stored binary coordinate is an integer divided by a power of two.
    ratios = [float(x).as_integer_ratio() for tri in (face, edges) for x in tri.flat]
    scale = max(q for _, q in ratios)
    values = iter(p * (scale // q) for p, q in ratios)
    a, b, c, *vertices = zip(values, values, values)

    def sub(u, v):
        return u[0]-v[0], u[1]-v[1], u[2]-v[2]

    def cross(u, v):
        return (u[1]*v[2] - u[2]*v[1], u[2]*v[0] - u[0]*v[2], u[0]*v[1] - u[1]*v[0])

    def project(u, v):
        return u[0]*v[0] + u[1]*v[1] + u[2]*v[2]

    n = cross(sub(b, a), sub(c, a))
    if n == (0, 0, 0):
        raise ValueError("degenerate triangle in clearance search")
    heights = [project(n, sub(x, a)) for x in vertices]
    for i in range(3):
        j = (i + 1) % 3
        h, k = heights[i], heights[j]
        if h*k >= 0:
            continue
        # Signed volumes of the three tetrahedra sharing the crossing
        # edge give the barycentric signs. Zeros include the rim.
        x, y = vertices[i], vertices[j]
        direction = sub(y, x)
        sides = [project(direction, cross(sub(p, x), sub(q, x)))
                 for p, q in ((a, b), (b, c), (c, a))]
        if min(sides) >= 0 or max(sides) <= 0:
            return [(h*v - k*u) / ((h-k)*scale) for u, v in zip(x, y)]
    return None


def pierce(edges, faces):
    """One witness per pair. Reject clear same-side pairs in bulk."""
    edges = np.asarray(edges, dtype=np.float64)
    faces = np.asarray(faces, dtype=np.float64)
    with np.errstate(over="ignore", invalid="ignore", under="ignore"):
        u = faces[:, 1] - faces[:, 0]
        v = faces[:, 2] - faces[:, 0]
        r = edges - faces[:, :1]
        height = np.einsum("ijk,ik->ij", r, np.cross(u, v))
        # A scalar triple product sums six triple products. Each term
        # accumulates at most eight roundings including the differences.
        # Bound their absolute error with room for subnormals near zero.
        span = np.maximum(np.abs(u), np.abs(v)).max(axis=1)
        span = np.maximum(span, np.abs(r).max(axis=(1, 2)))
        error = 64 * np.finfo(float).eps * np.maximum(1., span)**3
        clear = (height.min(axis=1) > error) | (height.max(axis=1) < -error)
    found = np.zeros(len(edges), bool)
    points = np.zeros((len(edges), 3))
    for i in np.flatnonzero(~clear):
        point = exact_hit(edges[i], faces[i])
        if point is not None:
            found[i] = True
            points[i] = point
    return found, points


def candidates(centre, radius, starts, ear):
    """Cover each entire ribbon segment with balls, then test the original triangles.

    The segment's convex hull is inside the centreline expanded by the larger
    half-width. Cover each subinterval using half its length plus that width.
    The spacing changes the work, never the geometry tested.
    """
    low, high = ear.min((0, 1)), ear.max((0, 1))
    a, b = centre[starts], centre[starts + 1]
    r = np.maximum(radius[starts], radius[starts + 1])
    ids = np.flatnonzero(((np.maximum(a, b) + r[:, None] >= low)
                        & (np.minimum(a, b) - r[:, None] <= high)).all(axis=1))
    if not len(ids):
        return
    targets = ear.mean(1)
    cover = np.linalg.norm(ear-targets[:, None], axis=2).max(1)
    tree = cKDTree(targets)
    for start in range(0, len(ids), 1024):
        parts = ids[start:start+1024]
        v = b[parts] - a[parts]
        length = np.sqrt(squared(v))
        n = np.clip(np.ceil(length / 1.5), 1, 32).astype(int)
        owner = np.repeat(np.arange(len(parts)), n)
        u = (np.arange(len(owner)) - (np.cumsum(n)-n)[owner] + .5) / n[owner]
        samples = a[parts[owner]] + v[owner]*u[:, None]
        bound = (r[parts] + .5*length/n)[owner] + cover.max() + 1e-9
        near = tree.query_ball_point(samples, bound, return_sorted=True)
        counts = np.fromiter(map(len, near), np.int64, len(near))
        if not counts.any():
            continue
        i = np.repeat(owner, counts)
        j = np.fromiter((k for group in near for k in group), np.int64, int(counts.sum()))
        # A second bound uses each ear triangle's own radius.
        delta = targets[j] - a[parts[i]]
        d = squared(v[i])
        t = np.divide(dot(delta, v[i]), d, out=np.zeros_like(d), where=d > 0)
        gap = delta - v[i] * np.clip(t, 0., 1.)[:, None]
        keep = squared(gap) <= (r[parts[i]] + cover[j] + 1e-9)**2
        pairs = np.unique(parts[i[keep]] * len(ear) + j[keep])
        if len(pairs):
            yield np.divmod(pairs, len(ear))


def crossings(points, quads, first, ears):
    """Rows and triangles come from the validated contiguous GLB strips."""
    if not np.isfinite(points).all() or not len(quads):
        raise ValueError("missing or non-finite hair")
    centre = (points[::2] + points[1::2]) * .5
    radius = np.linalg.norm(points[::2] - points[1::2], axis=1) * .5
    starts = quads[:, 0] // 2
    report = {}
    for side, ear in ears.items():
        if not len(ear) or not np.isfinite(ear).all():
            raise ValueError(f"missing or non-finite {side}")
        pairs = hits = 0
        strips = set()
        witness = None
        for i, j in candidates(centre, radius, starts, ear):
            for half in range(2):
                ribbon = points[quads[i, 3*half:3*half+3]]
                pinna = ear[j]
                forward, p = pierce(ribbon, pinna)
                reverse, q = pierce(pinna, ribbon)
                crossed = np.flatnonzero(forward | reverse)
                pairs += len(i)
                hits += len(crossed)
                if len(crossed):
                    owners = np.searchsorted(first, quads[i[crossed], 0], side="right") - 1
                    strips.update(owners.tolist())
                    if witness is None:
                        k = crossed[0]
                        witness = dict(strip=int(owners[0]), ribbon_face=int(2*i[k] + half),
                                       ear_face=int(j[k]), point_mm=(p[k] if forward[k] else q[k]).tolist())
        report[side] = dict(ear_faces=len(ear), tested_pairs=pairs, crossing_pairs=hits,
                            crossing_strips=len(strips), witness=witness)
    return report
