"""Damage real tape reports after decoding the source GLB and bind report.

python3 scripts/test_measurements.py out/tapes
python3 scripts/test_measurements.py out/repeated --replay
python3 scripts/test_measurements.py out/web-tapes --wasm
"""
import argparse
from copy import deepcopy
import json
from pathlib import Path
import struct

from check_measurements import (check_replay, check_site, compare_reports, decode_wasm,
                                inputs, metadata, path_error, projection, replay_sections,
                                section_command, section_events, sites, wasm_inputs)
from check_tapes import compare_cut, failed_cut, geometry, perimeter, section


def reject(reason, function, *args):
    try:
        function(*args)
    except AssertionError as error:
        if str(error) != reason:
            raise
        return reason
    raise AssertionError("accepted damage: "+reason)


def challenge_chest(vertices, faces, heads, measurements):
    """A one-loop result can be unusable with or without a reported length."""
    waist = measurements["waist_vertex_indices"]
    chest = measurements["sections"][1]
    assert chest["name"] == "chest_m"
    plane = chest["plane"]
    paths = section(vertices, faces, plane)
    length = measurements["values"]["chest_m"]
    original = compare_cut(vertices, waist, heads, chest, length, paths)
    assert not failed_cut(original)
    moved = deepcopy(chest)
    moved["ring"]["area_m2"] *= 2
    assert failed_cut(compare_cut(vertices, waist, heads, moved, length, paths))
    yield "compact contour area"

    # Keep the station and actual exported skin. Move only the elbow so
    # the upper-arm axis crosses the tape, then so it misses the plane.
    center = plane["origin_m"]
    joined = heads[:]
    for side, other, i in [("left", "right", 50), ("right", "left", 76)]:
        shoulder, elbow = heads[i], heads[i+2]
        fraction = (center[2]-shoulder[2])/(elbow[2]-shoulder[2])
        inside = [a+(b-a)/fraction for a,b in zip(shoulder, center, strict=True)]
        joined[i+2] = inside
        for point, reason, error in [
            (inside, "chest_includes_arm", "chest tape includes "+side+" arm"),
            (shoulder, "upper_arm_axis_unavailable", side+" upper arm misses chest level"),
        ]:
            altered = heads[:]
            altered[i+2] = point
            for report, value in [(chest, length), (dict(chest, ring=None, reason=reason), None)]:
                result = compare_cut(vertices, waist, altered, report, value, paths)
                assert failed_cut(result) and result["arm_error"] == error
                assert result["arm_errors"] == {side:error}
                assert result["missing"] == report["reason"] and result["candidates"] == 1
                assert ("tape_m" in result) == (value is not None)
                gaps = result["arm_axis_gaps_m"]
                assert gaps[other] == original["arm_axis_gaps_m"][other]
                if reason == "chest_includes_arm":
                    assert gaps[side] < 0
                else:
                    assert side not in gaps
                yield side+" "+reason + (" withheld" if value is None else " reported")
    missing = dict(chest, ring=None, reason="chest_includes_arm")
    both = compare_cut(vertices, waist, joined, missing, None, paths)
    assert failed_cut(both) and set(both["arm_errors"]) == {"left", "right"}
    assert all(both["arm_axis_gaps_m"][side] < 0 for side in ("left", "right"))
    yield "both arms inside the tape"


