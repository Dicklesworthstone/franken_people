"""Capture four haircuts in a head turn and remeasure their delivered geometry.

python3 -B scripts/study_hair.py out/hair --people target/release/people --jobs 2
python3 -B scripts/study_hair.py out/hair --verify

A complete study includes five original photographs and one film per case.
A successful readback does not accept appearance, every clump, or motion between keys.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction
from hashlib import sha256
from hmac import compare_digest
from io import BytesIO
import json
from math import atan2, degrees, isfinite
from pathlib import Path
import subprocess
import sys
import threading
from time import monotonic

import numpy as np
from PIL import Image

from body_views import renderer_sha256
from check_hair_turn import inspect, need
from check_hairline import Groom
from check_hair_outline import outline
from study_command import command, digest
from study_files import matches, read, store


HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
CLIP = HERE / "hair-turn.json"
WIDTH, HEIGHT = 640, 608
ANGLES = (0, 90, 135, 180, -90)
STYLES = ("crop", "bob", "ponytail", "coils")
CASES = [(style, age) for style in STYLES for age in ((34, 68) if style == "crop" else (26, 68))]
INPUTS = [HERE / name for name in (
    "study_hair.py", "study_hair.html", "check_hair_turn.py", "check_motion_surface.py", "check_hairline.py",
    "check_hair_outline.py", "test_hair_turn.py", "test_hairline.py", "studio.mjs",
    "body_views.py", "study_command.py", "study_files.py", "check_hair_ears.py", "triangle_gap.py",
)] + [CLIP, ROOT/"assets/body.fpsolid", ROOT/"assets/portrait.fpsolid"]
GPU = threading.Lock()


def receipt(folder, label, args, verify):
    if not verify:
        command(folder, label, *args)
    rec = read(folder/(label+".json"))
    need(rec["exit_status"] == 0 and rec["cwd"] == str(ROOT) and rec["argv"] == list(map(str, args)),
         f"bad command for {label}")
    for stream, suffix in (("stdout", ".log"), ("stderr", ".log.err")):
        need(matches(folder/(label+suffix), rec[stream+"_sha256"]), f"changed {label} {stream}")
    return digest(folder/(label+".json"))


def inputs():
    """A fixed-age pigment control for each cut, plus the same man's coils to identify the fine edge."""
    files = {}
    for style, age in CASES:
        man = style == "crop"
        who = f"{age}y " + ("man 5ft 11in 185lb 12% body fat long legs" if man else "woman 165cm 60kg")
        tag = f"{style}-{age}"
        for tone in ("warm", "deep"):
            files[tag+"-"+tone] = (age, who, style, tone)
        if man:
            files[f"reference-{age}"] = (age, who, "coils", "warm")
    return files


def publication(report, output, groom, age):
    """Bind the published bytes and motion to the subject that the CLI says it fitted."""
    need(report["ok"] and not report["dry_run"] and report["command"] == "portrait", "failed portrait")
    data, meta = report["data"], groom.meta
    artifact = data["artifact"]
    need(artifact["published"] is True and artifact["path"] == str(output)
         and artifact["bytes"] == output.stat().st_size and compare_digest(groom.sha, artifact["sha256"]),
         "wrong portrait artifact")
    need(data["person"]["request"]["age_years"] == age and data["person"]["id"] == meta["id"]
         and data["appearance"] == meta["appearance"] and data["playback"] == meta["playback"]
         and compare_digest(data["portrait_sha256"], meta["portrait"]), "different fit or playback")
    need(data["detail"] == "head_and_neck" and data["motion"]["samples"] == 73
         and data["motion"]["duration_s"] == 2.4, "incomplete turn")


