"""Replay wearable measurements on the exported GLB bind surface.

python3 scripts/check_measurements.py out/tapes --export target/release/people
python3 scripts/check_measurements.py out/tapes
python3 scripts/check_measurements.py out/repeated --export target/release/people --replay
python3 scripts/check_measurements.py out/repeated --replay
python3 scripts/check_measurements.py out/web-tapes --wasm
python3 scripts/check_measurements.py out/web-tapes --wasm --compare-cli out/tapes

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
from check_tapes import area, check_availability, compare_cut, failed_cut, geometry, hull, perimeter, section


def capture(root, binary, replay=False):
    binary = binary.resolve(strict=True)
    digest = sha256(binary.read_bytes()).hexdigest()
    check(binary, root, [])
    assert sha256(binary.read_bytes()).hexdigest() == digest, "changed CLI during export"
    capture_details(root, binary, replay)


def section_command(profile, site):
    # Each list is a separate argument, including a negative first coordinate.
    plane = site["plane"]
    origin, normal = (",".join(map(str, plane[k])) for k in ("origin_m", "normal"))
    return ["measure", *PROFILES[profile], "--section", origin, "--normal", normal, "--paths", "--json"]


def capture_details(root, binary, replay=False):
    """Add bind and path records to an existing check_forms run."""
    binary = binary.resolve(strict=True)
    digest = sha256(binary.read_bytes()).hexdigest()

    def record(log, argv):
        run = subprocess.run([binary, *argv], cwd=root, stdin=subprocess.DEVNULL,
                             capture_output=True, text=True, timeout=90)
        log.write(json.dumps(dict(argv=argv, exit=run.returncode, people_sha256=digest,
                                  stdout=run.stdout, stderr=run.stderr))+"\n")
        log.flush()
        run.check_returncode()

    with (root / "paths.jsonl").open("x") as log:
        for subject in PROFILES.values():
            for verb, flag in [("measure", "--paths"), ("joints", "--bind")]:
                record(log, [verb, *subject, flag, "--json"])
    if replay:
        with (root / "sections.jsonl").open("x") as log:
            for profile, _, m, _ in inputs(root):
                for site in m["sections"]:
                    record(log, section_command(profile, site))
    assert sha256(binary.read_bytes()).hexdigest() == digest, "changed CLI during capture"


def section_events(root):
    with (root / "paths.jsonl").open() as stream:
        binaries = {json.loads(line).get("people_sha256") for line in stream}
    assert None not in binaries, "capture a fresh CLI ledger with --export and --replay"
    assert len(binaries) == 1, "mixed CLI binaries"
    digest, = binaries
    assert isinstance(digest, str) and len(digest) == 64 and bytes.fromhex(digest).hex() == digest, "CLI digest"
    events = {}
    with (root / "sections.jsonl").open() as stream:
        for line in stream:
            row = json.loads(line)
            assert row["people_sha256"] == digest, "mixed CLI binaries"
            assert row["exit"] == 0 and not row["stderr"], "section command failed"
            key = tuple(row["argv"])
            assert key not in events, "repeated section command"
            events[key] = row["stdout"]
    return digest, events


def check_replay(m, site, output):
    """Within one runtime even the starting point and edge splits must agree."""
    response = json.loads(output)
    assert (response["schema"] == "frankenpeople.cli/1" and response["ok"] is True
            and response["command"] == "measure" and response["dry_run"] is False), "CLI envelope"
    report = response["data"]
    assert report.get("schema") == "frankenpeople.section/1", "section schema"
    for key in ("id", "model", "basis_sha256", "posture"):
        assert report[key] == m[key], "section mismatch: "+key
    assert report["frame"] == report["posture"] == "fitted_bind" and report["pose"] is None, "section frame"
    assert report["units"] == "m" and report["axes"] == "X left, Y posterior, Z up", "section coordinates"
    assert isinstance(report.get("qualification"), str) and report["qualification"].strip(), "section qualification"
    cut = report["section"]
    assert cut["plane"] == site["plane"], "section plane"
    check_availability(site, m["values"][site["name"]])
    assert all(isinstance(ring["contains_origin"], bool) for ring in cut["rings"]), "section containment"
    hits = [ring for ring in cut["rings"] if ring["contains_origin"]]
    assert len(hits) == site["candidates"], "section candidates"
    count = cut["open_components"]
    assert isinstance(count, int) and not isinstance(count, bool) and count >= 0, "section count"
    assert (count > 0) == (site["reason"] == "open_contour"), "section closure"
    if site["ring"] is None:
        return False  # A withheld chest can still have a single enclosing ring.
    assert hits == [site["ring"]], "ordered section ring"
    return True


def replay_sections(profile, m, events):
    replayed = 0
    for site in m["sections"]:
        key = tuple(section_command(profile, site))
        assert key in events, "missing replay: "+profile+" "+site["name"]
        replayed += check_replay(m, site, events.pop(key))
    return dict(planes=len(m["sections"]), replayed=replayed)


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


def decode_wasm(record, profile, module):
    assert record["source"] == "fp-wasm" and record["name"] == profile, "wrong Wasm profile"
    assert record["wasm_sha256"] == module, "mixed Wasm modules"
    assert len(module) == 64 and bytes.fromhex(module).hex() == module, "invalid module digest"
    info, artifact = record["info"], record["artifact"]
    assert info["schema"] == "frankenpeople.inspect/1"
    assert info["person"]["request"] == artifact["request"], "wrong exported request"
    assert artifact["file"] == profile+".glb", "wrong exported file"
    assert artifact["numErrors"] == artifact["numWarnings"] == 0, "GLB validation"
    assert record["frame"] == "fitted_bind", "wrong Wasm frame"
    m = record["detailed"]
    assert compact(m) == record["compact"], "paths changed a measurement"
    # Model.joints returns only units and landmarks. Use the recorded
    # call argument and inspect result as context. The independent
    # pivot comparison below checks that the points really do match.
    joints = record["joints"]
    assert set(joints) == {"units", "landmarks"}
    bind = dict(joints, frame=record["frame"], pose=None, id=info["person"]["id"],
                model=info["fit"]["model"], basis_sha256=info["fit"]["basis_sha256"])
    return dict(info, artifact=artifact, wasm_sha256=module), m, bind


def wasm_inputs(root):
    """Read check_form_exports.cjs --tapes-only without inventing CLI events."""
    for suffix in (".glb", ".json"):
        assert {p.stem for p in root.glob("*"+suffix)} == set(PROFILES), "wrong set of Wasm fits"
    module = None
    for profile in PROFILES:
        record = json.loads((root / (profile+".json")).read_bytes())
        if module is None:
            module = record["wasm_sha256"]
        yield profile, *decode_wasm(record, profile, module)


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
    assert m["model"] == bind["model"] == fit["fit"]["model"] == extras["model"], "model revision"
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
    assert abs(area(projection(trace, plane))-ring["area_m2"]) < 1e-12, "contour area"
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
    check_availability(item, value)
    ring = item["ring"]
    if ring is None:
        return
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
    assert all(gap < 1e-6 for gap in gaps), "bind pivot"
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
        name = site[0]
        check_site(item, site, values[name])
        # Reconstruct at the specified plane, checked above against the
        # f32 file. Do not use the reported contour to derive either length.
        candidates = section(v, faces, item["plane"])
        row = compare_cut(v, waist, h, item, values[name], candidates)
        observed.append(row)
        if row["missing"]:
            continue
        path, = candidates
        row.update(path_error_m=path_error(projection(item["ring"]["path_m"], item["plane"]), path),
                   taut_error_m=path_error(projection(item["ring"]["taut_m"], item["plane"]), hull(path)))
    return dict(file=file.name, sha256=digest, id=m["id"], model=m["model"],
                basis=m["basis_sha256"], posture=m["posture"], head_error_m=max(gaps),
                mass_error_kg=mass-values["mass_proxy_kg"], scalar_error_m=scalar,
                hand_tip_source="bind_landmark_tail", sections=observed)


def compare_reports(web, native):
    """Compare two audited bind reports, even if the GLBs store different default poses."""
    m, bind = web
    other, joints = native
    for key in ("id", "model", "basis_sha256", "posture", "waist_vertex_indices", "qualification"):
        assert m[key] == other[key], "runtime mismatch: "+key
    assert m["values"].keys() == other["values"].keys()
    differences = {}
    for name, value in m["values"].items():
        reference = other["values"][name]
        if value is None or reference is None:
            assert value is reference, "availability: "+name
            differences[name] = None
            continue
        differences[name] = value - reference
        assert abs(differences[name]) < 1e-6, "runtime value: "+name
    pivots = [dist(a[k], b[k]) for a, b in zip(bind["landmarks"], joints["landmarks"], strict=True)
              for k in ("head_m", "tail_m")]
    assert all(gap < 1e-6 for gap in pivots), "runtime landmark"
    curves = {}
    for a,b in zip(m["sections"], other["sections"], strict=True):
        name = a["name"]
        for key in ("name", "side", "method", "reason", "candidates"):
            assert a[key] == b[key], "runtime section: "+key
        plane = a["plane"]
        for key in ("normal", "origin_m"):
            assert dist(plane[key], b["plane"][key]) < 1e-6, "runtime station: "+name
        if a["ring"] is None or b["ring"] is None:
            assert a["ring"] is b["ring"], "runtime ring: "+name
            continue
        # Project both into one coordinate system. Separate origins could
        # hide a translated curve with the correct circumference.
        errors = {k:path_error(projection(a["ring"][k], plane), projection(b["ring"][k], plane))
                  for k in ("path_m", "taut_m")}
        errors["contour_m"] = abs(a["ring"]["contour_m"] - b["ring"]["contour_m"])
        assert all(gap < 1e-5 for gap in errors.values()), "runtime paths: "+name
        curves[name] = errors
    return dict(wasm_minus_cli=differences, max_landmark_error_m=max(pivots), curve_error_m=curves)


def failures_for(result):
    for row in result["sections"]:
        if failed_cut(row) or not all(abs(row[k]) < 1e-5 for k in ("path_error_m", "taut_error_m")):
            yield row["name"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--export", type=Path)
    mode.add_argument("--wasm", action="store_true", help="read Wasm --tapes-only captures")
    parser.add_argument("--replay", action="store_true", help="capture or check exact native section replays")
    parser.add_argument("--compare-cli", type=Path, help="also verify and compare the CLI ledger")
    args = parser.parse_args()
    if args.compare_cli and not args.wasm:
        parser.error("--compare-cli requires --wasm")
    if args.replay and args.wasm:
        parser.error("--replay requires native CLI records")
    if not __debug__:
        raise RuntimeError("Run with Python assertions enabled")
    if args.export:
        capture(args.root, args.export, args.replay)
    if args.replay:
        digest, events = section_events(args.root)
    pack = (Path(__file__).resolve().parents[1] / "assets/body.fpsolid").read_bytes()
    failures = []
    reader = wasm_inputs if args.wasm else inputs
    if args.compare_cli:
        native = {name:(fit, m, bind) for name, fit, m, bind in inputs(args.compare_cli)}
    for profile, fit, m, bind in reader(args.root):
        result = audit(args.root / (profile+".glb"), fit, m, bind, pack)
        if args.replay:
            result.update(people_sha256=digest, replay=replay_sections(profile, m, events))
        if args.wasm:
            result.update(source="fp-wasm", wasm_sha256=fit["wasm_sha256"])
        if args.compare_cli:
            original, detailed, joints = native[profile]
            assert fit["person"]["request"] == original["person"]["request"], "runtime request"
            cli = audit(args.compare_cli / (profile+".glb"), original, detailed, joints, pack)
            failures.extend(("cli", profile, name) for name in failures_for(cli))
            result["cli_sha256"] = cli["sha256"]
            result["comparison"] = compare_reports((m, bind), (detailed, joints))
        print(json.dumps(result, allow_nan=False), flush=True)
        failures.extend((profile, name) for name in failures_for(result))
    if args.replay:
        assert not events, "unexpected section commands"
    if failures:
        raise ValueError(f"Unavailable or disagreeing example measurements: {failures}")


if __name__ == "__main__":
    main()
