"""Read the facial surface in the head frame from a neutral, fitted GLB.

Record the frontal section through each cheek and both temples. The landmarks
are geometric proxies. No skeleton correspondence is assumed. In the saved
maps rows go up the face and columns go outwards from the midline.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

from check_profile import Export, meridian

# Positions along the 64.2 mm reference eye spacing used by check_profile.
# Integer columns and rows permit exact indexing of both sides of a chord.
X = np.arange(20, 63, 2)
Y = np.arange(-46, 33)
# Geometric limits, not population percentiles. On a 24 mm chord a 0.5 mm
# rise corresponds to a 144 mm radius. A 20 degree turn across 3 mm gives a
# ridge of radius about 9 mm. Allow isolated high curvature near a brow.
MIN_RISE_M = .0005
MAX_RIDGE_RAD = np.deg2rad(20.)


def measure_grid(surface, unit):
    if surface.shape != (len(Y), len(X)) or not np.isfinite(surface).all():
        raise ValueError("incomplete frontal grid")

    def patch(a, b, u, v):
        return surface[np.ix_((Y >= a) & (Y <= b), (X >= u) & (X <= v))]

    arc = patch(-32, -20, 26, 50)
    rise = arc[:, 6] - .5*(arc[:, 0]+arc[:, -1])
    # Change of vertical tangent on each side of a point. The two
    # secants run three reference mm, deliberately wider than a pore.
    slope = np.arctan2(surface[3:]-surface[:-3], 3*unit)
    turn = slope[3:]-slope[:-3]
    # A crease from brow to ear runs across several sections. Find the
    # path whose weakest turn is largest, allowing one row per mm of run.
    region = turn[np.ix_((Y[3:-3] >= 1) & (Y[3:-3] <= 21), X >= 50)]
    ridge = 0.
    for sign in (-1., 1.):
        strength = sign*region[:, 0]
        for step in sign*region[:, 1:].T:
            near = np.lib.stride_tricks.sliding_window_view(
                np.pad(strength, 2, constant_values=-np.inf), 5)
            strength = np.minimum(step, near.max(axis=1))
        ridge = max(ridge, float(strength.max()))
    # Depth below the less prominent of two shoulders of a trough.
    # A uniform incline, however steep, has no trough.
    lower = patch(-23, -5, 28, 42)
    hollow = np.minimum(lower[:-10], lower[10:])-lower[5:-5]
    return dict(cheek_rise_m=float(np.median(rise)), temple_ridge_rad=ridge,
                under_lid_recess_m=float(max(0., hollow.max())),
                turns_rad=turn.tolist(), depth_m=surface.tolist())


def faults(metrics):
    if metrics["cheek_rise_m"] < MIN_RISE_M:
        yield "flat cheek"
    if metrics["temple_ridge_rad"] > MAX_RIDGE_RAD:
        yield "continuous brow to temple ridge"


def negative_controls():
    flat = np.zeros((len(Y), len(X)))
    if "flat cheek" not in faults(measure_grid(flat, .001)):
        raise ValueError("accepted a flat cheek")
    groove = flat.copy()
    groove[Y == 10, :] = -.002
    if "continuous brow to temple ridge" not in faults(measure_grid(groove, .001)):
        raise ValueError("accepted a continuous temple crease")
    groove[:, X == 56] = 0.
    if "continuous brow to temple ridge" in faults(measure_grid(groove, .001)):
        raise ValueError("reported an interrupted crease as continuous")


def inspect(path):
    model = Export(path, shared_meshes=("face", "pinna_L", "pinna_R"))
    if len(model.times) != 1:
        raise ValueError("expected a static neutral portrait")
    world = model.transforms(0, 0.)
    joints = {model.nodes[i]["name"]: world[i] for i in model.joints}
    head = joints["head"][:3, :3]
    if not np.allclose(head, joints["jaw"][:3, :3], atol=1e-6):
        raise ValueError("expected a neutral jaw")
    eyes = np.stack([joints["eye."+side][:3, 3] for side in "LR"])
    unit = np.linalg.norm(eyes[0]-eyes[1])/64.2
    if not .0003 < unit < .002:
        raise ValueError("invalid eye spacing")
    face = (model.skin(0, 0.)[0]-eyes.mean(axis=0)) @ head
    marks = model.doc["asset"]["extras"]
    info = {k: marks[k] for k in ("id", "shapeBasis", "model", "portrait")}
    info.update(sha256=sha256(model.blob).hexdigest(), unit_m=float(unit),
                x_m=(X*unit).tolist(), y_m=(Y*unit).tolist(),
                turn_y_m=(Y[3:-3]*unit).tolist())
    # The subnasal point is the recess below the tip of the nose.
    heights = np.arange(-56, -42, .25)*unit
    central = meridian(face, model.faces, .01*unit, heights)
    lowest = int(np.argmin(central))
    info["subnasal_yz_m"] = [float(heights[lowest]), float(central[lowest])]
    errors = []
    for sign, name in ((1., "left"), (-1., "right")):
        grid = np.stack([meridian(face, model.faces, sign*x*unit, Y*unit) for x in X], axis=1)
        data = measure_grid(grid, unit)
        # Project the malar contour under the outer canthus relative
        # to a vertical through the subnasal point, in the head frame.
        malar = grid[(Y >= -32) & (Y <= -18), X.tolist().index(46)]
        data["malar_projection_m"] = float(malar.max()-central[lowest])
        info[name] = data
        errors.extend(name+" "+error for error in faults(data))
    return dict(info, errors=errors, exit=int(bool(errors)))


def check(path):
    try:
        return dict(inspect(path), path=str(path))
    except (OSError, AssertionError, KeyError, ValueError, IndexError) as exc:
        return dict(path=str(path), errors=[repr(exc)], exit=1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    parser.add_argument("portraits", nargs="+", type=Path)
    args = parser.parse_args()
    negative_controls()
    with args.report.open("x") as stream, ProcessPoolExecutor(max_workers=2) as pool:
        checks = list(pool.map(check, args.portraits))
        for row in checks:
            print("FAIL" if row["exit"] else "ok", row["path"], *row["errors"], flush=True)
        status = int(any(row["exit"] for row in checks) or len(checks) != len(args.portraits))
        json.dump(dict(command=sys.argv, cases=checks, negative_controls=3,
                       minimum_rise_m=MIN_RISE_M, maximum_turn_rad=MAX_RIDGE_RAD,
                       exit=status), stream, allow_nan=False)
    return status


if __name__ == "__main__":
    sys.exit(main())
