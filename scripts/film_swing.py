"""Film both closest hand passes and the fixed comparison on one synthetic surface walk.

python3 scripts/film_swing.py walk.glb NEW_FOLDER [--solid assets/body.fpsolid]
The measurement brackets distance. The times identify witnesses within input
key intervals. They do not bound the time of the true minimum.
"""
import argparse
import json
import math
from hashlib import sha256
from hmac import compare_digest
from pathlib import Path
import subprocess
import sys

import numpy as np

from arm_clearance import axis_contacts
from body_views import renderer_sha256
from check_swing import Chart, Export, measure, SEARCH_M


HERE = Path(__file__).resolve().parent
FIXED = "hand:-12:0:1:0.95:11:-5,hand:9:-3:1.4:0.95:11:6,hand:0:4:1.8:0.95:11:-3"
STUDIO = ["--width", "672", "--height", "624", "--light", "window",
          "--preset", "studio", "--staging", "none", "--stage", "off"]
FPS = 60
VIEWS = (("thumb", "finger1-3", .044), ("fingertip", "finger3-3", .052), ("hand", "finger3-1", .174))


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def save(path, data):
    with path.open("x") as stream:
        json.dump(data, stream, indent=2, allow_nan=False)
        stream.write("\n")
    return digest(path)


def read_record(data):
    try:
        return json.loads(data)
    except (ValueError, UnicodeError) as error:
        raise ValueError(f"invalid capture or video receipt: {error}") from error


def unit(v):
    return v / np.linalg.norm(v)


def visible(points, faces, eye, stop):
    """Check the open segment, omitting the final micron at the measured surface."""
    ray = unit(stop-eye)
    a = unit(np.cross(ray, np.eye(3)[np.argmin(abs(ray))]))
    ids = faces
    for axis in (a, np.cross(ray, a)):
        heights = ((points-eye) @ axis)[ids]
        ids = ids[(heights.min(axis=1) <= 1e-10) & (heights.max(axis=1) >= -1e-10)]
    return not axis_contacts(points, ids, eye, stop-ray*1e-6)["hits"]


def camera(model, height, side, sample):
    """Try views in a fixed order, between the two local tangent planes."""
    suffix = "." + side[0].upper()
    sites = np.array([sample["hand_m"], sample["leg_or_trunk_m"]])[:, [0, 2, 1]] * [1., 1., -1.]
    centre = sites.mean(axis=0)
    normal = unit(sites[0]-sites[1])
    key = sample["key"], sample["fraction"]
    world = model.transforms(*key)
    points, _ = model.skin(*key)
    options = []
    for view, name, size in VIEWS:
        joint = name + suffix
        index, = [i for i, node in enumerate(model.nodes) if node.get("name") == joint]
        focus = world[index, :3, 3]
        options.append((math.dist(sites[0], focus), view+suffix, joint, focus, size))
    _, view, joint, focus, size = min(options)
    # Fit a sphere around the sites with margin for neighbouring poses.
    radius = np.linalg.norm(sites-focus, axis=1).max()
    scale = max(1.5, 3.*float(radius)/(height*size))
    distance = height*size*scale*.5/math.tan(math.radians(5.5))
    along = np.dot(centre-focus, normal)
    for angle in (0, 15, -15, 30, -30, 45, -45, 60, -60, 75, -75, 180):
        t = math.radians(angle)
        d = np.array([0., math.sin(t), math.cos(t)])
        tangent = d - normal*np.dot(normal, d)
        if np.linalg.norm(tangent) < 1e-6:
            continue
        arm = normal*along + unit(tangent)*math.sqrt(distance**2-along**2)
        eye = focus+arm
        if all(visible(points, model.faces, eye, p) for p in (*sites, centre)):
            return dict(view=view, joint=joint, scale=scale,
                        azimuth_rad=math.atan2(arm[0], arm[2]), elevation_rad=math.asin(arm[1]/distance))
    return None


def window(start, end, bracket, t):
    """Prefer the witness at frame six. A shorter clip can require a separate still."""
    span = min(15, math.floor((end-start)*FPS + 1e-10))
    first = min(max(start, t-6/FPS), end-span/FPS)
    times = [first + i/FPS for i in range(span)]
    if not times or times[0] >= bracket[0] or times[-1] <= bracket[1]:
        return None
    if not any(bracket[0] <= s <= bracket[1] for s in times):
        # A sub-frame interval can fall between playback times. The
        # independent still preserves it even when playback steps over it.
        assert bracket[1] - bracket[0] < 1/FPS
    return times

