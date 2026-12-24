"""Compare the same bind surfaces before and after an adult contour change.

Run once per executable. --against reopens the previous run's models. See
docs/limbs.md for the camera setup, measurements and limits of this check.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hmac import compare_digest
import json
from pathlib import Path
import sys

import numpy as np

from check_motion_surface import Export
from check_taper import analyse, require
from study_command import command, digest

HERE = Path(__file__).resolve().parent
ADULTS = {
    "woman": "26y woman 165cm 60kg",
    "man": "34y man 5'11 185lb 12% body fat long legs",
    "woman-80": "26y woman 165cm 80kg",
    "man-70": "34y man 5'11 70kg 12% body fat long legs",
}
CONTROLS = {
    "age7": "7y boy 122cm 23kg", "age9": "9y girl 134cm 30kg",
    "age15": "15y girl 157cm 47kg", "age16": "16y boy 175cm 62kg",
}
FPS = 8
VIEWS = (0, 35, 90, 180)


def read(path):
    try:
        return json.loads(path.read_bytes())
    except ValueError as err:
        raise ValueError(f"invalid JSON in {path}") from err


def store(path, obj):
    with path.open("x", encoding="utf8") as f:
        json.dump(obj, f, indent=2, sort_keys=True, allow_nan=False)


def matches(path, expected):
    return compare_digest(digest(path), expected)


def export(folder, program, description, verb, *args):
    reply = read(command(folder, verb, program, verb, description, "--json", *args))
    require(reply["ok"] and reply["command"] == verb, f"failed {verb}")
    data = reply["data"]
    if verb != "measure":
        artifact = data["artifact"]
        require(artifact["published"] and matches(args[-1], artifact["sha256"]),
                f"wrong {verb} GLB")
        fit = data["fit"]
        require(abs(fit["height_error_m"]) < 1e-10 and abs(fit["mass_error_kg"]) < 1e-6,
                f"invalid fit in {verb}")
    return data


def motion_results(output):
    try:
        return [json.loads(line) for line in output.splitlines() if line.startswith(b"{")]
    except ValueError as err:
        raise ValueError("invalid motion report from Blender") from err


def check_motion(folder, blender, files):
    result = command(folder, "motion", blender, "-b", "-noaudio", "--factory-startup",
                     "--disable-autoexec", "-t", 2, "--python-exit-code", 4, "-P",
                     HERE/"check_motion_surface.py", "--", "--midpoints", *files)
    rows = motion_results(result.read_bytes())
    for row, file, count in zip(rows, files, (1, 2*FPS+1), strict=True):
        require(row["file"] == file.name and matches(file, row["sha256"])
                and row["frames"] == count and row["omitted"] == row["failed_frames"] == 0
                and row["max_pairs"] == 0 and row["max_joint_length_drift_m"] < 1e-6,
                f"missed or failed frames in {file}")
    return rows


def shoot(folder, file, moving):
    """Only render the untextured adult inspection mesh."""
    angles = (35,) if moving else VIEWS
    recipe = ",".join(f"body:{a}:3" for a in angles)
    output = folder/(file.stem+"-grey")
    movie = ["--film", FPS, "--shutter", 0] if moving else []
    command(folder, "shoot-"+file.stem, "node", HERE/"studio.mjs", file, "--capture", output,
            "--shots", recipe, "--clay", "--body-midline", "--body-focus-z-m=0", *movie,
            "--light", "window", "--photo", 64, "--bounce", 32, "--width", 720, "--height", 1080)
    data = read(output/"capture.json")
    require(matches(file, data["hashes"]["/person"]) and
            data["viewport"] == dict(width=720, height=1080), "wrong capture input or viewport")
    report = dict(capture_sha256=digest(output/"capture.json"), frames=len(data["shots"]))
    if moving:
        film = data["film"]
        require((film["count"], film["fps"], film["shutter"]) == (FPS, FPS, 0)
                and len(film["keys"]) == 1, "wrong movie")
        report["film_sha256"] = digest(output/"film.mp4")
    for i, shot in zip(range(FPS if moving else len(angles)), data["shots"], strict=True):
        s = data["film"]["keys"][0] if moving else shot["shot"]
        r = shot["result"]
        require(s["azimuth"] == (35 if moving else angles[i]) and s["elevation"] == 3
                and s["bodyFocusZM"] == 0 and s["bodyMidline"] and r["view"] == "body"
                and r["time"] == (i/FPS if moving else 0) and r["optical"]["fov"] == 26
                and r["setup"] == "window" and r["clay"]["color"] == "a6a6a6"
                and (r["photograph"]["count"], r["photograph"]["bounce"]) == (64, 32)
                and r["rust"]["enabled"] and not r["errors"] and not r["executed"]["missing"]
                and r["executed"]["skinnedMeshes"] == 1, f"unexpected shot {output}/{i}")
        path = output/shot["file"]
        expected = f"{i:05d}.png" if moving else f"{i:03d}-body.png"
        require(shot["file"] == expected and matches(path, shot["sha256"]), f"wrong PNG {path}")
    return report


def compare_mesh(before, after, control):
    """Compare bind data, ignoring model revision and JSON layout changes."""
    names = [[m.nodes[i]["name"] for i in m.joints] for m in (before, after)]
    require(names[0] == names[1] and before.parents == after.parents, "joint tree changed")
    require(np.array_equal(before.faces, after.faces), "triangle layout changed")
    same = {key: np.array_equal(getattr(before, key), getattr(after, key))
            for key in ("vertices", "binds", "indices", "weights")}
    if control:
        require(all(same.values()), f"juvenile bind changed {same}")
        return dict(identical=same)
    # Use the same vertex indices on both sides. Include only vertices
    # fully carried by one subtree in the original, avoiding blend zones.
    regions = {}
    for site in ["head", "wrist.L", "wrist.R", "foot.L", "foot.R"]:
        root = names[0].index(site)
        included = np.zeros(len(names[0]), dtype=bool)
        included[root] = True
        for joint, parent in enumerate(before.parents):
            if parent is not None and included[parent]:
                included[joint] = True
        mask = np.all((before.weights == 0) | included[before.indices], axis=1)
        require(mask.any(), f"no distal vertices for {site}")
        pivots = [np.linalg.inv(m.binds[root])[:3, 3] for m in (before, after)]
        relative = [m.vertices[mask]-p for m, p in zip((before, after), pivots, strict=True)]
        d = np.linalg.norm(relative[1]-relative[0], axis=1)
        regions[site] = dict(count=int(mask.sum()), max_relative_m=float(d.max()),
                             p95_relative_m=float(np.percentile(d, 95)),
                             pivot_shift_m=float(np.linalg.norm(pivots[1]-pivots[0])))
    return dict(identical=same, distal=regions)


def change(previous, current):
    """Keep differences signed and tied to the same named side and fraction."""
    require(previous["id"] == current["id"] and previous["posture"] == current["posture"]
            and previous["basis_sha256"] == current["basis_sha256"], "different bind inputs")
    require(previous["limbs"].keys() == current["limbs"].keys(), "different sides or limbs")
    result = {}
    for label, rows in current["limbs"].items():
        changes = []
        for a, b in zip(previous["limbs"][label], rows, strict=True):
            require((a["name"], a["fraction"]) == (b["name"], b["fraction"]),
                    f"mismatched station on {label}")
            values = {k: b[k]-a[k] for k in ("width_m", "depth_m", "area_m2", "tape_m",
                      "medial_m", "lateral_m", "anterior_m", "posterior_m")}
            changes.append(dict(fraction=b["fraction"], name=b["name"], **values))
        result[label] = changes
    return dict(limbs=result, median_recess_m=current["midline"]["median_m"]
                - previous["midline"]["median_m"])


def study(folder, name, program, blender, capture, against, prior):
    description = (ADULTS | CONTROLS)[name]
    folder.mkdir()
    stand = folder/"stand.glb"
    data = export(folder, program, description, "pose", "--detail", "surface",
                  "--preset", "stand", "-o", stand)
    fit = data["fit"]
    who = data["person"]["id"]
    glb = Export(stand)
    require(not glb.doc.get("images") and not glb.targets and glb.doc["asset"]["extras"]["id"] == who,
            "wrong inspection model")
    record = dict(id=who, model=fit["model"], basis_sha256=fit["basis_sha256"],
                  surface_sha256=digest(stand), height_error_m=fit["height_error_m"],
                  mass_error_kg=fit["mass_error_kg"], description=description)
    control = name in CONTROLS
    if prior is not None:
        root = against/name
        prev = prior["subjects"][name]
        require((prev["id"], prev["description"], prev["basis_sha256"]) ==
                (who, description, fit["basis_sha256"]) and matches(root/"stand.glb", prev["surface_sha256"]),
                f"wrong previous subject {name}")
        record["comparison"] = compare_mesh(Export(root/"stand.glb"), glb, control)
    if control:
        print(name, "control", who, flush=True)
        return record
    measurements = export(folder, program, description, "measure")
    sections = analyse(stand, measurements)
    store(folder/"sections.json", sections)
    record.update(sections_sha256=digest(folder/"sections.json"), measure_sha256=digest(folder/"measure.log"),
                  median_recess_m=sections["midline"]["median_m"])
    if prior is not None:
        require(matches(root/"measure.log", prev["measure_sha256"]) and
                matches(root/"sections.json", prev["sections_sha256"]), "changed previous sections")
        before = analyse(root/"stand.glb", read(root/"measure.log")["data"])
        require(before == read(root/"sections.json"), "cannot reproduce previous sections")
        store(folder/"delta.json", change(before, sections))
        record["delta_sha256"] = digest(folder/"delta.json")
    walk = folder/"walk.glb"
    motion = export(folder, program, description, "animate", "--motion", "walk", "--seconds", 1,
                    "--fps", FPS, "--detail", "surface", "-o", walk)
    require(motion["person"]["id"] == who and motion["fit"] == fit
            and motion["motion"]["samples"] == FPS+1 and motion["motion"]["duration_s"] == 1,
            "wrong moving fit or missing samples")
    moving = Export(walk)
    require(not moving.doc.get("images") and moving.doc["asset"]["extras"]["id"] == who
            and np.array_equal(moving.vertices, glb.vertices) and np.array_equal(moving.faces, glb.faces)
            and np.array_equal(moving.times, np.arange(FPS+1)/FPS), "wrong animated mesh or clock")
    record["motion"] = check_motion(folder, blender, [stand, walk])
    if capture:
        record["views"] = [shoot(folder, stand, False), shoot(folder, walk, True)]
    print(name, "80 sections, 8 tapes, 1 stand and 17 walk samples, median recess",
          round(record["median_recess_m"]*1000, 3), "mm", flush=True)
    return record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--people", type=Path, required=True)
    parser.add_argument("--blender", type=Path, required=True)
    parser.add_argument("--against", type=Path, help="completed run with the earlier executable")
    parser.add_argument("--capture", action="store_true", help="also record adult grey views and walks")
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    if args.jobs < 1:
        parser.error("expected positive job count")
    folder, program, blender = (p.resolve() for p in (args.directory, args.people, args.blender))
    folder.mkdir(parents=True)
    report = dict(argv=sys.argv, subjects={}, errors={}, exit_status=1, captures=args.capture,
                  limits=dict(mass_error_kg=1e-6, height_error_m=1e-10, joint_length_drift_m=1e-6),
                  qualification="Bind sections and sampled skin only. Review the frames separately.")
    try:
        report.update(program_sha256=digest(program), blender_sha256=digest(blender))
        report["scripts"] = {file: digest(HERE/file) for file in
                             ["study_taper.py", "check_taper.py", "check_motion_surface.py",
                              "check_profile.py", "check_tapes.py", "study_command.py"]}
        previous = None
        names = list(ADULTS | CONTROLS)
        if args.against:
            path = args.against/"report.json"
            previous = read(path)
            require(previous["exit_status"] == 0 and set(previous["subjects"]) == set(names)
                    and previous["scripts"] == report["scripts"], "incomplete or different protocol")
            report["against_sha256"] = digest(path)

        def run(name):
            return study(folder/name, name, program, blender, args.capture, args.against, previous)

        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            tasks = {name: pool.submit(run, name) for name in names}
            for name, task in tasks.items():
                try:
                    report["subjects"][name] = task.result()
                except Exception as err:
                    report["errors"][name] = f"{type(err).__name__} {err}"
                    print(name, report["errors"][name], file=sys.stderr, flush=True)
        require(not report["errors"] and set(report["subjects"]) == set(names), "incomplete run")
        require(len({(r["model"], r["basis_sha256"]) for r in report["subjects"].values()}) == 1
                and matches(program, report["program_sha256"])
                and matches(blender, report["blender_sha256"])
                and all(matches(HERE/f, d) for f, d in report["scripts"].items()), "mixed inputs")
        report["exit_status"] = 0
    except Exception as err:
        report["failure"] = str(err)
        raise
    finally:
        store(folder/"report.json", report)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for GLB checks")
    main()
