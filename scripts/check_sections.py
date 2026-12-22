"""Independently read the Sculta forms, the controls and the body binary.

Report precision of radial recovery at the packed rays, then test the
angular interpolant halfway between rays. No authoring code is imported.
"""
import argparse
from hashlib import sha256
import json
from math import cos, hypot, isfinite, sin, sqrt, tau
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
    z, x0, y0, _ = header
    x, y, a, b = calipers(spec, z)
    if abs(x*1000-x0) > .50001 or abs(y*1000-y0) > .50001:
        raise ValueError("shoulder chart origin")
    def radius(k):
        u = k*tau/COLUMNS
        r = a*b/hypot(b*cos(u), a*sin(u))
        vx, vy, h = grid[j*COLUMNS+k]
        if max(abs(z-h), abs(vx-x-r*cos(u)), abs(vy-y-r*sin(u))) > 1e-5:
            raise ValueError("shoulder chart solid")
        return r
    return radius


def inputs(folder, spec_path):
    receipt = json.loads((folder / "body.json").read_bytes())
    facts = receipt["forms"]
    spec = json.loads(read_checked(spec_path, facts["recipe_sha256"]))
    data = read_checked(folder / "body.fpsolid", receipt["sha256"])
    if data[:8] != b"SCLBODY4" or facts["columns"] != COLUMNS:
        raise ValueError("unexpected format")
    size, = struct.unpack_from("<I", data, 8)
    header = json.loads(data[12:12+size])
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
        if child["domains_mm"] != {k: list(v) for k, v in YOUNG.items()} or child["cap_start_mm"] != 1320:
            raise ValueError("juvenile domain")
        young = json.loads(read_checked(spec_path.with_name("juvenile.json"), child["recipe_sha256"]))
    families = ("male", "female", "juvenile") if current else ("male", "female")
    solids = {name: read_checked(folder / (name + ".obj"), receipt["jobs"][name]["obj"])
              for name in families}
    return raw, spec, young, solids


def controls_for_child(young):
    if young["format"] != "juvenile_sections/1" or young["normalization_mm"] != 1800:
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


def compare(raw, spec, young, solids):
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
            solid, pack, half, outer = [], [], [], []
            for i, z in enumerate(samples):
                head = struct.unpack_from("<Hiii", raw, cursor)
                if head[0] != z:
                    raise ValueError("station sequence")
                cursor += 14
                points = rows[i*COLUMNS:(i+1)*COLUMNS]
                chart = None
                if youth:
                    radius, drift = young_radius(head, source)
                    if any(abs(h-z) > 1e-6 for _, _, h in points):
                        raise ValueError("juvenile station out of plane")
                    if key == "arm" and z >= 1320:
                        chart = cap_reference(head, cap, objects["cap_chart"], (z-1320)//5)
                else:
                    radius, drift = radii(head, points, source), head[3]*.001
                targets = []
                for k, (x, y, _) in enumerate(points):
                    ref, target, band = struct.unpack_from("<3H", raw, cursor)
                    cursor += 6
                    if ref == 0:
                        raise ValueError("missing reference radius")
                    if chart and abs(ref*.01-chart(k)) > .00501:
                        raise ValueError("shoulder chart reference")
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
    cli.add_argument("--spec", type=Path,
                     default=Path(__file__).resolve().parents[1] / "tools/sculpt/sections.json")
    args = cli.parse_args()
    verify(args.build, args.spec)
