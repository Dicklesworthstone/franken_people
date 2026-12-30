"""Replay the two-sole publication check on synthetic surface GLBs.

python3 scripts/study_sole_hold.py out/holds --people target/release/people

The reader runs as a separate command on the delivered bytes. Its interval
bounds are numerical and only cover the two soles of these squat motions.
"""
import argparse
import json
from pathlib import Path
import struct
import sys
import time

from study_command import ROOT, digest, run
from study_files import matches, read, store


def require(condition, message):
    if not condition:
        raise ValueError(message)


def invoke(folder, label, *args):
    output = folder / (label + ".log")
    receipt = folder / (label + ".command.json")
    start = time.monotonic()
    try:
        run(output, *args, record=receipt)
    except ValueError:
        if not receipt.exists() or read(receipt)["exit_status"] is None:
            raise
    return (read(receipt)["exit_status"], output, time.monotonic() - start)


def unpack(blob):
    magic, version, size, length, kind = struct.unpack_from("<4sIII4s", blob)
    require((magic, version, size, kind) == (b"glTF", 2, len(blob), b"JSON"), "bad GLB")
    end = 20 + length
    require(blob[end+4:end+8] == b"BIN\0", "missing BIN")
    return json.loads(blob[20:end]), end + 8


def disturb(source, path):
    """Change one packed root key without touching the clock or the old receipt."""
    blob = bytearray(source.read_bytes())
    doc, start = unpack(blob)
    animation, = doc["animations"]
    channel, = [c for c in animation["channels"]
                if c["target"] == {"node": 0, "path": "translation"}]
    sampler = animation["samplers"][channel["sampler"]]
    a = doc["accessors"][sampler["output"]]
    view = doc["bufferViews"][a["bufferView"]]
    key = a["count"] // 2
    require(0 < key < a["count"] - 1 and a["type"] == "VEC3" and a["componentType"] == 5126,
            "expected interior VEC3 root key")
    offset = (start + view.get("byteOffset", 0) + a.get("byteOffset", 0)
              + key * view.get("byteStride", 12))
    x, = struct.unpack_from("<f", blob, offset)
    struct.pack_into("<f", blob, offset, x + 0.005)
    with path.open("xb") as f:
        f.write(blob)
    return dict(key=key, axis="glTF X", delta_m=0.005, source_sha256=digest(source))


def measure(path, expected):
    status, output, seconds = invoke(
        path.parent, path.stem + "-read", sys.executable, "-B", ROOT / "scripts/check_squat.py",
        "--require-sole-report", "--intervals", path)
    rows = [json.loads(line) for line in output.read_bytes().splitlines()]
    row, = [r for r in rows if r.get("file") == path.name]
    require(matches(path, row["sha256"]), "reader saw different bytes")
    require(row["passed"] == expected and status == int(not expected), str(row["failures"]))
    sides = row["intervals"]["sides"]
    for side in ("L", "R"):
        counts = sides[side]
        require(counts["unresolved"] == 0, f"unresolved interval on {side}")
        require((counts["violated"] == 0) == expected, f"wrong decision on {side}")
    return dict(sha256=row["sha256"], bytes=path.stat().st_size, reader_exit=status,
                reader_s=seconds, intervals=row["intervals"], support=row["support"],
                failures=row["failures"])


