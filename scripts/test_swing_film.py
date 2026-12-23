"""Independently replay a hand-pass review on the supplied GLB and source chart.

python3 scripts/test_swing_film.py walk.glb REVIEW [--solid PATH]
Requires NumPy, ffmpeg and ffprobe. Retain the printed JSON alongside the review.
"""
import argparse
from copy import deepcopy
from hashlib import sha256
from hmac import compare_digest
import json
import math
from pathlib import Path
import subprocess
import sys
from time import perf_counter

import numpy as np

from body_views import renderer_sha256
from check_swing import Chart, Export, measure
from test_hand_film import cameras, check
from test_swing import check_sample


def load(path, expected=None):
    raw = path.read_bytes()
    if expected is not None:
        assert compare_digest(sha256(raw).hexdigest(), expected), path
    try:
        return json.loads(raw)
    except ValueError as error:
        raise ValueError(f"{path}: {error}") from error


def reject(label, test, rejected):
    try:
        test()
    except (AssertionError, ValueError, KeyError):
        rejected.append(label)
    else:
        raise AssertionError(f"accepted {label}")


def check_order(source, decoded):
    """Each decoded luma plane must match its own raw frame best."""
    assert len(decoded) == len(source) and len(source) > 1
    residual = []
    for i, frame in enumerate(decoded):
        diff = np.abs(source-frame).mean(axis=(1, 2))
        assert diff[i] < 4. and diff[i] < np.delete(diff, i).min(), f"wrong picture at frame {i}"
        residual.append(float(diff[i]))
    return max(residual)