def export(folder, exe, key, verify):
    age, who, style, tone = inputs()[key]
    output = folder/(key+".glb")
    args = [exe, "portrait", who, "--tone", tone, "--hair", style, "--clip", CLIP, "--fps", 30,
            "-o", output, "--json"]
    log = receipt(folder, key, args, verify)
    groom = Groom(output)
    publication(read(folder/(key+".log")), output, groom, age)
    meta = groom.meta
    need(meta["hair"] == style and meta["appearance"] == dict(hair=style, tone=tone), "wrong appearance")
    need(matches(ROOT/"assets/portrait.fpsolid", meta["portrait"])
         and matches(ROOT/"assets/body.fpsolid", meta["shapeBasis"]), "changed portrait or body")
    need(meta["playback"]["source"]["kind"] == "bare", "wrong clip provenance")
    return dict(sha256=groom.sha, receipt=log, subject=who, model=meta["model"], fit=meta["id"],
                style=style, tone=tone, file=output.name)


def photograph(folder, glb, groom, film, verify):
    label = "turn" if film else "stills"
    scale, samples = (1.28, 48) if film else (1.12, 64)
    angles = [116] if film else ANGLES
    shots = ",".join(f"head:{a}:0:0:{scale}:17" for a in angles)
    dest = folder/label
    args = ["node", HERE/"studio.mjs", glb, "--capture", dest, "--shots", shots, "--light", "portrait",
            "--width", WIDTH, "--height", HEIGHT, "--photo", samples, "--bounce", 16]
    if film:
        args += ["--film", 10, "--shutter", 0]
    # Only the shared graphics adapter is serialized.
    with GPU:
        log = receipt(folder, "shoot-"+label, args, verify)
    return capture_data(dest, groom, film, log)


def checked_rgb(name, raw, expected, *, size=(WIDTH, HEIGHT)):
    need(compare_digest(sha256(raw).hexdigest(), expected), f"changed photograph {name}")
    try:
        with Image.open(BytesIO(raw), formats=["PNG"]) as image:
            need(image.size == size and image.mode in ("RGB", "RGBA")
                 and not image.is_animated, f"wrong photograph format or dimensions at {name}")
            image.verify()
        with Image.open(BytesIO(raw), formats=["PNG"]) as image:
            bands = image.convert("RGBA").getextrema()
            need(bands[3] == (255, 255), f"transparent photograph {name}")
            need(any(low != high for low, high in bands[:3]), f"blank photograph {name}")
            return image.convert("RGB").tobytes()
    except (OSError, SyntaxError, Image.DecompressionBombError) as err:
        raise ValueError(f"invalid PNG {name}") from err


def check_photographs(images):
    """The GPU can finish an exposure while the compositor returns a blank page."""
    pixels, originals = set(), []
    for name, raw, expected in images:
        raw_rgb = checked_rgb(name, raw, expected)
        pixels.add(sha256(raw_rgb).digest())
        originals.append(rgb_blocks(raw_rgb))
    need(len(pixels) > 1, "all photographs in the capture have the same pixels")
    return originals


def rgb_blocks(raw):
    """Keep channel sums for each 8 by 8 square. The codec is lossy."""
    image = np.frombuffer(raw, dtype=np.uint8).reshape(HEIGHT // 8, 8, WIDTH // 8, 8, 3)
    return image.sum(axis=(1, 3), dtype=np.int32)


def frame_errors(originals, decoded, keys):
    """Compare to the source at the recorded time, including during a hold."""
    need(len(originals) == len(decoded) == 24, "incomplete film comparison")

    def squared(a, b):
        delta = a - b
        # Channel sums are at most 64 * 255. Accumulate their squares in 64 bits.
        return int(np.sum(delta * delta, dtype=np.int64))

    # Use only adjacent exposures wholly inside a change of pose. A turn
    # can revisit the same angle, and a hold can repeat the same image.
    turning = [(a["time_s"], b["time_s"]) for a, b in zip(keys, keys[1:]) if a["pose"] != b["pose"]]
    steps = [squared(a, b) for i, (a, b) in enumerate(zip(originals, originals[1:]))
             if any(start <= i/10 and (i+1)/10 <= end for start, end in turning)]
    need(steps and min(steps) > 0, "no measurable step during the turn")
    smallest = min(steps)
    errors = [squared(a, b) for a, b in zip(originals, decoded, strict=True)]
    for i, error in enumerate(errors):
        # Disjoint error balls for every adjacent pair on the moving arcs.
        need(4 * error < smallest, f"film differs from photograph at {i}")

    def rms(value):
        return (value / originals[0].size) ** .5 / 64

    return dict(block_px=8, moving_steps=len(steps), minimum_step_rms_rgb8=rms(smallest),
                frame_rms_rgb8=[rms(e) for e in errors])


def match_film(path, originals):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-nostdin", "-xerror", "-threads", "1",
                                   "-i", str(path), "-map", "0:v:0", "-fps_mode", "passthrough",
                                   "-pix_fmt", "rgb24", "-f", "rawvideo", "-"], timeout=90)
    size = WIDTH * HEIGHT * 3
    need(len(raw) == 24 * size, "incomplete RGB film")
    pixels = memoryview(raw)
    decoded = [rgb_blocks(pixels[i:i+size]) for i in range(0, len(raw), size)]
    return frame_errors(originals, decoded, read(CLIP)["keys"])


