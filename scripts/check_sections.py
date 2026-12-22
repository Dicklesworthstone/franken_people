"""Independently read the Sculta forms, the controls and the body binary.

Reconstruct each reference section from its native loft and literal
centre controls. Compare target radii at and halfway between packed
rays. No authoring code is imported.
"""
import argparse
import ast
from bisect import bisect_left, bisect_right
from hashlib import sha256
from itertools import groupby
import json
from math import atan2, cos, hypot, isfinite, sin, sqrt, tau
from pathlib import Path
import struct


DOMAINS = {"torso": (880, 1440, 10), "leg": (100, 780, 10), "arm": (960, 1300, 20)}
YOUNG = {"torso": (870, 1510, 5), "leg": (100, 850, 5), "arm": (960, 1510, 5)}
COLUMNS = 64


def read_checked(path, digest):
    data = path.read_bytes()
    if sha256(data).hexdigest() != digest:
        raise ValueError(f"unexpected bytes in {path}")
    return data


def read_object(data, source):
    """Identify the offending receipt, recipe or embedded header on failure."""
    def unique(pairs):
        result = dict(pairs)
        if len(result) != len(pairs):
            raise ValueError("duplicate key")
        return result

    def real(token):
        number = float(token)
        if not isfinite(number):
            raise ValueError("non-finite number")
        return number

    try:
        result = json.loads(data, object_pairs_hook=unique, parse_constant=real, parse_float=real)
        if not isinstance(result, dict):
            raise ValueError("expected a JSON object")
    except ValueError as error:
        raise ValueError(f"{source}: {error}") from error
    return result


def controls(values, turn):
    """de Boor recursion with uniform periodic knots."""
    position = turn * len(values)
    span = int(position)
    local = position - span
    work = [values[(span + i) % len(values)] for i in (-1, 0, 1, 2)]
    for width in (3, 2, 1):
        work = [a + (b - a) * (local + width - i - 1) / width
                for i, (a, b) in enumerate(zip(work, work[1:]))]
    return work[0]


def calipers(spec, z):
    """Evaluate sparse station controls as cubic Bezier curves."""
    if z in spec:
        return spec[z]
    keys = sorted(spec)
    j = next(i for i, key in enumerate(keys) if key > z)
    a, b = keys[j - 1:j + 1]
    t = (z - a) / (b - a)
    u = 1 - t
    result = []
    for axis in range(len(spec[a])):
        slopes = [(spec[q][axis] - spec[p][axis]) / (q - p)
                  for p, q in zip(keys, keys[1:])]
        def tangent(k):
            if k == 0 or k == len(keys) - 1:
                return slopes[j - 1]
            left, right = slopes[k-1:k+1]
            return 0 if left * right <= 0 else 2 / (1/left + 1/right)
        p, s = spec[a][axis], spec[b][axis]
        q = p + tangent(j-1) * (b-a) / 3
        r = s - tangent(j) * (b-a) / 3
        result.append(u**3*p + 3*u*u*t*q + 3*u*t*t*r + t**3*s)
    return result


def radii(head, xyz, spec):
    """Produce an independent radius function in the local section chart."""
    z, _, _, offset = head
    if any(abs(h - z) > 1e-6 for x, y, h in xyz):
        raise ValueError(f"station {z} is out of plane")
    source = spec.get(z)
    if source is None or len(source) == 2:
        # No diameter is inferred from the scene being checked.
        a, b = (v / 20 for v in calipers(spec, z))
        if offset or min(a, b) <= 0:
            raise ValueError("invalid arm cross-section")
        return lambda t: 1 / hypot(cos(t * tau) / a, sin(t * tau) / b)
    drift, knots, _ = source
    if offset != drift * 100:
        raise ValueError(f"sagittal offset mismatch at {z}")
    return lambda t: controls(knots, t) / 10


def groups(data, names):
    objects = {}
    for line in data.decode().splitlines():
        if line.startswith("o "):
            name = line[2:].strip()
            if name in objects:
                raise ValueError(f"repeated part {name}")
            objects[name] = []
        if line.startswith("v "):
            x, y, z = map(float, line.split()[1:])
            if not all(map(isfinite, (x, y, z))):
                raise ValueError("non-finite point")
            objects[name].append((x, y, z))
    if objects.keys() != names:
        raise ValueError("missing or unexpected section")
    return objects


def measure(errors):
    return dict(n=len(errors), max_mm=max(errors),
                rms_mm=sqrt(sum(v*v for v in errors) / len(errors)))


