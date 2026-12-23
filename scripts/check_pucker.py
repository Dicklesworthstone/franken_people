"""Measure the groove beside pursed lips on both fitted adult examples.

python3 scripts/check_pucker.py path/to/people new-output-folder

The two endpoints of a section can move together even when its middle
creases. Check both the tilt and the bow of the change in profile. Distances
use the same 64.2 mm eye spacing as check_face.py. These are smoothness
limits for the expression, not measurements of human tissue.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

from check_face import ACTS, Fault, Head, Skin, crossings, need, run

# A change of slope of 1 in 5 over 4 mm. The second bound is the
# maximum relief allowed for the intentional pucker lines in mouth.rs.
TILT_MM = 0.8
BOW_MM = 0.15
KEYS = [
    ("rest", 0, {}),
    ("pucker", 0, {"pucker": 1}),
    ("jaw", 4, {}),
    ("oo", 4, {"pucker": 0.5, "funnel": 0.6}),
]


def stations(skin):
    """Find the outside of each relaxed cheek once. Follow the same skin throughout."""
    for side in (-1, 1):
        seam = skin.seam(side * 19)
        for radius in range(26, 34):
            x = side * radius
            line, _, sense, _, (which, weights) = crossings(
                skin.rest, skin.faces, 1, (x, seam - 4), (x, seam + 4), (1., 1.))
            _, first = np.unique(line, return_index=True)
            need(len(first) == 9 and np.all(sense[first] < 0), f"missing cheek at x={x}")
            yield x, float(seam), skin.faces[which[first]], weights[first]


def profile(name, strength, delta, columns):
    """Measure a change of shape after subtracting the matching relaxed pose."""
    rows, faults = [], []
    # A file with no action would have perfectly smooth cheeks.
    peak = float(np.linalg.norm(delta, axis=1).max())
    need(np.isfinite(peak) and peak >= ACTS["pucker"][1] * strength, f"{name} moves only {peak:g} mm")
    for x, z, triangles, weights in columns:
        forward = -(delta[triangles, 1] * weights).sum(1)
        need(np.isfinite(forward).all(), f"{name} invalid displacement at x={x}")
        tilt = forward[4:] - forward[:-4]
        bow = forward[2:-2] - (forward[:-4] + forward[4:]) / 2
        rows.append(dict(action=name, x=x, seam_z=z, forward=forward.tolist(),
                         tilt=tilt.tolist(), bow=bow.tolist()))
        for field, values, limit in (("tilt", tilt, TILT_MM), ("bow", bow, BOW_MM)):
            for offset, value in zip(range(-2, 3), values, strict=True):
                if abs(value) > limit:
                    faults.append(f"{name} at x={x}, z=seam{offset:+d} has {field} "
                                  f"{value:.4f} mm, limit ±{limit:g} mm")
    return peak, rows, faults


def measure(head):
    need(np.array_equal(head.times, np.arange(4)), "expected four samples one second apart")
    jaw = [head.jaw(i) for i in range(4)]
    need(np.allclose(jaw, [k[1] for k in KEYS], atol=1e-4, rtol=0), f"wrong jaw angles {jaw}")
    skin = Skin(head, head.rest())
    poses = [skin.join(head.pose(i))[0] for i in range(4)]
    columns = list(stations(skin))
    rows, faults, motion = [], [], {}
    for i in (1, 3):
        name, _, strengths = KEYS[i]
        delta = poses[i] - poses[i - 1]
        peak, measured, failures = profile(name, strengths["pucker"], delta, columns)
        motion[name] = peak
        rows.extend(measured)
        faults.extend(failures)
    return dict(jaw_deg=jaw, peak_mm=motion, rows=rows, faults=faults,
                max_seam_tilt=max(abs(r["tilt"][2]) for r in rows),
                max_tilt=max(abs(v) for r in rows for v in r["tilt"]),
                max_bow=max(abs(v) for r in rows for v in r["bow"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("out", type=Path)
    args = parser.parse_args()
    program = args.program.resolve(strict=True)
    digest = sha256(program.read_bytes()).hexdigest()
    args.out.mkdir(parents=True)
    clip = args.out / "pucker.json"
    clip.write_text(json.dumps(dict(easing="linear", keys=[
        dict(time_s=i, pose=dict(support="free", angles_deg=dict(jaw=jaw), expression=actions))
        for i, (_, jaw, actions) in enumerate(KEYS)])))
    results = {}
    for example in ("man", "woman"):
        glb = args.out / f"{example}.glb"
        cmd = ["portrait", "--example", example, "--hair", "none", "--clip",
               str(clip), "--fps", "1", "-o", str(glb), "--json"]
        try:
            result = json.loads(run(program, *cmd))
        except json.JSONDecodeError as error:
            raise Fault(f"{example} portrait returned invalid JSON: {error}") from error
        data = measure(Head(glb))
        results[example] = dict(command=cmd, receipt=result, sha256=sha256(glb.read_bytes()).hexdigest(),
                                **data)
        print(f"{example}  {len(data['faults'])} faults in {len(data['rows']) * 5} sections. "
              f"Max tilt {data['max_tilt']:.4f} mm, bow {data['max_bow']:.4f} mm.")
    need(sha256(program.read_bytes()).hexdigest() == digest, "program changed during the study")
    failed = any(r["faults"] for r in results.values())
    report = dict(program=str(program), program_sha256=digest, units="mm", keys=KEYS,
                  offsets=list(range(-2, 3)), forward_offsets=list(range(-4, 5)),
                  tilt_limit=TILT_MM, bow_limit=BOW_MM, examples=results, exit=int(failed))
    (args.out / "report.json").write_text(json.dumps(report, indent=1, allow_nan=False) + "\n")
    return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except Fault as error:
        raise SystemExit(f"check_pucker.py: {error}")