def challenge(file, fit, measurements, bind, pack):
    with file.open("rb") as stream:
        stream.seek(12)
        size, = struct.unpack("<I", stream.read(4))
        stream.seek(20)
        model = json.loads(stream.read(size))
    vertices, faces, heads = geometry(file, model, with_heads=True)
    waist = measurements["waist_vertex_indices"]
    center = [sum(vertices[i][j] for i in waist)/len(waist) for j in range(3)]
    table = list(sites(heads, center))
    metadata(fit, measurements, bind, model, pack)
    for site, item in zip(table, measurements["sections"], strict=True):
        check_site(item, site, measurements["values"][item["name"]])

    bad_waist = waist[:]
    bad_waist[1:3] = reversed(bad_waist[1:3])
    yield reject("waist order", metadata, fit, dict(measurements, waist_vertex_indices=bad_waist),
                 bind, model, pack)
    yield reject("joint units", metadata, fit, measurements, dict(bind, units="mm"), model, pack)
    yield reject("wrong wearer", metadata, fit, dict(measurements, id="other"), bind, model, pack)
    yield reject("model revision", metadata, fit, dict(measurements, model="other"), bind, model, pack)
    swapped = deepcopy(model)
    ids = swapped["skins"][0]["joints"]
    ids[50], ids[76] = ids[76], ids[50]
    yield reject("joint order", metadata, fit, measurements, bind, swapped, pack)

    item = measurements["sections"][4]
    value = measurements["values"]["left.thigh_m"]
    site = table[4]
    assert item["side"] == "left" and item["name"] == "left.thigh_m" and value > 0
    yield reject("site order or side", check_site, dict(item, side="right"), site, value)
    yield reject("tape method", check_site, dict(item, method="contour"), site, value)
    absent = dict(item, ring=None, candidates=0, reason="no_enclosing_contour")
    check_site(absent, site, None)
    yield reject("missing measurement", check_site, absent, site, 0)
    yield reject("missing measurement", check_site, dict(absent, reason=None), site, None)
    yield reject("candidate count", check_site, dict(absent, candidates=False), site, None)
    yield reject("missing reason", check_site, dict(absent, candidates=1), site, None)
    yield reject("missing reason", check_site, dict(absent, reason="unknown"), site, None)
    yield reject("missing reason", check_site, dict(absent, candidates=1, reason="chest_includes_arm"), site, None)
    wrong = deepcopy(item)
    wrong["ring"]["area_m2"] *= 2
    yield reject("contour area", check_site, wrong, site, value)
    moved = deepcopy(item)
    moved["plane"]["origin_m"][2] += .02
    yield reject("station", check_site, moved, site, value)
    rotated = deepcopy(item)
    rotated["plane"]["normal"] = [0, 0, -1]
    yield reject("axis", check_site, rotated, site, value)
    for key, reason in [("path_m", "contour order"), ("taut_m", "taut order")]:
        crossed = deepcopy(item)
        trace = crossed["ring"][key]
        j = len(trace)//2
        trace[1], trace[j] = trace[j], trace[1]
        yield reject(reason, check_site, crossed, site, value)
    # The complete closed curve must match even if the two readers choose
    # opposite directions, different starting points or extra edge splits.
    real = projection(item["ring"]["path_m"], item["plane"])
    j = len(real)//2
    changed = real[j:] + real[:j]
    changed.insert(0, [(a+b)/2 for a,b in zip(changed[-1], changed[0], strict=True)])
    assert path_error(real, changed[::-1]) < 1e-10
    shifted = [(x+.003, y) for x,y in real]
    assert abs(perimeter(real)-perimeter(shifted)) < 1e-10
    assert path_error(real, shifted) > 1e-5
    yield "same perimeter in the wrong place"
    yield from challenge_chest(vertices, faces, heads, measurements)


def challenge_wasm(root, profile, m, bind):
    record = json.loads((root / (profile+".json")).read_bytes())
    module = record["wasm_sha256"]
    artifact = record["artifact"]
    for reason, damage in [
        ("wrong Wasm profile", dict(name="other")),
        ("mixed Wasm modules", dict(wasm_sha256="0"*64)),
        ("wrong Wasm frame", dict(frame="stand")),
        ("wrong exported file", dict(artifact=dict(artifact, file="other.glb"))),
        ("wrong exported request", dict(artifact=dict(artifact, request={}))),
        ("GLB validation", dict(artifact=dict(artifact, numWarnings=1))),
        ("paths changed a measurement", dict(compact=dict(record["compact"], values={}))),
    ]:
        yield reject(reason, decode_wasm, dict(record, **damage), profile, module)

    # This exercises the comparator with one source. Cross-runtime evidence
    # requires an independent CLI capture in check_measurements.py.
    original = m, bind
    same = compare_reports(original, original)
    assert len(same["curve_error_m"]) == 16 and same["max_landmark_error_m"] == 0
    for key in ("id", "model", "basis_sha256", "qualification"):
        yield reject("runtime mismatch: "+key, compare_reports, original, (dict(m, **{key:"other"}), bind))
    for value, reason in [(None, "availability"), (m["values"]["chest_m"]+.001, "runtime value")]:
        changed = dict(m, values=dict(m["values"], chest_m=value))
        yield reject(reason+": chest_m", compare_reports, original, (changed, bind))
    for field, delta in [("head_m", .001), ("tail_m", .001), ("head_m", float("nan"))]:
        moved = deepcopy(bind)
        moved["landmarks"][50][field][0] += delta
        yield reject("runtime landmark", compare_reports, original, (m, moved))

    def compare_chest(reason, chest):
        sections = m["sections"][:]
        sections[1] = chest
        return reject(reason, compare_reports, original, (dict(m, sections=sections), bind))

    chest = m["sections"][1]
    assert chest["name"] == "chest_m"
    yield compare_chest("runtime section: candidates", dict(chest, candidates=2))
    yield compare_chest("runtime section: reason", dict(chest, reason="chest_includes_arm"))
    yield compare_chest("runtime ring: chest_m", dict(chest, ring=None))
    for key in ("normal", "origin_m"):
        moved = deepcopy(chest)
        moved["plane"][key][0] += .001
        yield compare_chest("runtime station: chest_m", moved)
    for key in ("path_m", "taut_m"):
        moved = deepcopy(chest)
        for point in moved["ring"][key]:
            point[0] += .003
        assert abs(perimeter(moved["ring"][key])-perimeter(chest["ring"][key])) < 1e-10
        yield compare_chest("runtime paths: chest_m", moved)


