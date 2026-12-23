"""Exercise each ingress and the coupled solve. All requests are synthetic."""
import json


def verify_limits(invoke, root):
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