def movie(folder, frames, record, fps, start, rejected):
    video = folder/"film.mp4"
    assert compare_digest(sha256(video.read_bytes()).hexdigest(), record["video_sha256"])
    times = subprocess.check_output([
        "ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries",
        "frame=best_effort_timestamp_time,width,height", "-of", "csv=p=0", str(video)], timeout=90)
    pts = []
    for line in times.decode().splitlines():
        if line:
            t, w, h, *_ = line.split(",")
            assert (int(w), int(h)) == (672, 624)
            pts.append(float(t))
    assert len(pts) == len(frames) == len(record["frames"])
    observed = []
    for i, (time, row, shot) in enumerate(zip(pts, record["frames"], frames, strict=True)):
        player = shot["result"]["optical"]["tracking"]["sampleTime"]
        observed.append(player)
        assert abs(time-i/fps) < 1e-6 and row["decoded_s"] == time
        assert abs(start+time-player) < 1e-6, "presentation time drift"

    def luminance(pattern, filters):
        raw = subprocess.check_output([
            "ffmpeg", "-v", "error", "-threads", "2", "-i", str(folder/pattern),
            "-vf", filters+"extractplanes=y", "-fps_mode", "passthrough",
            "-threads", "1", "-f", "rawvideo", "pipe:"], timeout=120)
        return np.frombuffer(raw, dtype=np.uint8).reshape(len(pts), 624, 672).astype(np.int16)

    decoded = luminance("film.mp4", "")
    raw = luminance("%05d.png", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,")
    error = check_order(raw, decoded)
    reject("dropped frame", lambda: check_order(raw, decoded[:-1]), rejected)
    reject("exchanged frames", lambda: check_order(raw, decoded[::-1]), rejected)
    reject("same duration, wrong pictures", lambda: check_order(raw, np.roll(decoded, 1, axis=0)), rejected)
    repeat = decoded.copy()
    repeat[1] = repeat[0]
    reject("repeated frame", lambda: check_order(raw, repeat), rejected)
    predicted = [start+time for time in pts]
    offset = max(abs(a-b) for a, b in zip(predicted, observed, strict=True))
    return dict(presentation_s=pts, predicted_source_s=predicted, observed_source_s=observed,
                max_offset_s=offset, frames=len(pts), max_mean_luma_error=error)


def observable(points, faces, eye, site):
    """Test both windings, including a foreground triangle from another body part."""
    # Möller–Trumbore against the entire exported mesh. The site can be
    # on an edge. Omit the final micron at the measured endpoint.
    direction = site-eye
    a, b, c = (points[ids] for ids in faces.T)
    edge = b-a
    p = np.cross(direction, c-a)
    dot = lambda x, y: np.einsum("ij,ij->i", x, y)
    det = dot(edge, p)
    use = np.abs(det) > 1.e-18
    u = dot(eye-a[use], p[use])/det[use]
    live = np.flatnonzero(use)[(u >= -1e-9) & (u <= 1.+1e-9)]
    q = np.cross(eye-a[live], edge[live])
    v = (q @ direction)/det[live]
    u = dot(eye-a[live], p[live])/det[live]
    t = dot(c[live]-a[live], q)/det[live]
    hit = (v >= -1e-9) & (u+v <= 1.+1e-9) & (t > 0.) & (t < 1.-1e-6/math.dist(eye, site))
    assert not hit.any(), "foreground blocks measured point"


def project(projection, view, sites):
    clip = np.column_stack((sites, np.ones(len(sites)))) @ (projection @ view).T
    assert (clip[:, 3] > 0).all(), "behind camera"
    ndc = clip[:, :3]/clip[:, 3, None]
    assert (np.abs(ndc[:, :2]) < 1.).all() and ((ndc[:, 2] > 0.) & (ndc[:, 2] < 1.)).all(), "clipped"
    pixels = (ndc[:, :2]*[1., -1.]+1.)*[336., 312.]
    assert math.dist(*pixels) >= 1., "subpixel separation"
    return pixels.tolist()


def camera(model, height, result, side, event, t):
    recipe = event["camera"]
    view = recipe["view"]
    stem, suffix = view.split(".")
    assert suffix == side[0].upper() and result["view"] == view
    bone, size = {"hand": ("finger3-1", .174), "thumb": ("finger1-3", .044),
                  "fingertip": ("finger3-3", .052)}[stem]
    optical = result["optical"]
    actual = optical["tracking"]
    joint = bone+"."+suffix
    assert joint == actual["joint"] == recipe["joint"]
    index, = [i for i, node in enumerate(model.nodes) if node.get("name") == joint]
    k = int(np.searchsorted(model.times, t, side="right"))-1
    assert 0 <= k < len(model.times)-1
    f = (t-model.times[k])/(model.times[k+1]-model.times[k])
    focus = model.transforms(k, f)[index, :3, 3]
    a, e = recipe["azimuth_rad"], recipe["elevation_rad"]
    back = np.array([math.sin(a)*math.cos(e), math.sin(e), math.cos(a)*math.cos(e)])
    right = np.array([math.cos(a), 0., -math.sin(a)])
    basis = np.array([right, np.cross(back, right), back])
    view_matrix = np.array(actual["view"]).reshape(4, 4).T
    assert optical["fov"] == 11 and optical["roll"] == 0
    scale = 1./math.tan(math.radians(5.5))
    position = focus + back*(height*size*.5*recipe["scale"]*scale)
    assert math.dist(focus, optical["focus"]) < 1e-6 and math.dist(position, optical["position"]) < 1e-6
    expected = np.eye(4)
    expected[:3, :3] = basis
    expected[:3, 3] = -basis @ position
    assert np.max(abs(view_matrix-expected)) < 1e-6, "moved camera"
    n, h = actual["near"], actual["far"]
    assert 0. < n < h
    projection = np.array(actual["projection"]).reshape(4, 4).T
    reference = np.diag([scale*624/672, scale, h/(n-h), 0.])
    reference[3, 2], reference[2, 3] = -1., h*n/(n-h)
    assert np.max(abs(projection-reference)) < 1e-9, "changed projection"
    return projection, view_matrix, np.array(optical["position"])


def coverage(times, interval, start, end, witness):
    """At an endpoint only one side can exist. Never count it as a complete pass."""
    lo, hi = interval
    assert start <= lo <= witness <= hi <= end and lo < hi
    assert times and times[0] >= start and times[-1] <= end
    assert all(abs(s-times[0]-i/60) < 1e-12 for i, s in enumerate(times))
    count = min(15, math.floor(60*(end-start)+1e-10))
    assert len(times) == count
    first = min(max(start, witness-.1), end-count/60)
    assert abs(times[0]-first) < 1.e-12
    if times[0] >= lo or times[-1] <= hi:
        return "missing neighbours"
    if not any(lo <= s <= hi for s in times):
        assert hi-lo < 1/60
        return "diagnostic only inside bracket"
    return "bracketed"


def window(model, side, event, sample):
    assert event["status"] == "captured" and event["sample"] == sample
    check_sample(model, sample)
    k = sample["key"]
    lo, hi = model.times[k:k+2]
    assert event["interval_s"] == [lo, hi]
    assert event["camera"]["joint"].endswith("."+side[0].upper())
    still, = event["diagnostic"]["frames"]
    time = sample["time_s"]
    assert still["source_s"] == time and still["decoded_s"] is None
    times = [row["source_s"] for row in event["playback"]["frames"]]
    status = coverage(times, (lo, hi), model.times[0], model.times[-1], time)
    assert status != "missing neighbours", status
    return time, status


def features(result, lights):
    assert lights and result["lights"] == lights
    assert result["setup"] == "window" and result["preset"] == "studio"
    core, ran = result["rust"], result["executed"]
    assert core["implementationOwner"] == "rust-wasm-f3d-runtime"
    assert core["initialized"] and core["enabled"] and core["wasmCalls"] > 0
    assert result["requested"]["staging"] is None and not result["errors"] and not ran["missing"]
    assert ran["draws"] == ran["skinnedMeshes"] == ran["deformedMeshes"] == 1
    assert ran["environmentBytes"] > 0 and ran["shadowBytes"] == 0
    for key in ("shadows", "environment", "scattering"):
        feature = ran["features"][key]
        assert feature["requested"] == feature["ran"] == (key == "environment")


def both_sides(report):
    assert not report["errors"] and set(report["events"]) == {"left", "right"}


def same_measurement(supplied, replayed):
    assert supplied == replayed, "altered distance or trajectory"
    for side in replayed["sides"].values():
        assert side["lower_m"] > 0 and side["counts"]["unresolved"] == 0
        assert side["closest_sample"] is not None, "no witness in search range"


def verify(glb, folder, solid):
    report = load(folder/"review.json")
    both_sides(report)
    model = Export(glb)
    chart = Chart(solid)
    assert compare_digest(sha256(model.blob).hexdigest(), report["glb_sha256"])
    assert report["times_s"] == model.times.tolist()
    measurement = load(folder/"swing.json", report["measurement_sha256"])
    # The swept-distance reader has no camera code. Run it on the supplied
    # input again. Neither the hash on its own nor a near sample is a bound.
    replay = measure(model, chart, search_m=measurement["search_m"])
    same_measurement(measurement, replay)
    height = float(np.ptp(model.skin(0, 0.)[0][:, 1]))
    invalid = []
    films, projected, events = {}, {}, {}
    reject("fixed only", lambda: both_sides(dict(report, events={})), invalid)
    reject("one side", lambda: both_sides(dict(report, events={"left": report["events"]["left"]})), invalid)
    stale = deepcopy(measurement)
    stale["sides"]["left"]["lower_m"] += .001
    reject("stale bound", lambda: same_measurement(stale, replay), invalid)
    first = [i/60 for i in range(15)]
    last = [1.-.25+t for t in first]
    assert coverage(first, (0., 1/60), 0., 1., 0.) == "missing neighbours"
    assert coverage(last, (59/60, 1.), 0., 1., 1.) == "missing neighbours"
    assert coverage(first, (.039, .041), 0., 1., .04) == "diagnostic only inside bracket"
    engine = None
    lights = None

    def receipt(name, row, times, rate=None):
        nonlocal engine, lights
        location = folder/name
        data = load(location/"capture.json", row["receipt_sha256"])
        assert compare_digest(data["hashes"]["/person"], report["glb_sha256"])
        renderer = renderer_sha256(data["hashes"])
        if engine is None:
            engine = renderer
        assert compare_digest(engine, renderer) and not data["warnings"]
        assert data["viewport"] == {"width": 672, "height": 624}
        frames = data["shots"]
        raw = {p.name: sha256(p.read_bytes()).hexdigest() for p in location.glob("*.png")}
        assert len(raw) == len(frames) == len(times)
        for i, (item, saved, t) in enumerate(zip(frames, row["frames"], times, strict=True)):
            wanted = f"{i:05d}.png" if rate else f'000-{item["result"]["view"]}.png'
            assert item["file"] == saved["file"] == wanted
            assert compare_digest(item["sha256"], raw[wanted]) and compare_digest(saved["sha256"], raw[wanted])
            result = item["result"]
            player = result["optical"]["tracking"]["sampleTime"]
            assert saved["source_s"] == player == result["time"] and abs(t-player) < 1e-12
            assert player == saved["requested_s"] == item["shot"]["time"] and item["shot"].get("open", 0) == 0
            if lights is None:
                lights = result["lights"]
            features(result, lights)
        if rate:
            film = data["film"]
            assert film["count"] == len(times) and film["fps"] == rate and film["shutter"] is None
            assert film["start"] == times[0] and abs(film["end"]-times[0]-len(times)/rate) < 1e-12
            films[name] = movie(location, frames, row, rate, times[0], invalid)
        else:
            assert "film" not in data and not (location/"film.mp4").exists()
        return data, raw

    fixed, hashes = receipt("fixed", report["fixed"], [1+i/15 for i in range(12)], 15)
    check(fixed, list(cameras(model)), report["glb_sha256"], hashes)
    for side, event in report["events"].items():
        sample = replay["sides"][side]["closest_sample"]
        t, status = window(model, side, event, sample)
        other = report["events"]["right" if side == "left" else "left"]
        missing = {k: v for k, v in event.items() if k != "diagnostic"}
        retimed = deepcopy(event)
        retimed["playback"]["frames"][1]["source_s"] += 1/60
        shifted = deepcopy(event)
        for row in shifted["playback"]["frames"]:
            row["source_s"] += 1/60
        swapped = deepcopy(event)
        frames = swapped["playback"]["frames"]
        frames[2], frames[5] = frames[5], frames[2]
        for label, bad in (("missing still", missing), ("other side", other), ("retimed", retimed),
                           ("shifted one frame", shifted), ("swapped timestamps", swapped),
                           ("unviewable", dict(event, status="occluded")),
                           ("wrong window", dict(event, playback=report["fixed"])),
                           ("changed interval", dict(event, interval_s=[t, t]))):
            reject(label, lambda: window(model, side, bad, sample), invalid)
        still, _ = receipt(side+"-diagnostic", event["diagnostic"], [t])
        start = event["playback"]["frames"][0]["source_s"]
        times = [start+i/60 for i in range(len(event["playback"]["frames"]))]
        playback, _ = receipt(side, event["playback"], times, 60)
        sites = np.array([sample["hand_m"], sample["leg_or_trunk_m"]])[:, [0, 2, 1]]*[1., 1., -1.]
        points = model.skin(sample["key"], sample["fraction"])[0]
        seen = []
        for shot in [*still["shots"], *playback["shots"]]:
            result = shot["result"]
            projection, view, eye = camera(model, height, result, side, event, result["time"])
            if abs(result["time"]-t) < 1e-12:
                seen.append(project(projection, view, sites))
                for site in (*sites, sites.mean(axis=0)):
                    observable(points, model.faces, eye, site)
        projected[side] = seen
        assert seen
        events[side] = dict(witness_s=t, interval_s=event["interval_s"], coverage=status,
                            joint=event["camera"]["joint"], diagnostic_s=still["shots"][0]["result"]["time"])
        wrong = deepcopy(still["shots"][0]["result"])
        wrong["executed"]["features"]["environment"]["ran"] = False
        reject("lighting pass", lambda: features(wrong, lights), invalid)
        unlit = dict(still["shots"][0]["result"], lights=[])
        reject("wrong lights", lambda: features(unlit, lights), invalid)
        wrong = deepcopy(still["shots"][0]["result"])
        wrong["optical"]["tracking"]["view"][12] += .003
        reject("shifted projection", lambda: camera(model, height, wrong, side, event, t), invalid)
        wrong = deepcopy(still["shots"][0]["result"])
        wrong["optical"]["tracking"]["joint"] = other["camera"]["joint"]
        reject("wrong joint", lambda: camera(model, height, wrong, side, event, t), invalid)
        reject("clipped", lambda: project(projection, view, sites+[10., 0., 0.]), invalid)
        screen = np.array([[-1., -1., .3], [1., -1., .3], [0., 1., .3]])
        reject("occluded", lambda: observable(screen, np.array([[0, 1, 2]]),
                                              np.array([0., 0., 1.]), np.zeros(3)), invalid)
    assert compare_digest(engine, report["renderer_sha256"])
    return dict(file=str(glb), glb_sha256=report["glb_sha256"], renderer_sha256=engine,
                review_sha256=sha256((folder/"review.json").read_bytes()).hexdigest(),
                films=films, events=events, projected_pixels=projected, rejected=invalid,
                features=fixed["shots"][0]["result"]["executed"]["features"],
                measurement_sha256=report["measurement_sha256"],
                counts=dict(verified=len(events), skipped=0, unknown=0, rejected=len(invalid)))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("glb", type=Path)
    parser.add_argument("review", type=Path)
    parser.add_argument("--solid", type=Path, default=Path(__file__).resolve().parents[1]/"assets/body.fpsolid")
    args = parser.parse_args()
    if not __debug__:
        parser.error("run with assertions enabled")
    started = perf_counter()
    source = Path(__file__)
    evidence = dict(command=[sys.executable, *sys.argv], verifier_sha256=sha256(source.read_bytes()).hexdigest(),
                    solid_sha256=sha256(args.solid.read_bytes()).hexdigest())
    try:
        result = verify(args.glb, args.review, args.solid)
    except (AssertionError, KeyError, ValueError, OSError, subprocess.SubprocessError) as exc:
        print(json.dumps(dict(evidence, seconds=perf_counter()-started, exit=1, error=repr(exc))))
        raise
    print(json.dumps(dict(evidence, **result, seconds=perf_counter()-started, exit=0), allow_nan=False))
