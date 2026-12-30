"""Measure changes in one studio film, in specified rectangles of the delivered image.

Use --static for a locked camera and subject. Otherwise reject an adjacent repeated
picture in either the original PNGs or the decoded film. The temporal residual is a
diagnostic. Occlusion, acceleration and real lighting changes also contribute to it.
"""
import argparse
from hashlib import sha256
import json
from math import isclose, isfinite
from pathlib import Path
import subprocess

import numpy as np

from check_hair_film import decode
from study_hair import check_timeline, checked_rgb


def need(ok, message):
    if not ok:
        raise ValueError(message)


def regions(specs, width, height):
    boxes = {"frame": (0, 0, width, height)}
    for arg in specs:
        name, _, coordinates = arg.partition("=")
        x, y, w, h = map(int, coordinates.split(","))
        need(name and name not in boxes, f"missing or repeated region name {name!r}")
        need(x >= 0 and y >= 0 and x + w <= width and y + h <= height
             and w >= 8 and h >= 8, f"invalid region {arg}")
        boxes[name] = (x, y, w, h)
    return boxes


def luma(rgb):
    """Luma of the encoded channels, in 8-bit levels."""
    return np.einsum("ijk,k->ij", rgb, np.array([.2126, .7152, .0722], dtype=np.float32))


def rms(data):
    return float(np.sqrt(np.mean(np.square(data, dtype=np.float32), dtype=np.float64)))


def patches(a):
    return np.lib.stride_tricks.sliding_window_view(a, (8, 8))


def cells(image, scale):
    """Average each complete cell in an eight-pixel patch without a sampling offset."""
    if scale == 1:
        return patches(image)
    part = np.lib.stride_tricks.sliding_window_view(image, (scale, scale))
    mean = part.mean(axis=(-1, -2))
    n = 9 - scale
    return np.lib.stride_tricks.sliding_window_view(mean, (n, n))[:, :, ::scale, ::scale]


