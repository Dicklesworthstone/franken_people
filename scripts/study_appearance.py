"""Photograph six synthetic adults and compare seven regions under two lights.

See docs/appearance.md. Capture diagnostics alone do not run or pass the
reference comparison. Use a new output directory, including for a replay.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import subprocess
import sys

from PIL import Image, ImageDraw

import appearance_capture as cap


def command(output, *args):
    """Keep even failed subprocess output. All generated paths have a fresh parent."""
    cmd = list(map(str, args))
    with output.open("xb") as out, output.with_suffix(output.suffix + ".err").open("xb") as err:
        proc = subprocess.run(cmd, cwd=cap.ROOT, stdout=out, stderr=err)
    cap.receipt(output.with_suffix(output.suffix + ".command.json"),
                dict(argv=cmd, exit_status=proc.returncode, stdout_sha256=cap.digest(output)))
    if proc.returncode:
        raise ValueError(f"exit {proc.returncode}, see {output} and {output.name}.err")


def for_part(task):
    program, root, subject, part, assets = task
    case = root / subject
    checks = []
    error = None
    try:
        if program:
            cap.capture(program, command, case, subject, part, assets)
        optics_m = cap.optics(case / (part+".glb"), part)
    except Exception as exc:
        error = f"export {exc}"
    for light in cap.LIGHTS:
        row = dict(subject=subject, part=part, light=light, exit_status=1)
        try:
            if error:
                raise ValueError(error)
            if program:
                result = cap.expose(command, case, subject, part, light, assets, optics_m)
            else:
                result = cap.inspect(case, subject, part, light, assets, optics_m)
            row.update(result, exit_status=0)
        except Exception as exc:
            row["error"] = str(exc)
        print(subject, part, light, row.get("error", "ok"), flush=True)
        checks.append(row)
    return checks


def inventory(rows):
    """Reject partial, duplicated or heterogeneous runs, including missing light pairs."""
    expected = {(s, r, light) for s in cap.SUBJECTS for r in cap.SHOTS for light in cap.LIGHTS}
    frames = {}
    for check in rows:
        cap.require(check["exit_status"] == 0, check.get("error", "capture failed"))
        for region, item in check["frames"].items():
            key = (check["subject"], region, check["light"])
            cap.require(key not in frames, f"duplicate {key}")
            frames[key] = dict(item, part=check["part"])
    cap.require(set(frames) == expected, f"wrong view set {sorted(set(frames) ^ expected)}")
    # The matte draw loads fewer modules than the textured draws. Check the
    # intersection across passes and the full set within each pass.
    loaded = {}
    for row in rows:
        for key, value in row["modules"].items():
            cap.require(loaded.setdefault(key, value) == value, "changed renderer module " + key)
    for part in cap.PARTS:
        hashes = {row["renderer"] for row in rows if row["part"] == part}
        cap.require(len(hashes) == 1, "inconsistent sources for " + part)
    cap.require(len({r["glb"]["model"] for r in rows}) == 1, "model changed between pictures")
    return frames


def contact(root, out, frames):
    """A page per light. Never include private photographs or the offline comparison."""
    side, title = 216, 24
    label = 100
    for light in cap.LIGHTS:
        page = Image.new("RGB", (side * len(cap.SHOTS) + label, side * len(cap.SUBJECTS) + title), "#202228")
        ink = ImageDraw.Draw(page)
        ink.text((9, 5), light)
        for i, region in enumerate(cap.SHOTS):
            ink.text((label + i * side + 6, 5), region if region != "body" else "body (matte)")
        for j, (subject, (desc, tone, _)) in enumerate(cap.SUBJECTS.items()):
            top = title + side * j
            ink.multiline_text((9, top + 18), f"{subject}\n{tone}\n{desc.split(' face ')[-1]} (face)")
            for i, region in enumerate(cap.SHOTS):
                name = frames[subject, region, light]["file"]
                with Image.open(root / subject / name) as photo:
                    page.paste(photo.resize((side, side), Image.Resampling.LANCZOS), (label + i * side, top))
        with (out / f"{light}.png").open("xb") as file:
            page.save(file, format="PNG")


def photographs(program, revision, out, jobs, saved=None):
    root = saved or out
    assets = cap.inputs(revision)
    if saved:
        previous = json.loads((saved / "capture-run.json").read_bytes())
        cap.require(previous["exit_status"] == 0 and previous["assets"] == assets, "wrong saved revision")
        binary = previous["program"]
    else:
        binary = dict(path=str(program), sha256=cap.digest(program))
        for subject in cap.SUBJECTS:
            (out / subject).mkdir()
    log = dict(assets=assets, program=binary, subjects=cap.SUBJECTS,
               shots=cap.SHOTS, lights=cap.LIGHTS, samples=cap.FRAMES, size=cap.SIZE,
               camera_tolerance_m=cap.DISTANCE_M, protocol_sha256=cap.digest(Path(cap.__file__)),
               checks=[], exit_status=1)
    try:
        tasks = [(None if saved else program, root, subject, part, assets)
                 for subject in cap.SUBJECTS for part in cap.PARTS]
        with ThreadPoolExecutor(max_workers=jobs) as pool:
            for pair in pool.map(for_part, tasks):
                log["checks"].extend(pair)
        frames = inventory(log["checks"])
        if saved:
            cap.require(previous["checks"] == log["checks"], "saved captures or receipts changed")
        else:
            cap.require(cap.digest(program) == binary["sha256"], "executable changed during run")
        contact(root, out, frames)
        log["exit_status"] = 0
        return frames, log
    finally:
        cap.receipt(out / "capture-run.json", log)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--people", type=Path, help="compiled people executable")
    source.add_argument("--saved", type=Path, help="recheck an existing capture directory")
    parser.add_argument("revision", help="commit to verify against both Sculta packs")
    parser.add_argument("out", type=Path, help="new study directory")
    parser.add_argument("--jobs", type=int, default=2)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--references", type=Path, help="external private reference directory")
    mode.add_argument("--capture-only", action="store_true", help="diagnostic only, no score")
    diagnostic = parser.add_mutually_exclusive_group()
    diagnostic.add_argument("--blender", type=Path, help="path tracer for diagnostic comparison")
    diagnostic.add_argument("--offline", type=Path, help="verify an existing set of diagnostic captures")
    parser.add_argument("--against", type=Path, help="completed study with the same cameras and scoring")
    args = parser.parse_args()
    if args.jobs < 1 or bool(args.blender or args.offline) != bool(args.references):
        parser.error("use a positive job count and provide --blender or --offline with --references")
    if args.against and args.capture_only:
        parser.error("--against requires a reference comparison")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    saved = args.saved.resolve() if args.saved else None
    log = dict(argv=sys.argv, mode="capture only" if args.capture_only else "comparison",
               exit_status=1, photographic_acceptance=False, checks=[])
    try:
        frames, bundle = photographs(args.people.resolve() if args.people else None,
                                     args.revision, out, args.jobs, saved)
        log["checks"].append(dict(name="studio views", count=len(frames), exit_status=0))
        log["capture_sha256"] = cap.digest(out / "capture-run.json")
        if args.references:
            from appearance_comparison import evaluate
            evaluate(saved or out, out, frames, bundle, args.references.resolve(),
                     args.blender.resolve() if args.blender else None,
                     args.offline.resolve() if args.offline else out / "offline", args.jobs, command, log,
                     args.against.resolve() if args.against else None)
        log["exit_status"] = 0
    except Exception as exc:
        log["failure"] = str(exc)
        print("failed", exc, file=sys.stderr, flush=True)
    finally:
        cap.receipt(out / "study.json", log)
    return log["exit_status"]


if __name__ == "__main__":
    raise SystemExit(main())
