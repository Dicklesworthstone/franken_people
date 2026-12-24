"""Replay the blink, measure the shelves and photograph four fitted eyes under two real lamps.

python3 -B scripts/study_margin.py OUT --people target/release/people --jobs 2
python3 -B scripts/study_margin.py OUT --verify

Each subject gets a fresh CLI portrait, a geometric readback and two lighting
studies. The diagnostic stills are separate from the ordinary photographs.
This is a surface and lighting study. It cannot certify photographic realism.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import math
from pathlib import Path
import subprocess
import sys
import threading

import check_catchlight as glint
import check_gaze as gaze
import check_margin as margin
from body_views import renderer_sha256
from study_command import ROOT, command, digest
from study_files import matches, read, store
from study_gaze import FPS, HERE, SUBJECTS, check_camera, require

CLIP = HERE/"lid-motion.json"
LIGHTS = {"portrait": 17, "window": 32}
# The first three are straight, aside and up. Include the fully shut
# lid and two stages of reopening. The GLB check visits every sample.
TIMES = [0., .375, .75, 1.125, 1.25, 1.375]
CAMERA = dict(width=632, height=458)
GPU = threading.Lock()
CHECKS = {"export", "margin", "gaze", *(k+s for k in LIGHTS for s in ("", "-key", "-light"))}


def take(folder, name, lamp, diagnostic):
    angle, elevation = (LIGHTS[lamp], -12) if diagnostic else (5, 0)
    destination = folder/(lamp+("-key" if diagnostic else ""))
    views = ",".join(f"iris:{angle}:{elevation}:{t}:1.18:7" for t in ([0] if diagnostic else TIMES))
    args = ["node", HERE/"studio.mjs", folder/"blink.glb", "--capture", destination,
            "--light", lamp, "--shots", views, "--width", CAMERA["width"], "--height", CAMERA["height"],
            "--photo", 384 if diagnostic else 128, "--bounce", 0 if diagnostic else 32, "--linear"]
    if diagnostic:
        args.append("--cornea-key")
    # Geometry and exports run in parallel. Keep one Chromium capture on
    # the adapter at a time so two large photographic buffers don't race.
    with GPU:
        command(folder, "shoot-"+destination.name, *args)
    return inspect(destination, name, lamp, diagnostic)


def camera_check(optics, lamp, diagnostic):
    if not diagnostic:
        return check_camera(optics)
    # A high key is partly hidden by the lid when seen straight on.
    # Look up at the same eye to keep the entire panel on the cornea.
    yaw, pitch = map(math.radians, (LIGHTS[lamp], -12))
    axis = [math.sin(yaw)*math.cos(pitch), math.sin(pitch), math.cos(yaw)*math.cos(pitch)]
    v = [x-y for x, y in zip(optics["position"], optics["focus"], strict=True)]
    length = math.hypot(*v)
    require(length > 0 and math.dist([x/length for x in v], axis) < 1e-7
            and optics["roll"] == 0 and optics["fov"] == 7 and optics["mm"] > 0
            and abs(2*length*math.tan(math.radians(3.5)) - 43*optics["mm"]*1.18) < 1e-6
            and 0. < optics["sharp"] < math.inf, "wrong key diagnostic camera")
    return {k: v for k, v in optics.items() if k != "sharp"}


def inspect(destination, name, lamp, diagnostic):
    data = read(destination/"capture.json")
    times = [0.] if diagnostic else TIMES
    require(not data["warnings"] and data["viewport"] == CAMERA and len(data["shots"]) == len(times),
            "missing shots, wrong resolution or a GPU warning")
    require(matches(destination.parent/"blink.glb", data["hashes"]["/person"]), "wrong source")
    renderer = renderer_sha256(data["hashes"])
    shots = data["shots"]
    first = shots[0]["result"]
    optical = camera_check(first["optical"], lamp, diagnostic)
    for i, (row, t) in enumerate(zip(shots, times, strict=True)):
        png = f"{i:03}-iris.png"
        raw = row["linear"]
        require(row["file"] == png and matches(destination/png, row["sha256"])
                and raw["file"] == png[:-4]+".rgba32f" and raw["format"] == "rgba32float-le"
                and (destination/raw["file"]).stat().st_size == 16*CAMERA["width"]*CAMERA["height"]
                and matches(destination/raw["file"], raw["sha256"]), "changed image or light buffer")
        result = row["result"]
        photo, rust, taken = result["photograph"], result["rust"], result["taken"]
        require(result["view"] == "iris" and result["time"] == t and result["setup"] == lamp
                and result["preset"] == "studio" and not result["clay"]
                and result["lights"] == first["lights"] and photo == first["photograph"]
                and camera_check(result["optical"], lamp, diagnostic) == optical
                and photo["count"] == (384 if diagnostic else 128)
                and photo["bounce"] == (0 if diagnostic else 32)
                and photo.get("diagnostic") == ("cornea-key" if diagnostic else None)
                and (diagnostic or taken["reflected"]["frames"] > 0)
                and not result["errors"] and not result["executed"]["missing"]
                and rust["enabled"] and rust["initialized"] and rust["wasmCalls"] > 0
                and rust["implementationOwner"] == "rust-wasm-f3d-runtime",
                f"{name} {lamp} {png} missing render features or wrong setting")
    return dict(directory=destination.name, capture=digest(destination/"capture.json"),
                renderer=renderer, times_s=times, camera=optical,
                lights=first["lights"], photograph=first["photograph"])


def geometry(folder, check):
    evidence = folder/(check+".log")
    try:
        command(folder, check, sys.executable, "-B", HERE/("check_"+check+".py"), folder/"blink.glb")
    finally:
        if evidence.exists() and evidence.stat().st_size:
            # Keep failed measurements too. The nonzero command status
            # still propagates, even for syntactically valid JSON.
            row = read(evidence)
            store(folder/(check+"-measurements.json"), row)
    return row


def verify_geometry(row, check, model, identity):
    require(row["passed"] and not row["failures"] and row["samples"] == 33
            and matches(model, row["sha256"]) and matches(CLIP, row["clip_sha256"])
            and row["source"]["id"] == identity, "missing samples or wrong input")
    key = "mesh" if check == "margin" else "side"
    expected = margin.SWEEPS if check == "margin" else ("L", "R")
    require([(p["time_s"], p[key]) for p in row["poses"]] ==
            [(i/FPS, name) for i in range(33) for name in expected], "missing lid samples")
    if check == "margin":
        require(row["measurements"] == 33*4*60 and row["limits"] == margin.LIMITS
                and row["stations_per_lid"] == 60 and row["wet_sweeps"] == list(margin.SWEEPS)
                and row["bank_offset_reference_mm"] == margin.OFFSET
                and not any(list(margin.faults(p)) for p in row["poses"]), "invalid margin result")
    else:
        require(row["limits"] == gaze.LIMITS and row["spacing_mm"] == gaze.STEP
                and all({"turn_deg", "rigid_mm", "pivot_mm", "outside_mm2"} <= p.keys()
                        and (p["closure"] != 1 or "shut_mm" in p)
                        and not list(gaze.faults({k: p[k] for k in p.keys() & gaze.LIMITS.keys()}))
                        for p in row["poses"]), "invalid gaze result")
    return dict(file=check+"-measurements.json", samples=row["samples"], source=row["source"],
                limits=row["limits"], measurements=row.get("measurements", len(row["poses"])))


def subject(root, name, program):
    folder = root/name
    folder.mkdir()
    model = folder/"blink.glb"
    person, tone = SUBJECTS[name]
    row = dict(subject=name, request=person, tone=tone, checks={}, exit_status=1)

    def step(label, run):
        entry = row["checks"][label] = dict(exit_status=1)
        try:
            entry["data"] = run()
            entry["exit_status"] = 0
        except Exception as exc:
            entry["error"] = str(exc)
            evidence = folder/(label+"-measurements.json")
            if evidence.is_file():
                result = read(evidence)
                entry["failed_measurements"] = dict(
                    file=evidence.name, sha256=digest(evidence), first=result["failures"][:1],
                    count=len(result["failures"]), measurements=result.get("measurements"))
        print(name, label, entry.get("error", "ok"), flush=True)
        return entry.get("data")

    def export():
        raw = command(folder, "export", program, "portrait", person, "--hair", "none",
                      "--tone", tone, "--json", "--clip", CLIP, "--fps", FPS, "-o", model)
        data = read(raw)["data"]
        artifact = data["artifact"]
        require(artifact["published"] and matches(model, artifact["sha256"]), "missing portrait")
        return dict(sha256=artifact["sha256"], id=data["person"]["id"], receipt=digest(raw))

    source = step("export", export)
    if not source:
        return row
    for label in ("margin", "gaze"):
        def measure(kind=label):
            data = geometry(folder, kind)
            summary = verify_geometry(data, kind, model, source["id"])
            summary["sha256"] = digest(folder/summary["file"])
            return summary
        step(label, measure)

    for lamp in LIGHTS:
        photos = step(lamp, lambda k=lamp: take(folder, name, k, False))
        control = step(lamp+"-key", lambda k=lamp: take(folder, name, k, True))
        if photos and control:
            def meter(key=lamp):
                result = glint.report(model, folder/key, folder/(key+"-key"))
                store(folder/(key+"-light.json"), result)
                require(result["passed"], ", ".join(result["failures"]))
                return result
            step(lamp+"-light", meter)
    if (set(row["checks"]) == CHECKS and matches(model, source["sha256"])
            and all(c["exit_status"] == 0 for c in row["checks"].values())):
        row["exit_status"] = 0
    return row


def compare(rows):
    require([r["subject"] for r in rows] == list(SUBJECTS)
            and all(r["exit_status"] == 0 for r in rows), "incomplete or failed subject")
    renders, models, sources, lamps = set(), set(), set(), {}
    for row in rows:
        checks = row["checks"]
        require((row["request"], row["tone"]) == tuple(SUBJECTS[row["subject"]])
                and checks.keys() == CHECKS and all(c["exit_status"] == 0 for c in checks.values()),
                "wrong request, failed or missing check")
        source = checks["margin"]["data"]["source"]
        models.add(source["id"])
        sources.add(tuple(source[k] for k in ("model", "portrait", "shapeBasis")))
        require(checks["gaze"]["data"]["source"] == source
                and checks["export"]["data"]["id"] == source["id"], "different models")
        for lamp in LIGHTS:
            photo = checks[lamp]["data"]
            key = checks[lamp+"-key"]["data"]
            require(checks[lamp+"-light"]["data"]["passed"], "failed light measurement")
            require(lamps.setdefault(lamp, photo["lights"]) == photo["lights"]
                    and key["lights"] == photo["lights"][:1], "changed panel")
            renders.update([key["renderer"], photo["renderer"]])
    require(len(renders) == len(sources) == 1 and len(models) == len(SUBJECTS),
            "mixed renderers or revisions, or duplicate fit")
    require(lamps["portrait"] != lamps["window"], "repeat of same setup")


def verify(folder, row):
    """Read the original outputs again, without running a saved command."""
    name = row["subject"]
    checks = row["checks"]
    model = folder/"blink.glb"
    for label in ["export", "margin", "gaze", *("shoot-"+k+s for k in LIGHTS for s in ("", "-key"))]:
        receipt = read(folder/(label+".json"))
        require(receipt["exit_status"] == 0
                and matches(folder/(label+".log"), receipt["stdout_sha256"])
                and matches(folder/(label+".log.err"), receipt["stderr_sha256"]),
                f"{name} {label} failed command or changed log")
    source = checks["export"]["data"]
    data = read(folder/"export.log")["data"]
    require(matches(folder/"export.log", source["receipt"]) and matches(model, source["sha256"])
            and data["artifact"]["published"] and data["artifact"]["sha256"] == source["sha256"]
            and data["person"]["id"] == source["id"], "different portrait export")
    for label, reader in [("margin", margin), ("gaze", gaze)]:
        result = reader.report(model, CLIP)
        stamp = verify_geometry(result, label, model, source["id"])
        path = folder/stamp["file"]
        require(result == read(path) == read(folder/(label+".log"))
                and dict(stamp, sha256=digest(path)) == checks[label]["data"],
                f"{name} changed {label} measurements")
        print(name, label, "verified", flush=True)
    for lamp in LIGHTS:
        for diagnostic in (False, True):
            label = lamp+("-key" if diagnostic else "")
            require(inspect(folder/label, name, lamp, diagnostic) == checks[label]["data"],
                    f"{name} changed {label} capture")
        light = glint.report(model, folder/lamp, folder/(lamp+"-key"))
        require(light["passed"] and light == read(folder/(lamp+"-light.json"))
                == checks[lamp+"-light"]["data"], f"{name} changed {lamp} light")
        print(name, lamp, "verified", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--people", type=Path)
    mode.add_argument("--verify", action="store_true", help="remeasure a saved successful study")
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    if args.jobs <= 0:
        parser.error("use positive --jobs")
    dest = args.out.resolve()
    if args.verify:
        saved = read(dest/"report.json")
        require(saved["exit_status"] == 0 and not saved["photographic_acceptance"]
                and saved["limits"] == dict(geometry=margin.LIMITS, light=glint.LIMITS),
                "failed study or changed limits")
        compare(saved["checks"])
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            tasks = [pool.submit(verify, dest/row["subject"], row) for row in saved["checks"]]
            for task in tasks:
                task.result()
        return 0
    dest.mkdir(parents=True)
    program = args.people.resolve()
    summary = dict(argv=sys.argv, checks=[], exit_status=1, photographic_acceptance=False,
                   limits=dict(geometry=margin.LIMITS, light=glint.LIMITS))
    try:
        require(__debug__, "run with Python assertions enabled")
        paths = [program, CLIP, *(HERE/f for f in (
            "study_margin.py", "study_gaze.py", "check_catchlight.py", "check_margin.py",
            "study_command.py", "study_files.py", "body_views.py", "check_gaze.py",
            "check_face.py", "studio.mjs"))]
        summary["inputs"] = {str(p): digest(p) for p in paths}
        summary["revision"] = subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True, timeout=15).strip()

        def run(name):
            try:
                return subject(dest, name, program)
            except Exception as exc:
                print(name, "failed", exc, flush=True)
                return dict(subject=name, exit_status=1, error=str(exc))

        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            summary["checks"].extend(pool.map(run, SUBJECTS))
        compare(summary["checks"])
        require(all(matches(Path(path), sha) for path, sha in summary["inputs"].items()), "input changed")
        summary["exit_status"] = 0
    except Exception as exc:
        summary["error"] = str(exc)
        print("failed", exc, file=sys.stderr)
    finally:
        store(dest/"report.json", summary)
    return summary["exit_status"]


if __name__ == "__main__":
    raise SystemExit(main())
