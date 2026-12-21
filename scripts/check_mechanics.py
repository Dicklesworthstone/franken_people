"""Check reach, mass, balance, loads and walking across processes.

Each result is recomputed here from other commands' output, not from its own summary.
"""
from math import dist
import json

G = 9.80665
ADULT = ["--example", "adult"]
WOMAN = ["--example", "woman"]


def triple(p):
    return ",".join(f"{x:.6f}" for x in p)


def joint(invoke, subject, pose, name):
    data = invoke("joints", *subject, "--pose-file", str(pose), "--name", name)
    return data["landmarks"][0]["head_m"]


def verify_reach(invoke, root):
    """Two builds take the same fixed handle. The rig then reports the wrist itself."""
    handle = [0.12, -0.42, 1.12]
    for subject in (ADULT, WOMAN):
        name = f"handle-{subject[1]}.json"
        data = invoke("reach", *subject, f"--left={triple(handle)}", "--site", "wrist",
                      "--trace", "-o", name)
        goal = data["reach"]["goals"][0]
        assert data["reach"]["reached"] and goal["residual_mm"] < data["tolerance_mm"]
        assert data["reach"]["trace"], "a trace was requested"
        pose = root / f"pose-{subject[1]}.json"
        pose.write_text(json.dumps(data["pose"]), encoding="utf8")
        assert dist(joint(invoke, subject, pose, "wrist.L"), handle) < 6e-4
        assert dist(goal["achieved_m"], handle) * 1000 - goal["residual_mm"] < 1e-6
        # The saved subject replays on the full skin with the same pose.
        again = invoke("create", "-i", name, "-o", name.replace(".json", ".obj"))
        assert again["pose"] == data["pose"]
        assert (root / name.replace(".json", ".obj")).stat().st_size > 1_000_000
    far = ["reach", *ADULT, "--left=0.3,-2.5,1.4"]
    error = invoke(*far, exit_code=3, code="unreachable")
    assert "closest point" in error["message"]
    near = invoke(*far, "--nearest")["reach"]
    assert not near["reached"] and near["goals"][0]["residual_mm"] > 1000
    assert "omitted" in near["trace"]
    invoke("reach", *ADULT, exit_code=2, code="usage")
    invoke("reach", *ADULT, "--left=1,2", exit_code=2, code="usage")
    invoke("reach", *ADULT, "--site", "wrist", exit_code=2, code="usage")


def verify_mass(invoke):
    long_legs, short_legs = (
        invoke("mass", f"30y man 180cm 80kg {legs} legs")["mass"] for legs in ("long", "short"))
    for m in (long_legs, short_legs):
        parts = m["segments"]
        assert len(parts) == 15 and abs(sum(s["mass_kg"] for s in parts) - 80) < 1e-9
        for k in range(3):
            centre = sum(s["mass_kg"] * s["com_m"][k] for s in parts) / 80
            assert abs(centre - m["com_m"][k]) < 1e-9
        assert all(min(s["principal_moments_kg_m2"]) > 0 for s in parts)
    thigh = [next(s for s in m["segments"] if s["name"] == "thigh") for m in (long_legs, short_legs)]
    assert thigh[0]["com_from_joint_m"][2] < thigh[1]["com_from_joint_m"][2] - 0.005
    light = invoke("mass", *ADULT, "--segment", "left.shank=2", "--segment", "left.foot=0.7")
    assert light["mass"]["com_m"][0] < 0 and abs(light["mass"]["closure_kg"]) < 1e-9
    for bad in (["torso=500"], ["torso=-1"], ["torso=nan"], ["torso"], ["tail=1"],
                ["head=4", "--segment", "head=5"]):
        expected = {"torso=500": "invalid_mass", "torso=-1": "invalid_mass",
                    "tail=1": "unknown_segment"}.get(bad[0], "usage")
        invoke("mass", *ADULT, "--segment", *bad, exit_code=2, code=expected)


