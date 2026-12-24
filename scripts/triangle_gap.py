"""Unsigned distances between paired triangles in one frame and unit system."""
import numpy as np


def dot(a, b):
    return np.einsum("ij,ij->i", a, b)


def squared(a):
    return dot(a, a)


def normal(t):
    n = np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0])
    size = np.sqrt(squared(n))
    if not np.all(size > 0):
        raise ValueError("degenerate triangle in clearance search")
    return n / size[:, None]


def inside(p, t, n):
    """Test the three oriented edge half-planes in a triangle's plane."""
    ok = np.ones(len(n), bool)
    for k in range(3):
        a = t[:, k]
        ok &= dot(np.cross(t[:, (k+1) % 3] - a, p - a), n) >= 0
    return ok


def closest(a, b):
    """Return distances, points on a and b, and the winning feature per pair.

    Codes are 0 for piercing, 1/2 for vertex to face, 3/4 for vertex to edge
    and 5 for two edge interiors. Odd vertex codes start on a, even on b.
    """
    if not len(a) or a.shape != b.shape or a.shape[1:] != (3, 3):
        raise ValueError("expected paired triangles")
    best = np.full(len(a), np.inf)
    first, second = np.empty((2, len(a), 3))
    feature = np.empty(len(a), dtype=np.int8)

    def offer(p, q, code, valid=True):
        d = squared(p - q)
        better = (d < best) & valid
        best[better] = d[better]
        first[better], second[better] = p[better], q[better]
        feature[better] = code

    # Test both directions. A crossing can be entirely inside one face.
    for swap, (s, t) in enumerate(((a, b), (b, a))):
        n = normal(t)
        for k in range(3):
            p, v = s[:, k], s[:, (k+1) % 3]
            h = dot(p - t[:, 0], n)
            foot = p - n * h[:, None]
            offer(foot if swap else p, p if swap else foot, 1 + swap, inside(foot, t, n))
            g = dot(v - t[:, 0], n)
            across = (h != g) & (h*g <= 0)
            if np.any(across):
                fraction = np.divide(h, h-g, out=np.zeros_like(h), where=across)
                q = p + (v-p) * fraction[:, None]
                offer(q, q, 0, across & inside(q, t, n))
            for j in range(3):
                r = t[:, j]
                u = t[:, (j+1) % 3] - r
                # The closest point on a finite segment includes its endpoints.
                fraction = np.clip(dot(p-r, u) / squared(u), 0, 1)
                foot = r + u * fraction[:, None]
                offer(foot if swap else p, p if swap else foot, 3 + swap)

    # Parallel edges already have a minimum at an endpoint of one segment.
    # Two skew edges can have a closer pair strictly inside both segments.
    for k in range(3):
        p = a[:, k]
        u = a[:, (k+1) % 3] - p
        for j in range(3):
            q = b[:, j]
            v = b[:, (j+1) % 3] - q
            n = np.cross(u, v)
            scale = squared(n)
            s, t = dot(np.cross(q-p, v), n), dot(np.cross(q-p, u), n)
            interior = (s > 0) & (s < scale) & (t > 0) & (t < scale)
            if np.any(interior):
                inv = np.divide(1., scale, out=np.zeros_like(scale), where=interior)
                offer(p + u * (s*inv)[:, None], q + v * (t*inv)[:, None], 5, interior)
    if not np.isfinite(best).all():
        raise ValueError("undefined clearance")
    return np.sqrt(best), first, second, feature