def check_timeline(info, *, count=24, fps=10, size=(WIDTH, HEIGHT)):
    """Verify presentation times on the encoded stream's integer time base."""
    streams, frames = info["streams"], info["frames"]
    need(len(streams) == 1 and streams[0]["codec_type"] == "video", "expected one video stream")
    stream = streams[0]
    tick = Fraction(stream["time_base"])
    need(tick > 0 and len(frames) == count and stream["duration_ts"] * tick == Fraction(count, fps),
         "wrong film length")
    for i, frame in enumerate(frames):
        need((frame["width"], frame["height"]) == size, f"wrong film dimensions at {i}")
        need(frame["best_effort_timestamp"] * tick == Fraction(i, fps), f"wrong film time at {i}")


def check_film(path, *, count=24, fps=10, size=(WIDTH, HEIGHT)):
    """Decode independently of the studio's count of encoded packets."""
    fields = "frame=best_effort_timestamp,width,height:stream=time_base,duration_ts,codec_type"
    probe = subprocess.run(["ffprobe", "-v", "error", "-show_entries", fields, "-of", "json", str(path)],
                           capture_output=True, check=True, timeout=90)
    need(not probe.stderr, f"film decode error in {path}")
    try:
        check_timeline(json.loads(probe.stdout), count=count, fps=fps, size=size)
    except (json.JSONDecodeError, KeyError, TypeError, ZeroDivisionError) as err:
        raise ValueError(f"invalid video metadata in {path}") from err
    lines = subprocess.check_output(["ffmpeg", "-v", "error", "-nostdin", "-xerror", "-threads", "1",
                                     "-i", str(path), "-map", "0:v:0", "-fps_mode", "passthrough",
                                     "-f", "framehash", "-hash", "sha256", "-"], timeout=90)
    hashes = [line.rsplit(b",", 1)[-1].strip() for line in lines.splitlines()
              if line and not line.startswith(b"#")]
    need(len(hashes) == count and all(len(h) == 64 for h in hashes), "incomplete decoded film")
    need(len(set(hashes)) > 1, "all decoded film frames have the same pixels")


def portrait_lighting(frames):
    """Compare the actual lamp placement as well as the portrait preset."""
    def finite(x):
        return type(x) in (float, int) and isfinite(x)

    setup = None
    for row in frames:
        data = row["result"]
        photo = data["photograph"]
        aim = photo.get("aim")
        need(isinstance(aim, list) and len(aim) == 3 and all(map(finite, aim)), "invalid lamp target")
        need(data["lights"] and photo.get("sky") and photo.get("stage") is False
             and photo.get("camera") is None and "diagnostic" not in photo, "wrong portrait setup")
        # The studio sizes the light volume and the camera clipping planes
        # from the head and its hair. Changing a few tips can move the lamps.
        positive = (data.get("height"), photo.get("reachM"), photo.get("lensRadiusM"),
                    photo.get("exposure"), data["optical"].get("sharp"))
        need(all(finite(x) and x > 0 for x in positive), "invalid portrait exposure")
        # Sample count belongs to the individual frames. Sharp focus may
        # also move as the head turns. The other settings stay fixed.
        current = dict(lights=data["lights"], height_m=data["height"],
                       photograph={k: v for k, v in photo.items() if k != "count"})
        if setup is None:
            setup = current
        need(current == setup, f"changed portrait lighting at {row['file']}")
    need(setup is not None, "no portrait exposures")
    return setup


