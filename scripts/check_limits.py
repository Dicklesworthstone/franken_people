"""Exercise each ingress and the coupled solve. All requests are synthetic."""
import json


ELBOW_ADULTS = {
    "w47": "23y woman 158cm 47kg", "w52": "31y woman 170cm 52kg",
    "w60": "26y woman 165cm 60kg", "w67": "45y woman 155cm 67kg",
    "w74": "32y woman 170cm 74kg", "w81": "55y woman 163cm 81kg",
    "w88": "45y woman 175cm 88kg", "w94": "28y woman 166cm 94kg",
    "w105": "45y woman 170cm 105kg", "w114": "29y woman 178cm 114kg",
    "m56": "28y man 169cm 56kg", "m64": "42y man 181cm 64kg",
    "m78": "28y man 180cm 78kg", "m85": "51y man 189cm 85kg",
    "m92": "36y man 170cm 92kg", "m100": "40y man 180cm 100kg",
    "m110": "45y man 185cm 110kg", "m118": "45y man 176cm 118kg",
    "m130": "28y man 178cm 130kg", "m135": "39y man 190cm 135kg",
}
ELBOW_FPS = 8


def elbow_stops(inspection):
    """Read both hinge sections. Check reported angles against the sector sum."""
    limits = inspection["fit"]["elbow_limits"]
    if [item["side"] for item in limits] != ["left", "right"]:
        raise ValueError("missing or transposed elbow limits")
    stops = {}
    for item in limits:
        first, last = item["uncompressed"], item["compression_end"]
        for section in (first, last):
            upper, fore = section["upper_deg"], section["forearm_deg"]
            if not (0 < upper < 90 and 0 < fore < 90 and
                    abs(section["contact_deg"] - (180 - upper - fore)) < 1e-9):
                raise ValueError("inconsistent elbow section")
        if not (0 < first["radius_m"] < last["radius_m"] and
                abs(first["radius_m"] * 155 - last["radius_m"] * 145) < 1e-10):
            raise ValueError("wrong elbow section radii")
        end = min(145., last["contact_deg"])
        if not (0 < item["max_deg"] <= end and end - item["max_deg"] < 0.1):
            raise ValueError("wrong elbow stop")
        stops[item["side"]] = item["max_deg"]
    return stops


def elbow_sequence(adults, stops):
    # Include every five-degree mark and each joint's exact final angle.
    # If the arms differ, leave the shorter sweep at its own limit.
    if adults:
        bends = [a for a in range(0, 145, 5) if a < max(stops.values())]
    else:
        bends = [0, 45, 90, 120]
    bends.append("stop")
    if adults:
        turns = [(bends, 0, 0), (bends[::-1], -75, 80), (bends, 80, -75)]
    else:
        turns = [([0], 0, 0), (bends, -75, 80), (["stop"], 0, 0), (bends[::-1], 80, -75), ([0], 0, 0)]
    keys = []
    for arc, left, right in turns:
        for angle in arc:
            pose = {}
            for side, turn in (("left", left), ("right", right)):
                limit = stops[side]
                pose[side+".abduct"] = 15
                pose[side+".elbow"] = limit if angle == "stop" else min(angle, limit)
                pose[side+".pronate"] = turn
            keys.append(dict(time_s=len(keys) / (ELBOW_FPS if adults else 2),
                             pose=dict(support="free", angles_deg=pose)))
    return dict(easing="linear", keys=keys)


def verify_elbows(invoke, root):
    """Run the same fitted sweeps as the Blender reader through the public sampler."""
    for name, person in ELBOW_ADULTS.items():
        inspection = invoke("inspect", person)
        stops = elbow_stops(inspection)
        clip = elbow_sequence(True, stops)
        filename = f"bends-{name}.json"
        with (root / filename).open("x") as stream:
            json.dump(clip, stream, allow_nan=False)
        data = invoke("animate", person, "--clip", filename, "--fps", str(ELBOW_FPS))
        assert data["person"]["id"] == inspection["person"]["id"]
        assert data["fit"]["elbow_limits"] == inspection["fit"]["elbow_limits"]
        assert data["motion"]["samples"] == len(clip["keys"])
        for side, stop in stops.items():
            joint = side + ".elbow"
            path = f"refused-{name}-{side}.glb"
            error = invoke("pose", person, "--set", f"{joint}={stop + 1:.1f}", "-o", path,
                           exit_code=3, code="joint_limit")
            assert joint in error["message"] and "contact" in (error["message"] + error["hint"])
            assert not (root / path).exists()


def verify_limits(invoke, root):
    verify_elbows(invoke, root)
    args = ["--example", "adult"]
    names = [c["name"] for c in invoke("limits")["controls"]]
    assert len(names) == len(set(names)) == 82
    assert {"converge", "left.invert", "right.invert"} < set(names)
    assert {f"{side}.thumb{part}" for side in ("left", "right")
            for part in ("", "_across", "_lift", ".mcp", ".ip")} < set(names)
    assert {"pelvis", "pelvis_list", "pelvis_turn"} < set(names)
    joint = "right.knee"
    bad = {"angles_deg": {joint: -1}}
    middle = {"keys": [{"time_s": i, "pose": p} for i,p in enumerate([{},bad,{}])]}
    planted = {"keys": [{"time_s": t, "pose": {"support": "turnout", "angles_deg":
               {"left.knee": angle, "right.knee": angle}}} for t,angle in [(0,0),(1,110)]]}
    for i,(verb, more, payload, words) in enumerate([
        ("pose", ["--set", "right.knee=-1"], None, [joint, "-1", "0..=130"]),
        ("portrait", ["--pose-file", "-"], bad, [joint, "-1", "0..=130"]),
        ("pose", ["--pose-file", "-"], bad, [joint, "-1", "0..=130"]),
        ("animate", ["--clip", "-"], middle, [joint, "-1", "0..=130", "Key 1 at 1 s"]),
        ("animate", ["--clip", "-", "--fps", "8"], planted, ["ankle", "-45..=30", "Frame ", " s."]),
    ]):
        path = f"refused-{i}.glb"
        response = invoke(verb, *args, *more, "-o", path, exit_code=3, code="joint_limit",
                          input_data=json.dumps(payload).encode() if payload else None)
        assert all(w in response["message"] for w in words), response
        assert response["hint"] and not (root / path).exists()
    invoke("joints", *args, "--name", "left.not_a_joint", exit_code=2, code="unknown_joint")
    invoke("joints", *args, "--preset", "squat", "--bind", exit_code=2, code="usage")
    assert invoke("joints", *args, "--name", "neck", "--bind")["landmarks"][0]["name"] == "neck01"
