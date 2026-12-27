"""Compare two live canvas densities with a denser head turn and an identical take without scalp hair.

python3 -B scripts/study_hair_sampling.py out/sampling --people target/release/people --jobs 2
python3 -B scripts/study_hair_sampling.py out/sampling --verify

The two holds are for flicker. Motion also changes pixels during the turn and pullback.
A completed comparison makes no claim about photographic appearance.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from io import BytesIO
import json
from math import dist, isfinite
from pathlib import Path
from statistics import fmean, median
import sys

import numpy as np
from PIL import Image
from scipy.ndimage import binary_erosion

from body_views import renderer_sha256
from check_hair_turn import LASHES, need
from check_hairline import Groom
from study_command import digest
from study_files import matches, read, store
from study_hair import GPU, HEIGHT, HERE, INPUTS, ROOT, WIDTH, check_film, export, receipt


CASES = ("crop-34-warm", "bob-68-warm", "coils-68-warm", "ponytail-26-warm")
MODES = ("output", "live", "reference", "without")
FPS, COUNT = 24, 96
KEYS = [(0, 0, 1), (0, .5, 1), (35, 1, 1), (80, 1.5, 1), (160, 2, 1),
        (175, 2.5, 1), (175, 3, 1), (175, 3.5, 5.5), (175, 4, 5.5)]
# Half-open intervals. Let the head finish its 2.4 s turn before the near hold.
PARTS = {"turn": (0, 60), "near": (60, 73), "pullback": (73, 84), "far": (84, COUNT)}
STRONG, WEAK, SAMPLES, INSET = 16, 4, 5, 2
SOURCES = INPUTS + [Path(__file__).resolve(), HERE/"test_hair_sampling.py", HERE/"study_hair_sampling.html"] + [
    ROOT/"web"/name for name in ("studio.html", "studio.mjs", "scene.mjs", "fine_hair.mjs",
                                 "fibre.mjs", "camera.mjs", "exposure.mjs", "skin.mjs", "bounce.mjs")]


def luma(rgb):
    """Round at the native resolution in display space, before taking the mean."""
    return np.asarray(Image.fromarray(rgb).convert("L", matrix=(.2126, .7152, .0722, 0)), dtype=np.float32)


def pool(image):
    h, w = image.shape
    return image.reshape(h//3, 3, w//3, 3).sum((1, 3), dtype=np.float32)


def reference(full, without):
    """Only the separate high-density controls decide which pixels count, including cast shadows."""
    delta = np.zeros(full.shape[:2], dtype=np.int16)
    for k in range(3):
        distance = np.subtract(full[:, :, k], without[:, :, k], dtype=np.int16)
        np.maximum(delta, np.abs(distance), out=delta)
    scalp = pool(delta >= STRONG) >= SAMPLES
    any_change = pool(delta >= WEAK) > 0
    regions = dict(scalp=scalp, core=binary_erosion(scalp, iterations=INSET),
                   edge=any_change & ~scalp, outside=~any_change)
    return pool(luma(full))/9, regions


def stats(value):
    need(value.size, "empty comparison region")
    return dict(n=int(value.size), mean=float(value.mean(dtype=np.float64)),
                mae=float(np.abs(value).mean(dtype=np.float64)))


def compare(trials, target, regions, previous):
    """Signed and absolute differences. Compare consecutive frames only on common pixels."""
    out = {}
    for mode, image in trials.items():
        out[mode] = {}
        for name, mask in regions.items():
            row = dict(error=stats((image-target)[mask]))
            if previous is not None:
                old, before, masks = previous
                common = mask & masks[name]
                change = image-old[mode]
                row.update(change=stats(change[common]), excess=stats((change-(target-before))[common]))
            out[mode][name] = row
    return out


def summarize(frames):
    """Give every frame in a section the same weight, irrespective of changes in the area of the scalp."""
    summary = {}
    for name, (lo, hi) in PARTS.items():
        rows = frames[lo:hi]
        need(len(rows) == hi-lo, f"missing {name} frames")
        if name in ("near", "far"):
            need(all(row["camera"] == rows[0]["camera"] for row in rows), f"camera moved in {name} hold")
        group = {}
        for mode in MODES[:2]:
            group[mode] = dict(median_gpu_ms=median(row["gpu_ms"][mode] for row in rows))
            for area in ("scalp", "core", "edge", "outside"):
                result = {}
                for metric in ("error", "change", "excess"):
                    pairs = rows if metric == "error" else rows[1:]
                    values = [r["scores"][mode][area][metric] for r in pairs]
                    result[metric] = dict(frames=len(values), pixels=sum(v["n"] for v in values),
                                          mean=fmean(v["mean"] for v in values), mae=fmean(v["mae"] for v in values))
                group[mode][area] = result
        summary[name] = group
    return summary


def size(mode):
    factor = 3 if mode in ("reference", "without") else 1
    return WIDTH*factor, HEIGHT*factor


def arguments(model, dest, mode):
    width, height = size(mode)
    shots = ",".join(f"head:{angle}:0:{time}:{scale}" for angle, time, scale in KEYS)
    args = ["node", HERE/"studio.mjs", model, "--capture", dest, "--shots", shots, "--light", "window",
            "--width", width, "--height", height, "--film", FPS]
    if mode == "live":
        args.append("--live-sampling")
    if mode == "without":
        args.append("--hide-scalp-hair")
    return args


def check_frame(row, mode, index, hair):
    data = row["result"]
    when = index/FPS
    need(row["file"] == f"{index:05}.png" and row["shot"] == dict(time=when, open=0)
         and data["time"] == when and data["view"] == "head", "wrong frame or time")
    need(0 < data["height"] < .6 and data["preset"] == "studio" and data["setup"] == "window"
         and data["lights"] and not data["clay"] and not data.get("photograph"), "wrong lighting or head")
    rust, executed = data["rust"], data["executed"]
    need(rust["initialized"] and rust["wasmCalls"] and rust["implementationOwner"] == "rust-wasm-f3d-runtime",
         "missing FrankenThreeD runtime")
    active = sorted(k for k, v in executed["features"].items() if v["ran"])
    need(not executed["missing"] and not data["errors"] and executed["enhanced"]
         and active == ["environment", "scattering", "shadows"], "incomplete lighting passes")
    gpu = executed.get("gpuMs")
    need(gpu and isfinite(gpu) and gpu > 0, "missing GPU timing")
    width, height = size(mode)
    live = mode == "live"
    factor = 2 if live else 1
    need(data["sampling"] == dict(mode="live" if live else "output", width=width*factor,
                                   height=height*factor, settle=3), "wrong canvas or draw count")
    fine = data["fineHair"]
    need(fine and fine.get("samples") == 1 and fine["strands"] == hair["brows"]+hair["lashes"]
         and fine["pixel"] > 0 and fine["version"] in (0, 1)
         and (fine["width"] > 0 if fine["version"] else fine["width"] == 0), "wrong fine hairs")
    need(data.get("hiddenScalpStrands") == (hair["scalp"] if mode == "without" else None),
         "wrong hidden scalp count")
    camera = data["optical"]
    need(camera["fov"] == 26 and camera["roll"] == 0 and isfinite(camera["mm"]) and camera["mm"] > 0
         and all(len(camera[k]) == 3 and all(map(isfinite, camera[k])) for k in ("position", "focus"))
         and dist(camera["position"], camera["focus"]) > 0, "invalid head camera")
    return dict(camera=camera, lights=data["lights"], height=data["height"], active=active,
                gpu_ms=gpu, draws=executed["draws"], skinned=executed["skinnedMeshes"], fine=fine)


def check_names(shots, paths):
    """A Mac writing to a shared volume can leave ._ sidecars beside the actual frames."""
    names = [f"{i:05}.png" for i in range(COUNT)]
    need([row["file"] for row in shots] == names, "incomplete or reordered frame records")
    need(sorted(p.name for p in paths if not p.name.startswith("._")) == names, "unexpected frame files")


def capture(folder, model, hair, mode, verify):
    dest = folder/mode
    with GPU:
        log = receipt(folder, "shoot-"+mode, arguments(model, dest, mode), verify)
    name = dest/"capture.json"
    data = read(name)
    width, height = size(mode)
    need(not data["warnings"] and data["viewport"] == dict(width=width, height=height)
         and data["hashes"]["/person"] == hair["sha256"], "wrong model or viewport")
    for path in SOURCES:
        if path.parent == ROOT/"web":
            route = "/" if path.suffix == ".html" else "/"+path.name
            need(matches(path, data["hashes"][route]), f"different viewer file {path.name}")
    film = data["film"]
    keys = [dict(view="head", azimuth=az, elevation=0, time=t, scale=scale, roll=0) for az, t, scale in KEYS]
    need(film["fps"] == FPS and film["start"] == 0 and film["end"] == COUNT/FPS
         and film["shutter"] is None and film["count"] == COUNT and film["keys"] == keys
         and film["video"] == "film.mp4", "wrong film or camera path")
    check_names(data["shots"], dest.glob("*.png"))
    frames = [check_frame(r, mode, i, hair) for i, r in enumerate(data["shots"])]
    runtime = data["shots"][0]["result"]
    identity = dict(browser=data["version"], adapter=runtime["adapter"], revision=runtime["revision"],
                    renderer=renderer_sha256(data["hashes"]))
    need(identity["adapter"] and all(row["result"]["adapter"] == identity["adapter"]
                                   and row["result"]["revision"] == identity["revision"]
                                   for row in data["shots"]), "changed GPU or renderer")
    video = dest/film["video"]
    check_film(video, count=COUNT, fps=FPS, size=(width, height))
    meta = dict(receipt=log, capture=digest(name), video=digest(video), runtime=identity,
                viewport=data["viewport"], sampling=runtime["sampling"])
    print(folder.name, mode, "checked", COUNT, "frames and film", flush=True)
    return meta, frames, data["shots"]


def image(folder, mode, shot):
    path = folder/mode/shot["file"]
    raw = path.read_bytes()
    need(sha256(raw).hexdigest() == shot["sha256"], f"changed {path}")
    with Image.open(BytesIO(raw), formats=["PNG"]) as frame:
        need(frame.size == size(mode), f"wrong dimensions in {path}")
        values = np.asarray(frame.convert("RGB"))
    need(np.any(values != values[0, 0]), f"blank frame {path}")
    return values


def paired(views):
    """Check the camera and actual passes for every frame of all four takes."""
    first, large, hidden = views["output"], views["reference"], views["without"]
    for key in ("camera", "height", "lights", "active"):
        need(all(view[key] == first[key] for view in views.values()), f"changed {key}")
    need(large["fine"] == hidden["fine"], "changed brow or lash treatment")
    need(all(views[k]["skinned"] == first["skinned"] for k in MODES[:3])
         and hidden["skinned"] == first["skinned"]-1, "expected one less skinned scalp")
    return dict(camera=first["camera"], height_m=first["height"], lights=first["lights"], active=first["active"],
                gpu_ms={k: v["gpu_ms"] for k, v in views.items()},
                fine_hair={k: v["fine"] for k, v in views.items()})


def measure(folder, model, hair, verify):
    if not verify:
        folder.mkdir()
    takes = {mode: capture(folder, model, hair, mode, verify) for mode in MODES}
    runtime = takes["output"][0]["runtime"]
    need(all(meta["runtime"] == runtime for meta, _, _ in takes.values()), "mixed renderers")
    frames = []
    for name, (start, stop) in PARTS.items():
        previous = None
        for i in range(start, stop):
            data = paired({k: v[1][i] for k, v in takes.items()})
            shots = {k: v[2][i] for k, v in takes.items()}
            trials = {k: luma(image(folder, k, shots[k])) for k in MODES[:2]}
            target, regions = reference(*(image(folder, k, shots[k]) for k in MODES[2:]))
            scores = compare(trials, target, regions, previous)
            y, x = np.nonzero(regions["scalp"])
            focus = [(float(x.mean())+.5)/WIDTH, (float(y.mean())+.5)/HEIGHT]
            frames.append(dict(index=i, part=name, seconds=i/FPS, focus=focus, scores=scores, **data))
            previous = trials, target, regions
        print(folder.name, name, "measured", stop-start, "frames", flush=True)
    summary = summarize(frames)
    path = folder/"measurements.json"
    if not verify:
        store(path, frames)
    need(read(path) == frames, f"changed measurements for {folder.name}")
    for name in ("near", "far"):
        values = [summary[name][k]["scalp"]["change"]["mae"] for k in MODES[:2]]
        print(folder.name, name, "mean absolute luma change, output and live", *values, flush=True)
    return dict(measurements=digest(path), summary=summary, takes={k: v[0] for k, v in takes.items()})


def subject(folder, exe, key, verify):
    hair = export(folder, exe, key, verify)
    model = folder/hair["file"]
    groom = Groom(model)
    need(groom.extras.get("groom") == "frankenpeople.groom/2" and groom.sha == hair["sha256"], "wrong groom")
    hair.update(scalp=len(groom.first), brows=groom.extras["brows"], lashes=LASHES,
                scalp_width_mm=dict(min=float(groom.width.min()), median=float(np.median(groom.width)),
                                    max=float(groom.width.max())))
    del groom
    print(key, "checked", hair["scalp"], "scalp strands,", hair["brows"], "brows,", LASHES, "lashes", flush=True)
    study = measure(folder/key, model, hair, verify)
    need(matches(model, hair["sha256"]), "changed hair during study")
    return dict(hair=hair, **study)


def frame_preview(frame):
    """Keep the exact numbers in measurements.json. The plot needs only the mean absolute differences."""
    camera = frame["camera"]
    values = {region: {field: [frame["scores"][mode][region].get(field, {}).get("mae") for mode in MODES[:2]]
                       for field in ("error", "change", "excess")} for region in frame["scores"]["output"]}
    return dict(part=frame["part"], focus=frame["focus"], distance=dist(camera["position"], camera["focus"]),
                camera=camera, values=values)


def review_page(folder, cases, verify):
    """Keep the reader usable offline. Never replace frames with thumbnails or changed colour values."""
    heads = {}
    for key in CASES:
        case = cases[key]
        runtime = case["takes"]["output"]["runtime"]
        source = folder/key/"measurements.json"
        need(matches(source, case["measurements"]), "measurements changed before review")
        frames = [frame_preview(row) for row in read(source)]
        for part in ("near", "far"):
            # One fixed crop per hold keeps the magnifier from introducing apparent motion.
            lo, hi = PARTS[part]
            focus = [fmean(row["focus"][axis] for row in frames[lo:hi]) for axis in (0, 1)]
            for row in frames[lo:hi]:
                row["focus"] = focus
        heads[key] = dict(hair=case["hair"], summary=case["summary"], frames=frames,
                          adapter=runtime["adapter"], revision=runtime["revision"],
                          takes={k: v["sampling"] for k, v in case["takes"].items()})
    content = json.dumps(dict(cases=heads, fps=FPS, parts=PARTS), allow_nan=False, separators=(",", ":"))
    html = (HERE/"study_hair_sampling.html").read_text(encoding="utf8")
    need(html.count("__STUDY__") == 1, "missing review data slot")
    page = html.replace("__STUDY__", content.replace("<", r"\u003c")).encode()
    path = folder/"index.html"
    if not verify:
        with path.open("xb") as out:
            out.write(page)
    expected = sha256(page).hexdigest()
    need(matches(path, expected), "changed sampling review")
    return expected


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--people", type=Path)
    mode.add_argument("--verify", action="store_true")
    parser.add_argument("--jobs", type=int, default=2)
    args = parser.parse_args()
    if not __debug__ or args.jobs < 1:
        parser.error("enable assertions and use at least one job")
    folder = args.folder.resolve()
    path = folder/"report.json"
    if args.verify:
        prior = read(path)
        exe = Path(prior["program"])
    else:
        exe = args.people.resolve(strict=True)
        folder.mkdir(parents=True)
    report = dict(schema="frankenpeople.hair-sampling/1", program=str(exe), cases={}, failures={},
                  fps=FPS, frames_per_take=COUNT, photographic_acceptance=False, exit_status=1,
                  thresholds=dict(channel_difference=STRONG, samples_of_nine=SAMPLES,
                                  edge_difference=WEAK, core_inset_px=INSET),
                  method="Display luma in 8-bit levels. The scalp region can include shadows. "
                         "Per-frame signed and absolute differences against a threefold linear resolution. "
                         "Change compares consecutive frames on common pixels within each section. "
                         "Excess subtracts the reference change. Only near and far hold still. "
                         "GPU time covers the last draw. No appearance threshold is applied.")
    try:
        report["program_sha256"] = digest(exe)
        report["sources"] = {str(p.relative_to(ROOT)): digest(p) for p in SOURCES}
        if args.verify:
            need(prior["exit_status"] == 0 and prior["program_sha256"] == report["program_sha256"]
                 and prior["sources"] == report["sources"], "changed program, source or failed study")
        with ThreadPoolExecutor(max_workers=args.jobs) as workers:
            tasks = {key: workers.submit(subject, folder, exe, key, args.verify) for key in CASES}
            for key, task in tasks.items():
                try:
                    report["cases"][key] = task.result()
                except Exception as exc:
                    report["failures"][key] = str(exc) or type(exc).__name__
                    print(key, "failed", report["failures"][key], file=sys.stderr, flush=True)
        need(set(report["cases"]) == set(CASES), "incomplete hair sampling study")
        cases = list(report["cases"].values())
        runtime = cases[0]["takes"]["output"]["runtime"]
        need(all(c["takes"]["output"]["runtime"] == runtime for c in cases), "mixed renderers across heads")
        report["review_sha256"] = review_page(folder, report["cases"], args.verify)
        need(matches(exe, report["program_sha256"]) and all(matches(ROOT/k, h) for k, h in report["sources"].items()),
             "inputs changed during study")
        if args.verify:
            need(prior == dict(report, exit_status=0), "saved comparison differs")
        report["exit_status"] = 0
    except Exception as exc:
        report["error"] = str(exc) or type(exc).__name__
        print("sampling study failed.", report["error"], file=sys.stderr)
    finally:
        if not args.verify:
            store(path, report)
    return report["exit_status"]


if __name__ == "__main__":
    sys.exit(main())