def check_studio(stills, film):
    need(stills["renderer"] == film["renderer"], "changed renderer")
    need(all(stills[k] == film[k] for k in ("lights", "height_m", "photograph")),
         "portrait lighting differs between stills and film")


def recorded_view(row, film, t, angle):
    """Read a single studio exposure at its recorded aim, including a moving focus."""
    scale, samples = (1.28, 48) if film else (1.12, 64)
    data = row["result"]
    name = row["file"]
    cam, photo, owner = data["optical"], data["photograph"], data["rust"]
    pos, target = cam["position"], cam["focus"]
    actual = degrees(atan2(pos[0]-target[0], pos[2]-target[2]))
    need(cam["fov"] == 17 and cam["roll"] == 0 and abs(pos[1]-target[1]) < 1e-6
         and abs((actual-angle+180)%360-180) < 1e-5, "wrong optical axis")
    if film:
        need(row["shot"]["open"] == 0 and row["shot"]["time"] == t, "wrong film instant")
    else:
        need(row["shot"] == dict(view="head", azimuth=angle, elevation=0, time=0,
                                 scale=scale, roll=0, fov=17), "wrong static view")
    need(data["view"] == "head" and abs(data["time"]-t) < 1e-6 and data["setup"] == "portrait"
         and data["preset"] == "studio" and not data["clay"]
         and photo["count"] == samples and photo["bounce"] == 16, "changed light or sampling")
    active = sorted(k for k, v in data["executed"]["features"].items() if v["ran"])
    need(owner["implementationOwner"] == "rust-wasm-f3d-runtime" and owner["enabled"]
         and owner["initialized"] and owner["wasmCalls"] > 0 and not data["errors"]
         and not data["executed"]["missing"] and {"scattering", "shadows"}.issubset(active),
         "incomplete renderer")
    return dict(file=name, sha256=row["sha256"], time_s=t, angle_deg=angle, features=active,
                camera=cam, samples=samples, bounce=16)


def capture_data(dest, groom, film, log):
    meta = read(dest/"capture.json")
    need(not meta["warnings"] and meta["viewport"] == dict(width=WIDTH, height=HEIGHT)
         and meta["hashes"]["/person"] == groom.sha, "wrong head or viewport")
    frames = meta["shots"]
    need(len(frames) == (24 if film else len(ANGLES)), "incomplete capture")
    names = [f"{i:05}.png" if film else f"{i:03}-head.png" for i in range(len(frames))]
    need([row["file"] for row in frames] == names, "wrong photograph names")
    originals = check_photographs((name, (dest/name).read_bytes(), row["sha256"])
                                  for name, row in zip(names, frames, strict=True))
    result = dict(receipt=log, capture=digest(dest/"capture.json"),
                  renderer=renderer_sha256(meta["hashes"]), frames=[], **portrait_lighting(frames))
    if film:
        time = meta["film"]
        key = dict(view="head", azimuth=116, elevation=0, time=0, scale=1.28, roll=0, fov=17)
        need(time["count"] == 24 and time["fps"] == 10 and time["shutter"] == time["start"] == 0
             and abs(time["end"]-2.4) < 1e-6 and time["keys"] == [key] and time["video"] == "film.mp4",
             "wrong timeline")
        film_path = dest/"film.mp4"
        check_film(film_path)
        result["comparison"] = match_film(film_path, originals)
        result["video_sha256"] = digest(film_path)
    else:
        surfaces, pose = groom.at_time(0.)
    for i, row in enumerate(frames):
        t, angle = (i/10, 116) if film else (0., ANGLES[i])
        frame = recorded_view(row, film, t, angle)
        if film:
            surfaces, pose = groom.at_time(t)
        frame.update(pose=pose, outline=outline(surfaces, frame["camera"], WIDTH, HEIGHT))
        need(frame["outline"]["hair_vertices_outside"] == 0, f"cropped hair outline at {frame['file']}")
        result["frames"].append(frame)
    return result