def export(folder, people, example, fps, request, reference):
    path = folder / (f"{example}-{fps}-" + ("checked" if request else "ordinary") + ".glb")
    # The same coarse grid fits the smaller subject. The height and
    # travel limits apply to actual metres, independently of frame rate.
    expected = (example, fps) != ("adult", 8)
    args = [people, "animate", "--example", example, "--motion", "squat", "--seconds", "2.5",
            "--fps", fps, "-o", path, "--json"]
    if request:
        args.append("--verify-sole-hold")
    status, output, seconds = invoke(folder, path.stem, *args)
    result = dict(example=example, fps=fps, requested=request, program_exit=status,
                  elapsed_s=seconds, published=path.exists())
    if request and not expected:
        error = read(output.with_suffix(".log.err"))["error"]
        require(status != 0 and not path.exists(), "refused export wrote bytes")
        require(error["code"] == "sole_hold_violated" and "interval" in error["message"]
                and "--fps" in error["hint"], str(error))
        return dict(result, status="violated", error=error, ordinary_sha256=reference["sha256"])
    require(status == 0 and path.is_file(), f"missing export {path}")
    data = read(output)["data"]
    blob = path.read_bytes()
    doc, start = unpack(blob)
    published = data["artifact"]
    extras = doc["asset"]["extras"]
    embedded = extras["soleMotion"]
    delivery = embedded["delivery"]
    expected_status = "verified" if request else "unverified"
    require(published["published"] and published["bytes"] == len(blob)
            and matches(path, published["sha256"]), "publication receipt mismatch")
    require(published["sole_motion"] == embedded and extras["playback"]["fps"] == fps,
            "rate or measurements changed")
    require(data["sole_hold"] == delivery["status"] == expected_status, "wrong assurance")
    audit = measure(path, expected)
    if request:
        ordinary = folder / f"{example}-{fps}-ordinary.glb"
        other = ordinary.read_bytes()
        original, base = unpack(other)
        require(blob[start:] == other[base:] and doc["animations"] == original["animations"]
                and doc["nodes"] == original["nodes"], "verification changed playback")
        require(delivery["fps"] == fps and delivery["key_intervals"] == fps * 2.5
                and delivery["interval_s"] == [0, 2.5], "wrong delivery grid")
        for side in ("L", "R"):
            bound = delivery[side]["bound"]
            observed = audit["intervals"]["sides"][side]["observed_displacement_m"]
            require(observed <= bound["peak_displacement_m"] < 0.002,
                    f"travel bound disagrees on {side}")
            for phase in ("keys", "midpoints"):
                measured = audit["support"][side][phase]
                require(-0.0015 <= bound["min_floor_m"] <= measured["min_floor_m"]
                        <= measured["max_floor_m"] <= bound["max_floor_m"] <= 0.0015,
                        f"floor bound disagrees on {side}")
    return dict(result, **audit, status=expected_status, delivery=delivery,
                model=extras["model"], basis_sha256=extras["shapeBasis"])


def study(folder, people):
    folder.mkdir(parents=True)
    checks = {}
    for name in ("adult", "child"):
        for fps in (8, 24):
            ordinary = None
            for request in (False, True):
                label = f"{name}-{fps}-" + ("checked" if request else "ordinary")
                try:
                    checks[label] = export(folder, people, name, fps, request, ordinary)
                    if not request:
                        ordinary = checks[label]
                except (OSError, ValueError, KeyError, IndexError, TypeError, struct.error) as exc:
                    checks[label] = dict(status="error", error=str(exc))
                print(label, checks[label]["status"], flush=True)
    path = folder / "damaged.glb"
    try:
        edit = disturb(folder / "adult-24-checked.glb", path)
        audit = measure(path, False)
        require(any("displaced sole" in issue for issue in audit["failures"]), "missed edited key")
        checks["damaged"] = dict(status="violated", edit=edit, **audit)
    except (OSError, ValueError, KeyError, IndexError, TypeError, struct.error) as exc:
        checks["damaged"] = dict(status="error", error=str(exc))
    print("damaged", checks["damaged"]["status"], flush=True)
    counts = {kind:sum(r["status"] == kind for r in checks.values())
              for kind in ("verified", "violated", "unverified", "unknown", "skipped", "error")}
    scripts = ("study_sole_hold.py", "study_command.py", "study_files.py", "check_squat.py",
               "sole_bounds.py", "check_motion_surface.py")
    first = next((k for k, v in checks.items() if v["status"] == "error"), None)
    store(folder / "summary.json", dict(
        argv=sys.argv, people_sha256=digest(people),
        scripts={s:digest(ROOT / "scripts" / s) for s in scripts}, cases=checks,
        first_error=first, counts=counts, passed=first is None))
    if first is not None:
        raise SystemExit(f"see {folder}/summary.json, first failure {first}")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("output", type=Path)
    cli.add_argument("--people", required=True, type=Path)
    args = cli.parse_args()
    study(args.output.resolve(), args.people.resolve(strict=True))
