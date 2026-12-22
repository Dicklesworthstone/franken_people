"""Damage real 24 Hz squat exports in memory. Nothing is written to disk.

python3 scripts/test_squat.py adult-squat.glb child-squat.glb
"""
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
import subprocess
import sys
from copy import copy, deepcopy

import numpy as np

from check_motion_surface import Export
from check_squat import (FLOOR_LIMIT_M, SOLE_TRAVEL_LIMIT_M, compare_report, measure,
                         quat, verify, violations)
from sole_bounds import SoleIntervals, angular_rates, curvature, envelope


def challenge_receipt(path, result):
    """Keep the independently measured profile fixed and falsify the GLB claims."""
    worst = compare_report(result["support"], result["embedded"])
    for keys, value, why in (
        ((), None, "missing sole report"),
        (("travel_origin",), "bind", "wrong sole report convention"),
        (("bind_band_m",), .001, "wrong sole report convention"),
        (("L", "vertices"), 1, "wrong sole vertex count"),
        (("R", "midpoints", "samples"), 61, "wrong sole sample count"),
        (("L", "keys", "samples"), 61.0, "wrong sole sample count"),
        (("L", "keys", "peak_displacement_m"), -1.e-10, "invalid sole record"),
        (("R", "keys", "max_floor_m"), None, "invalid sole record"),
        (("L", "midpoints", "peak_displacement_m"), 0., "sole estimate disagrees"),
        (("R", "midpoints", "min_floor_m"), 0., "sole estimate disagrees"),
    ):
        damaged = deepcopy(result)
        path_keys = ("embedded", *keys)
        slot = damaged
        for key in path_keys[:-1]:
            slot = slot[key]
        slot[path_keys[-1]] = value
        try:
            verify(damaged, require_report=True)
        except ValueError as error:
            assert why in str(error), (keys, error)
            print(json.dumps(dict(file=path.name, report_damage=keys, rejected=True, reason=str(error))))
            continue
        raise AssertionError(f"accepted falsified sole record {keys}")
    print(json.dumps(dict(file=path.name, worst_sole_estimate_error_m=worst)))

    # A floor failure cannot mask drift on either side, a second failing
    # interval, or a missing report. Keep the pass thresholds unchanged.
    damaged = deepcopy(result)
    damaged["embedded"] = None
    reasons = {"missing sole report"}
    for side in ("L", "R"):
        for phase in ("keys", "midpoints"):
            row = damaged["support"][side][phase]
            row["min_floor_m"] = -.00151
            row["peak_displacement_m"] = .002
            reasons.add(f"sole outside contact band: {side} {phase}")
            reasons.add(f"displaced sole: {side} {phase}")
    failures = violations(damaged, require_report=True)
    assert len(failures) == len(reasons) and set(failures) == reasons
    print(json.dumps(dict(file=path.name, damage="combined sole failures",
                          rejected=True, failures=failures)))


def check_batch(path):
    # A directory cannot be read as a clip. The real second input must
    # still produce its measurements. The process must return nonzero.
    command = [sys.executable, "-B", str(Path(__file__).with_name("check_squat.py")),
               "--require-sole-report"]
    run = subprocess.run([*command, path.parent, path], text=True, capture_output=True, timeout=300)
    assert run.returncode == 1 and "1 of 2 squat clips failed" in run.stderr, run.stderr
    rows = []
    for number, line in enumerate(run.stdout.splitlines(), 1):
        try:
            rows.append(json.loads(line))
        except json.JSONDecodeError as error:
            raise AssertionError(f"invalid check_squat.py output on line {number}") from error
    failure, success = [r for r in rows if "file" in r]
    assert failure["passed"] is False and failure["sha256"] is None and failure["failures"]
    assert success["passed"] is True and not success["failures"]
    assert success["sha256"] == sha256(path.read_bytes()).hexdigest()
    assert success["frames"] == 61 and success["support"]["R"]["midpoints"]["samples"] == 60
    empty = subprocess.run(command, text=True, capture_output=True, timeout=60)
    assert empty.returncode == 2 and "supply one or more clips" in empty.stderr
    print(json.dumps(dict(batch=["unreadable", path.name], exit=run.returncode,
                          reports=2, empty_exit=empty.returncode)))


