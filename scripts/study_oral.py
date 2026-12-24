"""Replay lip, chin and dental-arch stress cases on the two synthetic adult heads.

python3 -B scripts/study_oral.py OUT --people target/release/people --blender blender
python3 -B scripts/study_oral.py OUT --verify

The stress clip is a sequence of independent poses, one second apart. Only
the keys are meaningful. Reopen exported bytes two ways. check_face reads
shapes and joints, and Blender checks triangle intersections including the
hidden lining. Use the full check_face study too before qualifying a change.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
import math
from pathlib import Path
import shutil
import sys

import check_face as face
from study_command import command, digest
from study_files import matches, read, store

HERE = Path(__file__).resolve().parent
EXAMPLES = ("woman", "man")
# Append new controls so archived triangle failures keep their sample indices.
NAMES = (
    "rest", "lid_close", "lid_close + cheek_raise", "lid_close 1 + cheek_raise 0.5",
    "corner_pull + cheek_raise + lid_close", "nose_wrinkle + cheek_raise + lid_close",
    "pucker + cheek_raise + lid_close", "lip_press + chin_raise", "ah",
    "corner_pull + dimple", "corner_pull", "lip_stretch + lips_part + lower_lip_depress",
    "funnel + lips_part + lower_lip_depress", "pucker + funnel + lips_part",
    "funnel + chin_raise", "funnel", "pucker", "lower_lip_depress + funnel", "laugh",
    "wink", "lips_part", "lip_press", "chin_raise", "lower_lip_depress", "lip_stretch",
    "cheek_raise", "lip_seal", "ee", "oo", "lid_close 0.5",
    "mm", "jaw", "mm, jaw at half", "jaw at half", "smile",
    "corner_pull + cheek_raise + upper_lip_raise", "corner_pull + dimple + lip_press",
    "corner_depress + chin_raise + lip_press",
    "pucker 1 + chin_raise 0.5", "pucker + chin_raise",
    "pucker 0.5 + chin_raise 1", "pucker 0.5 + chin_raise 0.5",
    # A lifted chin and upper lip lost 6.03% of the upper slab on the
    # male fit even though the two walls did not intersect.
    "upper_lip_raise + chin_raise", "upper_lip_raise 1 + chin_raise 0.5",
    "upper_lip_raise 0.5 + chin_raise 1", "upper_lip_raise 0.5 + chin_raise 0.5",
    "corner_pull + chin_raise",
    # Neither action on its own turned the skin at the inner lid.
    "brow_lower + lid_close",
)


def require(condition, reason):
    if not condition:
        raise ValueError(reason)


def plan(limits):
    face.ACTIONS[:] = limits["data"]["face"]
    poses = {key[0]: key for clip in face.plan() for key in clip}
    require(len(set(NAMES)) == len(NAMES) and poses.keys() >= set(NAMES),
            f"repeated or missing stress poses {sorted(set(NAMES)-poses.keys())}")
    tests = [poses[name] for name in NAMES]
    keys = []
    for i, (_, jaw, strengths) in enumerate(tests):
        pose = dict(support="free", angles_deg=dict(jaw=float(jaw)), expression=face.spread(strengths))
        keys.append(dict(time_s=i, pose=pose))
    return tests, dict(easing="linear", keys=keys)


def check_publication(path, output, extras, example, length):
    file, motion, person = output["artifact"], output["motion"], output["person"]
    require(file["published"] is True and file["bytes"] == path.stat().st_size
            and file["path"] == str(path) and matches(path, file["sha256"]),
            "CLI receipt does not describe the published file")
    require(person["request"]["sex"] == {"woman": "female", "man": "male"}[example]
            and person["id"] == extras["id"] and extras["portrait"] == output["portrait_sha256"]
            and extras["appearance"] == output["appearance"] and extras["hair"] == "none"
            and extras["playback"] == output["playback"], "different head or playback")
    require(output["detail"] == "head_and_neck" and motion["samples"] == length
            and motion["duration_s"] == length-1, "incomplete export")


def inspect_skin(path, tests, count, output, example):
    head = face.Head(path)
    check_publication(path, output, head.extras, example, len(tests))
    require(len(head.times) == len(tests), "incomplete pose sequence")
    require(len([n for n in head.meshes if n.startswith(("upper_", "lower_"))]) == count,
            "wrong crown count")
    skin = face.Skin(head, head.rest())
    rows, faults = [], []
    for i, key in enumerate(tests):
        require(abs(head.times[i]-i) < .001 and abs(head.jaw(i)-key[1]) < .001,
                f"wrong time or jaw at {key[0]}")
        row = face.measure(skin, head.pose(i), key)
        rows.append(row)
        faults.extend(face.faults(skin.open, row))
    faults.extend(face.seals(rows))
    return dict(units="reference mm at 64.2 mm eye spacing", limits=face.LIMITS,
                samples=rows, failures=faults)


def inspect_arch(log, path, names, count):
    try:
        reports = [json.loads(line) for line in log.splitlines() if line.startswith('{"file":')]
    except json.JSONDecodeError as exc:
        raise ValueError("malformed Blender readback") from exc
    require(len(reports) == 1, "missing or repeated Blender readback")
    report, = reports
    require(report["file"] == path.name and matches(path, report["sha256"])
            and report["crowns"] == count, "wrong arch or file")
    teeth = {f"{arch}_{n}_{side}" for arch in ("lower", "upper")
             for n in range(1, count//4+1) for side in "LR"}
    failures, nearest = [], {}
    for i, (name, row) in enumerate(zip(names, report["samples"], strict=True)):
        require(row["sample"] == i and row["time_s"] == i and row["skin_triangles"] > 0,
                f"missing skin or wrong sample at {name}")
        if row["intersections"] or row["skin_pairs"]:
            failures.append(dict(key=name, pairs=row["skin_pairs"], first=row["first_pairs"],
                                 intersections=row["intersections"]))
        require(row["lining"].keys() == teeth, f"missing lining measurement at {name}")
        for tooth, hit in row["lining"].items():
            gap = hit["distance_m"]
            require(math.isfinite(gap) and gap >= 0 and hit["crown_vertex"] >= 0
                    and hit["skin_triangle"] >= 0, f"invalid lining sample on {tooth} at {name}")
            if tooth not in nearest or gap < nearest[tooth]["distance_m"]:
                nearest[tooth] = dict(key=name, sample=i, **hit)
    require(report["passed"] is (not failures), "incorrect Blender verdict")
    return dict(nearest_vertices=nearest, failures=failures)


def receipt(folder, name, argv):
    status = read(folder/(name+".json"))
    require(status["argv"] == list(map(str, argv))
            and matches(folder/(name+".log"), status["stdout_sha256"])
            and matches(folder/(name+".log.err"), status["stderr_sha256"]),
            f"changed {name} command or output")
    return status["exit_status"]


def study(folder, program, blender, tests, count, verify):
    name = folder.name
    path = folder/"stress.glb"
    export = [program, "portrait", "--example", name, "--hair", "none",
              "--clip", folder.parent/"stress.json", "--fps", "1", "-o", path]
    check = [blender, "-b", "-noaudio", "--factory-startup", "--disable-autoexec", "-t", "2",
             "--python-exit-code", "4", "-P", HERE/"check_portrait.py", "--",
             "--crowns", count, "--mouth-motion", path]
    if not verify:
        folder.mkdir()
        command(folder, "export", *export)
        try:
            command(folder, "arch", *check)
        except ValueError:
            # A crossed lip makes Blender exit 4 after writing the offending
            # pairs. Keep measuring that same clip to distinguish failure modes.
            if receipt(folder, "arch", check) != 4:
                raise
    require(receipt(folder, "export", export) == 0, "export did not succeed")
    code = receipt(folder, "arch", check)
    arch = inspect_arch((folder/"arch.log").read_text(), path, NAMES, count)
    require(code == (4 if arch["failures"] else 0), "Blender exit disagrees with the readback")
    skin = inspect_skin(path, tests, count, read(folder/"export.log"), name)
    return dict(example=name, sha256=digest(path), arch=arch, skin=skin,
                passed=not (arch["failures"] or skin["failures"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out", type=Path)
    run = parser.add_mutually_exclusive_group(required=True)
    run.add_argument("--people", type=Path)
    run.add_argument("--verify", action="store_true")
    parser.add_argument("--blender", default="blender")
    parser.add_argument("--crowns", type=int, choices=(12, 16), default=16)
    parser.add_argument("--jobs", type=int, choices=(1, 2), default=1)
    args = parser.parse_args()
    root = args.out.resolve()
    report = root/"report.json"
    if args.verify:
        original = read(report)
        info = original["inputs"]
        program, blender = Path(info["people"]), Path(info["blender"])
    else:
        found = shutil.which(args.blender)
        if not found:
            parser.error("supply Blender via --blender")
        program, blender = args.people.resolve(strict=True), Path(found).resolve(strict=True)
        root.mkdir(parents=True)
        scripts = [HERE/name for name in ("study_oral.py", "check_face.py", "check_portrait.py",
                                          "check_motion_surface.py", "study_command.py", "study_files.py")]
        info = dict(people=str(program), blender=str(blender), crowns=args.crowns,
                    sha256={str(p): digest(p) for p in (program, blender, *scripts)})
        command(root, "limits", program, "limits", "--json")
    require(receipt(root, "limits", [program, "limits", "--json"]) == 0, "no face limits")
    tests, clip = plan(read(root/"limits.log"))
    if not args.verify:
        store(root/"stress.json", clip)
    require(read(root/"stress.json") == clip, "changed pose inputs")
    require(info["crowns"] in (12, 16), "unexpected arch size")

    def run_one(name):
        try:
            row = study(root/name, program, blender, tests, info["crowns"], args.verify)
        except (OSError, ValueError, IndexError, KeyError, TypeError, RuntimeError) as exc:
            row = dict(example=name, passed=False, error=str(exc))
        print(name, row.get("error", "pass" if row["passed"] else "failed"), flush=True)
        return row

    with ThreadPoolExecutor(args.jobs) as pool:
        rows = list(pool.map(run_one, EXAMPLES))
    result = dict(inputs=info, keys=list(NAMES), results=rows, passed=all(r["passed"] for r in rows))
    if args.verify:
        require(json.dumps(result, sort_keys=True, allow_nan=False)
                == json.dumps(original, sort_keys=True, allow_nan=False), "changed readback")
    else:
        store(report, result)
    return 0 if result["passed"] else 1


if __name__ == "__main__":
    sys.exit(main())
