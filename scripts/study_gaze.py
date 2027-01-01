"""Reproduce the neutral-eye, blink, gaze and lid-crossing checks from the CLI.

See docs/portrait.md. Evidence is written to a fresh directory even on failure.
The frames and films require visual review and cannot earn acceptance here.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
from pathlib import Path
import sys

from body_views import renderer_sha256
from study_command import command, digest
from study_files import matches, read, store

HERE = Path(__file__).resolve().parent
FPS = 8
MAN = "34y man 5ft 11in 185lb 12% body fat long legs"
WOMAN = "26y woman 165cm 60kg"
SUBJECTS = {"woman": (WOMAN, "warm"), "man": (MAN, "warm"),
            "woman7": (WOMAN+" face 7", "light"), "man14": ("28y man 180cm 78kg face 14", "deep")}
CLIPS = {"blink": "lid-motion.json", "limits": "gaze-limits.json", "follow": "lid-follow.json"}
SAMPLES = {"blink": 33, "limits": 25, "follow": 58}
STILL_TIMES = {"limits": [0, 1.75, 2, 2.25, 2.5, 2.75],
               "follow": [0, 1, 1.25, 1.875, 5.5, 6.625]}
CASES = {
    "stand": [],
    "shut": ["--express", "lid_close=1"],
    "squint": ["--express", "lid_tighten=1", "--express", "lid_close=0.3"],
    **{key: ["--clip", HERE / file, "--fps", str(FPS)] for key, file in CLIPS.items()},
}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def wet_clip():
    """Sample the lid path under different loads, including the tight 30% squint."""
    keys = []
    for action in ({}, {"lid_tighten": 1}, {"lid_tighten": 0.7}, {"cheek_raise": 1},
                   {"lid_raise": 1}, {"lid_tighten": 1, "brow_lower": 1, "nose_wrinkle": 1}):
        for step in range(21):
            expression = {f"{side}.{channel}": value for side in ("left", "right")
                          for channel, value in dict(action, lid_close=step/20).items()}
            keys.append(dict(time_s=len(keys)/FPS, pose=dict(support="free", expression=expression)))
    return dict(easing="linear", keys=keys)


def verify_follow(label, row, path):
    """Bind both eyes to the scheduled clip. Missing stations must fail."""
    times = [i/FPS for i in range(58)]
    require(row["file"] == path.name and matches(path, row["sha256"])
            and matches(HERE / CLIPS["follow"], row["clip_sha256"])
            and row["samples"] == len(times) and row["passed"] and not row["failures"],
            f"wrong {label} input or clock")
    if label == "margins":
        fields = ("film_L", "film_R", "tear_L", "tear_R")
        key = "mesh"
    else:
        fields, key = ("L", "R"), "side"
    expected = [(t, s) for t in times for s in fields]
    actual = [(r["time_s"], r[key]) for r in row["poses"]]
    require(sorted(actual) == sorted(expected), f"incomplete {label} measurements")


def verify_lids(label, rows, models):
    """Check that all three clips were sampled in order, including their last key."""
    for (case, count), row in zip(SAMPLES.items(), rows, strict=True):
        require(row["file"] == models[case].name and matches(models[case], row["sha256"]),
                f"wrong {label} input for {case}")
        times = [i/(2*FPS) for i in range(2*count-1)]
        require(row["passed"] and row["keys"] == count, f"failed {label} for {case}")
        if label == "corners":
            corners = row["corners"]
            require(set(corners) == {"L", "R"}
                    and all(not r["failures"] and r["times_s"] == times
                            and math.isfinite(r["min_radial_gap_mm"]) and r["min_radial_gap_mm"] > 0.
                            for r in corners.values()), f"incomplete corner check for {case}")
        elif label == "roots":
            require(not row["failures"] and row["strands"] == 364
                    and row["samples"] == len(times) and row["times_s"] == times,
                    f"incomplete lash check for {case}")
        else:
            require(label == "folds" and len(row["samples"]) == len(times)
                    and all(sample["time_s"] == t and sample["sample"] == i//2
                            and sample["fraction"] == (i % 2)/2 and sample["triangles"] > 0
                            and sample["pairs"] == 0 and not sample["first_pairs"]
                            for i, (sample, t) in enumerate(zip(row["samples"], times, strict=True))),
                    f"incomplete lid check for {case}")


def verify_wet(rows, models):
    """Every saved line must have been checked at the keys and halfway between."""
    expected = dict(SAMPLES, sweep=126)
    for (case, count), row in zip(expected.items(), rows, strict=True):
        require(row["file"] == models[case].name and matches(models[case], row["sha256"]),
                f"wrong wet check input for {case}")
        lines = row["lines"]
        require(row["keys"] == count and set(lines) == {"tear_R", "tear_L", "film_R", "film_L"},
                f"incomplete wet check for {case}")
        for name, line in lines.items():
            require(line["samples"] == 2*count-1 and not line["failures"] and line["volume_m3"][0] > 0,
                    f"incomplete or failed wet check for {case} {name}")


def subject(folder, name, program, blender):
    description, tone = SUBJECTS[name]
    folder.mkdir()
    models = {}
    records = []
    sweep = ["--clip", folder.parent/"sweep.json", "--fps", str(FPS)]
    for case, options in dict(CASES, sweep=sweep).items():
        path = folder / (case+".glb")
        receipt = command(folder, "export-"+case, program, "portrait", description,
                          "--hair", "none", "--tone", tone, "--json", *options, "-o", path)
        data = read(receipt)["data"]
        artifact = data["artifact"]
        require(artifact["published"] and matches(path, artifact["sha256"]), f"wrong {case} GLB")
        models[case] = path
        records.append(dict(case=case, id=data["person"]["id"], sha256=artifact["sha256"]))
    require(len({r["id"] for r in records}) == 1, "different fits in one subject")
    py = [sys.executable, "-B"]
    bpy = [blender, "-b", "-noaudio", "--factory-startup", "--disable-autoexec", "-t", "2",
           "--python-exit-code", "4", "-P"]
    clips = [models[name] for name in CLIPS]
    checks = [
        ("neutral", [*py, HERE/"check_lids.py", "--adult", models["stand"]]),
        ("gaze", [*py, HERE/"check_gaze.py", models["blink"]]),
        ("range", [*py, HERE/"check_gaze.py", "--limits", models["limits"]]),
        ("follow", [*py, HERE/"check_gaze.py", "--follow", models["follow"]]),
        ("margins", [*py, HERE/"check_margin.py", "--follow", models["follow"]]),
        ("solids", [*bpy, HERE/"check_portrait.py", "--",
                    models["stand"], models["shut"], models["squint"]]),
        ("lashes", [*bpy, HERE/"check_lashes.py", "--", models["stand"]]),
        ("roots", [*bpy, HERE/"check_lashes.py", "--", "--motion", *clips]),
        ("folds", [*bpy, HERE/"check_portrait.py", "--", "--lid-motion", *clips]),
        ("corners", [*bpy, HERE/"check_portrait.py", "--", "--corner-motion",
                     *clips]),
        ("wet", [*bpy, HERE/"check_portrait.py", "--", "--wet-motion",
                 *clips, models["sweep"]]),
    ]
    result = dict(subject=name, files=records, checks=[], exit_status=0)
    for label, args in checks:
        try:
            raw = command(folder, label, *args)
            rows = [json.loads(line) for line in raw.read_bytes().splitlines() if line.startswith(b"{")]
            count = {"solids": 3, "roots": 3, "folds": 3, "corners": 3, "wet": 4}.get(label, 1)
            require(len(rows) == count and all(r["passed"] for r in rows), "missing or failed report")
            if label in ("follow", "margins"):
                verify_follow(label, rows[0], models["follow"])
            if label == "wet":
                verify_wet(rows, models)
            if label in ("roots", "folds", "corners"):
                verify_lids(label, rows, models)
            result["checks"].append(dict(name=label, reports=len(rows), sha256=digest(raw), exit_status=0))
            print(name, label, "ok", flush=True)
        except Exception as err:
            result["checks"].append(dict(name=label, error=str(err), exit_status=1))
            result["exit_status"] = 1
            print(name, label, str(err), flush=True)
    return result


def photograph(folder, name, case):
    motion = case == "blink"
    light = "portrait" if motion else "window"
    times = [0] if motion else STILL_TIMES[case]
    shots = ",".join(f"iris:5:0:{t}:1.18:7" for t in times)
    destination = folder / (case+"-study")
    file = folder / (case+".glb")
    movie = ["--film", FPS, "--shutter", 0] if motion else []
    command(folder, "shoot-"+case, "node", HERE/"studio.mjs", file, "--capture", destination,
            "--shots", shots, *movie, "--light", light, "--photo", 64, "--bounce", 32,
            "--width", 632, "--height", 458)
    return inspect_capture(folder, name, case)


def check_camera(optical):
    """Read the executed axis and field height independently of the shot request."""
    axis = [p-f for p, f in zip(optical["position"], optical["focus"], strict=True)]
    distance = math.hypot(*axis)
    angle = math.radians(5)
    require(distance > 0 and optical["fov"] == 7 and optical["roll"] == 0 and
            math.dist([v/distance for v in axis], [math.sin(angle), 0., math.cos(angle)]) < 1e-7,
            "wrong iris angle")
    height = 2*distance*math.tan(math.radians(3.5))
    require(optical["mm"] > 0 and abs(height - 43*optical["mm"]*1.18) < 1e-6,
            "wrong iris magnification")
    # studio.mjs focuses each still on the first moving surface along the
    # central ray. That optical depth is separate from the camera transform.
    require(math.isfinite(optical["sharp"]) and optical["sharp"] > 0, "invalid focus distance")
    return {k: v for k, v in optical.items() if k != "sharp"}


def inspect_capture(folder, name, case):
    """Bind images to one export, a fixed optical setup and the renderer actually loaded."""
    if not __debug__:
        raise RuntimeError("enable assertions for renderer verification")
    motion = case == "blink"
    light = "portrait" if motion else "window"
    times = [i/FPS for i in range(32)] if motion else STILL_TIMES[case]
    destination = folder / (case+"-study")
    file = folder / (case+".glb")
    source = destination / "capture.json"
    data = read(source)
    require(matches(file, data["hashes"]["/person"]), "different input model")
    require(data["viewport"] == {"width": 632, "height": 458}, "wrong iris viewport")
    require(not data["warnings"] and len(data["shots"]) == len(times), "incomplete capture")
    first = data["shots"][0]["result"]
    report = dict(subject=name, clip=case, capture=digest(source), frames=len(data["shots"]),
                  renderer_sha256=renderer_sha256(data["hashes"]), lights=first["lights"],
                  optical=check_camera(first["optical"]), focus_distances_m=[])
    if motion:
        film = data["film"]
        require((film["count"], film["fps"], film["shutter"], film["video"]) ==
                (32, FPS, 0, "film.mp4"), "wrong film")
        report["film_sha256"] = digest(destination/"film.mp4")
    for i, (shot, time) in enumerate(zip(data["shots"], times, strict=True)):
        result = shot["result"]
        rust = result["rust"]
        require(result["time"] == time and result["view"] == "iris" and result["setup"] == light
                and check_camera(result["optical"]) == report["optical"] and result["lights"] == report["lights"]
                and result["preset"] == "studio" and not result["clay"]
                and result["photograph"]["count"] == 64 and result["photograph"]["bounce"] == 32
                and rust["enabled"] and rust["initialized"] and rust["wasmCalls"] > 0
                and rust["implementationOwner"] == "rust-wasm-f3d-runtime"
                and not result["executed"]["missing"] and not result["errors"], "wrong shot or GPU failure")
        report["focus_distances_m"].append(result["optical"]["sharp"])
        expected = f"{i:05}.png" if motion else f"{i:03}-iris.png"
        require(shot["file"] == expected and matches(destination/expected, shot["sha256"]), "changed image")
    print(name, case, report["frames"], "frames for review", flush=True)
    return report


def compare_captures(shots):
    """One renderer for the batch, one lamp setup per clip and one camera per head."""
    require(len(shots) == len(SUBJECTS)*len(CLIPS) and
            {(s["subject"], s["clip"]) for s in shots} == {(n, c) for n in SUBJECTS for c in CLIPS},
            "incomplete eye study")
    lamps, cameras = {}, {}
    for shot in shots:
        require(shot["renderer_sha256"] == shots[0]["renderer_sha256"], "renderer files changed")
        require(shot["lights"] == lamps.setdefault(shot["clip"], shot["lights"]), "changed lights")
        require(shot["optical"] == cameras.setdefault(shot["subject"], shot["optical"]), "changed camera")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path, help="new directory")
    parser.add_argument("--people", type=Path, required=True)
    parser.add_argument("--blender", type=Path, required=True)
    parser.add_argument("--jobs", type=int, default=1)
    parser.add_argument("--capture", action="store_true", help="also shoot FrankenThreeD films and stills")
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("use a positive number of jobs")
    dest = args.out.resolve()
    dest.mkdir(parents=True)
    program, blender = args.people.resolve(), args.blender.resolve()
    report = dict(argv=sys.argv, results=[], shots=[], exit_status=1, photographic_acceptance=False)
    try:
        report.update(program_sha256=digest(program), blender_sha256=digest(blender))
        report["scripts"] = {file: digest(HERE/file) for file in (
            "study_gaze.py", "study_files.py", "study_command.py", "body_views.py", "check_lids.py", "check_gaze.py",
            "check_portrait.py", "check_margin.py", "check_lashes.py", "check_face.py", "check_motion_surface.py")}
        sweep = dest/"sweep.json"
        store(sweep, wet_clip())
        clips = {file: HERE/file for file in CLIPS.values()}
        clips[sweep.name] = sweep
        report["clips"] = {file: digest(path) for file, path in clips.items()}

        def run(name):
            try:
                return subject(dest/name, name, program, blender)
            except Exception as err:
                print(name, str(err), flush=True)
                return dict(subject=name, error=str(err), exit_status=1)

        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            report["results"].extend(pool.map(run, SUBJECTS))
        if args.capture:
            for name in SUBJECTS:
                for case in CLIPS:
                    report["shots"].append(photograph(dest/name, name, case))
            compare_captures(report["shots"])
        require(matches(program, report["program_sha256"]) and matches(blender, report["blender_sha256"])
                and all(matches(clips[file], sha) for file, sha in report["clips"].items())
                and all(matches(HERE/file, sha) for file, sha in report["scripts"].items()), "input changed")
        require(all(x["exit_status"] == 0 for x in report["results"]), "failed geometry")
        report["exit_status"] = 0
    except Exception as err:
        report["error"] = str(err)
        print("failed", err, file=sys.stderr)
    finally:
        store(dest/"report.json", report)
    return report["exit_status"]


if __name__ == "__main__":
    raise SystemExit(main())
