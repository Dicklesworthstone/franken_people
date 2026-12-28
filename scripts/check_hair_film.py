"""Measure a studio hair film against its own PNGs or verify an RGB archive.

A separate archive gets a byte-for-byte test. The original studio film keeps
its own result, even when the archive succeeds. Neither test judges the cut.
"""
import argparse
from hashlib import sha256
from hmac import compare_digest
from itertools import pairwise
import json
from pathlib import Path
import subprocess
import sys

import numpy as np

from body_views import renderer_sha256
from check_hair_span import additional_view, capture_width, check_aim
from check_hair_turn import need
from check_hairline import Groom, instant
from study_command import digest
from study_files import matches, read
from study_hair import CASES, CLIP, HEIGHT, check_film, checked_rgb


def blocks(rgb, size):
    """Integer channel sums, including any extra columns at the original pixel pitch."""
    width, height = size
    need(width % 8 == height % 8 == 0, "expected complete 8 by 8 blocks")
    pixels = np.frombuffer(rgb, dtype=np.uint8).reshape(height // 8, 8, width // 8, 8, 3)
    return pixels.sum(axis=(1, 3), dtype=np.int32)


def squared(a, b):
    # Each channel sum is at most 64 * 255. Accumulate squares in 64 bits.
    delta = a - b
    return int(np.sum(delta * delta, dtype=np.int64))


def moving_steps(originals, keys, fps):
    """Exclude holds from the scale, keeping every exposure in the error test."""
    arcs = [(a["time_s"], b["time_s"]) for a, b in pairwise(keys) if a["pose"] != b["pose"]]
    steps = [squared(a, b) for i, (a, b) in enumerate(pairwise(originals))
             if any(t <= i/fps and (i+1)/fps <= end for t, end in arcs)]
    need(steps and min(steps) > 0, "no measurable step during the turn")
    return steps


def compare(originals, steps, hashes, decoded, size, *, exact):
    """Read in presentation order. Pixel changes can cancel within one block."""
    smallest = min(steps)
    errors, changed, pixel_hashes = [], [], []
    for i, (a, expected, raw) in enumerate(zip(originals, hashes, decoded, strict=True)):
        actual = sha256(raw).hexdigest()
        pixel_hashes.append(actual)
        if not compare_digest(actual, expected):
            changed.append(i)
        errors.append(squared(a, blocks(raw, size)))

    def rms(n):
        return (n / originals[0].size) ** .5 / 64

    failures = [i for i, value in enumerate(errors) if 4 * value >= smallest]
    return dict(block_px=8, moving_steps=len(steps), minimum_step_rms_rgb8=rms(smallest),
                frame_rms_rgb8=[rms(e) for e in errors], over_or_at_half_step=failures,
                decoded_rgb_sha256=pixel_hashes, different_rgb=changed, require_identical=exact,
                exit_status=int(bool(failures or (exact and changed))))


def decode(path, count, size):
    args = ["ffmpeg", "-v", "error", "-nostdin", "-xerror", "-threads", "1", "-i", str(path),
            "-map", "0:v:0", "-fps_mode", "passthrough", "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]
    length = size[0] * size[1] * 3
    with subprocess.Popen(args, stdout=subprocess.PIPE) as proc:
        for i in range(count):
            data = proc.stdout.read(length)
            need(len(data) == length, f"short RGB frame at {i}")
            yield data
        need(not proc.stdout.read(1), "extra decoded frames")
        need(proc.wait(timeout=90) == 0, "RGB decode failed")


def encode(dest, path, fps, count):
    need(not path.exists() and not path.is_symlink(), f"archive path already exists: {path}")
    need(path.suffix.lower() == ".mp4", "choose a new .mp4 for the archive")
    args = ["ffmpeg", "-n", "-loglevel", "error", "-nostdin", "-xerror", "-threads", "1",
            "-framerate", str(fps), "-start_number", "0", "-i", "%05d.png", "-frames:v", str(count),
            "-an", "-c:v", "libx264rgb", "-qp", "0", "-preset", "medium", "-threads", "2",
            "-pix_fmt", "rgb24", "-movflags", "+faststart", str(path.absolute())]
    subprocess.run(args, cwd=dest, timeout=300, check=True)
    return args


def photographs(dest, meta, sequence, body, size, *, extra):
    eyes = []
    for name in ("eye.L", "eye.R"):
        joint, = [i for i in body.joints if body.nodes[i]["name"] == name]
        eyes.append(joint)
    rest = body.transforms(0, 0.)[eyes, :3, 3]
    frames, originals = [], []
    for i in range(len(meta["shots"])):
        row = additional_view(meta, sequence, True, i, float(body.times[-1]))
        name = f"{i:05}.png"
        need(row["file"] == name, "wrong photograph name")
        need(row["features"] == sequence["frames"][0]["features"], "changed active features")
        left, fraction = instant(body.times, row["time_s"])
        check_aim(row, True, rest, body.transforms(left, fraction)[eyes, :3, 3])
        if not extra:
            saved = sequence["frames"][i]
            need(all(saved[k] == v for k, v in row.items()), "frame does not match study")
        raw = checked_rgb(name, (dest/name).read_bytes(), row["sha256"], size=size)
        frames.append(dict(**row, left_key=left, fraction=fraction, rgb_sha256=sha256(raw).hexdigest()))
        originals.append(blocks(raw, size))
    return frames, originals


def measure(args, result):
    study = args.study
    report = study/"report.json"
    pins = {report: digest(report)}
    data = read(report)
    need(data["schema"] == "frankenpeople.hair-study/2" and data["exit_status"] == 0, "incomplete study")
    pins[CLIP] = data["sources"]["scripts/hair-turn.json"]
    need(matches(CLIP, pins[CLIP]), "changed turn script")
    case, = [c for c in data["cases"] if c["key"] == args.key]
    sequence = case["film"]
    model = data["exports"][args.key+"-warm"]
    need(model["file"] == args.key+"-warm.glb", "unexpected model path")
    head = study/model["file"]
    groom = Groom(head)
    need(compare_digest(groom.sha, model["sha256"]) and groom.meta["id"] == model["fit"], "changed head")
    pins[head] = groom.sha

    extra = args.capture is not None
    dest = args.capture if extra else study/args.key/"turn"
    capture, movie = dest/"capture.json", dest/"film.mp4"
    pins[capture], pins[movie] = digest(capture), digest(movie)
    if not extra:
        need(compare_digest(pins[capture], sequence["capture"])
             and compare_digest(pins[movie], sequence["video_sha256"]), "changed study film")
    meta = read(capture)
    need(compare_digest(meta["hashes"]["/person"], groom.sha), "wrong head")
    renderer = renderer_sha256(meta["hashes"])
    expected = args.renderer_sha256 if extra and args.renderer_sha256 else sequence["renderer"]
    result.update(study_sha256=pins[report], model_sha256=groom.sha, clip_sha256=pins[CLIP],
                  capture_sha256=pins[capture], renderer_sha256=renderer, study_renderer_sha256=sequence["renderer"])
    need(compare_digest(renderer, expected), "unexpected renderer")
    size = capture_width(meta["viewport"], extra=extra), HEIGHT
    film = meta["film"]
    fps, count = film["fps"], len(meta["shots"])
    need(film["video"] == movie.name and type(fps) is int and 1 <= fps <= 240 and count > 1, "invalid film")
    frames, originals = photographs(dest, meta, sequence, groom.model, size, extra=extra)
    steps = moving_steps(originals, read(CLIP)["keys"], fps)
    hashes = [row["rgb_sha256"] for row in frames]
    pins.update({dest/r["file"]: r["sha256"] for r in frames})
    result.update(size_px=size, fps=fps, frame_count=count, frames=frames)

    def inspect(path, exact):
        check_film(path.absolute(), count=count, fps=fps, size=size)
        decoded = decode(path.absolute(), count, size)
        info = compare(originals, steps, hashes, decoded, size, exact=exact)
        return dict(file=str(path), sha256=pins[path], **info)

    result["studio"] = inspect(movie, False)
    if not extra:
        need(all(result["studio"][k] == v for k, v in sequence["comparison"].items()),
             "film measurements do not match study")
    archive = args.archive or args.verify_archive
    if archive is not None:
        if args.archive:
            result["encoder"] = encode(dest, archive, fps, count)
        need(not movie.samefile(archive), "expected a separate archive")
        pins[archive] = digest(archive)
        result["archive"] = inspect(archive, True)
    need(all(matches(path, h) for path, h in pins.items()), "inputs or movies changed during comparison")
    result["exit_status"] = result[result["checked"]]["exit_status"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("study", type=Path)
    parser.add_argument("key", choices=[f"{s}-{age}" for s, age in CASES])
    parser.add_argument("--capture", type=Path, help="Additional zero-shutter film of this head")
    parser.add_argument("--renderer-sha256", help="Expected renderer digest for an additional capture")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--archive", type=Path, help="Make and check a new RGB H.264 copy from the PNGs")
    mode.add_argument("--verify-archive", type=Path, help="Check an existing RGB copy against the PNGs")
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions for the GLB and renderer readers")
    if args.renderer_sha256 is not None and args.capture is None:
        parser.error("--renderer-sha256 needs --capture")
    result = dict(exit_status=1, photographic_acceptance=False, script_sha256=digest(Path(__file__)),
                  command=sys.argv, checked="archive" if args.archive or args.verify_archive else "studio")
    try:
        measure(args, result)
    except (AssertionError, OSError, ValueError, KeyError, IndexError, TypeError, OverflowError,
            subprocess.SubprocessError) as err:
        result["error"] = str(err) or type(err).__name__
    print(json.dumps(result, indent=2, allow_nan=False))
    return result["exit_status"]


if __name__ == "__main__":
    sys.exit(main())
