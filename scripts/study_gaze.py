"""Reproduce the neutral-eye, blink, gaze and lid-crossing checks from the CLI.

See docs/portrait.md. Evidence is written to a fresh directory even on failure.
The frames and films require visual review and cannot earn acceptance here.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import file_digest
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
FPS = 8
MAN = "34y man 5ft 11in 185lb 12% body fat long legs"
WOMAN = "26y woman 165cm 60kg"
SUBJECTS = {"woman": (WOMAN, "warm"), "man": (MAN, "warm"),
            "woman7": (WOMAN+" face 7", "light"), "man14": ("28y man 180cm 78kg face 14", "deep")}
CLIPS = {"blink": "lid-motion.json", "limits": "gaze-limits.json"}
CASES = {
    "stand": [],
    "shut": ["--express", "lid_close=1"],
    "squint": ["--express", "lid_tighten=1", "--express", "lid_close=0.3"],
    **{key: ["--clip", HERE / file, "--fps", str(FPS)] for key, file in CLIPS.items()},
}


def digest(path):
    with path.open("rb") as data:
        return file_digest(data, "sha256").hexdigest()


def require(ok, message):
    if not ok:
        raise ValueError(message)


def command(folder, label, *args):
    """Keep exact commands, raw output and the original failure status."""
    cmd = list(map(str, args))
    path = folder / (label+".log")
    with path.open("xb") as out, (folder / (label+".err")).open("xb") as err:
        status = subprocess.run(cmd, cwd=HERE.parent, stdout=out, stderr=err).returncode
    with (folder / (label+".json")).open("x", encoding="utf8") as out:
        json.dump(dict(argv=cmd, exit_status=status, sha256=digest(path)), out, indent=2)
    require(status == 0, f"exit {status} in {label}, see {path}")
    return path


def subject(folder, name, program, blender):
    description, tone = SUBJECTS[name]
    folder.mkdir()
    models = {}
    records = []
    for case, options in CASES.items():
        path = folder / (case+".glb")
        receipt = command(folder, "export-"+case, program, "portrait", description,
                          "--hair", "none", "--tone", tone, "--json", *options, "-o", path)
        data = json.loads(receipt.read_bytes())["data"]
        artifact = data["artifact"]
        require(artifact["published"] and artifact["sha256"] == digest(path), f"wrong {case} GLB")
        models[case] = path
        records.append(dict(case=case, id=data["person"]["id"], sha256=artifact["sha256"]))
    require(len({r["id"] for r in records}) == 1, "different fits in one subject")
    py = [sys.executable, "-B"]
    bpy = [blender, "-b", "-noaudio", "--factory-startup", "--disable-autoexec", "-t", "2",
           "--python-exit-code", "4", "-P"]
    checks = [
        ("neutral", [*py, HERE/"check_lids.py", models["stand"]]),
        ("gaze", [*py, HERE/"check_gaze.py", models["blink"]]),
        ("range", [*py, HERE/"check_gaze.py", "--limits", models["limits"]]),
        ("solids", [*bpy, HERE/"check_portrait.py", "--",
                    models["stand"], models["shut"], models["squint"]]),
        ("lashes", [*bpy, HERE/"check_lashes.py", "--", models["stand"]]),
        ("roots", [*bpy, HERE/"check_lashes.py", "--", "--motion", models["blink"], models["limits"]]),
        ("folds", [*bpy, HERE/"check_portrait.py", "--", "--lid-motion", models["blink"], models["limits"]]),
    ]
    result = dict(subject=name, files=records, checks=[], exit_status=0)
    for label, args in checks:
        try:
            raw = command(folder, label, *args)
            rows = [json.loads(line) for line in raw.read_bytes().splitlines() if line.startswith(b"{")]
            count = {"solids": 3, "roots": 2, "folds": 2}.get(label, 1)
            require(len(rows) == count and all(r["passed"] for r in rows), "missing or failed report")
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
    times = [0] if motion else [0, 1.75, 2, 2.25, 2.5, 2.75]
    shots = ",".join(f"iris:5:0:{t}:1.18:7" for t in times)
    destination = folder / (case+"-study")
    file = folder / (case+".glb")
    movie = ["--film", FPS, "--shutter", 0] if motion else []
    command(folder, "shoot-"+case, "node", HERE/"studio.mjs", file, "--capture", destination,
            "--shots", shots, *movie, "--light", light, "--photo", 64, "--bounce", 32,
            "--width", 632, "--height", 458)
    source = destination / "capture.json"
    data = json.loads(source.read_bytes())
    require(data["hashes"]["/person"] == digest(file), "different input model")
    report = dict(subject=name, clip=case, capture=digest(source), frames=len(data["shots"]))
    if motion:
        film = data["film"]
        require((film["count"], film["fps"], film["shutter"]) == (32, FPS, 0), "wrong film")
        report["film_sha256"] = digest(destination/"film.mp4")
        times = [i/FPS for i in range(32)]
    for shot, time in zip(data["shots"], times, strict=True):
        result = shot["result"]
        require(result["time"] == time and result["view"] == "iris" and result["setup"] == light
                and result["optical"]["fov"] == 7 and result["photograph"]["count"] == 64
                and result["rust"]["enabled"] and not result["errors"], "wrong shot or GPU failure")
        require((destination/shot["file"]).parent == destination and
                digest(destination/shot["file"]) == shot["sha256"], "changed image")
    print(name, case, report["frames"], "frames for review", flush=True)
    return report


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
        report["program_sha256"] = digest(program)
        report["clips"] = {file: digest(HERE/file) for file in CLIPS.values()}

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
        require(report["program_sha256"] == digest(program) and all(
            sha == digest(HERE/file) for file, sha in report["clips"].items()), "input changed")
        require(all(x["exit_status"] == 0 for x in report["results"]), "failed geometry")
        report["exit_status"] = 0
    except Exception as err:
        report["error"] = str(err)
        print("failed", err, file=sys.stderr)
    finally:
        with (dest/"report.json").open("x", encoding="utf8") as log:
            json.dump(report, log, indent=2, allow_nan=False, sort_keys=True)
    return report["exit_status"]


if __name__ == "__main__":
    raise SystemExit(main())