def reference_inputs(folder, receipt, source, digests):
    """Read control points as literals. Never import or execute a recipe."""
    refs = {}
    for scene, script, parts in (
        ("torso", "trunk.py", [("torso", "trunk", "TRUNK"), ("leg", "thigh_shank_L", "LEG")]),
        ("hands", "extremities.py", [("arm", "arm_L", "ARM")]),
    ):
        job = receipt["jobs"][scene]
        data = read_checked(folder / (scene + ".obj"), job["obj"])
        objects = groups(data, set(job["parts"]))
        recipe = source / script
        code = (read_checked(recipe, digests["sculpt/"+script]) if digests is not None
                else recipe.read_bytes())
        assignments = [node for node in ast.parse(code).body if isinstance(node, ast.Assign)]
        for key, name, table in parts:
            values = [ast.literal_eval(node.value) for node in assignments
                      if any(isinstance(t, ast.Name) and t.id == table for t in node.targets)]
            if (len(values) != 1 or len(values[0]) < 2
                    or any(len(r) != 5 or not all(map(isfinite, r)) for r in values[0])
                    or any(a[0] >= b[0] for a, b in zip(values[0], values[0][1:]))):
                raise ValueError("invalid reference controls for "+key)
            controls = {z: v for z, *v in values[0]}
            # Preserve adjacency around each native ring and between rings.
            # Sorting the points by angle could conceal a folded or repeated edge.
            points = objects[name]
            rings = [(z, [(x, y) for x, y, _ in group])
                     for z, group in groupby(points, key=lambda p: p[2])]
            if len(rings) < 2 or len(points) != job["parts"][name][0]:
                raise ValueError("reference mesh size for "+key)
            if rings[0][0] > rings[-1][0]:
                rings.reverse()
            levels, rows = zip(*rings)
            if (len(rows[0]) < 3 or any(len(r) != len(rows[0]) for r in rows)
                    or any(a >= b for a, b in zip(levels, levels[1:]))):
                raise ValueError("invalid reference rings for "+key)
            refs[key] = controls, levels, rows
    return refs


def reference_section(key, z, reference):
    """Intersect a transverse station with corresponding edges of the native loft."""
    controls, heights, rows = reference
    if not (min(controls) <= z <= max(controls) and heights[0] <= z <= heights[-1]):
        raise ValueError("station outside reference loft")
    dims = calipers(controls, z)
    cx, cy = (0., (dims[1]+dims[2])/2) if key == "torso" else dims[:2]
    i = max(1, bisect_left(heights, z))
    low, high = heights[i-1:i+1]
    t = (z-low)/(high-low)
    points = [((1-t)*x + t*u - cx, (1-t)*y + t*v - cy)
              for (x,y), (u,v) in zip(rows[i-1], rows[i], strict=True)]
    # Each ray must belong to exactly one angular sector. Rotate the seam
    # to the smallest angle and intersect the chord spanning that sector.
    angles = [atan2(y, x) % tau for x, y in points]
    start = angles.index(min(angles))
    angles = angles[start:] + angles[:start] + [angles[start]+tau]
    points = points[start:] + points[:start] + [points[start]]
    if (any(p == (0., 0.) for p in points)
            or any(not 0. < b-a < tau/2 for a,b in zip(angles, angles[1:]))):
        raise ValueError("ambiguous reference sector")

    def radius(k):
        a = tau*k/COLUMNS
        # A zero ray can round to the final knot on wrapping.
        j = bisect_right(angles, a if a >= angles[0] else a+tau, 1, len(angles)-1)
        (x,y), (u,v) = points[j-1:j+1]
        return (x*v-y*u) / (cos(a)*(v-y) - sin(a)*(u-x))
    return cx, cy, radius


def young_radius(header, spec):
    z, _, _, shift = header
    width, front, back, drift = calipers(spec, z)
    if min(width, front, back) <= 0 or abs(shift - drift*1000) > .50001:
        raise ValueError("incorrect juvenile radius or offset")
    def radius(t):
        depth = front if t > .5 else back
        return width*depth/hypot(depth*cos(t*tau), width*sin(t*tau))
    return radius, drift


def cap_reference(header, spec, grid, j):
    z = header[0]
    x, y, a, b = calipers(spec, z)
    def radius(k):
        u = k*tau/COLUMNS
        r = a*b/hypot(b*cos(u), a*sin(u))
        vx, vy, h = grid[j*COLUMNS+k]
        if max(abs(z-h), abs(vx-x-r*cos(u)), abs(vy-y-r*sin(u))) > 1e-5:
            raise ValueError("shoulder chart solid")
        return r
    return x, y, radius


