"""Challenge the crossing diagnostic and independently replay its witnesses.

python3 scripts/test_atlas_pairs.py assets/anatomy.fpsolid
Additional arguments can be the packs from both clean builds.
"""
import argparse
from collections import Counter
from copy import deepcopy
from fractions import Fraction
from hashlib import sha256
from itertools import combinations, permutations
import json
from pathlib import Path
import struct
import subprocess
import sys
import unittest
from unittest.mock import patch
import zlib

import check_atlas_pairs as scan


PLANE = [(0, 0, 0), (4, 0, 0), (0, 4, 0)]
PIERCER = [(1, 1, -3), (1, 1, 3), (1, 2, 3)]
FACE = [(0, 1, 2)]
ASSETS = Path(__file__).resolve().parents[1] / "assets"
# Independent BVH list on this exact input (list_atlas_pairs.py), sorted first within
# pairs and then over pairs, encoded as compact JSON. A count can hide swaps.
REFERENCE = "d0c366f63613ceea89dda8d5d3612d63c839b6321115594bc5c88bac245ad5c3"
PAIR_DIGEST = "7620fa289b95200025d2d5c57b65c8aeab161ee0b49f92dbfb7ebd6610ab8a4c"


def subtract(a, b):
    return tuple(i-j for i, j in zip(a, b))


def dot(a, b):
    return sum(i*j for i, j in zip(a, b))


def cross(a, b):
    x, y, z = a
    i, j, k = b
    return y*k-z*j, z*i-x*k, x*j-y*i


def intersects(p, q, a, b, c):
    """Solve the line-plane hit and invert the triangle's Gram matrix."""
    x, y = subtract(b, a), subtract(c, a)
    n = cross(x, y)
    direction = subtract(q, p)
    rate = dot(direction, n)
    if not rate:
        return False
    t = Fraction(dot(subtract(a, p), n), rate)
    if not 0 < t < 1:
        return False
    r = [offset + t*step for offset, step in zip(subtract(p, a), direction)]
    xx, xy, yy = dot(x, x), dot(x, y), dot(y, y)
    u = (yy*dot(r, x)-xy*dot(r, y)) / (xx*yy-xy*xy)
    v = (xx*dot(r, y)-xy*dot(r, x)) / (xx*yy-xy*xy)
    return u > 0 and v > 0 and u+v < 1 and all(
        u*i + v*j == k for i, j, k in zip(x, y, r)
    )


def read_json(data, source):
    try:
        result = json.loads(data)
    except (json.JSONDecodeError, UnicodeError) as error:
        raise ValueError(f"{source}: invalid JSON: {error}") from error
    if not isinstance(result, dict):
        raise ValueError(f"{source}: expected a JSON object")
    return result


def original_parts(raw):
    """Separate decoder for the same bytes after the bounded reader accepted them."""
    start = 12 + int.from_bytes(raw[8:12], "little")
    parts = {}
    for p in read_json(zlib.decompress(raw[12:start]), "part index")["parts"]:
        i = start + p["offset"]
        block = zlib.decompress(raw[i:i+p["length"]])
        split = 12*p["vertices"]
        points = [struct.unpack_from("<iii", block, j) for j in range(0, split, 12)]
        faces = [struct.unpack_from("<HHH", block, j) for j in range(split, len(block), 6)]
        parts[p["id"]] = p["layer"], points, faces
    return parts


def volumes(p, q, a, b, c):
    def volume(i, j, k, origin):
        return str(dot(cross(subtract(i, origin), subtract(j, origin)), subtract(k, origin)))
    return [volume(a, b, c, p), volume(a, b, c, q),
            volume(p, q, a, b), volume(p, q, b, c), volume(p, q, c, a)]


def verify(report, digest, parts):
    if report["schema"] != "frankenpeople.atlas-crossings/1" or report["sha256"] != digest:
        raise ValueError("wrong schema or source")
    layers = Counter("/".join(sorted((a[0], b[0]))) for a, b in combinations(parts.values(), 2))
    if (report["parts"] != len(parts) or report["total_pairs"] != sum(layers.values())
            or report["tests"] != layers):
        raise ValueError("wrong denominator")
    names = set()
    counts = Counter()
    for hit in report["witnesses"]:
        left, right = hit["edge"], hit["face"]
        pair = tuple(sorted((left, right)))
        if left == right or pair in names or left not in parts or right not in parts:
            raise ValueError("invalid pair")
        names.add(pair)
        layer, p, f = parts[left]
        other, q, g = parts[right]
        i, edge, j = hit["indices"]
        if not (0 <= i < len(f) and 0 <= j < len(g) and 0 <= edge < 3):
            raise ValueError("invalid face or edge")
        points = [p[f[i][edge]], p[f[i][(edge+1) % 3]], *(q[k] for k in g[j])]
        if hit["points_um"] != list(map(list, points)) or hit["layer"] != "/".join(sorted((layer, other))):
            raise ValueError("wrong source coordinates or layer")
        if volumes(*points) != hit["determinants"] or not intersects(*points):
            raise ValueError("invalid piercing")
        counts[hit["layer"]] += 1
    if counts != report["pairs"] or len(names) != report["crossing_pairs"]:
        raise ValueError("wrong pair counts")
    actual = sha256(json.dumps(sorted(names), separators=(",", ":")).encode()).hexdigest()
    if digest == REFERENCE and (actual != PAIR_DIGEST or len(parts) != 341 or len(names) != 357
                                or counts["bone/bone"] != 28 or counts["muscle/muscle"] != 74):
        raise ValueError("reference pair set changed")
    return actual


