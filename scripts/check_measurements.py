"""Replay wearable measurements on the exported GLB bind surface.

python3 scripts/check_measurements.py out/tapes --export target/release/people
python3 scripts/check_measurements.py out/tapes

Only synthetic examples from check_forms are used. Keep the raw CLI events.
"""
import argparse
from hashlib import sha256
import json
from math import dist, fsum, hypot, isfinite
from pathlib import Path
import struct
import subprocess

from check_forms import PROFILES, check
from check_tapes import chest_clearance, geometry, hull, perimeter, section


def capture(root, binary):
    binary = binary.resolve(strict=True)
    check(binary, root, [])
    capture_details(root, binary)


def capture_details(root, binary):
    """Add bind and path records to an existing check_forms run."""
    binary = binary.resolve(strict=True)
    with (root / "paths.jsonl").open("x") as log:
        for subject in PROFILES.values():
            for verb, flag in [("measure", "--paths"), ("joints", "--bind")]:
                argv = [verb, *subject, flag, "--json"]
                run = subprocess.run([binary, *argv], cwd=root, stdin=subprocess.DEVNULL,
                                     capture_output=True, text=True, timeout=90)
                log.write(json.dumps(dict(argv=argv, exit=run.returncode,
                                          stdout=run.stdout, stderr=run.stderr))+"\n")
                log.flush()
                run.check_returncode()


def inputs(root):
    """Match by exact command and output. Never match by ledger position."""
    events = {}
    for name in ("events.jsonl", "paths.jsonl"):
        with (root / name).open() as stream:
            for line in stream:
                row = json.loads(line)
                assert row["exit"] == 0 and not row["stderr"]
                payload = json.loads(row["stdout"])
                assert payload["ok"] and payload["schema"] == "frankenpeople.cli/1"
                key = tuple(row["argv"])
                if name == "events.jsonl" and key[0] in ("pose", "joints") and "--preset" in key:
                    continue  # Separate check_pose_frames evidence
                assert key not in events, "repeated event"
                events[key] = payload["data"]
    for profile, args in PROFILES.items():
        fit = events.pop(("create", *args, "--json", "-o", profile+".glb"))
        assert fit == json.loads((root / (profile+".json")).read_text())
        small = events.pop(("measure", *args, "--json"))
        detailed = events.pop(("measure", *args, "--paths", "--json"))
        bind = events.pop(("joints", *args, "--bind", "--json"))
        assert compact(detailed) == small, "paths changed a measurement"
        yield profile, fit, detailed, bind
    assert not events, "unexpected CLI events"


def compact(measurements):
    def remove(ring):
        return {k:v for k,v in ring.items() if k not in ("path_m", "taut_m")}
    return dict(measurements, sections=[
        dict(t, ring=remove(t["ring"])) if t["ring"] else t
        for t in measurements["sections"]])


def mix(a, b, t=.5):
    return [x+(y-x)*t for x,y in zip(a, b, strict=True)]


def sites(heads, waist):
    """Reconstruct all 16 stations from the file before reading any tape."""
    up = [0, 0, 1]
    yield "neck_m", None, mix(heads[101], heads[102], .38), up
    yield "chest_m", None, mix(waist, mix(heads[50], heads[76]), .6), up
    yield "waist_m", None, waist, up
    yield "hips_m", None, mix(heads[2], heads[22]), up
    for side, leg, arm in [("left", 2, 50), ("right", 22, 76)]:
        for name, i, t in [("thigh", leg, .38), ("calf", leg+2, .32),
                           ("ankle", leg+2, .90), ("upper_arm", arm, .52),
                           ("forearm", arm+2, .30), ("wrist", arm+2, .94)]:
            a, b = heads[i], heads[i+2]
            yield side+"."+name+"_m", side, mix(a,b,t), [
                (x-y)/dist(a,b) for x,y in zip(a,b,strict=True)]


def expected_spans(h, landmarks):
    shoulders, hips = mix(h[50], h[76]), mix(h[2], h[22])
    values = dict(shoulder_breadth_m=dist(h[50], h[76]), hip_breadth_m=dist(h[2], h[22]),
                  hip_height_m=hips[2], shoulder_height_m=shoulders[2], torso_m=dist(hips, shoulders))
    for side, leg, arm in [("left", 2, 50), ("right", 22, 76)]:
        upper = dist(h[arm], h[arm+2])
        lower = dist(h[arm+2], h[arm+4])
        # The tip is not a joint in glTF. Its only source is the named
        # terminal link in the bind report. Keep this distinction visible.
        spans = dict(femoral_span_m=dist(h[leg], h[leg+2]), shank_span_m=dist(h[leg+2], h[leg+4]),
                     upper_arm_span_m=upper, forearm_span_m=lower, arm_m=upper+lower,
                     knee_height_m=h[leg+2][2], ankle_height_m=h[leg+4][2],
                     hand_span_m=dist(h[arm+4], landmarks[arm+15]["tail_m"]))
        values.update({side+"."+k:v for k,v in spans.items()})
    values["leg_m"] = sum(values[s+"."+k+"_m"] for s in ("left", "right")
                          for k in ("femoral_span", "shank_span"))/2
    return values


