"""Separate trunk inflation from shoulder motion on saved, untextured GLBs.

Run check_breath.py PROGRAM OUT. The only change between the two readings
of each frame is setting the Ribs and Belly morphs to zero in memory.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
from copy import copy
from pathlib import Path
import sys

import numpy as np

from check_motion_surface import Export, volume
from study_command import command, digest
from study_files import matches, read, store

CASES = {
    "man": ("34y man 5ft 11in 185lb 12% body fat long legs", 0.5),
    "child": ("3.5 year old girl weighing 37.5 pounds and normal height", 0.25),
    "heavy": ("55y man 175cm 120kg", 0.5),
    "woman": ("30y woman 160cm 48kg", 0.4),
    "standard": ("26y man 178cm 74kg", 0.6),
    "standard2": ("26y woman 165cm 60kg", 0.5),
}
FPS = 4
LIMITS = {"inflation_fraction": 0.05, "shoulder_fraction": 0.10}
HERE = Path(__file__).resolve().parent


def require(ok, message):
    if not ok:
        raise ValueError(message)


def diagnose(full_l, lifted_l, rest_l, requested_l, rise_m):
    """Volumes in litres, relative errors signed and dimensionless."""
    require(requested_l > 0 and len(rise_m) == 2 and
            np.isfinite([full_l, lifted_l, rest_l, requested_l, *rise_m]).all(), "invalid breath")
    gain = full_l - lifted_l
    extra = lifted_l - rest_l
    failures = []
    if abs(gain/requested_l - 1) >= LIMITS["inflation_fraction"]:
        failures.append("trunk inflation")
    if abs(extra/requested_l) >= LIMITS["shoulder_fraction"]:
        failures.append("shoulder volume")
    if min(rise_m) <= 0:
        failures.append("missing shoulder lift")
    return dict(requested_l=requested_l, full_l=full_l, lifted_l=lifted_l, still_l=rest_l,
                gain_l=gain, shoulder_l=extra, shoulder_rise_m=rise_m, failures=failures)


def measure(clip, amount):
    """Read both slopes of a triangular breath. Keep the original transforms and weights."""
    times = np.arange(2*FPS+1)/FPS
    require(np.array_equal(clip.times, times), "different breath clock")
    (mesh, _), = clip.strengths
    names = clip.doc["meshes"][mesh]["extras"]["targetNames"]
    require(names.count("Ribs") == names.count("Belly") == 1, "missing or duplicate breath channels")
    air = [names.index("Ribs"), names.index("Belly")]
    weights = clip.channels[mesh, "weights"]
    expected = amount * (1 - np.abs(times-1))
    # The exporter rounds each weight to binary32.
    require(np.allclose(weights[:, air], expected[:, None]*[0.65, 0.35],
                        atol=0, rtol=np.finfo(np.float32).eps), "missing or mis-scaled breath")
    empty = copy(clip)
    empty.channels = clip.channels.copy()
    reduced = weights.copy()
    reduced[:, air] = 0.
    empty.channels[mesh, "weights"] = reduced
    joints = [clip.nodes[i]["name"] for i in clip.joints]
    arms = [clip.joints[joints.index("upperarm01."+side)] for side in ("L", "R")]

    def litres(points):
        return 1000 * volume(points, clip.faces)

    rest, initial = clip.skin(0, 0)
    still = litres(rest)
    require(still > 0, "nonpositive rest volume")
    rows = []
    for i in range(1, len(times)-1):
        full, raised = clip.skin(i, 0)
        lifted, same = empty.skin(i, 0)
        require(np.array_equal(raised, same), "skeleton changed during readback")
        # glTF Y is up. The pivot order here and in the report is anatomical left, right.
        rise = (raised[arms, 1]-initial[arms, 1]).tolist()
        row = diagnose(litres(full), litres(lifted), still, float(expected[i]), rise)
        rows.append(dict(time_s=float(times[i]), **row))
    require(np.array_equal(rest, clip.skin(len(times)-1, 0)[0]), "breath did not return to rest")
    return rows


def export(folder, program, verb, who, file, *options):
    receipt = read(command(folder, verb, program, verb, who, "--detail", "surface",
                           "--json", *options, "-o", file))["data"]
    artifact = receipt["artifact"]
    require(artifact["published"] and matches(file, artifact["sha256"]), f"wrong {verb} output")
    return receipt


def study(folder, program, who, amount):
    folder.mkdir()
    pose = export(folder, program, "pose", who, folder/"stand.glb", "--preset", "stand")
    clip = folder/"lift.json"
    keys = [dict(time_s=i, pose=dict(pose["pose"], breath_l=t)) for i, t in enumerate((0., amount, 0.))]
    store(clip, dict(easing="linear", keys=keys))
    file = folder/"moving.glb"
    data = export(folder, program, "animate", who, file, "--clip", clip, "--fps", FPS)
    model = Export(file)
    identity = model.doc["asset"]["extras"]
    require(data["person"]["id"] == pose["person"]["id"] == identity["id"], "mixed fits")
    rows = measure(model, amount)
    ok = not any(r["failures"] for r in rows)
    worst = max(abs(r["shoulder_l"]/r["requested_l"]) for r in rows)
    return dict(person=data["person"], model=identity["model"], source=identity["shapeBasis"],
                clip_sha256=digest(clip), glb_sha256=digest(file), samples=rows,
                max_shoulder_fraction=worst, exit_status=int(not ok))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("people", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--jobs", type=int, default=1)
    args = parser.parse_args()
    if not __debug__ or args.jobs < 1:
        parser.error("enable assertions and use a positive worker count")
    dest, program = args.out.resolve(), args.people.resolve()
    dest.mkdir(parents=True)
    report = dict(argv=sys.argv, fps=FPS, limits=LIMITS, shoulder_order=["L", "R"],
                  subjects={}, exit_status=1, photographic_acceptance=False)

    def run(name):
        try:
            result = study(dest/name, program, *CASES[name])
            print(name, "max shoulder fraction", round(result["max_shoulder_fraction"], 6),
                  "exit", result["exit_status"], flush=True)
            return result
        except Exception as err:
            print(name, "failed", str(err), flush=True)
            return dict(exit_status=1, error=str(err))

    try:
        report["program_sha256"] = digest(program)
        scripts = ("check_breath.py", "check_motion_surface.py", "study_files.py", "study_command.py")
        report["scripts"] = {k: digest(HERE/k) for k in scripts}
        with ThreadPoolExecutor(max_workers=args.jobs) as pool:
            report["subjects"] = dict(zip(CASES, pool.map(run, CASES), strict=True))
        require(matches(program, report["program_sha256"]) and
                all(matches(HERE/k, sha) for k, sha in report["scripts"].items()), "input changed")
        require(all(r["exit_status"] == 0 for r in report["subjects"].values()), "failed breath")
        report["exit_status"] = 0
    except Exception as err:
        report["error"] = str(err)
        print(str(err), file=sys.stderr)
    finally:
        store(dest/"report.json", report)
    return report["exit_status"]


if __name__ == "__main__":
    raise SystemExit(main())