def inputs(folder, spec_path):
    verification = folder.parent / "verification.json"
    proof = None
    digests = None
    if verification.is_file():
        proof = read_object(verification.read_bytes(), verification)
        digests = proof["inputs"]
        if not isinstance(digests, dict):
            raise ValueError("missing rebuild input digests")
        raw_receipt = read_checked(folder / "body.json", proof["outputs"]["body.json"])
        if spec_path is None:
            spec_path = folder.parent / "recipes/sculpt/sections.json"
    else:
        raw_receipt = (folder / "body.json").read_bytes()
    receipt = read_object(raw_receipt, folder / "body.json")
    if proof is not None and proof["outputs"]["body.fpsolid"] != receipt["sha256"]:
        raise ValueError("body differs from verified rebuild")
    if spec_path is None:
        spec_path = Path(__file__).resolve().parents[1] / "tools/sculpt/sections.json"
    facts = receipt["forms"]
    if digests is not None and facts["recipe_sha256"] != digests["sculpt/sections.json"]:
        raise ValueError("adult recipe differs from verified rebuild")
    spec = read_object(read_checked(spec_path, facts["recipe_sha256"]), spec_path)
    data = read_checked(folder / "body.fpsolid", receipt["sha256"])
    if data[:8] != b"SCLBODY4" or facts["columns"] != COLUMNS:
        raise ValueError("unexpected format")
    size, = struct.unpack_from("<I", data, 8)
    header = read_object(data[12:12+size], folder / "body.fpsolid")
    base = 12 + size + 39 * header["vertices"] + 12 * header["faces"]
    raw = data[base:]
    # Earlier replay directories have only the two adult blocks. Keep
    # them measurable for before/after studies, with their own receipts.
    current = facts["format"] == "SCLFORM2"
    if (facts["format"] not in ("SCLFORM1", "SCLFORM2") or raw[:8] != facts["format"].encode()
            or current != ("juvenile" in facts) or current != ("juvenile" in receipt["jobs"])
            or sha256(raw).hexdigest() != facts["sha256"]):
        raise ValueError("section record differs from receipt")
    if facts["domains_mm"] != {k: list(v) for k, v in DOMAINS.items()}:
        raise ValueError("adult domain")
    young = None
    if current:
        child = facts["juvenile"]
        if digests is not None and child["recipe_sha256"] != digests["sculpt/juvenile.json"]:
            raise ValueError("juvenile recipe differs from verified rebuild")
        if child["domains_mm"] != {k: list(v) for k, v in YOUNG.items()} or child["cap_start_mm"] != 1320:
            raise ValueError("juvenile domain")
        recipe = spec_path.with_name("juvenile.json")
        young = read_object(read_checked(recipe, child["recipe_sha256"]), recipe)
    families = ("male", "female", "juvenile") if current else ("male", "female")
    solids = {name: read_checked(folder / (name + ".obj"), receipt["jobs"][name]["obj"])
              for name in families}
    return raw, spec, young, solids, reference_inputs(folder, receipt, spec_path.parent, digests)


def controls_for_child(young):
    if (young["format"] != "juvenile_sections/1" or young["normalization_mm"] != 1800
            or young["order"] != ["height_mm", "lateral_radius_mm", "anterior_radius_mm",
                                  "posterior_radius_mm", "offset_mm"]
            or young["cap_chart_order"] != ["height_mm", "centre_x_mm", "centre_y_mm",
                                            "lateral_radius_mm", "depth_mm"]):
        raise ValueError("juvenile coordinate system")
    if young["arm"][-1] != young["shoulder"][0]:
        raise ValueError("sleeve and shoulder differ")
    young = {**young, "arm": young["arm"] + young["shoulder"][1:]}
    cap = {z: values for z, *values in young["cap_chart"]}
    if (not cap or sorted(cap) != [row[0] for row in young["cap_chart"]]
            or min(cap) != 1320 or max(cap) != 1510
            or any(len(v) != 4 or not all(map(isfinite, v)) or min(v[2:]) <= 0
                   for v in cap.values())):
        raise ValueError("shoulder chart control")
    return young, cap