def challenge_replay(profile, m, events):
    """Damage copies of real cuts, keeping the independently measured paths intact."""
    site = m["sections"][4]
    assert site["name"] == "left.thigh_m"
    key = tuple(section_command(profile, site))
    envelope = json.loads(events[key])
    report = envelope["data"]
    cut = report["section"]
    assert check_replay(m, site, events[key])

    def damage(reason, **fields):
        return reject(reason, check_replay, m, site, json.dumps(dict(envelope, data=dict(report, **fields))))

    yield reject("CLI envelope", check_replay, m, site, json.dumps(dict(envelope, dry_run=True)))
    yield damage("section schema", schema="legacy")
    for field in ("id", "basis_sha256", "model", "posture"):
        yield damage("section mismatch: "+field, **{field:"other"})
    yield damage("section frame", frame="posed")
    yield damage("section frame", pose={})
    yield damage("section coordinates", units="cm")
    yield damage("section coordinates", axes="Z forward")
    yield damage("section qualification", qualification="")
    yield damage("section plane", section=dict(cut, plane=m["sections"][5]["plane"]))
    yield damage("section count", section=dict(cut, open_components=-1))
    yield damage("section closure", section=dict(cut, open_components=1))
    hit, = [r for r in cut["rings"] if r["contains_origin"]]
    yield damage("section containment", section=dict(cut, rings=[dict(hit, contains_origin=1)]))
    yield damage("section candidates", section=dict(cut, rings=[]))
    yield damage("section candidates", section=dict(cut, rings=[hit, hit]))
    for path in ("path_m", "taut_m"):
        # The region, closed polygon and its perimeter are unchanged.
        points = hit[path]
        ring = dict(hit, **{path:points[1:]+points[:1]})
        yield damage("ordered section ring", section=dict(cut, rings=[ring]))

    chest = m["sections"][1]
    assert chest["name"] == "chest_m"
    missing = dict(chest, ring=None, reason="chest_includes_arm")
    withheld = dict(m, values=dict(m["values"], chest_m=None))
    assert not check_replay(withheld, missing, events[tuple(section_command(profile, chest))])
    assert replay_sections(profile, m, events) == dict(planes=16, replayed=16)


def main(root, wasm, replay=False):
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    pack = (Path(__file__).resolve().parents[1] / "assets/body.fpsolid").read_bytes()
    reader = wasm_inputs if wasm else inputs
    if replay:
        _, events = section_events(root)
    for profile, fit, m, bind in reader(root):
        errors = list(challenge(root / (profile+".glb"), fit, m, bind, pack))
        assert len(errors) == 29
        if wasm:
            errors.extend(challenge_wasm(root, profile, m, bind))
            assert len(errors) == 52
        if replay:
            errors.extend(challenge_replay(profile, m, events))
            assert len(errors) == 48
        print(json.dumps(dict(profile=profile, rejected=len(errors), errors=errors)), flush=True)
    if replay:
        assert not events, "unexpected section commands"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--wasm", action="store_true")
    mode.add_argument("--replay", action="store_true")
    args = parser.parse_args()
    main(args.root, args.wasm, args.replay)
