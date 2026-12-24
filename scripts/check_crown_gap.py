"""Measure the smallest unsigned crown-to-skin gap at each sampled GLB pose.

python3 -B scripts/check_crown_gap.py --midpoints woman-mouth.glb man-mouth.glb

Requires NumPy and SciPy. Emit one JSON line per input, with a witness in the
delivered glTF frame. Keep the separate Blender crossing and topology checks.
Distances alone cannot tell which side of a closed surface a point lies on.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys
from time import monotonic

import numpy as np
from scipy.spatial import cKDTree

from check_face import crowns
from check_motion_surface import Export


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


FEATURES = ("edge through face", "crown vertex to skin face", "skin vertex to crown face",
            "crown vertex to skin edge", "skin vertex to crown edge", "edge to edge")


def closest(a, b):
    """Return a distance and both witnesses for each pair of triangles."""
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


def boxes(t):
    return t.min(axis=1), t.max(axis=1)


def candidates(a, b, bound):
    """Retain every pair that can match or beat a known surface distance."""
    # Round the search outwards only. Witnesses use the original coordinates.
    limit = bound + 128*np.finfo(float).eps*(1 + max(np.abs(a).max(), np.abs(b).max()))
    al, ah = boxes(a)
    bl, bh = boxes(b)
    ac, bc = (al+ah)/2, (bl+bh)/2
    ar, br = np.sqrt(squared(ah-al))/2, np.sqrt(squared(bh-bl))/2
    # A ball around each box covers the triangle. Bin by radius so one long
    # edge cannot inflate the search radius for the entire arch.
    bucket = np.frexp(ar)[1]
    for size in np.unique(bucket):
        ids = np.flatnonzero(bucket == size)
        tree = cKDTree(ac[ids])
        radius = limit + br + ar[ids].max()
        # A displaced arch can leave a very large search band. Do not
        # materialize the cartesian product of two meshes at once.
        batch = max(1, 262144 // len(ids))
        for start in range(0, len(b), batch):
            block = slice(start, start+batch)
            near = tree.query_ball_point(bc[block], radius[block], return_sorted=True)
            counts = np.fromiter(map(len, near), np.int64, len(near))
            if not counts.any():
                continue
            i = ids[np.fromiter((u for row in near for u in row), np.int64, int(counts.sum()))]
            j = np.repeat(start + np.arange(len(near)), counts)
            gap = np.maximum(0, np.maximum(al[i] - bh[j], bl[j] - ah[i]))
            keep = squared(gap) <= limit*limit
            if keep.any():
                yield i[keep], j[keep]


def measure(arch, skin, faces):
    """Minimize over both complete surfaces, keeping original triangle indices."""
    if not len(arch) or not len(faces):
        raise ValueError("missing skin or crown triangles")
    if not np.isfinite(arch).all() or not np.isfinite(skin).all():
        raise ValueError("non-finite position")
    # Any actual vertex pair gives an upper bound. Start near the arch,
    # expanding the box until the best vertex distance fits inside its band.
    lo, hi = arch.min(axis=(0, 1)), arch.max(axis=(0, 1))
    tooth_vertices = cKDTree(arch.reshape(-1, 3))
    band = .002

    def region_ids(band):
        keep = np.ones(len(faces), bool)
        for axis in range(3):
            col = skin[:, axis]
            for ok in (col >= lo[axis]-band, col <= hi[axis]+band):
                keep &= ok[faces[:, 0]] | ok[faces[:, 1]] | ok[faces[:, 2]]
        return np.flatnonzero(keep)

    ids = region_ids(band)
    vertices = np.unique(faces[ids] if len(ids) else faces)
    bound = float(tooth_vertices.query(skin[vertices])[0].min())
    if not np.isfinite(bound):
        raise ValueError("undefined vertex bound")
    if bound >= band or not len(ids):
        ids = region_ids(2*bound)
    region = skin[faces[ids]]
    best = None
    tested = 0
    for rows, cols in candidates(arch, region, bound):
        for start in range(0, len(rows), 4096):
            i, j = rows[start:start+4096], cols[start:start+4096]
            d, p, q, kind = closest(arch[i], region[j])
            tested += len(d)
            k = d.argmin()
            if best is None or d[k] < best["distance_m"]:
                best = dict(distance_m=float(d[k]), feature=FEATURES[kind[k]],
                            arch_triangle=int(i[k]), skin_triangle=int(ids[j[k]]),
                            crown_m=p[k].tolist(), skin_m=q[k].tolist())
    if best is None or best["distance_m"] > np.nextafter(bound, np.inf):
        raise ValueError("search lost the vertex witness")
    return dict(**best, tested_pairs=tested, vertex_bound_m=bound)


def inspect(path, blob, count, midpoints):
    if (len(blob) < 28 or blob[:8] != b"glTF\x02\x00\x00\x00"
            or int.from_bytes(blob[8:12], "little") != len(blob)):
        raise ValueError("invalid GLB header or file length")
    skin = Export(path, shared_meshes=("face",), blob=blob)
    meshes = {m["name"]: m for m in skin.doc["meshes"]}
    names = crowns(meshes)
    if len(names) != count:
        raise ValueError(f"expected {count} crowns, found {len(names)}")
    arch = Export(path, shared_meshes=names, blob=blob)
    if (not np.array_equal(skin.times, arch.times) or not len(skin.times)
            or not np.isfinite(skin.times).all()):
        raise ValueError("missing or inconsistent timeline")
    labels = []
    for name in names:
        index = meshes[name]["primitives"][0]["indices"]
        size = skin.doc["accessors"][index]["count"]
        if not size or size % 3:
            raise ValueError(f"invalid triangle count on {name}")
        labels.extend((name, i) for i in range(size//3))
    if len(labels) != len(arch.faces):
        raise ValueError("unexpected crown draws")
    rows = []
    for i, t in enumerate(skin.times):
        for f in ([0., .5] if midpoints and i+1 < len(skin.times) else [0.]):
            points, _ = skin.skin(i, f)
            teeth, _ = arch.skin(i, f)
            row = measure(teeth[arch.faces], points, skin.faces)
            name, face = labels[row.pop("arch_triangle")]
            time_s = float(t + f*(skin.times[i+1]-t)) if f else float(t)
            rows.append(dict(sample=i, fraction=f, time_s=time_s, crown=name, crown_triangle=face, **row))
    minimum = min(rows, key=lambda row: row["distance_m"])
    return dict(crowns=count, keys=len(skin.times),
                minimum=minimum, samples=rows, zero_gap=minimum["distance_m"] == 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("files", nargs="+", type=Path)
    parser.add_argument("--crowns", choices=(12, 16), type=int, default=16)
    parser.add_argument("--midpoints", action="store_true", help="also sample halfway between adjacent keys")
    args = parser.parse_args()
    if not __debug__:
        parser.error("the GLB reader requires Python assertions")
    failed = False
    for path in args.files:
        start = monotonic()
        result = dict(file=str(path), frame="glTF Y-up", unit="metre", midpoints=args.midpoints,
                      requested_crowns=args.crowns)
        try:
            blob = path.read_bytes()
            result["sha256"] = sha256(blob).hexdigest()
            result.update(inspect(path, blob, args.crowns, args.midpoints))
            result["exit"] = int(result["zero_gap"])
        except Exception as exc:
            reason = str(exc) or ("inconsistent GLB data" if isinstance(exc, AssertionError) else type(exc).__name__)
            result.update(error=reason, exit=1)
        failed |= bool(result["exit"])
        print(json.dumps(dict(**result, seconds=monotonic()-start), allow_nan=False), flush=True)
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())
