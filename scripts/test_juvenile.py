"""Challenge subject, table, pose and branch checks using the actual growth exports.

python3 scripts/test_juvenile.py out/growth out/measurements
"""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

from check_juvenile import Chart, decode, identity, measure, verify_pose
from measure_growth import check_bytes, read


def reject(label, expected, check):
    try:
        check()
    except (AssertionError, ValueError) as error:
        assert expected in str(error), (label, error)
        print(json.dumps(dict(damage=label, rejected=True, reason=str(error))))
        return
    raise AssertionError("accepted " + label)


def check(models, tables, pack):
    refs = read(tables)
    raw = (tables / "67m.csv").read_bytes()
    reject("short table", "aggregate table", lambda: check_bytes("67m", raw[:-1]))
    reject("swapped table", "aggregate table", lambda: check_bytes("67f", raw))
    reject("arm depth as girth", "aggregate table",
           lambda: check_bytes("231f", (tables / "235f.csv").read_bytes()))

    chart = Chart(pack)
    path = models / "girl-5-stand.glb"
    report = json.loads(path.with_suffix(".glb.json").read_bytes())
    blob = path.read_bytes()

    def load(meta=report, data=blob):
        return decode(path, meta, data, chart, 5, "female", "stand")

    valid = load()
    reject("missing reference", "missing reference", lambda: measure(models, chart, 5, "female", None))
    reject("borrowed reference", "unexpected reference",
           lambda: measure(models, chart, 4, "female", refs[5, "female"]))
    reject("survey on adult control", "unexpected reference",
           lambda: measure(models, chart, "lean", "female", refs[5, "female"]))
    tall = deepcopy(report["person"])
    tall["height_m"] = 1.8796
    tall["request"].update(age_years=28, height_m=1.8796, mass_kg=55)
    assert identity("tall", "female", tall) != report["person"]["id"]
    reject("omitted body fat", "wrong controls", lambda: identity("tall-18", "female", tall))
    tall["request"]["height_m"] = np.nextafter(1.8796, 2.)
    reject("changed last decimal", "wrong controls", lambda: identity("tall", "female", tall))
    reject("damaged payload", "changed GLB", lambda: load(data=blob[:-4]))
    for field, key, value, reason in (
        ((), "study", "raised", "incorrect study"),
        (("person", "request"), "age_years", 3, "wrong subject"),
        (("person", "request"), "sex", "male", "wrong subject"),
        (("person", "request"), "mass_kg", 17, "wrong size"),
        (("person", "request", "build"), "arms", 0.5, "wrong controls"),
        (("person",), "height_source", "who_median24_to60_months", "wrong controls"),
        (("person",), "id", "unrelated", "mixed models"),
        (("fit",), "density_assumption_kg_m3", 1000., "wrong density"),
        (("fit",), "mass_proxy_kg", 19., "wrong fitted mass"),
        (("fit",), "height_m", 1.11, "wrong fitted height"),
        (("fit",), "basis_sha256", "0" * 64, "different basis"),
    ):
        bad = deepcopy(report)
        target = bad
        for name in field:
            target = target[name]
        target[key] = value
        reject(key, reason, lambda: load(bad))

    # Attack both sides of the identity comparison together, preserving the
    # buffer layout, height, sex, request and GLB integrity check.
    forged = deepcopy(report)
    known = forged["person"]["id"].encode("ascii")
    alternate = b"fp1_" + b"0"*64
    assert known in blob and known != alternate
    renamed = blob.replace(known, alternate)
    forged["person"]["id"] = alternate.decode("ascii")
    forged["sha256"] = sha256(renamed).hexdigest()
    reject("relabelled request", "mixed models", lambda: load(forged, renamed))

    # Replacing the GLB and its checksum together must still fail on pose.
    raised = (models / "girl-5-raised.glb").read_bytes()
    renamed = dict(report, sha256=sha256(raised).hexdigest())
    reject("renamed pose", "wrong arm elevation", lambda: load(renamed, raised))
    caliper = models / "girl-5-calipers.glb"
    controls = decode(caliper, json.loads(caliper.with_suffix(".glb.json").read_bytes()),
                      caliper.read_bytes(), chart, 5, "female", "calipers")
    wrist = next(i for i, node in enumerate(controls.nodes) if node["name"] == "wrist.R")
    elbow = next(i for i, node in enumerate(controls.nodes) if node["name"] == "lowerarm01.R")
    palette = controls.transforms(0, 0.)
    # Only mutate this decoded pose. Keep the upper arm down and direct
    # the forearm backwards, without changing its length.
    palette[wrist, :3, 3] = 2 * palette[elbow, :3, 3] - palette[wrist, :3, 3]
    reject("reversed forearm", "forearm not forward",
           lambda: verify_pose(controls.nodes, palette, "calipers"))

    points, joints = valid.skin(0, 0.)
    bad_axis = joints.copy()
    shoulder = next(i for i, node in enumerate(valid.nodes) if node["name"] == "upperarm01.R")
    bad_axis[shoulder] = joints[elbow]
    reject("zero arm span", "invalid right upper arm axis",
           lambda: chart.arm(points, valid.nodes, bad_axis))
    for side in ("right", "left"):
        other = points.copy()
        other[chart.arms[side][0], 0] *= -1.
        reject(f"reflected {side} arm", f"missing or ambiguous {side} upper arm section",
               lambda: chart.arm(other, valid.nodes, joints, side))
    collapsed = points.copy()
    a, b, _ = chart.faces[0]
    collapsed[b] = points[a]
    reject("collapsed triangle", "bad triangle", lambda: chart.angles(collapsed))
    for window, mask in chart.windows.items():
        for side in (-1, 1):
            index = np.flatnonzero(mask & (side * chart.midpoint_mm[:, 0] > 0))[0]
            i, j = chart.adjacent[index]
            a, b = chart.edge[index]
            c, = set(chart.faces[i]) - {a, b}
            d, = set(chart.faces[j]) - {a, b}
            folded = points.copy()
            folded[c] = 0.8 * points[d] + 0.1 * (points[a] + points[b])
            result = chart.angles(folded)
            assert result[window]["over_60"] > 0 and result[window]["max_deg"] > 179.
            print(json.dumps(dict(damage=window, side=side, rejected=True)))
    row = measure(models, chart, 5, "female", refs[5, "female"])
    assert row["pass_angles"]
    assert set(row["arm_axis_clearance_m"]) == {"bind", "stand", "raised", "calipers"}
    for pair in row["arm_axis_clearance_m"].values():
        assert set(pair) == {"left", "right"} and min(pair.values()) > 0.
    tapes = row["upper_arm_tape_m"]
    assert set(tapes) == {"bind", "stand", "raised", "calipers"}
    for pair in tapes.values():
        assert set(pair) == {"left", "right"} and min(pair.values()) > 0.
    assert tapes["calipers"]["right"] == row["measured_m"]["arm_circumference"]
    # Widen only one raised arm about the joint midpoint. Its section
    # must scale with the mesh, even with the same unmodified transforms.
    path = models / "girl-5-raised.glb"
    high = decode(path, json.loads(path.with_suffix(".glb.json").read_bytes()),
                  raised, chart, 5, "female", "raised")
    posed, heads = high.skin(0, 0.)
    middle = (heads[shoulder] + heads[elbow]) / 2
    right = chart.arms["right"][0]
    posed[right] = middle + 1.25 * (posed[right] - middle)
    for side, scale in (("right", 1.25), ("left", 1.)):
        actual = chart.arm(posed, high.nodes, heads, side, lowered=False)["arm_circumference"]
        assert abs(actual - scale*tapes["raised"][side]) < 1.e-9, f"{side} tape missed change"
        print(json.dumps(dict(side=side, raised_scale=scale, tape_m=actual)))
    print(json.dumps(dict(unaltered=True, age=row["age"], sex=row["sex"])))


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for these checks")
    check(Path(sys.argv[1]), Path(sys.argv[2]), Path(__file__).resolve().parents[1] / "assets/body.fpsolid")
