"""Hold the living stand against force plate records of real people.

python3 scripts/check_standing.py PROGRAM OUT
python3 scripts/check_standing.py --people DATA

The first form makes 30 s of `stand` and `wait` for four adults and checks

- size, speed, area and frequencies of the sway below the feet, from `people loads`,
- the volume of the trunk against the breath, the feet, and the seam where the clip starts
  again, from the exported GLB,
- that the weight goes to each leg and back,
- and films the wait of each adult in the studio, beside its first frame held still and beside the
  difference of the two, brightened four times, so that a viewer sees what moves.

A frozen stand and one with twice the sway must both fail the sway test. OUT receives every
export and report.json. The run fails after a fault or when a part did not run.

The second form measures the records again: trials of eyes-open standing on a firm floor by
healthy young adults from Santos and Duarte 2016, https://physionet.org/content/hbedb/1.0.0/.
DATA holds BDSinfo.txt and the .hea and .dat files of those trials.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
import csv
from hashlib import sha256
import json
from pathlib import Path
import re
import subprocess
import sys

import numpy as np
from scipy.signal import butter, sosfiltfilt, welch

SECONDS, PLATE_FPS, FILM_FPS = 30, 50, 20
REPO = Path(__file__).resolve().parent.parent
# Percentiles 2.5, 25, 50, 75 and 97.5 of 141 trials of 47 people, 30 s each, by `measures`.
PEOPLE = {
    "sd_ahead_mm": (1.73, 2.51, 3.27, 4.25, 9.58),
    "sd_across_mm": (0.93, 1.58, 2.13, 2.97, 5.77),
    "speed_mm_s": (4.07, 5.65, 7.36, 9.64, 14.97),
    "area_mm2": (33.81, 76.76, 130.15, 201.45, 731.72),
    "half_power_ahead_hz": (0.05, 0.15, 0.20, 0.25, 0.40),
    "half_power_across_hz": (0.10, 0.15, 0.25, 0.35, 0.55),
    "most_power_ahead_hz": (0.33, 0.70, 0.95, 1.15, 1.50),
    "most_power_across_hz": (0.43, 0.70, 0.95, 1.20, 1.55),
}
ADULTS = {
    "man": "26y man 178cm 74kg", "woman": "26y woman 165cm 60kg",
    "heavy": "45y man 185cm 110kg", "slim": "20y woman 158cm 48kg",
}
LIMITS = {"breath": 0.05, "foot_mm": 0.1, "seam_mm": 0.01, "seam_steps": 2.0, "over": 0.75}


def measures(mm, fps):
    """Sway of a path in mm, forward and sideways, without the parts above 5 Hz."""
    path = sosfiltfilt(butter(2, 5, fs=fps, output="sos"), mm, axis=0)
    path = path - path.mean(axis=0)
    step = np.diff(path, axis=0) * fps
    hz, power = welch(path, fps, nperseg=20 * fps, noverlap=10 * fps, axis=0, detrend="linear")
    keep = (hz >= .05) & (hz <= 5)
    share = np.cumsum(power[keep], axis=0) / power[keep].sum(axis=0)
    below = lambda part, k: float(hz[keep][np.searchsorted(share[:, k], part)])
    sd = path.std(axis=0)
    return {
        "sd_ahead_mm": float(sd[0]), "sd_across_mm": float(sd[1]),
        "speed_mm_s": float(np.hypot(*step.T).mean()),
        # Ellipse that holds 95% of the points.
        "area_mm2": float(np.pi * 5.991 * np.sqrt(np.linalg.det(np.cov(path.T)))),
        "half_power_ahead_hz": below(.5, 0), "half_power_across_hz": below(.5, 1),
        "most_power_ahead_hz": below(.95, 0), "most_power_across_hz": below(.95, 1),
    }


def sway_faults(found):
    """Sizes belong to the middle half of the people, frequencies to the middle 95%."""
    out = []
    for name, value in found.items():
        low, high = PEOPLE[name][::4] if name.endswith("hz") else PEOPLE[name][1:4:2]
        if not low <= value <= high:
            out.append(f"{name} {value:.3g}, people {low:g} to {high:g}")
    return out


def run(program, *args):
    p = subprocess.run([str(program), *map(str, args), "--json"], capture_output=True, text=True, check=False)
    if p.returncode:
        raise SystemExit(f"{args} exits {p.returncode}: {p.stderr[-500:]}")
    return json.loads(p.stdout)["data"]


def plate(program, who, *motion):
    """Path of the pressure below the feet in mm, and the share of the left foot."""
    data = run(program, "loads", who, *motion, "--fps", PLATE_FPS, "--history")
    rows = data["loads"]["history"]
    path = 1000 * np.array([r["center_of_pressure_m"] for r in rows])
    # Forward is -Y, and the last sample repeats the first.
    return np.column_stack([-path[:, 1], path[:, 0]])[:-1], [r["left_share"] for r in rows], data


def film(path):
    """Breath, feet and seam of an exported clip."""
    from check_motion_surface import Export, volume
    clip = Export(path)
    names = clip.doc["meshes"][0]["extras"]["targetNames"]
    air = [names.index(n) for n in ("Ribs", "Belly")]
    (mesh, _), = clip.strengths
    weights = clip.channels[mesh, "weights"]
    litres = weights[:, air].sum(axis=1)
    soles = clip.skin(0, 0)[0][:, 1] < 0.004
    first, last, pace = clip.skin(0, 0)[0], None, None
    foot, gains, changes = 0., [], []
    # Where a clip that lost its last tenth would start again.
    cut, step = int(0.9 * len(clip.times)), clip.times[1] - clip.times[0]
    most = lambda a, b: float(1000 * np.linalg.norm(a - b, axis=1).max() / step)
    for i in range(len(clip.times)):
        full = clip.skin(i, 0)[0]
        if last is not None:
            before, pace = pace, full - last
            if before is None:
                start = pace
            else:
                changes.append(most(pace, before))
            if i == cut:
                early = most(start, pace)
        foot = max(foot, float(np.linalg.norm(full[soles] - first[soles], axis=1).max()))
        if litres[i] > 0.05 and i % 4 == 0:
            kept = weights[i].copy()
            weights[i, air] = 0
            empty = clip.skin(i, 0)[0]
            weights[i] = kept
            gains.append(1000 * (volume(full, clip.faces) - volume(empty, clip.faces)) / litres[i])
        last = full
    joints = clip.doc["skins"][0]["joints"]
    speed = {}
    for node in joints:
        q = clip.channels.get((node, "rotation"))
        if q is not None:
            turn = 2 * np.arccos(np.clip(np.abs(np.sum(q[1:] * q[:-1], axis=1)), 0, 1))
            speed[clip.doc["nodes"][node]["name"]] = float(np.degrees(turn.max() / step))
    fastest = dict(sorted(speed.items(), key=lambda v: -v[1])[:5])
    return {
        "fastest_joints_deg_s": fastest,
        "frames": len(clip.times), "points": len(first), "sole_points": int(soles.sum()),
        "litres": float(litres.max()), "breaths": int(np.sum((litres[1:-1] > litres[:-2]) & (litres[1:-1] >= litres[2:]))),
        "breath_ratio": [min(gains), max(gains)], "breath_frames": len(gains),
        "foot_mm": 1000 * foot,
        "seam_mm": 1000 * float(np.linalg.norm(last - first, axis=1).max()),
        # Change of speed from one step to the next: at the seam, typical, and with a tenth cut off.
        "seam_speed_mm_s": most(start, pace), "step_speed_mm_s": float(np.median(changes)), "cut_speed_mm_s": early,
    }


def person(job):
    program, out, name, seed = job
    who, faults = ADULTS[name], []
    result = {"request": who, "seed": seed}
    path, _, data = plate(program, who, "--motion", "stand", "--seed", seed)
    result["id"], result["sway"] = data["id"], measures(path, PLATE_FPS)
    # From the centre of pressure to the edge of the feet.
    result["least_margin_mm"] = 1000 * min(r["margin_m"] for r in data["loads"]["history"])
    faults += [f"stand: {f}" for f in sway_faults(result["sway"])]
    # The same stand frozen, and with twice the sway.
    for label, size in (("frozen", 0), ("double", 2)):
        keys = [{"time_s": t, "pose": {"angles_deg": {"left.abduct": 10, "right.abduct": 10}}} for t in (0, SECONDS)]
        file = out / f"{name}-{label}.json"
        file.write_text(json.dumps({"keys": keys, "alive": {"seed": seed, "sway": size}}), encoding="utf8")
        found = measures(plate(program, who, "--clip", file)[0], PLATE_FPS)
        result[label] = {"sway": found, "faults": sway_faults(found)}
        wrong = [f for f in result[label]["faults"] if f.startswith(("sd_", "speed", "area"))]
        if not wrong:
            faults.append(f"the sway test accepts a {label} stand")
    _, share, _ = plate(program, who, "--motion", "wait", "--seed", seed)
    result["left_share"] = [min(share), max(share)]
    if not (max(share) >= LIMITS["over"] and min(share) <= 1 - LIMITS["over"]):
        faults.append(f"wait: the left foot carries {min(share):.2f} to {max(share):.2f}")
    return name, {**result, "faults": faults}


def filmed(job):
    """Export one motion of one adult and look for faults in it."""
    program, out, name, seed, motion = job
    glb, faults = out / f"{name}-{motion}.glb", []
    run(program, "animate", ADULTS[name], "--motion", motion, "--seed", seed, "--fps", FILM_FPS, "--full-weights", "-o", glb)
    f = {**film(glb), "sha256": sha256(glb.read_bytes()).hexdigest()}
    if f["breath_frames"] < 50 or any(abs(r - 1) > LIMITS["breath"] for r in f["breath_ratio"]):
        faults.append(f"{motion}: the trunk grows by {f['breath_ratio']} of the breath in {f['breath_frames']} frames")
    for key in ("foot_mm", "seam_mm"):
        if not f[key] <= LIMITS[key]:
            faults.append(f"{motion}: {key} {f[key]:.3g}, limit {LIMITS[key]:g}")
    limit = LIMITS["seam_steps"] * f["step_speed_mm_s"]
    if not f["seam_speed_mm_s"] <= limit:
        faults.append(f"{motion}: speed jumps by {f['seam_speed_mm_s']:.3g} mm/s at the seam, usual steps by {f['step_speed_mm_s']:.3g}")
    if not f["cut_speed_mm_s"] > limit:
        faults.append(f"{motion}: the seam test accepts a clip that lost its end")
    return name, motion, f, faults


def video(job):
    """Film the wait of one adult, and put it beside its first frame held still and beside their
    difference, brightened four times. Needs node with the studio and ffmpeg."""
    out, name = job
    glb, frames, faults = out / f"{name}-wait.glb", out / f"{name}-film", []
    shot = subprocess.run(["node", str(REPO / "scripts" / "studio.mjs"), str(glb), "--capture", str(frames),
                           "--film", str(FILM_FPS), "--shots", "body:30:0:0", "--width", "480", "--height", "640"],
                          cwd=REPO, capture_output=True, text=True, check=False)
    pictures = sorted(frames.glob("[0-9][0-9][0-9][0-9][0-9].png"))
    if shot.returncode or len(pictures) < SECONDS * FILM_FPS:
        return name, None, [f"film: the studio made {len(pictures)} frames of the wait: {shot.stderr[-300:]}"]
    beside = out / f"{name}-beside-frozen.mp4"
    graph = ("[0:v]format=rgb24,split[moving][a];[1:v]format=rgb24,split[still][b];"
             "[a][b]blend=all_mode=difference,lutrgb=r=4*val:g=4*val:b=4*val[change];"
             "[moving][still][change]hstack=inputs=3,format=yuv420p[v]")
    made = subprocess.run(["ffmpeg", "-n", "-loglevel", "error", "-framerate", str(FILM_FPS), "-i", str(frames / "%05d.png"),
                           "-loop", "1", "-framerate", str(FILM_FPS), "-i", str(pictures[0]), "-filter_complex", graph,
                           "-map", "[v]", "-frames:v", str(len(pictures)), "-c:v", "libx264", "-crf", "18",
                           "-movflags", "+faststart", str(beside)], capture_output=True, text=True, check=False)
    if made.returncode or not beside.is_file():
        return name, None, [f"film: ffmpeg could not put the film beside the frozen frame: {made.stderr[-300:]}"]
    # How far the picture strays from the frozen frame, as the mean change of a pixel in 8-bit steps.
    from PIL import Image
    first = np.asarray(Image.open(pictures[0]).convert("RGB"), dtype=float)
    stray = [float(np.abs(np.asarray(Image.open(p).convert("RGB"), dtype=float) - first).mean()) for p in pictures[::FILM_FPS]]
    found = {"video": str(beside), "frames": len(pictures), "sha256": sha256(beside.read_bytes()).hexdigest(),
             "mean_change_each_second": stray}
    if max(stray) == 0:
        faults.append("film: no pixel changes in the wait")
    return name, found, faults


def people(folder):
    rows = {r["Trial"].strip(): r for r in csv.DictReader(
        (folder / "BDSinfo.txt").open(encoding="utf8", errors="replace"), delimiter="\t")}
    found = []
    for path in sorted(folder.glob("*.dat")):
        r = rows[path.stem]
        assert (r["Vision"], r["Surface"], r["AgeGroup"], r["Illness"]) == ("Open", "Firm", "Young", "No"), path
        head = path.with_suffix(".hea").read_text().splitlines()
        width, fps = int(head[0].split()[1]), int(head[0].split()[2])
        raw = np.fromfile(path, "<i4").reshape(-1, width).astype(float)
        signals = {}
        for k, line in enumerate(head[1:width + 1]):
            gain, base, unit = re.match(r"\S+ 32 ([\d.eE+-]+)\((-?\d+)\)/(\S+)", line).groups()
            signals[line.split()[-1]] = (raw[:, k] - int(base)) / float(gain) * {"cm": 10}.get(unit, 1)
        middle = slice(15 * fps, 45 * fps)
        found.append(measures(np.column_stack([signals["COPx"], signals["COPy"]])[middle], fps))
    print(len(found), "trials of", len({rows[p.stem]["Subject"] for p in folder.glob("*.dat")}), "people")
    wrong = 0
    for name, known in PEOPLE.items():
        now = np.percentile([f[name] for f in found], [2.5, 25, 50, 75, 97.5])
        same = np.allclose(now, known, atol=0.006)
        wrong += not same
        print(f"{name:22s}", " ".join(f"{v:8.2f}" for v in now), "" if same else "  differs from the table")
    raise SystemExit(bool(wrong))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--people", type=Path, metavar="DATA")
    parser.add_argument("program", type=Path, nargs="?", help="path to the trusted people executable")
    parser.add_argument("out", type=Path, nargs="?")
    args = parser.parse_args()
    if args.people:
        if args.program or args.out:
            parser.error("--people takes only DATA")
        return people(args.people)
    if not args.program or not args.out or not args.program.is_file():
        parser.error("expected a regular executable and a new output directory")
    program, out = args.program.resolve(strict=True), args.out
    digest = sha256(program.read_bytes()).hexdigest()
    version = run(program, "version")["version"]
    out.mkdir(parents=True, exist_ok=False)
    jobs = [(program, out, name, seed) for seed, name in enumerate(ADULTS, 1)]
    # Each worker decodes a complete 30 s clip and skins every vertex.
    # Keep the memory bound independent of the number of subjects.
    with ProcessPoolExecutor(2) as pool:
        stands = pool.map(person, jobs)
        films = pool.map(filmed, [(*job, motion) for job in jobs for motion in ("stand", "wait")])
        results = dict(stands)
        for name, motion, found, faults in films:
            results[name][motion] = found
            results[name]["faults"] += faults
        for name, found, faults in pool.map(video, [(out, name) for name in results]):
            results[name]["film"] = found
            results[name]["faults"] += faults
    faults = [f"{name}: {f}" for name, r in results.items() for f in r["faults"]]
    if results.keys() != ADULTS.keys():
        faults.append("a person is missing")
    if digest != sha256(program.read_bytes()).hexdigest():
        faults.append("the people executable changed during the study")
    report = {
        "replay": ["python3", *sys.argv],
        "program": f"people {version}", "program_sha256": digest,
        "limits": LIMITS, "people_percentiles": PEOPLE, "adults": results, "faults": faults, "exit": int(bool(faults)),
    }
    (out / "report.json").write_text(json.dumps(report, indent=1), encoding="utf8")
    for name, r in results.items():
        s, f = r["sway"], r["stand"]
        print(f"{name}: sway {s['sd_ahead_mm']:.2f} and {s['sd_across_mm']:.2f} mm, {s['speed_mm_s']:.1f} mm/s, {s['area_mm2']:.0f} mm²"
              f" | trunk {f['breath_ratio'][0]:.3f} to {f['breath_ratio'][1]:.3f} of {f['litres']:.2f} l, {f['breaths']} breaths"
              f" | feet {max(f['foot_mm'], r['wait']['foot_mm']):.4f} mm | left foot {r['left_share'][0]:.2f} to {r['left_share'][1]:.2f}")
        if r.get("film"):
            print(f"{name}: film beside a frozen frame, {r['film']['frames']} frames, {r['film']['video']}")
    print(f"{len(faults)} faults for {len(results)} adults. Report: {out / 'report.json'}")
    for f in faults:
        print("FAULT", f)
    raise SystemExit(bool(faults))


if __name__ == "__main__":
    main()
