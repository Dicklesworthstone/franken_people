"""Find exact edge/face crossings between distinct Sculta reference parts.

python3 scripts/check_atlas_pairs.py assets/anatomy.fpsolid

Reports one strict piercing per unordered pair with a hit, in source order.
Exit 0 means the inventory ran to completion. Absence of a witness cannot
rule out containment, tangency, coplanarity or boundary-only intersections.
This does not judge attachments, fitted poses, tissue loads or injury.
"""
import argparse
from collections import Counter
from dataclasses import dataclass
from functools import cached_property
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import struct
import zlib

from check_sections import read_object


# Bound the diagnostic independently of file claims. The atlas has 345 parts,
# 389,581 vertices and 778,066 faces with the lungs, airway and diaphragm.
# Reject incomplete runs.
MAX_FILE = 32 << 20
MAX_HEADER = 4 << 20
MAX_PARTS = 1024
MAX_VERTICES = 400_000
MAX_FACES = 800_000
MAX_CANDIDATES = 3_000_000


def inflate(block, limit):
    stream = zlib.decompressobj()
    data = stream.decompress(block, limit + 1)
    if len(data) > limit or not stream.eof or stream.unused_data:
        raise ValueError("oversized, truncated or trailing compressed data")
    return data


def area_nonzero(a, b, c):
    u = [x-y for x, y in zip(a, c)]
    v = [x-y for x, y in zip(b, c)]
    return any(u[i]*v[i-1] != u[i-1]*v[i] for i in range(3))


def decode(raw):
    """Read contiguous little-endian streams without fitting or float conversion."""
    if len(raw) > MAX_FILE or len(raw) < 12 or raw[:8] != b"SCLANAT2":
        raise ValueError("expected a bounded SCLANAT2 file")
    start = 12 + struct.unpack_from("<I", raw, 8)[0]
    index = read_object(inflate(raw[12:start], MAX_HEADER), "atlas index")
    if index.get("credit") != "Original FrankenPeople solids authored with Sculta":
        raise ValueError("unexpected source credit")
    parts = index.get("parts")
    if not isinstance(parts, list) or not 1 <= len(parts) <= MAX_PARTS:
        raise ValueError("invalid part count")
    meshes = {}
    end = total_vertices = total_faces = 0
    for i, p in enumerate(parts):
        if not isinstance(p, dict) or any(
            type(p.get(k)) is not int for k in ("vertices", "triangles", "length", "offset")
        ):
            raise ValueError(f"invalid part record {i}")
        name, layer = p.get("id"), p.get("layer")
        if (not isinstance(name, str) or not name.strip() or name in meshes
                or not isinstance(layer, str) or not layer.strip() or "/" in layer):
            raise ValueError(f"invalid or duplicate identifier or layer at part {i}")
        nv, nf = p["vertices"], p["triangles"]
        total_vertices += nv
        total_faces += nf
        if (not 3 <= nv <= 65536 or nf < 1 or total_vertices > MAX_VERTICES
                or total_faces > MAX_FACES):
            raise ValueError(f"{name}: invalid mesh counts")
        if p["offset"] != end or p["length"] <= 0 or start + end + p["length"] > len(raw):
            raise ValueError(f"{name}: invalid block range")
        offset = start + end
        end += p["length"]
        size = 12*nv + 6*nf
        data = inflate(raw[offset:start+end], size)
        if len(data) != size:
            raise ValueError(f"{name}: inconsistent mesh size")
        points = list(struct.iter_unpack("<3i", data[:12*nv]))
        faces = list(struct.iter_unpack("<3H", data[12*nv:]))
        for j, (a, b, c) in enumerate(faces):
            if max(a, b, c) >= nv or not area_nonzero(points[a], points[b], points[c]):
                raise ValueError(f"{name}: invalid triangle {j}")
        meshes[name] = Mesh(name, layer, points, faces)
    if start + end != len(raw):
        raise ValueError("trailing atlas data")
    groups = index.get("groups")
    if not isinstance(groups, dict):
        raise ValueError("expected group index")
    for key, group in groups.items():
        members = group.get("members") if isinstance(group, dict) else None
        if (not isinstance(members, list) or not members
                or any(not isinstance(x, str) or x not in meshes for x in members)
                or len(set(members)) != len(members)):
            raise ValueError(f"{key}: invalid group membership")
    return list(meshes.values())


