"""Measure eight fitted heads and photograph each with and without skin detail.

python3 scripts/study_midface.py target/release/people out/midface
Use a new directory. The two passes on a subject read exactly the same GLB.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import math
from pathlib import Path
from secrets import compare_digest
import subprocess
import sys

from check_midface import check, negative_controls


ROOT = Path(__file__).resolve().parents[1]
ANGLES = [(0, 0), (34, 0), (-42, -4), (82, -4), (14, 18)]
SHOTS = ",".join(f"head:{a}:{e}:0:1.14" for a, e in ANGLES)
SUBJECTS = [
    (sex+str(seed), f"{text} face {seed}", tone)
    for sex, text in [("man", "28y man 180cm 78kg"), ("woman", "26y woman 165cm 60kg")]
    for seed, tone in [(0, "warm"), (7, "light"), (14, "deep"), (37, "brown")]
]


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def views(folder, source, clay):
    """Only the material and hair may change between corresponding pictures."""
    try:
        report = json.loads((folder / "capture.json").read_bytes())
    except json.JSONDecodeError as error:
        raise ValueError(f"unreadable capture in {folder}") from error
    shots = report["shots"]
    if not compare_digest(report["hashes"]["/person"], source) or len(shots) != len(ANGLES):
        raise ValueError(f"wrong subject or shot count in {folder}")
    settings = []
    for entry, (az, el) in zip(shots, ANGLES, strict=True):
        file = folder / entry["file"]
        shot, result = entry["shot"], entry["result"]
        ran, taken = result["executed"], result["taken"]
        if (not compare_digest(digest(file), entry["sha256"]) or result["errors"] or ran["missing"]
                or not ran["enhanced"] or not ran["features"]["shadows"]["ran"]
                or ran["features"]["scattering"]["ran"] != (not clay)
                or bool(result["clay"]) != clay or result["setup"] != "window"
                or (shot["view"], shot["azimuth"], shot["elevation"]) != ("head", az, el)):
            raise ValueError(f"incomplete or unexpected capture at {file}")
        settings.append((report["viewport"], shot, result["optical"], result["lights"], taken["frames"]))
    return settings


def study(program, output, subject):
    label, description, tone = subject
    case = output / label
    case.mkdir()
    model = case / "head.glb"
    commands = []
    errors = []

    def run(*args):
        command = list(map(str, args))
        log = case / f"step-{len(commands)+1}"
        step = dict(command=command, exit=None)
        commands.append(step)
        with log.with_suffix(".out").open("xb") as out, log.with_suffix(".err").open("xb") as err:
            proc = subprocess.run(command, cwd=ROOT, stdout=out, stderr=err, timeout=3600, check=False)
        step["exit"] = proc.returncode
        proc.check_returncode()

    angles = ""
    try:
        run(program, "portrait", description, "--hair", "none", "--tone", tone, "--json", "-o", model)
        row = check(model)
        (case / "sections.json").write_text(json.dumps(row, allow_nan=False))
        errors.extend(row["errors"])
        source = digest(model)
        pairs = []
        for name in ("clay", "skin"):
            run("node", "scripts/studio.mjs", model, "--capture", case / name, "--shots", SHOTS,
                "--photo", "32", "--bounce", "0", "--turn=-18", "--light", "window",
                "--width", "608", "--height", "690", *(["--clay"] if name == "clay" else []))
            pairs.append(views(case / name, source, name == "clay"))
        if pairs[0] != pairs[1]:
            errors.append("camera or lighting changed between passes")
        if "profile" in row:
            p = row["profile"]
            angles = " ".join(f"{math.degrees(p[s]['jaw_angle_rad']):.1f}°" for s in ("left", "right"))
            angles += f" jaw to arch {p['width_ratio']:.3f}"
    except (OSError, ValueError, TypeError, KeyError, subprocess.SubprocessError) as error:
        errors.append(str(error))
    result = dict(subject=label, commands=commands, errors=errors, exit=int(bool(errors)))
    (case / "run.json").write_text(json.dumps(result, indent=2))
    print("FAIL" if errors else "ok", label, angles, *errors, flush=True)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    program = args.program.resolve(strict=True)
    output = args.output.resolve()
    output.mkdir(parents=True)
    negative_controls()
    binary = digest(program)
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        rows = list(pool.map(lambda person: study(program, output, person), SUBJECTS))
    changed = not compare_digest(binary, digest(program))
    status = int(changed or any(row["exit"] for row in rows))
    report = dict(command=sys.argv, program_sha256=binary, program_changed=changed, cases=rows,
                  shots_per_pass=len(ANGLES), units={"length": "m", "angle": "rad"}, exit=status)
    (output / "report.json").write_text(json.dumps(report, indent=2))
    return status


if __name__ == "__main__":
    sys.exit(main())