def signed_six(a,b,c):
    x,y,z = a
    i,j,k = b
    p,q,r = c
    return x*(j*r-k*q)+y*(k*p-i*r)+z*(i*q-j*p)


def metadata(fit, m, bind, model, pack):
    assert m["schema"] == "frankenpeople.measurements/1"
    assert m["posture"] == bind["frame"] == "fitted_bind" and bind["pose"] is None
    assert bind["units"] == "m", "joint units"
    extras = model["asset"]["extras"]
    assert m["id"] == bind["id"] == fit["person"]["id"] == extras["id"], "wrong wearer"
    assert m["model"] == fit["fit"]["model"] == extras["model"], "model revision"
    digest = sha256(pack).hexdigest()
    assert digest == m["basis_sha256"] == bind["basis_sha256"] == extras["shapeBasis"]
    assert digest == fit["fit"]["basis_sha256"] and pack[:8] == b"SCLBODY4"
    size, = struct.unpack_from("<I", pack, 8)
    source = json.loads(pack[12:12+size])
    waist = m["waist_vertex_indices"]
    assert waist == source["waist"] and len(set(waist)) == len(waist) == 160, "waist order"
    assert len(bind["landmarks"]) == len(source["joints"]) == 107
    for i,(p,j) in enumerate(zip(bind["landmarks"], source["joints"], strict=True)):
        assert p["index"] == i and p["name"] == j[0] and p["parent"] == (j[1] if i else None)
        node = model["nodes"][model["skins"][0]["joints"][i]]
        assert node["name"] == p["name"], "joint order"


def check_path(ring, plane):
    trace, taut = ring["path_m"], ring["taut_m"]
    assert len(trace) == ring["intersections"] >= 3 and 3 <= len(taut) <= len(trace)
    assert abs(perimeter(trace)-ring["contour_m"]) < 1e-10, "contour order"
    assert abs(perimeter(taut)-ring["tape_m"]) < 1e-10, "taut order"
    points = set(map(tuple, trace))
    assert set(map(tuple, taut)) <= points, "tape support"
    assert ring["bounds_m"] == [[op(axis) for axis in zip(*trace)] for op in (min, max)]
    origin, normal = plane["origin_m"], plane["normal"]
    for p in trace:
        offset = sum((x-y)*n for x,y,n in zip(p, origin, normal, strict=True))
        assert abs(offset) < 1e-10, "off-plane path"


def projection(trace, plane):
    """Use the same perpendicular directions as the independent triangle cut."""
    a, b, c = plane["normal"]
    x, y, z = plane["origin_m"]
    length = hypot(a, b)
    u, v = (-b/length, a/length) if length else (1., 0.)
    return [(u*(i-x)+v*(j-y), -c*v*(i-x)+c*u*(j-y)+(a*v-b*u)*(k-z))
            for i,j,k in trace]


def path_error(source, target):
    """Compare whole closed curves, allowing a change of seam and direction.

    Rounding positions can change the intersected edge or the vertices on
    a straight convex hull segment. Match by fractional arc length. Between
    any two consecutive knots of the combined grid the difference is affine,
    so its Euclidean norm has a maximum at an endpoint.
    """
    def winding(trace):
        return fsum(x*b-y*a for (x,y),(a,b) in zip(trace,trace[1:]+trace[:1]))

    if winding(source)*winding(target) < 0:
        target = target[::-1]
    x, y = source[0]
    nearest = None
    for i, ((a,b),(c,d)) in enumerate(zip(target, target[1:]+target[:1])):
        dx, dy = c-a, d-b
        if dx == dy == 0:
            continue
        t = min(1., max(0., ((x-a)*dx+(y-b)*dy)/(dx*dx+dy*dy)))
        p = a+t*dx, b+t*dy
        gap = dist(source[0], p)
        if nearest is None or gap < nearest[0]:
            nearest = gap, i, p
    assert nearest is not None, "degenerate loop"
    _, i, p = nearest
    aligned = [p] + target[i+1:] + target[:i+1]

    def knots(trace):
        total = 0.
        result = [(0., trace[0])]
        for a,b in zip(trace, trace[1:]+trace[:1]):
            total += dist(a,b)
            if total > result[-1][0]:
                result.append((total, b))
        assert total > 0
        return [(position/total, point) for position, point in result]

    def errors(left, right):
        j = 0
        for t, point in left:
            while t > right[j+1][0]:
                j += 1
            low, high = right[j], right[j+1]
            yield dist(point, mix(low[1], high[1], (t-low[0])/(high[0]-low[0])))

    a, b = knots(source), knots(aligned)
    return max(max(errors(a,b)), max(errors(b,a)))