def challenge_intervals(path, model, result):
    audit = result["intervals"]
    assert audit["key_intervals"] == 60
    assert all(row["bounded"] == audit["pieces"] for row in audit["sides"].values())
    for field in ("unresolved", "violated"):
        bad = deepcopy(result)
        row = bad["intervals"]["sides"]["R"]
        row[field] = 1
        row["bounded"] -= 1
        assert violations(bad) == ["sole intervals "+field+": R 1"]
    bad = deepcopy(result)
    bad["intervals"]["pieces"] -= 1
    assert "incomplete sole intervals" in violations(bad)
    for field, damage in (("upper_displacement_m", SOLE_TRAVEL_LIMIT_M), ("lower_floor_m", math.nan)):
        bad = deepcopy(result)
        bad["intervals"]["sides"]["L"][field] = damage
        assert violations(bad) == ["invalid interval bounds: L"]

    # Check the curvature inequality on actual material points between
    # the knots. These extra samples are independent of adaptive decisions.
    m = copy(model)
    keep = m.vertices[:, 1] < .004
    m.vertices, m.weights, m.indices = m.vertices[keep], m.weights[keep], m.indices[keep]
    m.targets = [target[keep] for target in m.targets]
    bound = curvature(m)
    start, _ = m.skin(0, 0.)
    a = start
    count = 0
    for k, limit in enumerate(bound):
        b, _ = m.skin(k+1, 0.)
        for t in (.125, .25, .375, .625, .75, .875):
            p, _ = m.skin(k, t)
            err = np.linalg.norm(p-((1-t)*a+t*b), axis=1).max()
            assert err <= limit*t*(1-t)/2 + 1e-12, (k, t, err, limit)
            for side, mask in (("L", m.vertices[:, 0]>0), ("R", m.vertices[:, 0]<0)):
                row = audit["sides"][side]
                assert row["lower_floor_m"] <= p[mask, 1].min() <= row["upper_floor_m"]
                assert np.linalg.norm(p[mask]-start[mask], axis=1).max() <= row["upper_displacement_m"]
            count += 1
        a = b
    print(json.dumps(dict(file=path.name, interior_samples=count, sites=len(start),
                          pieces=audit["pieces"], extra_samples=audit["subdivisions"])))

    for why, changes in [
        ("sole point affected by morph", dict(targets=[np.ones_like(m.vertices)])),
        ("moving local offset", dict(channels={**m.channels, (1, "translation"):np.zeros((61, 3))})),
        ("expected unit rotation", dict(channels={**m.channels, (0, "rotation"):np.zeros((61, 4))})),
    ]:
        changed = copy(m)
        vars(changed).update(changes)
        try:
            curvature(changed)
        except ValueError as error:
            assert why in str(error)
        else:
            raise AssertionError("accepted "+why)


def challenge_gap(model):
    # Two fixed points switch places at constant velocity. Their minimum
    # height at either endpoint is zero, but the sole lifts 1.75 mm.
    a = np.array([[0., 0., 0.], [0., .0035, 0.]])
    sample, outer = envelope(a, a[::-1], a, 0.)
    assert sample[1] == 0. and outer[1] >= .00175 > FLOOR_LIMIT_M

    # An analytic one-joint control using the actual reader's skin method.
    # Each site follows a 1 mm arc with its low point at fraction 1/4.
    m = copy(model)
    m.joints, m.parents, m.nodes = [0], [None], [dict(translation=[0., -.00055, 0.])]
    m.times, m.targets = np.array([0., 1.]), []
    m.binds = np.eye(4)[None, :, :]
    m.vertices = np.array([[.1, -.001, 0.], [-.1, -.001, 0.]])
    m.indices, m.weights = np.zeros((2, 1), dtype=int), np.ones((2, 1))
    keys = np.array([[math.sin(r/2), 0., 0., math.cos(r/2)] for r in (-.45, 1.35)])
    m.channels = {(0, "rotation"):keys}
    assert angular_rates(np.array([keys[0], -keys[0]])).item() == 0.
    masks = {"L":np.array([True, False]), "R":np.array([False, True])}
    for depth, state in [(1, "unresolved"), (8, "violated")]:
        audit = SoleIntervals(m, masks, FLOOR_LIMIT_M, SOLE_TRAVEL_LIMIT_M, depth)
        for step, t in enumerate((0., .5, 1.)):
            points, _ = m.skin(0, t)
            audit.observe(step, points)
            assert points[:, 1].min() > -FLOOR_LIMIT_M
            assert np.linalg.norm(points-audit.start, axis=1).max() < SOLE_TRAVEL_LIMIT_M
        for row in audit.summary["sides"].values():
            assert row[state] and row["bounded"] != audit.summary["pieces"]
            if state == "violated":
                first = row["first_violated"]
                assert .25 in first["fractions"] and abs(first["min_floor_m"]+.00155) < 1e-12
        print(json.dumps(dict(quarter_arc=state, pieces=audit.summary["pieces"])))


