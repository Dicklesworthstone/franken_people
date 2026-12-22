"""Damage real 24 Hz squat exports in memory. Nothing is written to disk.

python3 scripts/test_squat.py adult-squat.glb child-squat.glb
"""
from hashlib import sha256
import json
import math
from pathlib import Path
import struct
import sys
from copy import deepcopy

import numpy as np

from check_motion_surface import Export
from check_squat import compare_report, measure, quat, verify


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


def check(path):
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

    result = measure(path, raw, True)
    verify(result, require_report=True)
    challenge_receipt(path, result)
    assert path.read_bytes() == raw
    print(json.dumps(dict(file=path.name, sha256=sha256(raw).hexdigest(), unaltered=True)))


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) < 2:
        raise SystemExit("supply one or more squat exports with assertions enabled")
    for file in sys.argv[1:]:
        check(Path(file))