def check_site(item, site, value):
    name, side, point, normal = site
    assert name == item["name"] and item["side"] == side, "site order or side"
    assert item["method"] == "convex_hull_of_enclosing_section", "tape method"
    plane = item["plane"]
    assert dist(point, plane["origin_m"]) < 1e-6, "station"
    assert dist(normal, plane["normal"]) < 1e-6, "axis"
    ring = item["ring"]
    if ring is None:
        assert value is None and item["reason"], "missing measurement"
        return
    assert item["reason"] is None and ring["contains_origin"] and item["candidates"] == 1
    assert value == ring["tape_m"] and 0 < value <= ring["contour_m"]+1e-10
    assert isfinite(value) and ring["area_m2"] > 0
    check_path(ring, plane)


def audit(file, fit, m, bind, pack):
    blob = file.read_bytes()
    digest = sha256(blob).hexdigest()
    assert digest == fit["artifact"]["sha256"] and len(blob) == fit["artifact"]["bytes"]
    magic, version, size, n, kind = struct.unpack_from("<4sIII4s", blob)
    assert (magic, version, size, kind) == (b"glTF", 2, len(blob), b"JSON")
    model = json.loads(blob[20:20+n])
    metadata(fit, m, bind, model, pack)
    v, faces, h = geometry(file, model, with_heads=True)
    assert (len(v),len(faces)) == (fit["fit"]["vertices"],fit["fit"]["triangles"])
    gaps = [dist(p, q["head_m"]) for p,q in zip(h, bind["landmarks"], strict=True)]
    assert max(gaps) < 1e-6, "bind pivot"
    waist = m["waist_vertex_indices"]
    loop = [v[i] for i in waist]
    center = [fsum(axis)/len(loop) for axis in zip(*loop)]
    levels = [p[2] for p in v]
    values = m["values"]
    expected = expected_spans(h, bind["landmarks"])
    expected.update(waist_loop_m=perimeter(loop), height_m=max(levels)-min(levels))
    assert fit["fit"]["density_assumption_kg_m3"] == 980
    mass = 980/6*fsum(signed_six(v[i], v[j], v[k]) for i,j,k in faces)
    assert abs(mass-values["mass_proxy_kg"]) < .001
    assert abs(values["mass_proxy_kg"]-fit["person"]["request"]["mass_kg"]) < 1e-6
    assert abs(values["height_m"]-fit["person"]["height_m"]) < 1e-10
    scalar = {k:x-values[k] for k,x in expected.items()}
    assert abs(scalar["waist_loop_m"]) < 1e-5
    assert all(abs(e) < 1e-6 for k,e in scalar.items() if k != "waist_loop_m"), scalar
    table = list(sites(h, center))
    assert set(values) == {*expected, "mass_proxy_kg", *(s[0] for s in table)}
    observed = []
    for site, item in zip(table, m["sections"], strict=True):
        name, side = site[:2]
        check_site(item, site, values[name])
        # Reconstruct at the specified plane, checked above against the
        # f32 file. Do not use the reported contour to derive either length.
        candidates = section(v, faces, item["plane"])
        row = dict(name=name, side=side, candidates=len(candidates), missing=item["reason"])
        observed.append(row)
        assert item["candidates"] == len(candidates)
        if len(candidates) != 1:
            assert item["ring"] is None
            continue
        path, = candidates
        if name == "chest_m":
            try:
                row["arm_axis_gaps_m"] = chest_clearance(v, waist, h, item["plane"], path)
            except ValueError as exc:
                if not str(exc).startswith("chest tape includes "):
                    raise
                row["arm_error"] = str(exc)
                if item["reason"] == "chest_includes_arm":
                    continue
        if item["ring"] is None:
            raise ValueError("unexpected unavailable tape: "+name)
        taut = hull(path)
        tape, trace = perimeter(taut), perimeter(path)
        row.update(tape_m=tape, contour_m=trace, tape_error_m=tape-values[name],
                   contour_error_m=trace-item["ring"]["contour_m"],
                   path_error_m=path_error(projection(item["ring"]["path_m"], item["plane"]), path),
                   taut_error_m=path_error(projection(item["ring"]["taut_m"], item["plane"]), taut))
    return dict(file=file.name, sha256=digest, id=m["id"], model=m["model"],
                basis=m["basis_sha256"], posture=m["posture"], head_error_m=max(gaps),
                mass_error_kg=mass-values["mass_proxy_kg"], scalar_error_m=scalar,
                hand_tip_source="bind_landmark_tail", sections=observed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--export", type=Path)
    args = parser.parse_args()
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    if args.export:
        capture(args.root, args.export)
    pack = (Path(__file__).resolve().parents[1] / "assets/body.fpsolid").read_bytes()
    failures = []
    for profile, fit, m, bind in inputs(args.root):
        result = audit(args.root / (profile+".glb"), fit, m, bind, pack)
        print(json.dumps(result, allow_nan=False), flush=True)
        for row in result["sections"]:
            if row["missing"] or "arm_error" in row or not max(
                    abs(row["tape_error_m"]),abs(row["contour_error_m"]),
                    row["path_error_m"],row["taut_error_m"]) < 1e-5:
                failures.append((profile, row["name"]))
    if failures:
        raise ValueError(f"Unavailable or disagreeing example measurements: {failures}")


if __name__ == "__main__":
    main()