def check(path, first):
    raw = path.read_bytes()
    model = Export(path, blob=raw)
    doc = model.doc
    animation, = doc["animations"]
    count = len(model.times)
    assert count == 61 and model.times[30] == 1.25
    start = 28 + struct.unpack_from("<I", raw, 12)[0]

    def offset(index):
        a = doc["accessors"][index]
        view = doc["bufferViews"][a["bufferView"]]
        assert "byteStride" not in view and "sparse" not in a
        return start + view.get("byteOffset", 0) + a.get("byteOffset", 0)

    def sampler(name, prop):
        match, = [c for c in animation["channels"] if
                  doc["nodes"][c["target"]["node"]]["name"] == name and
                  c["target"]["path"] == prop]
        return animation["samplers"][match["sampler"]]

    def reject(label, blob, why, soles=False):
        try:
            verify(measure(path, blob, soles))
        except ValueError as error:
            assert why in str(error), (label, error)
            print(json.dumps(dict(file=path.name, damage=label, rejected=True, reason=str(error))))
            return
        raise AssertionError("accepted " + label)

    # Damage the time accessor shared by the rig and the morph channels.
    time = offset(sampler("pelvis", "translation")["input"])
    for label, value in (("repeated time", model.times[29]), ("decreasing time", 0.1),
                         ("nonfinite time", math.nan)):
        bad = bytearray(raw)
        struct.pack_into("<f", bad, time+4*30, value)
        reject(label, bad, "invalid key times")
    reject("nonkinematic label", raw.replace(b'"kinematic"', b'"simulated"', 1),
           "kinematic clip")
    bad = bytearray(raw)
    struct.pack_into("<f", bad, time+4*9, model.times[9]+.01)
    reject("asymmetric timing", bad, "fails to retrace", True)

    def tilt(name, k):
        blob = bytearray(raw)
        place = offset(sampler(name, "rotation")["output"]) + 16*k
        q = struct.unpack_from("<4f", blob, place)
        r = math.radians(18.)/2
        changed = quat(q, (math.sin(r), 0., 0., math.cos(r)))
        struct.pack_into("<4f", blob, place, *changed)
        return blob

    for side in ("L", "R"):
        bad = tilt("foot." + side, 30)
        result = measure(path, bad)
        assert result["peak_foot_drift_m"] > .02
        reject("ankle " + side, bad, "inconsistent exported squat")
    reject("wrist off the return path", tilt("lowerarm01.L", 22), "fails to retrace", True)
    reject("unequal endpoints", tilt("lowerarm01.R", 60), "inconsistent exported squat")

    # The skeleton is unchanged in both cases. A joint-only check must
    # accept them and an actual skinned-surface measurement must refuse.
    attr = doc["meshes"][0]["primitives"][0]["attributes"]
    vertex = int(model.vertices[:, 1].argmin())
    bad = bytearray(raw)
    struct.pack_into("<f", bad, offset(attr["POSITION"]) + 12*vertex + 4, math.nan)
    verify(measure(path, bad))
    reject("nonfinite sole height", bad, "non-finite surface data", True)
    bad = bytearray(raw)
    struct.pack_into("<f", bad, offset(attr["POSITION"]) + 12*vertex + 4, -.005)
    verify(measure(path, bad))
    reject("one point below ground", bad, "sole outside contact band", True)
    bad = bytearray(raw)
    joints = attr["JOINTS_0"]
    assert doc["accessors"][joints]["componentType"] == 5121
    assert model.weights[vertex, 0] > 0 and model.indices[vertex, 0] != 0
    bad[offset(joints) + 4*vertex] = 0
    verify(measure(path, bad))
    reject("sole bound to pelvis", bad, "sole", True)

    result = measure(path, raw, True, intervals=True)
    verify(result, require_report=True)
    challenge_receipt(path, result)
    challenge_intervals(path, model, result)
    if first:
        challenge_gap(model)
    assert path.read_bytes() == raw
    print(json.dumps(dict(file=path.name, sha256=sha256(raw).hexdigest(), unaltered=True)))


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) < 2:
        raise SystemExit("supply one or more squat exports with assertions enabled")
    for index, file in enumerate(sys.argv[1:]):
        check(Path(file), index == 0)
    check_batch(Path(sys.argv[1]))
