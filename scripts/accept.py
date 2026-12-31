"""Run a fresh, logged cross-process CLI check. Only synthetic profiles are used."""
import argparse
from hashlib import sha256
from math import dist
from check_squat import frames
from check_rig import verify_rig
from check_tapes import verify_tapes
from check_limits import verify_limits
from check_mechanics import verify_mechanics
import json
import os
from pathlib import Path
import subprocess
from tempfile import mkdtemp
from time import perf_counter

ADULT = "34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs"
CHILD = "3.5 year old girl weighing 37.5 pounds and normal height"


def validate_glb(path):
    data = path.read_bytes()
    assert data[:4] == b"glTF" and int.from_bytes(data[4:8], "little") == 2
    assert len(data) == int.from_bytes(data[8:12], "little")
    n = int.from_bytes(data[12:16], "little")
    doc = json.loads(data[20:20+n])
    assert len(doc["skins"][0]["joints"]) == 107
    assert doc["asset"]["version"] == "2.0"
    return doc


def main():
    if not __debug__:
        raise RuntimeError("Acceptance checks require an interpreter with assertions enabled.")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--output", type=Path, default=Path(os.getenv("BIG_SCRATCH", "out")))
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    args.output.mkdir(parents=True, exist_ok=True)
    root = Path(mkdtemp(dir=args.output, prefix="fp-accept-")).resolve()
    print(root, flush=True)
    ledger = root / "events.jsonl"
    runs = []

    def invoke(*args, input_data=None, exit_code=0, code=None):
        cmd = [str(binary), *args, "--json"]
        t = perf_counter()
        p = subprocess.run(cmd, cwd=root, input=input_data, capture_output=True, timeout=60)
        record = dict(argv=cmd[1:], exit=p.returncode, time_s=perf_counter()-t,
                      stdout_bytes=len(p.stdout), stderr_bytes=len(p.stderr),
                      stdout=p.stdout.decode(), stderr=p.stderr.decode())
        runs.append(record)
        if input_data is not None and len(input_data) <= 4096:
            record["stdin"] = input_data.decode()
        with ledger.open("a", encoding="utf8") as stream:
            stream.write(json.dumps(record) + "\n")
        print(p.returncode, " ".join(args), f'{record["time_s"]:.3f}s', flush=True)
        assert p.returncode == exit_code, (cmd, p.stdout[:400], p.stderr[:600])
        assert not (p.stdout if exit_code else p.stderr), (cmd, "mixed streams", p.stderr[:500])
        payload = json.loads(p.stderr if exit_code else p.stdout)
        assert payload["schema"] == "frankenpeople.cli/1"
        assert payload["ok"] is (exit_code == 0)
        if exit_code:
            assert payload["exit"] == exit_code and payload["error"]["hint"]
            assert payload["error"]["code"] == code, payload["error"]
            return payload["error"]
        return payload["data"]

    def pipe(data):
        return json.dumps({"ok": True, "schema": "frankenpeople.cli/1", "data": data}).encode()

    verify_limits(invoke, root)
    verify_mechanics(invoke, root)

    for desc in [CHILD, ADULT]:
        saved = invoke("save", desc, "--db", "people.db")
        assert saved["created"] and saved["stored"]
        assert not invoke("save", desc, "--db", "people.db")["created"]
        p = invoke("load", "--id", saved["id"], "--db", "people.db")
        assert p["id"] == saved["id"]
        assert invoke("inspect", "-i", "-", input_data=pipe(p))["person"]["id"] == p["id"]
    assert len(invoke("list", "--db", "people.db")["ids"]) == 2
    invoke("load", "--db", "people.db", "--id", "fp1_" + "0"*64, exit_code=5, code="not_found")
    invoke("save", CHILD, "--db", "dry.db", "--dry-run")
    assert not (root / "dry.db").exists()
    for verb in ["doctor", "capabilities", "--robot-triage", "robot-docs", "presets", "limits",
                 "schema", "version", "breathe", "finger"]:
        invoke(verb)
    text = invoke("parse", ADULT)
    flags = invoke("parse", "--sex", "male", "--age", "34", "--height", "5'11",
                   "--weight", "185lb", "--body-fat", "12", "--legs", "long")
    assert text["id"] == flags["id"]
    assert text["source_units"] == {"age":"year","height":"ft_in","mass":"pounds"}
    assert flags["source_units"] == {"age":"years","height":"ft_in","mass":"lb"}
    invoke("parse","--sex","male","--age","34","--height","84kg","--weight","180cm",
           exit_code=2,code="invalid_description")
    posed = invoke("pose", ADULT, "--preset", "seated", "--set", "left.knee=95",
                   "--hair", "bob", "--tone", "brown", "-o", "seated.json")
    reused = invoke("create", "-i", "seated.json", "-o", "seated-copy.json")
    assert (root/"seated.json").read_bytes() == (root/"seated-copy.json").read_bytes()
    assert reused["appearance"] == posed["appearance"] and reused["appearance"]["hair"] == "bob"
    assert reused["pose"]["angles_deg"]["left.knee"] == 95
    assert invoke("joints", "-i", "seated.json", "--name", "left.knee")["pose"] == posed["pose"]
    assert invoke("pose", "-i", "-", "--tone", "light", input_data=pipe(posed))["pose"] == posed["pose"]
    tampered = dict(text, id="incorrect")
    invoke("inspect", "-i", "-", input_data=pipe(tampered), exit_code=2, code="identity_mismatch")
    clip = invoke("animate", "-i", "seated.json", "--motion", "wave", "--fps", "21",
                  "-o", "wave.json")
    replay = invoke("animate", "-i", "wave.json", "-o", "replay.json")
    assert clip["motion"] == replay["motion"] and clip["appearance"] == posed["appearance"]
    assert (root/"wave.json").read_bytes() == (root/"replay.json").read_bytes()
    assert invoke("animate", CHILD, "--clip", "wave.json")["motion"]["samples"] == clip["motion"]["samples"]
    invoke("create", CHILD, "-o", "never.glb", "--select", "/person", exit_code=2, code="usage")
    assert not (root/"never.glb").exists()
    assert text["id"] == invoke("parse","34y man 5ft 11 185lb 12% fat long legs")["id"]
    girl = invoke("parse", "3.5y girl 37.5lb typical height")
    assert abs(girl["height_m"] - 0.990448) < 1e-12
    assert girl["height_m"] != invoke("parse","3.5y girl 37.5lb 101cm")["height_m"]
    invoke("parse","13y girl 40kg normal height",exit_code=2,code="height_required")
    assert invoke("joints", ADULT, "--name","left.ankle")["landmarks"][0]["name"]=="foot.L"
    pressures=[]
    for depth in ["0","0.5","1","2","3","4"]:
        contact=invoke("finger","--depth-mm",depth,"--speed-m-s","0.02")
        assert abs(contact["effective_pressure_pa"] * contact["area_m2"] - contact["normal_force_n"]) < 1e-9
        assert abs(contact["elastic_force_n"] * contact["rate_factor"] - contact["normal_force_n"]) < 1e-9
        pressures.append(contact["pressure_pa"])
    assert all(b>a for a,b in zip(pressures,pressures[1:]))
    assert invoke("finger","--speed-m-s","-2")["normal_force_n"]==0
    air=invoke("breathe")
    assert air["elapsed_ms"]==900 and air["inhaled_l"]>0 and abs(air["closure_error_l"])<1e-9
    failure=invoke("breathe","--phrase","-",input_data=b'[{"duration_ms":5000,"pressure_pa":400,"out_l_s":1}]',exit_code=3,code="outside_model")
    assert "ms failed" in failure["message"]
    atlas=invoke("anatomy","--reference","--id","FEMUR_L","-o","femur.obj")
    femur=(root/"femur.obj").read_text()
    written=[line.split(" ",1)[0] for line in femur.splitlines()]
    assert atlas["selection"]==dict(vertices=written.count("v"),triangles=written.count("f"),count=1)
    assert written.count("v")>1000
    if "Original FrankenPeople solids authored with Sculta" not in femur:
        raise AssertionError("Missing Sculta attribution on exported femur")
    anatomy=invoke("anatomy",ADULT,"--search","femur","--layer","bone","--overlay","--detail",
                   "--check-vertices","2000","--motion","squat","-o","femurs.glb")
    assert anatomy["selection"]["count"]==2 and not anatomy["registration"]["calibrated"]
    assert all(x["containment"]["outside"] == 0 for x in anatomy["records"])
    assert len(validate_glb(root/"femurs.glb")["meshes"])==3
    invoke("anatomy","--search","missing_example_2579",exit_code=5,code="not_found")
    assert invoke("probe",ADULT,"--point","0,-0.3,1.2")["contacts"][0]["signed_distance_m"]>0
    invoke("probe",ADULT,"--point","0,0",exit_code=2,code="usage")
    invoke("parse", "25y man 184", exit_code=2, code="invalid_description")
    invoke("create", "-i", "-", input_data=b"{", exit_code=2, code="invalid_json")
    invoke("inspect", "-i", "-", input_data=b" "*1_048_577, exit_code=2, code="too_large")
    invoke("finger", "--depth-mm", "7", exit_code=3, code="outside_model")
    # A moving head study plays its clip, and its loose hair has joints of its own that move.
    head = ("portrait", ADULT, "--hair", "ponytail")
    plain = invoke(*head, "-o", "still.glb")
    assert "look_at_m" not in plain and "converge" not in plain["pose"]["angles_deg"]
    target = ("--look-at", "-0.04,-0.85,1.65")
    aimed = invoke(*head, *target, "--set", "gaze=8", "-o", "focused.glb")
    assert aimed["look_at_m"] == [-.04, -.85, 1.65]
    angles = aimed["pose"]["angles_deg"]
    assert angles["eyes"] < 0 < angles["converge"] and angles["gaze"] == 8
    assert "animations" not in validate_glb(root/"focused.glb")
    invoke(*head, "--look-at", "0,-1", exit_code=2, code="usage")
    invoke(*head, *target, "--set", "eyes=0", exit_code=2, code="invalid_pose")
    invoke(*head, *target, "--motion", "walk", exit_code=2, code="usage")
    invoke(*head, "--look-at", "0,1,1.60", "-o", "behind.glb", exit_code=2, code="invalid_target")
    assert not (root/"behind.glb").exists()
    assert "animations" not in validate_glb(root/"still.glb")
    invoke(*head, "--motion", "walk", "--fps", "12", "-o", "moving.glb")
    doc = validate_glb(root/"moving.glb")
    hair = {i for i, node in enumerate(doc["nodes"]) if node["name"].startswith("hair")}
    moved = {c["target"]["node"] for c in doc["animations"][0]["channels"]}
    assert hair and hair <= moved and moved - hair
    invoke(*head, "--motion", "walk", "--set", "gaze=20", "-o", "both.glb", exit_code=2, code="usage")
    invoke(*head, "--left", "0.2,-0.4,1.2", "-o", "both.glb", exit_code=2, code="usage")
    assert not (root/"both.glb").exists()
    invoke("pose", ADULT, "--set", "left.knee=-1", "-o", "bad.glb", exit_code=3, code="joint_limit")
    assert not (root / "bad.glb").exists()
    knee = invoke("strength", "24y man 178cm 75kg", "--action", "knee_extension", "--angle", "60", "--speed", "0,120")
    still, moving = (t["torque_nm"] for t in knee["torques"])
    assert 100 < moving < still < 300 and not knee["not_tested"]
    elderly = invoke("strength", "80y woman 160cm 60kg")
    assert {t["action"] for t in elderly["torques"]} == {"shoulder_any_direction"} and len(elderly["not_tested"]) == 16
    invoke("strength", "80y woman 160cm 60kg", "--action", "knee_extension", exit_code=3, code="outside_model")
    for profile in ["adult", "child", "woman", "boy"]:
        x = ["--example", profile]
        fit = invoke("inspect", *x)
        assert abs(fit["fit"]["mass_error_kg"]) < 1e-6
        assert abs(fit["fit"]["height_error_m"]) < 1e-10
        path = profile+".glb"
        dry = invoke("create", *x, "-o", path, "--dry-run")
        assert not (root/path).exists() and not dry["artifact"]["published"]
        model = invoke("create", *x, "-o", path)
        assert dry["artifact"]["sha256"] == model["artifact"]["sha256"]
        exported=validate_glb(root/path)
        bind = verify_rig(invoke, root, profile, exported)
        verify_tapes(invoke, root, profile, exported, bind)
        assert "animations" not in exported and "images" not in exported and "textures" not in exported
        assert len(exported["meshes"])==1 and len(exported["materials"])==1
        invoke("create", *x, "-o", path, exit_code=5, code="already_exists")
        assert sha256((root/path).read_bytes()).hexdigest() == model["artifact"]["sha256"]
        invoke("create", *x, "-o", profile+".json")
        invoke("pose", "-i", profile+".json", "--preset", "seated", "--set", "left.knee=95", "-o", profile+".obj")
        name = profile+"-squat.glb"
        motion = invoke("animate", *x, "--motion", "squat", "-o", name)
        assert motion["motion"]["samples"] == 61
        assert motion["motion"]["peak_left_foot_drift_m"] < 0.002
        assert validate_glb(root/name)["animations"][0]["channels"]
        joint = invoke("joints", *x, "--name", "lowerleg01.L", "--preset", "squat")
        assert joint["landmarks"][0]["name"] == "lowerleg01.L"
        plie=profile+'-plie.glb'
        report=invoke('animate',*x,'--motion','plie','--fps','24','-o',plie)['motion']
        assert report['peak_left_foot_drift_m']>.04 and report['peak_right_foot_drift_m']>.04
        assert max(report['peak_'+side+'_foot_travel_from_start_m'] for side in ['left','right'])<.001
        seq=list(frames((root/plie).read_bytes()))
        assert len(seq)==61 and seq[30][1]['pelvis'][1]<seq[0][1]['pelvis'][1]-.03
        for part in ('foot','toe1-1','toe2-1','toe3-1','toe4-1','toe5-1'):
            for side in ('L','R'):
                key=part+'.'+side
                assert max(dist(joints[key],seq[0][1][key]) for _,joints in seq)<.001
        pulse = invoke("pulse", *x)
        assert pulse["fracture"] == pulse["bruise"] == "unknown"
        assert abs(pulse["energy"]["balance_error_j"]) < 1e-6
    print(json.dumps(dict(completed=len(runs), binary_sha256=sha256(binary.read_bytes()).hexdigest(),
                          log=str(ledger), profiles=4)))


if __name__ == "__main__":
    main()