def motion(previous, middle, following):
    """Estimate symmetric block motion from contrast, ignoring mean brightness.

    Use the centre frame's *structure* to stay on the subject. Otherwise a
    block on a narrow finger could minimize error by matching two pieces of
    background. Do not use a patch's mean level to choose a displacement.
    """
    height, width = previous.shape
    y, x = np.mgrid[height % 8 // 2:height - 7:8, width % 8 // 2:width - 7:8]
    y, x = y.ravel(), x.ravel()
    dy, dx = np.zeros_like(y), np.zeros_like(x)
    room_y, room_x = np.minimum(y, height - 8 - y), np.minimum(x, width - 8 - x)
    # Coarse structure seeds the finer search. Prefer the least
    # displacement when several patches have the same contrast.
    for scale in (4, 2, 1):
        before, after = cells(previous, scale), cells(following, scale)
        here = cells(middle, scale)[y, x]
        at_y, at_x = dy.copy(), dx.copy()
        costs = np.full(len(y), np.inf)
        for sy, sx in ((0, 0), (0, -1), (0, 1), (-1, 0), (1, 0),
                       (-1, -1), (-1, 1), (1, -1), (1, 1)):
            v, u = at_y + scale * sy, at_x + scale * sx
            k = np.flatnonzero((abs(v) <= room_y) & (abs(u) <= room_x))
            first = before[y[k] - v[k], x[k] - u[k]] - here[k]
            second = after[y[k] + v[k], x[k] + u[k]] - here[k]
            score = first.var(axis=(1, 2)) + second.var(axis=(1, 2))
            better = (score < costs[k]) | ((score == costs[k]) &
                                           (v[k]**2 + u[k]**2 < dy[k]**2 + dx[k]**2))
            chosen = k[better]
            dy[chosen], dx[chosen], costs[chosen] = v[chosen], u[chosen], score[better]
    a = before[y - dy, x - dx]
    b = after[y + dy, x + dx]
    return x, y, dx, dy, a, b


def temporal(a, middle, b, boxes):
    """Report the pixel and patch-mean residual, plus the disagreement of the two predictors."""
    x, y, dx, dy, left, right = motion(a, middle, b)
    centre = patches(middle)[y, x]
    error = centre - (left + right) * .5
    fixed = centre - (patches(a)[y, x] + patches(b)[y, x]) * .5
    results = {}
    for name, (x0, y0, w, h) in boxes.items():
        k = (x0 <= x+4) & (x+4 < x0+w) & (y0 <= y+4) & (y+4 < y0+h)
        need(k.any(), f"no block centres in {name}")
        results[name] = dict(blocks=int(k.sum()), fixed_y8=rms(fixed[k]), residual_y8=rms(error[k]),
                             block_y8=rms(error[k].mean(axis=(1, 2))),
                             endpoints_y8=rms(right[k] - left[k]),
                             motion_px=rms(np.hypot(dx[k], dy[k])))
    return results


def compare(previous, current, boxes):
    delta = current.astype(np.int16) - previous
    return {name: rms(delta[y:y+h, x:x+w]) for name, (x, y, w, h) in boxes.items()}


def timeline(path, count, fps, size):
    fields = "frame=best_effort_timestamp,width,height:stream=time_base,duration_ts,codec_type"
    result = subprocess.run(["ffprobe", "-v", "error", "-show_entries", fields,
                             "-of", "json", str(path)], check=True, capture_output=True, timeout=90)
    need(not result.stderr, f"film decode error in {path}")
    check_timeline(json.loads(result.stdout), count=count, fps=fps, size=size)


def check_manifest(record, fps, seconds):
    film, shots = record["film"], record["shots"]
    count = round(fps * seconds)
    need(count >= 3 and film["fps"] == fps and len(shots) == film["count"] == count
         and isclose(film["end"] - film["start"], seconds, abs_tol=1e-8), "wrong rate or frame count")
    need(film["video"] == "film.mp4", "missing video")
    need(isinstance(film["shutter"], (float, int)) and 0 <= film["shutter"] <= 360,
         "expected a photograph with a valid shutter angle")
    last = 0
    for loss in film.get("recoveries", []):
        i = loss["frame"]
        need(type(i) is int and last < i < count, "bad restart frame")
        need(loss["time"] == shots[i]["shot"]["time"]
             and loss["repeat"] == shots[i-1]["file"] and loss["sha256"] == shots[i-1]["sha256"]
             and "_DEVICE_LOST" in loss["reason"], f"inconsistent restart at {i}")
        last = i
    for i, shot in enumerate(shots):
        r = shot["result"]
        need(shot["file"] == f"{i:05d}.png", f"missing frame {i}")
        expected = film["start"] + i/fps
        for actual in (shot["shot"]["time"], r["time"]):
            need(abs(actual - expected) < 1e-7, f"wrong capture time at {i}")
        need(abs(shot["shot"]["open"] - film["shutter"] / (360 * fps)) < 1e-7,
             f"wrong shutter interval at {i}")
        ran = r["executed"]
        need(ran["features"] and all(not f["requested"] or f["ran"] for f in ran["features"].values())
             and not r["errors"] and not ran["missing"], f"incomplete render at {i}")
        need(isfinite(r["taken"]["seconds"]) and r["taken"]["seconds"] > 0, f"missing render time at {i}")


def statistics(values, start=1):
    return dict(mean=float(np.mean(values)), p95=float(np.percentile(values, 95)),
                peak=float(max(values)), peak_index=start + int(np.argmax(values)))


def changes(last, now, moving, frame, failures):
    for name, then in last.items():
        if moving and now[name] == then:
            failures.append(f"repeated {name} at {frame}")


def study(directory, fps, seconds, specs, static):
    raw = (directory / "capture.json").read_bytes()
    record = json.loads(raw)
    check_manifest(record, fps, seconds)
    restarts = record["film"].get("recoveries", [])
    for loss in restarts:
        receipt = directory / f"device-loss-{loss['frame']}.json"
        need(json.loads(receipt.read_bytes()) == loss, f"inconsistent device log {receipt}")
    width, height = (record["viewport"][k] for k in ("width", "height"))
    need(width >= 8 and height >= 8 and not (width % 2 or height % 2), "expected an even, uncropped frame")
    size, count = (width, height), len(record["shots"])
    boxes = regions(specs, width, height)
    path = directory / "film.mp4"
    timeline(path, count, fps, size)
    frames, failures = [], []
    old = last = previous = hashes = None
    for i, (item, decoded) in enumerate(zip(record["shots"], decode(path, count, size), strict=True)):
        name = item["file"]
        pixels = checked_rgb(name, (directory / name).read_bytes(), item["sha256"], size=size)
        now = {"original": sha256(pixels).hexdigest(), "video": sha256(decoded).hexdigest()}
        result = item["result"]
        row = dict(index=i, time_s=result["time"], render_s=result["taken"]["seconds"],
                   features=result["executed"]["features"], rgb_sha256=now)
        if "gpuSpanMs" in result["taken"]:
            row["gpu_span_ms"] = result["taken"]["gpuSpanMs"]
        rgb = np.frombuffer(pixels, dtype=np.uint8).reshape(height, width, 3)
        current = luma(rgb)
        if hashes is not None:
            changes(hashes, now, not static, i, failures)
            row["change_rgb8"] = compare(previous, rgb, boxes)
            if static:
                for key, value in row["change_rgb8"].items():
                    if value >= 1:
                        failures.append(f"static change in {key} at {i} is {value:.4f} levels RMS")
        if old is not None:
            frames[-1]["temporal"] = temporal(old, last, current, boxes)
        frames.append(row)
        previous, hashes = rgb, now
        old, last = last, current
    summary = {}
    for name, box in boxes.items():
        samples = [r["temporal"][name] for r in frames[1:-1]]
        summary[name] = dict(xywh=box, blocks=samples[0]["blocks"],
                             change_rgb8=statistics([r["change_rgb8"][name] for r in frames[1:]]),
                             **{k: statistics([s[k] for s in samples])
                                for k in ("fixed_y8", "residual_y8", "block_y8", "endpoints_y8", "motion_px")})
    return dict(directory=str(directory), fps=fps, seconds=seconds, static=static, count=count,
                manifest_sha256=sha256(raw).hexdigest(), video_sha256=sha256(path.read_bytes()).hexdigest(),
                render_s=statistics([r["render_s"] for r in frames], start=0), regions=summary,
                frames=frames, recoveries=restarts, failures=failures, passed=not failures)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("--fps", type=int, required=True)
    parser.add_argument("--seconds", type=float, required=True)
    parser.add_argument("--region", action="append", default=[], metavar="NAME=X,Y,W,H")
    parser.add_argument("--static", action="store_true")
    args = parser.parse_args()
    try:
        need(args.fps > 0 and isfinite(args.seconds) and args.seconds > 0, "expected positive rate and duration")
        result = study(args.directory, args.fps, args.seconds, args.region, args.static)
    except (OSError, ValueError, TypeError, KeyError, IndexError, OverflowError, subprocess.SubprocessError) as exc:
        result = dict(directory=str(args.directory), passed=False, failures=[str(exc)])
    print(json.dumps(result, allow_nan=False))
    return int(not result["passed"])


if __name__ == "__main__":
    raise SystemExit(main())