def compare(raw, spec, young, solids, references):
    if (spec["format"] != "periodic_sections/1" or spec["normalization_mm"] != 1800
            or spec["angular_order"] != "lateral posterior medial anterior"
            or spec["units"] != ["height_mm", "offset_tenth_mm", "radius_tenth_mm", "outer_band_mm"]):
        raise ValueError("adult coordinate system")
    if young is not None:
        young, cap = controls_for_child(young)
    cursor = 8
    for family in solids:
        youth = family == "juvenile"
        fields = young if youth else spec["forms"][family]
        domains = YOUNG if youth else DOMAINS
        scene = solids[family]
        objects = groups(scene, set(domains) | ({"cap_chart"} if youth else set()))
        if youth and len(objects["cap_chart"]) != 39*COLUMNS:
            raise ValueError("shoulder chart length")
        for key, (first, last, step) in domains.items():
            samples = range(first, last + 1, step)
            rows = objects[key]
            source = {z: values for z, *values in fields[key]}
            if len(rows) != len(samples) * COLUMNS:
                raise ValueError(f"bad station count for {family} {key}")
            if youth:
                # Control heights need not be multiples of the 5 mm sampling step.
                heights = [row[0] for row in fields[key]]
                if (heights != sorted(set(heights)) or heights[0] != first or heights[-1] != last
                        or any(len(v) != 4 or not all(map(isfinite, v)) or min(v[:3]) <= 0
                               for v in source.values())):
                    raise ValueError("juvenile control")
            elif not source.keys() <= set(samples):
                raise ValueError(f"bad station count for {family} {key}")
            elif key != "arm" and source.keys() != set(samples):
                raise ValueError(f"missing {key} control")
            elif key == "arm" and (first not in source or last not in source or
                                 any(len(values) != 2 for values in source.values())):
                raise ValueError("missing arm endpoint or diameter")
            solid, pack, half, outer, base, origins = [], [], [], [], [], []
            for i, z in enumerate(samples):
                head = struct.unpack_from("<Hiii", raw, cursor)
                if head[0] != z:
                    raise ValueError("station sequence")
                cursor += 14
                points = rows[i*COLUMNS:(i+1)*COLUMNS]
                if youth:
                    radius, drift = young_radius(head, source)
                    if any(abs(h-z) > 1e-6 for _, _, h in points):
                        raise ValueError("juvenile station out of plane")
                else:
                    radius, drift = radii(head, points, source), head[3]*.001
                chart = youth and key == "arm" and z >= 1320
                if chart:
                    x0, y0, original = cap_reference(head, cap, objects["cap_chart"], (z-1320)//5)
                else:
                    x0, y0, original = reference_section(key, z, references[key])
                origins.extend((abs(x0-head[1]*.001), abs(y0-head[2]*.001)))
                if not max(origins[-2:]) <= .00050001:
                    raise ValueError(f"reference origin for {family} {key} at {z} mm")
                targets = []
                for k, (x, y, _) in enumerate(points):
                    ref, target, band = struct.unpack_from("<3H", raw, cursor)
                    cursor += 6
                    if ref == 0:
                        raise ValueError("missing reference radius")
                    base.append(abs(ref*.01-original(k)))
                    if not base[-1] <= .00501:
                        field = "shoulder chart reference" if chart else "reference radius"
                        raise ValueError(f"{field} for {family} {key} at {z} mm ray {k}")
                    t = k / COLUMNS
                    r = radius(t)
                    expected = 0 if youth or key == "arm" else max(0., controls(source[z][2], t))
                    outer.append(abs(band * .01 - expected))
                    solid.append(hypot(x - r*cos(t*tau), y - drift - r*sin(t*tau)))
                    targets.append(target * .01)
                    pack.append(abs(targets[-1] - r))
                for k in range(COLUMNS):
                    a, b, c, d = (targets[(k+j) % COLUMNS] for j in (-1, 0, 1, 2))
                    mid = (9*(b+c) - a - d) / 16
                    half.append(abs(mid - radius((k + .5) / COLUMNS)))
            # Sculta coordinates pass through a six-decimal OBJ. Radii and
            # outer bands pack into steps of 0.01 mm. Half-rays are a
            # separate interpolation measurement, with no acceptance claim.
            passed = max(solid) <= 1e-5 and max(pack) <= .00501 and max(outer) <= .00500001
            yield dict(family=family, section=key, stations=len(samples),
                       interpolated_mm=sorted(set(samples) - source.keys()),
                       solid=measure(solid), packed=measure(pack),
                       reference=measure(base), origin_components=measure(origins),
                       half_ray=measure(half), band=measure(outer), passed=passed)
            if not passed:
                raise ValueError(f"section recovery failed for {family} {key}")
    if cursor != len(raw):
        raise ValueError("unconsumed section data")


def verify(folder, spec_path):
    for row in compare(*inputs(folder, spec_path)):
        print(json.dumps(row, allow_nan=False))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("build", type=Path)
    cli.add_argument("--spec", type=Path, help="sections.json beside the original control tables")
    args = cli.parse_args()
    verify(args.build, args.spec)