def capture(root, glb, docs, name, spec, times, fps=None):
    dest = root / name
    command = ["node", str(HERE/"studio.mjs"), str(glb), "--capture", str(dest),
               *STUDIO, "--shots", spec]
    if fps:
        command.extend(["--film", str(fps)])
    with (root / (name+".log")).open("x") as log:
        subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, timeout=900, check=True)
    receipt = dest/"capture.json"
    record = read_record(receipt.read_bytes())
    assert compare_digest(record["hashes"]["/person"], docs["glb_sha256"]), "different walk"
    engine = renderer_sha256(record["hashes"])
    assert compare_digest(engine, docs.setdefault("renderer_sha256", engine)), "renderer changed within the study"
    assert not record["warnings"] and len(record["shots"]) == len(times)
    result = dict(command=command, receipt_sha256=digest(receipt), frames=[])
    pts = [None]
    if fps:
        video = dest/"film.mp4"
        result["video_sha256"] = digest(video)
        decoded = subprocess.check_output(["ffprobe", "-v", "error", "-select_streams", "v:0",
                                           "-show_entries", "frame=best_effort_timestamp_time",
                                           "-of", "json", str(video)], timeout=90)
        pts = [float(row["best_effort_timestamp_time"]) for row in read_record(decoded)["frames"]]
        assert len(pts) == len(times) and all(abs(t-i/fps) < 1e-6 for i, t in enumerate(pts))
    for entry, time, stamp in zip(record["shots"], times, pts, strict=True):
        shot = entry["result"]
        assert compare_digest(digest(dest/entry["file"]), entry["sha256"])
        assert abs(entry["shot"]["time"]-time) < 1e-12 and abs(shot["time"]-time) < 1e-12
        assert not shot["executed"]["missing"] and not shot["errors"] and shot["lights"]
        tracking = shot["optical"]["tracking"]
        assert tracking["joint"] and abs(tracking["sampleTime"]-time) < 1e-12
        result["frames"].append(dict(file=entry["file"], sha256=entry["sha256"],
                                     requested_s=entry["shot"]["time"], source_s=tracking["sampleTime"],
                                     decoded_s=stamp))
    return result


def film_event(glb, model, report, root, side, passes, height):
    sample = passes["closest_sample"]
    if passes["counts"]["unresolved"] or not passes["lower_m"]:
        return dict(status="unresolved")
    if sample is None:
        return dict(status="outside search")
    k = sample["key"]
    bracket = model.times[k:k+2].tolist()
    t = sample["time_s"]
    assert t == bracket[0] + sample["fraction"] * (bracket[1]-bracket[0])
    result = dict(interval_s=bracket, sample=sample)
    angle = camera(model, height, side, sample)
    if angle is None:
        return dict(result, status="occluded")
    result["camera"] = angle

    def spec(time):
        a, e = (math.degrees(angle[key+"_rad"]) for key in ("azimuth", "elevation"))
        return f'{angle["view"]}:{a}:{e}:{time}:{angle["scale"]}:11'

    result["diagnostic"] = capture(root, glb, report, side+"-diagnostic", spec(t), [t])
    times = window(float(model.times[0]), float(model.times[-1]), bracket, t)
    if times is None:
        return dict(result, status="missing neighbours")
    shots = spec(times[0])+","+spec(times[0]+len(times)/FPS)
    result["playback"] = capture(root, glb, report, side, shots, times, FPS)
    result["status"] = "captured"
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("glb", type=Path)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--solid", type=Path, default=HERE.parent/"assets/body.fpsolid")
    parser.add_argument("--search-m", type=float, default=SEARCH_M)
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions for measurement and capture")
    root, glb = args.folder, args.glb
    root.mkdir()
    model = Export(glb)
    measurement = measure(model, Chart(args.solid), search_m=args.search_m)
    report = dict(glb_sha256=measurement["sha256"], measurement_sha256=save(root/"swing.json", measurement),
                  times_s=model.times.tolist(), events={}, errors={})
    if model.times[0] <= 1 and model.times[-1] >= 1.8:
        try:
            report["fixed"] = capture(root, glb, report, "fixed", FIXED, [1+i/15 for i in range(12)], 15)
            subprocess.run([sys.executable, str(HERE/"test_hand_film.py"), glb, root/"fixed"],
                           check=True, timeout=180)
        except (AssertionError, ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
            report["errors"]["fixed"] = str(error) or type(error).__name__
    else:
        report["errors"]["fixed"] = "source does not cover 1.0 to 1.8 s"
    height = float(np.ptp(model.skin(0, 0.)[0][:, 1]))
    for side, passes in measurement["sides"].items():
        try:
            result = film_event(glb, model, report, root, side, passes, height)
        except (AssertionError, ValueError, OSError, KeyError, subprocess.SubprocessError) as error:
            result = dict(status="missing", error=str(error) or type(error).__name__)
        report["events"][side] = result
        print(side, result["status"], result.get("error", ""), flush=True)
        if result["status"] != "captured":
            report["errors"][side] = result["status"]
    print(save(root/"review.json", report), root/"review.json")
    raise SystemExit(int(bool(report["errors"])))


if __name__ == "__main__":
    main()
