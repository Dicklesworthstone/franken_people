"""Read the facial surface in the head frame from a neutral, fitted GLB.

Record frontal sections through both cheeks and temples, a central profile
and lateral sections through the jaw. The landmarks are geometric proxies.
No skeleton correspondence is assumed. In the saved maps rows go up the
face and columns go outwards from the midline.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys

import numpy as np

from check_profile import Export, MissingSection, meridian

# Positions along the 64.2 mm reference eye spacing used by check_profile.
# Integer columns and rows permit exact indexing of both sides of a chord.
X = np.arange(20, 63, 2)
Y = np.arange(-46, 33)
UNSCORED = (Y[:, None] < -32) & (X[None, :] > 50)
# Geometric limits, not population percentiles. On a 24 mm chord a 0.5 mm
# rise corresponds to a 144 mm radius. A 20 degree turn across 3 mm gives a
# ridge of radius about 9 mm. Allow isolated high curvature near a brow.
MIN_RISE_M = .0005
MAX_RIDGE_RAD = np.deg2rad(20.)


def outside_cheek(points, faces, sign, unit):
    """Test a missed ray against the actual outer edge at its height.

    A narrow jaw can end before the bottom corners of the diagnostic
    map. Intersect triangles horizontally, independently of meridian.
    A gap on the inside of that outline still fails the vertical cut.
    """
    x, y = sign*points[:, 0], points[:, 1]
    edge = []
    for h in Y*unit:
        above = (y > h)[faces]
        cut = faces[above.any(axis=1) & ~above.all(axis=1)]
        i, j = cut.ravel(), np.roll(cut, -1, axis=1).ravel()
        hit = (y[i] > h) != (y[j] > h)
        i, j = i[hit], j[hit]
        if not len(i):
            raise ValueError("missing horizontal facial section")
        t = (h-y[i])/(y[j]-y[i])
        edge.append(np.max(x[i]+t*(x[j]-x[i])))
    return X[None, :]*unit > np.asarray(edge)[:, None]


def frontal_grid(points, faces, sign, unit):
    outside = None
    grid = np.full((len(Y), len(X)), np.nan)
    for j, x in enumerate(sign*X*unit):
        try:
            grid[:, j] = meridian(points, faces, x, Y*unit)
        except MissingSection:
            if outside is None:
                outside = outside_cheek(points, faces, sign, unit)
            inside = ~outside[:, j]
            if inside.all():
                raise
            grid[inside, j] = meridian(points, faces, x, Y[inside]*unit)
    return grid, outside


def measure_grid(surface, unit, outside=None):
    if outside is None:
        outside = np.zeros((len(Y), len(X)), dtype=bool)
    # Require every measured chord and its full stencil. Only the unscored
    # lower outer corners can fall outside the silhouette. Keep those null
    # in both maps, including turns that would need the missing samples.
    if (surface.shape != UNSCORED.shape or outside.shape != UNSCORED.shape
            or np.any(outside & ~UNSCORED) or np.any(outside[:, :-1] & ~outside[:, 1:])
            or not np.array_equal(np.isnan(surface), outside) or np.isinf(surface).any()):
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
                outside_samples=int(outside.sum()),
                turns_rad=np.ma.masked_invalid(turn).tolist(),
                depth_m=np.ma.masked_invalid(surface).tolist())


def faults(metrics):
    if metrics["cheek_rise_m"] < MIN_RISE_M:
        yield "flat cheek"
    if metrics["temple_ridge_rad"] > MAX_RIDGE_RAD:
        yield "continuous brow to temple ridge"


def negative_controls():
    if not __debug__:
        raise RuntimeError("enable assertions for profile checks")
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
    # A sloping outline cuts the outer corner. It must leave missing
    # measurements explicit and can never excuse a gap within the face.
    plane = np.array([[0., -50., 1.], [60., -50., 1.], [70., 40., 1.], [0., 40., 1.]])
    grid, outside = frontal_grid(plane*.001, np.array([[0, 1, 2], [0, 2, 3]]), 1, .001)
    data = measure_grid(grid, .001, outside)
    if (data['depth_m'][0][-1] is not None or data['turns_rad'][0][-1] is not None
            or data['depth_m'][20][-1] is None or not data['outside_samples']):
        raise ValueError("lost the silhouette in the diagnostic map")
    holes = [(0, -3, False), (0, -3, True), (30, -1, True), (20, 4, False)]
    for row, col, mark in holes:
        damaged, mask = grid.copy(), outside.copy()
        damaged[row, col], mask[row, col] = np.nan, mark
        try:
            measure_grid(damaged, .001, mask)
        except ValueError:
            continue
        raise ValueError("accepted an incomplete section")
    # An outline ending before the last column no longer contains
    # the brow-to-temple stencil. Record the holes on the correct side.
    narrow = plane.copy()
    narrow[1:3, 0] = 61.
    tiles = np.array([[0, 1, 2], [0, 2, 3]])
    try:
        meridian(narrow*.001, tiles, .062, Y*.001)
    except MissingSection as error:
        if error.axis != "x" or error.at != .062 or error.ys != (Y*.001).tolist():
            raise ValueError("lost a missing section")
    else:
        raise ValueError("accepted a section beyond the outline")
    # Leave the entire jaw off a flat sheet, and stop it short on
    # the left. The right cheek is still measurable, including its fault.
    narrow[[0, 3], 0] = -70.
    partial = sections(narrow*.001, tiles, {}, .001)
    missing = partial["missing_sections"]
    if (not partial["exit"] or "profile" in partial or "left" in partial
            or len(missing["left"]["outside_xy_m"]) != len(Y) - np.sum(Y < -32)
            or missing["profile"]["axis"] != "x"
            or "right flat cheek" not in partial["errors"]
            or "malar_projection_m" in partial["right"]):
        raise ValueError("lost a valid cheek or accepted an incomplete head")
    origin = np.zeros(3)
    if not np.isclose(included([1., 0., 0.], origin, [0., 1., 0.]), np.pi/2):
        raise ValueError("incorrect angle between perpendicular segments")
    try:
        included(origin, origin, [0., 1., 0.])
    except ValueError:
        pass
    else:
        raise ValueError("measured a jaw angle with a missing side")
    return 6 + len(holes)


def included(a, b, c):
    u, v = np.asarray(a)-b, np.asarray(c)-b
    if not (np.isfinite([u, v]).all() and np.linalg.norm(u) and np.linalg.norm(v)):
        raise ValueError("missing or coincident profile points")
    return float(np.arctan2(np.linalg.norm(np.cross(u, v)), np.dot(u, v)))


def lower_face(face, faces, ears, unit):
    """Use skin only. Record locations as X, up and anterior in the eye frame."""
    heights = np.arange(-125, 26, .25)*unit
    line = meridian(face, faces, .01*unit, heights)

    def central(low, high, sign):
        valid, = np.where((heights >= low*unit) & (heights <= high*unit))
        i = valid[np.argmax(sign*line[valid])]
        return np.array([.01*unit, heights[i], line[i]])

    n = central(-9., 12., -1)
    sn = central(-56., -42.25, -1)
    tip = central(-45., -23., 1)
    chin = central(-113., -86., 1)
    info = dict(root_m=n.tolist(), tip_m=tip.tolist(), subnasal_m=sn.tolist(), chin_m=chin.tolist(),
                nose_projection_m=float(tip[2]-sn[2]), chin_projection_m=float(chin[2]-sn[2]),
                convexity_rad=included(n, sn, chin), with_nose_rad=included(n, tip, chin))
    corners, cheekbones = [], []
    for side, sign in (("left", 1), ("right", -1)):
        # The projection in front of the bowl, at its lower entrance.
        # Scale both windows to the ear itself, including the free lobe.
        ear = ears[side]
        u, v, w = ear.T
        if not (np.ptp(v) > 0 and np.ptp(w) > 0):
            raise ValueError("collapsed ear")
        h = (v-v.min()) / np.ptp(v)
        d = (w-w.max()) / np.ptp(w)
        candidates, = np.where((d >= -.32) & (h > .30) & (h < .50))
        if not len(candidates):
            raise ValueError("missing tragus")
        tragus = ear[candidates[np.argmax(sign*u[candidates])]]
        # In front of the ear use the actual widest vertex of the arch.
        x, y, z = face.T
        candidates, = np.where((y > -32*unit) & (y < -9*unit) & (z > w.max()) & (z < -24*unit))
        if not len(candidates):
            raise ValueError("missing cheekbone")
        zy = face[candidates[np.argmax(sign*x[candidates])]]
        # Below and anterior to the ear, where the side turns from neck
        # into jaw. Measure the largest rise over the same 14 mm span on
        # five neighbouring sections. Use the median height of the turn.
        depths = tragus[2]+np.arange(10, 21, 2.5)*unit
        levels = np.arange(-115, -52)*unit
        lateral = face[:, [2, 1, 0]]*[1, 1, sign]
        spans = np.stack([meridian(lateral, faces, z, levels, axis="z") for z in depths])
        rise = spans[:, 14:] - spans[:, :-14]
        middle = levels[7:-7]
        peak = np.argmax(np.where((middle >= -105*unit) & (middle <= -65*unit), rise, -np.inf), axis=1)
        if not (rise[np.arange(len(depths)), peak] > 0).all():
            raise ValueError("missing neck to jaw turn")
        i = int(np.median(peak))
        go = np.array([sign*spans[2, i+7], middle[i], depths[2]])
        info[side] = dict(tragus_m=tragus.tolist(), jaw_m=go.tolist(), arch_m=zy.tolist(),
                          jaw_angle_rad=included(tragus, go, chin),
                          turn_heights_m=middle[peak].tolist(),
                          jaw_rise_m=rise[np.arange(len(depths)), peak].tolist())
        corners.append(go)
        cheekbones.append(zy)
    info["jaw_width_m"] = float(corners[0][0]-corners[1][0])
    info["arch_width_m"] = float(cheekbones[0][0]-cheekbones[1][0])
    if min(info["jaw_width_m"], info["arch_width_m"]) <= 0:
        raise ValueError("nonpositive facial breadth")
    info["width_ratio"] = info["jaw_width_m"]/info["arch_width_m"]
    return info


def inspect(path):
    model = Export(path, shared_meshes=["face"])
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
    ears = {}
    for name, part_name in (("left", "pinna_L"), ("right", "pinna_R")):
        part = Export(path, shared_meshes=[part_name], blob=model.blob)
        ears[name] = (part.skin(0, 0.)[0]-eyes.mean(axis=0)) @ head
    info.update(sections(face, model.faces, ears, unit))
    return info


def sections(face, faces, ears, unit):
    """Measure the jaw and each cheek independently. A missed section still fails the head."""
    info, missing, errors = {}, {}, []

    def failure(site, error):
        errors.append(f"{site} {error}")
        if isinstance(error, MissingSection):
            missing[site] = dict(axis=error.axis, at_m=error.at, heights_m=error.ys)

    try:
        profile = lower_face(face, faces, ears, unit)
    except (MissingSection, ValueError) as error:
        failure("profile", error)
    else:
        info["profile"] = profile
        info["subnasal_yz_m"] = profile["subnasal_m"][1:]

    for sign, name in ((1., "left"), (-1., "right")):
        outside = None
        try:
            grid, outside = frontal_grid(face, faces, sign, unit)
            data = measure_grid(grid, unit, outside)
        except (MissingSection, ValueError) as error:
            failure(name, error)
            if outside is not None:
                # Only report samples required by the original measurement.
                rows, cols = np.nonzero(outside & ~UNSCORED)
                if len(rows):
                    xy = np.column_stack([sign*X[cols], Y[rows]]) * unit
                    missing[name] = dict(outside_xy_m=xy.tolist())
            continue
        if "profile" in info:
            # The malar projection requires a measured subnasal point.
            malar = grid[(Y >= -32) & (Y <= -18), X.tolist().index(46)]
            data["malar_projection_m"] = float(malar.max()-profile["subnasal_m"][2])
        info[name] = data
        errors.extend(name+" "+error for error in faults(data))
    if missing:
        info["missing_sections"] = missing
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
    controls = negative_controls()
    with args.report.open("x", encoding="utf-8") as stream, ProcessPoolExecutor(max_workers=2) as pool:
        checks = list(pool.map(check, args.portraits))
        for row in checks:
            print("FAIL" if row["exit"] else "ok", row["path"], *row["errors"], flush=True)
        status = int(any(row["exit"] for row in checks) or len(checks) != len(args.portraits))
        json.dump(dict(command=sys.argv, cases=checks, negative_controls=controls,
                       frame="eye midpoint, +X anatomical left, +Y up, +Z anterior",
                       units={"length": "m", "angle": "rad"},
                       minimum_rise_m=MIN_RISE_M, maximum_turn_rad=MAX_RIDGE_RAD,
                       exit=status), stream, allow_nan=False)
    return status


if __name__ == "__main__":
    sys.exit(main())