def study(folder, exports, case, verify):
    style, age = case
    key = f"{style}-{age}"
    dest = folder/key
    if not verify:
        dest.mkdir()

    def file(label):
        return checked_export(folder, exports, label)

    path = file(key+"-warm")
    turn = inspect(path, path.read_bytes(), dense=True)
    if not verify:
        store(dest/"turn.json", turn)
    else:
        need(read(dest/"turn.json") == turn, "different turn measurements")
    need(turn["passed"], f"{key} failed a root, binding, fold, taper, step, swing, ear or depth check. See {dest/'turn.json'}")
    base = Groom(path)
    control = f"reference-{age}" if style == "crop" else f"coils-{age}-warm"
    nape = base.nape(base if style == "coils" else Groom(file(control)))
    colour = base.pigment(Groom(file(key+"-deep")))
    geometry = dict(turn_sha256=digest(dest/"turn.json"), nape=nape, pigment=colour)
    if not verify:
        store(dest/"geometry.json", geometry)
    else:
        need(read(dest/"geometry.json") == geometry, "changed geometry")
    print(key, "checked roots, motion, pinnae, colour and density", flush=True)
    stills = photograph(dest, path, base, False, verify)
    print(key, "checked five views", flush=True)
    film = photograph(dest, path, base, True, verify)
    check_studio(stills, film)
    review = [r["time_s"] for r in film["frames"] if r["outline"]["inspect_over_10_mm"]]
    multiple = [r["time_s"] for r in film["frames"] if r["outline"]["multiple_over_10_mm"]]
    visible = [r["time_s"] for r in film["frames"] if r["outline"]["visible_multiple_over_10_mm"]]
    print(key, "checked 24 film frames,", len(review), "over 10 mm,", len(multiple), "across strips,",
          len(visible), "across visible strips", flush=True)
    return dict(key=key, geometry=digest(dest/"geometry.json"), stills=stills, film=film,
                main=nape["main_transition"], all_roots=nape["combined_transition"],
                film_review_s=review, film_multiple_s=multiple, film_visible_multiple_s=visible,
                outline_review=[r["angle_deg"] for r in stills["frames"] if r["outline"]["inspect_over_10_mm"]])


def collect(jobs, section, failures):
    """Read every future in submission order, including jobs after the first failure."""
    results = {}
    for key, job in jobs.items():
        try:
            results[key] = job.result()
        except Exception as err:
            label = f"{section}/{key}"
            failures[label] = str(err) or type(err).__name__
            print(label, "failed", failures[label], file=sys.stderr, flush=True)
        else:
            if section != "cases":
                print(key, "checked export" if section == "exports" else "controls checked", flush=True)
    return results


def checked_export(folder, exports, label):
    need(label in exports, f"missing checked export {label}")
    row = exports[label]
    path = folder/row["file"]
    need(matches(path, row["sha256"]), f"changed {label}")
    return path


def control(folder, exports, verify, label, script, *names):
    paths = [checked_export(folder, exports, name) for name in names]
    cmd = [sys.executable, "-B", HERE/script, *paths]
    return receipt(folder, "test-"+label, cmd, verify)


def measure(folder, exe, verify, workers, report):
    failures = {}
    with ThreadPoolExecutor(workers) as pool:
        files = {key: pool.submit(export, folder, exe, key, verify) for key in inputs()}
        exports = collect(files, "exports", failures)
        report["exports"] = exports
        jobs = {f"{style}-{age}": pool.submit(study, folder, exports, (style, age), verify)
                for style, age in CASES}
        report["cases"] = list(collect(jobs, "cases", failures).values())
        tests = {"geometry": ["test_hairline.py"], "turn": ["test_hair_turn.py"],
                 "publication": ["test_hairline.py", "bob-26-warm", "bob-26-deep"],
                 "damage": ["test_hair_turn.py", "bob-26-warm", "ponytail-26-warm"]}
        controls = {label: pool.submit(control, folder, exports, verify, label, *spec)
                    for label, spec in tests.items()}
        report["controls"] = collect(controls, "controls", failures)
    if failures:
        report["failures"] = failures
        raise ValueError(f"{len(failures)} unsuccessful checks ({', '.join(failures)})")


