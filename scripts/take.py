"""Film the same ten seconds of one person with any program, and set them beside an earlier take.

python3 scripts/take.py PROGRAM OUT [--beside EARLIER_OUT] [--who "26y woman 165cm 60kg"] [--fps 24] [--photo 64]

A woman turns her head and meets the camera, moves her weight, walks three steps, and shows her face
and a hand. It is a rehearsal: it shows what looks wrong and grants nothing. OUT must be new. It
receives the clips, every frame, take.mp4 and report.json. With an earlier take it also gets
beside.mp4, the earlier one on the left.

Each picture sums --photo frames, as a still does, so hair, shadows and reflected light come out as
they do in a photograph. --photo 0 films in real time instead: about ten times faster, with stripes
in the hair and blotches in the shadows, so judge only motion by it.

The run fails when

- a segment is missing, or has too few or too many frames,
- a frame is dropped, or two frames in a row are the same picture,
- shadows, room light or skin scattering were asked for and did not run,
- a standing foot drifts by 2 mm, or a walking one slips faster than a tenth of the walking speed,
- the video holds another number of frames,
- the same program and settings gave other pictures in the earlier take.

A program too old for a part films what it can, and the report names what is missing. Needs what
scripts/studio.mjs needs, and ffmpeg.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import math
import os
from pathlib import Path
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]
SIZE = (720, 1080)
PHOTO = 64
DRIFT_M, SLIP = .002, .1
# Seconds of the five parts, in order.
PARTS = {"turn": 2.5, "weight": 2.5, "walk": 2., "portrait": 1.5, "hand": 1.5}
# What no program can do yet.
ALWAYS = ["a step while turning", "clothing", "hair that feels the motion"]


def ask(program, *args):
    p = subprocess.run([str(program), *map(str, args), "--json"], capture_output=True, text=True, check=False)
    if p.returncode:
        return None, json.loads(p.stderr)["error"]["message"] if p.stderr.startswith("{") else p.stderr[-300:]
    return json.loads(p.stdout)["data"], None


def turning(pose, own):
    """Keys of a person who looks away, moves the eyes first and then turns the head to the camera."""
    def at(time_s, **angles):
        return {"time_s": time_s, "pose": {**pose, "angles_deg": {**pose["angles_deg"], **angles}}}
    away = {"gaze": -48., "twist": -14.}
    return {**own, "keys": [at(0., **away), at(.8, **away), at(.95, **away, eyes=24.), at(1.7, eyes=0.), at(PARTS["turn"])]}


def clips(program, who, out):
    """Export the clips. Returns the file, report and start of each part, and what is missing."""
    missing, made = [], {}
    detail = ("--detail", "person", "--fps", 24)

    def export(name, *args):
        data, error = ask(program, "animate", who, *args, *detail, "-o", out / f"{name}.glb")
        made[name] = {"motion": data and data["motion"], "gait": data and data.get("gait"), "error": error}
        return data

    still = out / "still.json"
    data, _ = ask(program, "animate", who, "--motion", "stand", "--seconds", 3, "-o", still)
    if data:
        clip = json.loads(still.read_text(encoding="utf8"))["clip"]
        pose = clip["keys"][0]["pose"]
        own = {k: clip[k] for k in ("alive", "look") if k in clip}
    else:
        missing.append("a stand that sways and breathes")
        pose, own = {"angles_deg": {f"{s}.{k}": v for s in ("left", "right") for k, v in (("abduct", 10.), ("elbow", 12.))}}, {}
    walk = ("--motion", "walk", "--seconds", PARTS["walk"])
    if "look" in own:
        walk += ("--look", 1)
    else:
        missing.append("eyes that move and blink")
    turn = out / "turn.json"
    turn.write_text(json.dumps(turning(pose, own)), encoding="utf8")
    wait = ("--motion", "wait", "--seed", 1)
    if not data:
        rest = out / "rest.json"
        rest.write_text(json.dumps({"keys": [{"time_s": t, "pose": pose} for t in (0., 30.)]}), encoding="utf8")
        wait = ("--clip", rest)
        missing.append("a change from one leg to the other")
    with ThreadPoolExecutor(3) as pool:
        jobs = [pool.submit(export, *job) for job in (("turn", "--clip", turn), ("wait", *wait), ("walk", *walk))]
        for job in jobs:
            job.result()
    return made, missing + ALWAYS


def moments(out):
    """When the pelvis moves furthest in the waiting clip, and when a blink comes alone."""
    import numpy as np
    from check_motion_surface import Export
    clip = Export(out / "wait.glb", shared_meshes=("face", "pinna_L", "pinna_R"))
    root = clip.joints[0]
    move = clip.channels.get((root, "translation"))
    if move is None or len(move) != len(clip.times):
        return 0., 0.
    span = round(PARTS["weight"] * 24)
    far = np.linalg.norm(move[span:] - move[:-span], axis=1)
    weight = float(clip.times[int(far.argmax())]) if far.max() > .005 else 0.
    blink = 0.
    for mesh, _ in clip.strengths:
        names = clip.doc["meshes"][mesh].get("extras", {}).get("targetNames", [])
        values = clip.channels.get((mesh, "weights"))
        if values is not None and "left.lid_close" in names:
            shut = values[:, names.index("left.lid_close")] > .9
            starts = [float(t) for t in clip.times[np.flatnonzero(shut[1:] & ~shut[:-1]) + 1]]
            # The portrait shows .5 s before it and the rest after it.
            alone = [t for t in starts if .5 <= t <= clip.times[-1] - PARTS["portrait"]
                     and not any(u != t and -.8 < u - t < PARTS["portrait"] - .4 for u in starts)]
            blink = alone[0] - .5 if alone else 0.
    # Whole frames, so that the film samples the keys.
    return round(weight * 24) / 24, round(blink * 24) / 24


def film(out, name, glb, shots, fps, photo):
    """Render one part. The frames land in OUT/NAME."""
    started = time.time()
    p = subprocess.run(["node", "scripts/studio.mjs", str(out / glb), "--capture", str(out / name), "--film", str(fps),
                        "--shots", shots, "--width", str(SIZE[0]), "--height", str(SIZE[1]), "--light", "window",
                        *(["--photo", str(photo)] if photo else [])],
                       cwd=ROOT, capture_output=True, text=True, check=False)
    record = out / name / "capture.json"
    if not record.exists():
        return {"error": (p.stderr or p.stdout)[-600:], "command": shots}
    found = json.loads(record.read_text(encoding="utf8"))
    return {
        "clip": glb, "shots": shots, "exit": p.returncode, "seconds_to_film": time.time() - started, "warnings": found["warnings"],
        "frames": [{"sha256": s["sha256"], "time_s": s["result"]["time"], "missing": s["result"]["executed"]["missing"]} for s in found["shots"]],
    }


def faults(report):
    """Everything wrong with a take, from its report alone."""
    out, fps = [], report["fps"]
    for name, seconds in PARTS.items():
        part = report["parts"].get(name)
        if not part or "error" in part:
            out.append(f"{name}: missing. {(part or {}).get('error', '')}".strip())
            continue
        frames, due = part["frames"], round(seconds * fps)
        if len(frames) != due:
            out.append(f"{name}: {len(frames)} frames, expected {due}")
        for i, (a, b) in enumerate(zip(frames, frames[1:]), 1):
            if abs(b["time_s"] - a["time_s"] - 1 / fps) > 1e-6:
                out.append(f"{name}: frame {i} comes {b['time_s'] - a['time_s']:.3f} s after the last")
            if a["sha256"] == b["sha256"]:
                out.append(f"{name}: frame {i} repeats the last picture")
        lost = sorted({m for f in frames for m in f["missing"]})
        if lost:
            out.append(f"{name}: did not run: {', '.join(lost)}")
    for name, clip in report["clips"].items():
        if clip["error"]:
            out.append(f"clip {name}: {clip['error']}")
        elif name == "walk":
            slip, limit = clip["motion"]["peak_contact_slip_m_s"], SLIP * clip["gait"]["speed_m_s"]
            if not slip < limit:
                out.append(f"walk: a foot on the ground slips at {slip:.3f} m/s, limit {limit:.3f}")
        else:
            for side in ("left", "right"):
                drift = clip["motion"][f"peak_{side}_foot_drift_m"]
                if not drift < DRIFT_M:
                    out.append(f"{name}: the {side} foot drifts by {1000 * drift:.1f} mm")
    held, due = report["video_frames"], sum(round(s * fps) for s in PARTS.values())
    if held != due:
        out.append(f"the video holds {held} of {due} frames")
    return out


def pictures(report):
    return [f["sha256"] for name in PARTS for f in report["parts"].get(name, {}).get("frames", [])]


def difference(old, new, out_old, out_new, fps):
    """Mean difference of every tenth picture per part, from 0 to 255, and the share of equal pictures."""
    import numpy as np
    from PIL import Image
    found = {}
    for name, seconds in PARTS.items():
        apart = []
        for i in range(0, round(seconds * fps), 10):
            pair = [folder / name / f"{i:05d}.png" for folder in (out_old, out_new)]
            if all(p.exists() for p in pair):
                a, b = (np.asarray(Image.open(p).convert("RGB"), dtype=float) for p in pair)
                if a.shape == b.shape:
                    apart.append(float(np.abs(a - b).mean()))
        found[name] = max(apart) if apart else None
    a, b = pictures(old), pictures(new)
    return {"largest_mean_difference": found, "equal_pictures": sum(x == y for x, y in zip(a, b)), "pictures": len(b)}


def revision(folder):
    """Commit of a checkout, and whether a tracked file differs from it."""
    git = lambda *args: subprocess.run(["git", "-C", str(folder), *args], capture_output=True, text=True, check=False).stdout.strip()
    return {"revision": git("rev-parse", "HEAD"), "changed": bool(git("status", "--porcelain", "--untracked-files=no"))}


def same_input(a, b):
    keys = ("program_sha256", "who", "fps", "size", "photo", "renderer")
    return all(a.get(k) == b.get(k) for k in keys)


def join(out, fps):
    """One video of all parts. Returns the number of frames in it."""
    names = [out / name / f"{i:05d}.png" for name, s in PARTS.items() for i in range(round(s * fps))]
    listing = out / "frames.txt"
    listing.write_text("".join(f"file '{p}'\nduration {1 / fps:.9f}\n" for p in names if p.exists()), encoding="utf8")
    video = out / "take.mp4"
    subprocess.run(["ffmpeg", "-n", "-v", "error", "-f", "concat", "-safe", "0", "-i", str(listing), "-r", str(fps), "-fps_mode", "cfr",
                    "-c:v", "libx264", "-crf", "16", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(video)], check=False)
    p = subprocess.run(["ffprobe", "-v", "error", "-count_packets", "-select_streams", "v", "-show_entries", "stream=nb_read_packets",
                        "-of", "csv=p=0", str(video)], capture_output=True, text=True, check=False)
    return int(p.stdout or 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("program", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--beside", type=Path)
    parser.add_argument("--who", default="26y woman 165cm 60kg")
    parser.add_argument("--fps", type=int, default=24)
    parser.add_argument("--photo", type=int, default=PHOTO,
                        help="frames summed into each picture, 16 to 16384 as scripts/studio.mjs takes, 0 for real time")
    args = parser.parse_args()
    if args.photo != 0 and not 16 <= args.photo <= 16384:
        parser.error("--photo takes 0, or 16 to 16384 frames as scripts/studio.mjs does")
    started, out, fps = time.time(), args.out.resolve(), args.fps
    program = args.program.resolve(strict=True)
    earlier = args.beside and json.loads((args.beside / "report.json").read_text(encoding="utf8"))
    out.mkdir(parents=True)
    made, missing = clips(program, args.who, out)
    weight, blink = moments(out)
    s = lambda *shots: ",".join(f"{view}:{turn}:{rise}:{at:.6f}" for view, turn, rise, at in shots)
    plan = {
        "turn": ("turn.glb", s(("body", 0, 2, 0), ("bust", 0, 0, PARTS["turn"]))),
        "weight": ("wait.glb", s(("body", 12, 3, weight), ("body", 20, 3, weight + PARTS["weight"]))),
        "walk": ("walk.glb", s(("body", 40, 4, 0), ("body", 22, 4, PARTS["walk"]))),
        "portrait": ("wait.glb", s(("portrait", 14, 0, blink), ("close", 6, 0, blink + PARTS["portrait"]))),
        "hand": ("wait.glb", s(("hand", 62, 6, weight), ("hand", 38, 6, weight + PARTS["hand"]))),
    }
    # The five share one graphics card.
    with ThreadPoolExecutor(3) as pool:
        jobs = {name: pool.submit(film, out, name, glb, shots, fps, args.photo) for name, (glb, shots) in plan.items()}
        parts = {name: job.result() for name, job in jobs.items()}
    version, _ = ask(program, "version")
    renderer = {}
    for name in plan:
        record = out / name / "capture.json"
        if record.exists():
            renderer = json.loads(record.read_text(encoding="utf8"))
            renderer = {"browser": renderer["version"], "files": {k: v for k, v in renderer["hashes"].items() if k != "/person"}}
            break
    report = {
        "replay": ["python3", "scripts/take.py", str(args.program), str(args.out), *(["--beside", str(args.beside)] if args.beside else []),
                   "--who", args.who, "--fps", str(fps), "--photo", str(args.photo)],
        "version": version, "program_sha256": sha256(program.read_bytes()).hexdigest(), "who": args.who, "fps": fps, "size": SIZE,
        "photo": args.photo,
        "limits": {"drift_m": DRIFT_M, "slip_share_of_speed": SLIP}, "missing": missing, "clips": made, "parts": parts,
        "renderer": renderer, "video_frames": join(out, fps),
        "scripts": revision(ROOT), "franken_threed": revision(os.environ.get("FRANKEN_THREED") or ROOT.parent / "franken_threed"),
    }
    report["faults"] = faults(report)
    if earlier:
        report["beside"] = found = difference(earlier, report, args.beside, out, fps)
        if same_input(earlier, report) and found["equal_pictures"] != found["pictures"]:
            report["faults"].append(f"the same program gave {found['pictures'] - found['equal_pictures']} other pictures than before")
        subprocess.run(["ffmpeg", "-n", "-v", "error", "-i", str((args.beside / "take.mp4").resolve()), "-i", str(out / "take.mp4"),
                        "-filter_complex", "[0][1]hstack=shortest=1", "-c:v", "libx264", "-crf", "18", "-pix_fmt", "yuv420p",
                        str(out / "beside.mp4")], check=False)
    report["seconds"], report["exit"] = time.time() - started, int(bool(report["faults"]))
    (out / "report.json").write_text(json.dumps(report, indent=1), encoding="utf8")
    for name, part in parts.items():
        print(f"{name}: {len(part.get('frames', []))} frames in {part.get('seconds_to_film', math.nan):.0f} s")
    if earlier:
        print("largest mean difference to the earlier take:", {k: v and round(v, 1) for k, v in found["largest_mean_difference"].items()})
    print("missing:", "; ".join(missing))
    print(f"{len(report['faults'])} faults in {report['seconds']:.0f} s. Video: {out / 'take.mp4'}")
    for f in report["faults"]:
        print("FAULT", f)
    raise SystemExit(report["exit"])


if __name__ == "__main__":
    main()