def verify_balance(invoke):
    stand = invoke("balance", *ADULT, "--preset", "stand")["balance"]
    assert stand["balanced"] and 0.02 < stand["margin_m"] < 0.2
    seated = invoke("balance", *ADULT, "--preset", "seated")["balance"]
    assert not seated["balanced"] and seated["margin_m"] < 0
    # Planted ankles with bent knees push the shins through the floor. That is not balance.
    kneel = invoke("balance", *ADULT, "--set", "knee=90")["balance"]
    assert kneel["ground_penetration_m"] > 0.05 and not kneel["balanced"]
    posed = invoke("pose", *ADULT, "--set", "knee=90")
    assert posed["ground_penetration_m"] == kneel["ground_penetration_m"]
    assert invoke("pose", *ADULT, "--preset", "seated")["ground_penetration_m"] < 1e-6


def verify_loads(invoke, root):
    mass = invoke("inspect", *ADULT)["person"]["request"]["mass_kg"]
    pose = invoke("pose", *ADULT, "--preset", "stand")["pose"]
    still = root / "still.json"
    still.write_text(json.dumps({"keys": [{"time_s": t, "pose": pose} for t in (0, 1)]}),
                     encoding="utf8")
    plain = invoke("loads", *ADULT, "--clip", str(still), "--history", "--fps", "10")["loads"]
    for s in plain["history"]:
        assert abs(s["force_n"][2] / (mass * G) - 1) < 1e-6
        assert dist(s["center_of_pressure_m"], s["com_m"][:2]) < 1e-6
    laden = invoke("loads", *ADULT, "--clip", str(still), "--carry", "both=10", "--fps", "10",
                   "--history")["loads"]
    assert abs(laden["history"][0]["force_n"][2] - (mass + 20) * G) < 1e-3
    peaks = []
    for seconds in ("6", "2.5", "1.2"):
        r = invoke("loads", *ADULT, "--motion", "squat", "--seconds", seconds)["loads"]
        assert "history" not in r
        peaks.append(r["peak_vertical_body_weights"])
    assert 1 < peaks[0] < peaks[1] < peaks[2] < 4, peaks
    assert plain["sole_penetration_m"] < 0.002
    invoke("loads", *ADULT, "--seconds", "120", "--fps", "60", exit_code=2, code="too_many_frames")
    invoke("loads", *ADULT, "--carry", "foot=3", exit_code=2, code="usage")
    invoke("loads", *ADULT, "--carry", "left=1", "--carry", "both=1", exit_code=2,
           code="invalid_load")


def verify_walk(invoke, root):
    first = invoke("animate", *WOMAN, "--motion", "walk", "--speed", "1.2", "--seconds", "2",
                   "-o", "walk.json")
    slip = first["motion"]["peak_contact_slip_m_s"]
    assert first["gait"]["speed_m_s"] == 1.2 and slip < 0.1 * 1.2
    # The pelvis surges a little within each stride, so whole strides cover exactly their length.
    stride = first["gait"]["stride_s"]
    invoke("animate", *WOMAN, "--motion", "walk", "--speed", "1.2", "--seconds", repr(2 * stride),
           "-o", "strides.json")
    saved = json.loads((root / "strides.json").read_text(encoding="utf8"))
    ends = [k["pose"]["translation_m"][1] for k in (saved["clip"]["keys"][0], saved["clip"]["keys"][-1])]
    assert abs(ends[0] - ends[1] - 2 * stride * 1.2) < 1e-9
    again = invoke("animate", "-i", "walk.json")
    assert again["motion"] == first["motion"]
    invoke("animate", *WOMAN, "--motion", "squat", "--speed", "1.2", exit_code=2, code="usage")
    invoke("animate", *WOMAN, "--motion", "walk", "--speed", "9", exit_code=2, code="out_of_range")
    # Both hands keep hold of a rail through a squat, and the saved clip repeats it.
    rail = ["--left=0.2,-0.34,0.98", "--right=-0.2,-0.34,0.98"]
    held = invoke("animate", *WOMAN, "--motion", "squat", *rail, "-o", "rail.json")["motion"]
    assert held["peak_hold_error_mm"] < 0.5
    assert held["least_balance_margin_mm"] > 10
    assert invoke("animate", "-i", "rail.json")["motion"] == held
    fields = invoke("schema", "clip")["properties"]
    assert {"keys", "easing", "holds", "balance"} == set(fields)
    assert "walk" in invoke("presets")["motions"]


def verify_mechanics(invoke, root):
    verify_reach(invoke, root)
    verify_mass(invoke)
    verify_balance(invoke)
    verify_loads(invoke, root)
    verify_walk(invoke, root)