def review_frame(frame):
    """Keep the sampled warning even if skin or a gap breaks that line between samples."""
    outline = frame["outline"]
    view = {k: frame[k] for k in ("file", "angle_deg", "time_s", "samples", "bounce", "features", "camera", "sha256")}
    sides = {}
    for side in outline["inspect_over_10_mm"]:
        entry = outline["sides"][side]
        sample = entry["longest"]
        visible = entry["visible_multiple"]
        line = visible or sample
        row = dict(start=line["start_px"], end=line["end_px"], mm=line["span_mm"], sampled_mm=sample["span_mm"])
        if visible:
            profile = visible["between_samples"]["profile"]
            row.update(strips=len({p["strip"] for p in profile["pieces"]}), depth_step=profile["max_depth_step_mm"],
                       pieces=profile["pieces"], extra_strips=profile["extra_strips"])
            if (line["start_px"], line["end_px"]) != (sample["start_px"], sample["end_px"]):
                row["sample"] = dict(start=sample["start_px"], end=sample["end_px"])
        sides[side] = row
    return dict(view, sides=sides)


def review_page(folder, cases, verify):
    """Make the saved photographs inspectable without a web server or a second renderer."""
    entries = []
    for case in cases:
        views = [review_frame(frame) for lane in ("stills", "film") for frame in case[lane]["frames"]]
        entries.append(dict(key=case["key"], main=case["main"]["span_mm"],
                            fringe=case["all_roots"]["span_mm"], views=views))
    body = json.dumps(entries, separators=(",", ":"), allow_nan=False).replace("<", r"\u003c")
    template = HERE / "study_hair.html"
    page = template.read_text(encoding="utf-8").replace("__FRAMES__", body).encode()
    path = folder / "index.html"
    if not verify:
        with path.open("xb") as output:
            output.write(page)
    expected = sha256(page).hexdigest()
    need(matches(path, expected), "changed review page")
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
    start = monotonic()
    folder = args.folder.resolve()
    target = folder/"report.json"
    if args.verify:
        prior = read(target)
        exe = prior["program"]
    else:
        exe = str(args.people.resolve(strict=True))
        folder.mkdir(parents=True)
    sources = {str(p.relative_to(ROOT)): digest(p) for p in INPUTS}
    report = dict(schema="frankenpeople.hair-study/2", program=exe, sources=sources, exports={}, cases=[],
                  controls={}, photographic_acceptance=False, exit_status=1,
                  nape_frame="glTF mm about the head bind, |X| <= 30, Z < -15, Y up",
                  outline="Review exterior spans over 10 mm within half a pixel of the chord. "
                          "Visible spans require two strips with positive width and no intervening skin. "
                          "Several strips can belong to different locks. Inspect the photograph for gaps.",
                  density="15 mm full rising transition. Check the measured bands for additional peaks.")
    if not args.verify:
        report.update(command=sys.argv, program_sha256=digest(Path(exe)))
    try:
        if args.verify:
            need(prior["exit_status"] == 0 and sources == prior["sources"], "failed report or changed study")
            need(matches(Path(exe), prior["program_sha256"]), "changed people executable")
        measure(folder, exe, args.verify, args.jobs, report)
        need(len({c["film"]["renderer"] for c in report["cases"]}) == 1, "mixed renderers")
        report["review_sha256"] = review_page(folder, report["cases"], args.verify)
        need(all(matches(ROOT/k, sha) for k, sha in sources.items()), "study changed during run")
        need(all(matches(folder/r["file"], r["sha256"]) for r in report["exports"].values()), "changed files")
        if args.verify:
            need(all(v == prior[k] for k, v in report.items() if k != "exit_status"), "saved result differs")
        else:
            need(matches(Path(exe), report["program_sha256"]), "program changed during run")
        report["exit_status"] = 0
    except Exception as err:
        report["error"] = str(err) or type(err).__name__
        print("study failed.", report["error"], file=sys.stderr)
    finally:
        if not args.verify:
            store(target, dict(report, elapsed_s=monotonic()-start))
    return report["exit_status"]


if __name__ == "__main__":
    sys.exit(main())