def orient(a, b, c, d):
    """Six times signed volume in cubic micrometres. Python integers are exact."""
    x, y, z = a[0]-d[0], a[1]-d[1], a[2]-d[2]
    i, j, k = b[0]-d[0], b[1]-d[1], b[2]-d[2]
    u, v, w = c[0]-d[0], c[1]-d[1], c[2]-d[2]
    return x*(j*w-k*v) - y*(i*w-k*u) + z*(i*v-j*u)


def piercing(p, q, a, b, c):
    # The endpoints must straddle the plane. Viewed along pq, all three
    # directed sides must put the intersection strictly inside the triangle.
    h, k = orient(a, b, c, p), orient(a, b, c, q)
    if h*k >= 0:
        return None
    r, s, t = orient(p, q, a, b), orient(p, q, b, c), orient(p, q, c, a)
    if r*s > 0 and r*t > 0:
        return h, k, r, s, t
    return None


def bounds(points):
    return tuple((min(axis), max(axis)) for axis in zip(*points))


def overlaps(a, b):
    return all(low <= other_high and other_low <= high
               for (low, high), (other_low, other_high) in zip(a, b))


class Boxes:
    """Median split of triangle boxes. Keep boundary candidates for the exact test."""

    def __init__(self, items):
        self.bounds = tuple((min(lo for lo, _ in axis), max(hi for _, hi in axis))
                            for axis in zip(*(box for _, box in items)))
        if len(items) <= 8:
            self.items = items
            self.children = ()
        else:
            axis = max(range(3), key=lambda i: self.bounds[i][1]-self.bounds[i][0])
            items.sort(key=lambda item: sum(item[1][axis]))
            mid = len(items)//2
            self.items = ()
            self.children = (Boxes(items[:mid]), Boxes(items[mid:]))

    def candidates(self, box):
        for i, other in self.items:
            if overlaps(box, other):
                yield i
        for node in self.children:
            if overlaps(box, node.bounds):
                yield from node.candidates(box)


@dataclass
class Mesh:
    name: str
    layer: str
    points: list
    faces: list

    def triangle(self, index):
        return tuple(self.points[i] for i in self.faces[index])

    @cached_property
    def box(self):
        return bounds(self.points)

    @cached_property
    def tree(self):
        return Boxes([(i, bounds(self.triangle(i))) for i in range(len(self.faces))])


def witness(left, right, counts):
    # Sorting by file index makes the witness independent of the box-tree layout.
    for i in sorted(left.tree.candidates(right.box)):
        a = left.triangle(i)
        for j in sorted(right.tree.candidates(bounds(a))):
            counts["triangle_pairs_tested"] += 1
            if counts["triangle_pairs_tested"] > MAX_CANDIDATES:
                raise ValueError("triangle pair budget exceeded, inventory incomplete")
            b = right.triangle(j)
            for x, y, m, n, source, target in (
                (left, right, i, j, a, b), (right, left, j, i, b, a)
            ):
                for side in range(3):
                    points = (source[side], source[(side+1) % 3], *target)
                    volumes = piercing(*points)
                    if volumes:
                        # Strings preserve even determinants too large for a JS number.
                        return dict(edge=x.name, face=y.name, indices=[m, side, n],
                                    points_um=points, determinants=list(map(str, volumes)))
    return None


def inventory(raw):
    parts = decode(raw)
    tests, pairs = Counter(), Counter()
    counts = dict(part_boxes_disjoint=0, triangle_pairs_tested=0)
    hits = []
    for left, right in combinations(parts, 2):
        layer = "/".join(sorted((left.layer, right.layer)))
        tests[layer] += 1
        if not overlaps(left.box, right.box):
            counts["part_boxes_disjoint"] += 1
            continue
        hit = witness(left, right, counts)
        if hit:
            pairs[layer] += 1
            hits.append(dict(layer=layer, **hit))
    return dict(schema="frankenpeople.atlas-crossings/1", sha256=sha256(raw).hexdigest(),
                frame="Sculta reference, +X left, -Y anterior, +Z up",
                scope="Strict edge-interior to face-interior crossings only",
                parts=len(parts), total_pairs=sum(tests.values()), crossing_pairs=len(hits),
                tests=tests, pairs=pairs, search=counts, witnesses=hits)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("atlas", type=Path)
    args = parser.parse_args()
    try:
        with args.atlas.open("rb") as stream:
            result = inventory(stream.read(MAX_FILE + 1))
    except (OSError, ValueError, zlib.error, RecursionError) as exc:
        parser.error(f"{args.atlas}: {exc}")
    print(json.dumps(result, sort_keys=True, separators=(",", ":"), allow_nan=False))


if __name__ == "__main__":
    main()