def pack(meshes, change=None):
    """Minimal synthetic geometry. No human data or production encoder."""
    index = dict(parts=[], groups={"fixture": {"members": ["A"]}},
                 credit="Original FrankenPeople solids authored with Sculta")
    chunks = bytearray()
    for name, vertices, faces in meshes:
        block = b"".join(struct.pack("<3i", *p) for p in vertices)
        block += b"".join(struct.pack("<3H", *f) for f in faces)
        data = zlib.compress(block)
        index["parts"].append(dict(id=name, layer="fixture", vertices=len(vertices),
                                   triangles=len(faces), offset=len(chunks), length=len(data)))
        chunks.extend(data)
    if change:
        change(index)
    header = zlib.compress(json.dumps(index).encode())
    return b"SCLANAT2" + struct.pack("<I", len(header)) + header + chunks


class Geometry(unittest.TestCase):
    def test_strict_both_orders(self):
        for p, q, expected in [
            (*PIERCER[:2], True),
            ((1, 1, 0), (1, 1, 3), False),    # endpoint
            ((1, 1, 9), (1, 1, 3), False),    # same side
            ((4, 4, 3), (4, 4, -3), False),   # exterior
            ((2, 2, 3), (2, 2, -3), False),   # edge
            ((0, 0, 3), (0, 0, -3), False),   # vertex
            ((0, 1, 0), (4, 1, 0), False),    # coplanar
        ]:
            for triangle in permutations(PLANE):
                for pair in [(p, q), (q, p)]:
                    self.assertEqual(bool(scan.piercing(*pair, *triangle)), expected)

    def test_one_unit_on_a_tilted_plane(self):
        # 2z = x, so at x=1 the open segment straddles a half-integer.
        m = 2_000_000_000
        plane = [(-m, -m, -m//2), (m, -m, m//2), (0, m, 0)]
        hit = scan.piercing((1, 2, 0), (1, 2, 1), *plane)
        self.assertIsNotNone(hit)
        self.assertEqual(hit[0], -hit[1])

    def test_nested_coplanar_and_far(self):
        hull = [(0, 0, 0), (20, 0, 0), (0, 20, 0), (0, 0, 20)]
        inside = [tuple(n//20+2 for n in p) for p in hull]
        far = [tuple(n+40 for n in p) for p in hull]
        faces = [(0, 2, 1), (0, 1, 3), (1, 2, 3), (2, 0, 3)]
        report = scan.inventory(pack([("A", hull, faces), ("B", inside, faces),
                                      ("C", far, faces), ("D", PLANE, FACE)]))
        self.assertEqual(report["total_pairs"], 6)
        self.assertEqual(report["witnesses"], [])
        self.assertEqual(report["search"]["part_boxes_disjoint"], 4)

    def test_one_witness_and_reverse_direction(self):
        for a, b in permutations([("A", PLANE, FACE), ("B", PIERCER, FACE)]):
            source = pack([a, b])
            hit, = scan.inventory(source)["witnesses"]
            self.assertEqual((hit["edge"], hit["face"], hit["indices"]), ("B", "A", [0, 0, 0]))
            with patch.object(scan, "MAX_CANDIDATES", 0):
                with self.assertRaisesRegex(ValueError, "incomplete"):
                    scan.inventory(source)

    def test_pruning_against_exhaustive_search(self):
        # More than a leaf on each side. All boxes at each station overlap,
        # but in one case only the last station has a real crossing.
        def strips(base, hit):
            vertices, faces = [], []
            for i in range(12):
                shift = 0 if base or hit and i == 11 else 2
                triangle = PLANE if base else PIERCER
                vertices.extend((x+i*8+shift, y+shift, z) for x, y, z in triangle)
                faces.append((3*i, 3*i+1, 3*i+2))
            return vertices, faces

        for hit in [False, True]:
            parts = [("A", *strips(True, hit)), ("B", *strips(False, hit))]
            for _ in range(2):
                found = set()
                for (_, p, f), (_, q, g) in permutations(parts):
                    for i, face in enumerate(f):
                        for j, tri in enumerate(g):
                            for a, b in zip(face, face[1:]+face[:1]):
                                if intersects(p[a], p[b], *(q[k] for k in tri)):
                                    found.add((i, j))
                self.assertEqual(len(found), int(hit))
                raw = pack(parts)
                report = read_json(json.dumps(scan.inventory(raw)), "strip fixture")
                self.assertEqual(report["crossing_pairs"], int(hit))
                verify(report, sha256(raw).hexdigest(), original_parts(raw))
                parts = [(key, [(y+71, -x-9, z+31) for x, y, z in points],
                          [tuple(reversed(f)) for f in reversed(faces)])
                         for key, points, faces in reversed(parts)]

    def test_reject_corrupted_witnesses(self):
        raw = pack([("A", PLANE, FACE), ("B", PIERCER, FACE)])
        data = read_json(json.dumps(scan.inventory(raw)), "crossing fixture")
        digest = sha256(raw).hexdigest()
        parts = original_parts(raw)
        verify(data, digest, parts)
        for change in [
            lambda r: r.update(sha256="other"),
            lambda r: r.update(total_pairs=0),
            lambda r: r.update(parts=0),
            lambda r: r.update(crossing_pairs=0),
            lambda r: r.update(pairs={}),
            lambda r: r["witnesses"].append(r["witnesses"][0]),
            lambda r: r["witnesses"][0].update(layer="unrelated"),
            lambda r: r["witnesses"][0].update(indices=[0, 1, 0]),
            lambda r: r["witnesses"][0].update(indices=[-1, 0, 0]),
            lambda r: r["witnesses"][0].update(points_um=[]),
            lambda r: r["witnesses"][0].update(determinants=["0"]*5),
        ]:
            damaged = deepcopy(data)
            change(damaged)
            with self.assertRaises(ValueError):
                verify(damaged, digest, parts)

    def test_bad_input(self):
        models = [("A", PLANE, FACE), ("B", PIERCER, FACE)]
        clean = pack(models)
        for raw in [b"", clean[1:], clean[:10], clean[:-1], clean+b"extra"]:
            with self.assertRaises(ValueError):
                scan.decode(raw)
        for text in [b"not JSON", b'{"parts": [], "parts": []}', b'{"x": NaN}']:
            header = zlib.compress(text)
            with self.assertRaisesRegex(ValueError, "atlas index"):
                scan.decode(b"SCLANAT2" + struct.pack("<I", len(header)) + header)
        with self.assertRaises(zlib.error):
            scan.decode(clean[:12] + b"XX" + clean[14:])
        with patch.object(scan, "MAX_HEADER", 10):
            with self.assertRaisesRegex(ValueError, "oversized"):
                scan.decode(clean)
        for change in [
            lambda h: h.update(credit="unknown"),
            lambda h: h["groups"]["fixture"].update(members=["missing"]),
            lambda h: h["parts"][0].update(vertices=True),
            lambda h: h["parts"][0].update(vertices=1 << 40),
            lambda h: h["parts"][0].update(triangles=2),
            lambda h: h["parts"][0].update(length=h["parts"][0]["length"]+1),
            lambda h: h["parts"][1].update(offset=0),
            lambda h: h["parts"][1].update(id="A"),
        ]:
            with self.assertRaises(ValueError):
                scan.decode(pack(models, change))
        for points, faces in [(PLANE, [(0, 1, 3)]), (PLANE, [(1, 1, 2)]),
                              ([(2, 0, 0), (4, 0, 0), (6, 0, 0)], FACE)]:
            with self.assertRaisesRegex(ValueError, "invalid triangle"):
                scan.decode(pack([("A", points, faces)]))


def run_checked(atlas):
    cmd = [sys.executable, "-B", str(Path(__file__).with_name("check_atlas_pairs.py")), str(atlas)]
    return subprocess.run(cmd, capture_output=True, check=False, timeout=120)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("packs", type=Path, nargs="*", default=[ASSETS / "anatomy.fpsolid"])
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(Geometry)
    if not unittest.TextTestRunner(verbosity=2 if args.verbose else 1).run(suite).wasSuccessful():
        return 1
    invalid = run_checked(ASSETS / "body.fpsolid")
    if invalid.returncode != 2 or invalid.stdout or b"SCLANAT2" not in invalid.stderr:
        raise ValueError("wrong-pack control failed")
    seen = {}
    for path in args.packs:
        proc = run_checked(path)
        if proc.returncode or proc.stderr:
            raise ValueError(f"{path}: exit {proc.returncode}, {proc.stderr!r}")
        report = read_json(proc.stdout, path)
        raw = path.read_bytes()
        digest = sha256(raw).hexdigest()
        if digest != report["sha256"]:
            raise ValueError("source changed after scan")
        pair_hash = verify(report, digest, original_parts(raw))
        output = sha256(proc.stdout).hexdigest()
        if seen.setdefault(digest, output) != output:
            raise ValueError("inconsistent inventory for identical source")
        print(json.dumps(dict(file=str(path), sha256=digest, report_sha256=output,
                              pairs_sha256=pair_hash, total=report["total_pairs"],
                              verified=report["crossing_pairs"], reference_compared=digest == REFERENCE)))
    if set(seen) != {REFERENCE}:
        raise ValueError("unrecognised atlas digest, compare with scripts/list_atlas_pairs.py")
    return 0


if __name__ == "__main__":
    sys.exit(main())
