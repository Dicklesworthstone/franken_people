"""Independently measure a FrankenPeople squat GLB and compare projected landmarks.

Run with one or more *.glb files. Pass --soles for the skinned foot check
at every key and halfway between keys (requires NumPy). Use --require-sole-report
to also reject pre-report exports. --intervals bounds motion between samples.
Only reads the known, trusted exporter dialect.
Every clip gets a JSON line. Any failed clip makes the whole run fail.
The video reference, phase selection and uncertainty are in docs/references.md.
"""
import argparse
from hashlib import sha256
from itertools import product
import json
import math
from pathlib import Path
import struct

FLOOR_LIMIT_M = .0015
SOLE_TRAVEL_LIMIT_M = .002

# Hand-marked approximate projected hip, knee, ankle, shoulder. Left-facing.
# Contact sheet cells are 640 by 480. These are points on a silhouette.
VIDEO = {
    "high": [(350,259),(357,319),(363,380),(369,192)],
    "parallel": [(376,318),(332,320),(361,380),(367,248)],
    "deep": [(384,347),(334,322),(360,380),(365,278)]
}


def quat(a,b):
    x,y,z,w = a
    u,v,r,s = b
    return (w*u+x*s+y*r-z*v,w*v-x*r+y*s+z*u,w*r+x*v-y*u+z*s,w*s-x*u-y*v-z*r)


def transform(q,p,t):
    x,y,z,w = q
    d = quat(quat(q,(*p,0)),(-x,-y,-z,w))
    return tuple(a+b for a,b in zip(d,t))


def frames(blob):
    n, = struct.unpack_from("<I",blob,12)
    doc = json.loads(blob[20:20+n])
    if doc["asset"]["extras"].get("motion") != "kinematic":
        raise ValueError("expected a kinematic clip")

    def get(i):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        if a["componentType"] != 5126 or v.get("byteStride"):
            raise ValueError("expected packed f32")
        stride = {"SCALAR":1,"VEC3":3,"VEC4":4}[a["type"]]
        begin = 28+n+v.get("byteOffset",0)+a.get("byteOffset",0)
        end = begin+stride*a["count"]*4
        return list(struct.iter_unpack(f"<{stride}f",blob[begin:end]))

    anim, = doc["animations"]
    seq = {}
    times = None
    for c in anim["channels"]:
        s = anim["samplers"][c["sampler"]]
        t = get(s["input"])
        if s.get("interpolation", "LINEAR") != "LINEAR":
            raise ValueError("unexpected interpolation")
        if times is None:
            if not 3 <= len(t) <= 1801 or t[0] != (0.,):
                raise ValueError("expected start, bottom and end")
            if any(not math.isfinite(b) or b <= a for (a,), (b,) in zip(t, t[1:])):
                raise ValueError("invalid key times")
        if times is not None and t != times:
            raise ValueError("expected a shared time grid")
        times = t
        ch = c["target"]
        key = ch["node"], ch["path"]
        if key in seq:
            raise ValueError("repeated channel")
        values = get(s["output"])
        if ch["path"] != "weights" and len(values) != len(times):
            raise ValueError("incorrect transform count")
        if not all(math.isfinite(x) for row in values for x in row):
            raise ValueError("non-finite animation")
        seq[key] = values
    joints = doc["skins"][0]["joints"]
    for k, (time,) in enumerate(times):
        points = {}

        def visit(i, r, p):
            node = doc["nodes"][i]

            def value(prop, default):
                if (i,prop) in seq:
                    return seq[i,prop][k]
                return node.get(prop, default)

            pos = transform(r, value("translation",(0,0,0)), p)
            orientation = quat(r, value("rotation",(0,0,0,1)))
            if i in joints:
                points[node["name"]] = pos
            for child in node.get("children",[]):
                visit(child,orientation,pos)
        visit(joints[0], (0,0,0,1), (0,0,0))
        yield time,points


def angles(p):
    h,k,a,s = p
    shank = math.atan2(a[0]-k[0],a[1]-k[1])
    thigh = math.atan2(h[0]-k[0],k[1]-h[1])
    spine = math.atan2(h[0]-s[0],h[1]-s[1])
    return dict(trunk_deg=math.degrees(spine),shank_deg=math.degrees(shank),
                knee_flexion_deg=math.degrees(shank+thigh),
                hip_above_knee_over_shank=(k[1]-h[1])/math.dist(k,a))


def path_change(start, current):
    """Left-facing projection. Scale screen differences by standing shank length."""
    hip, knee, ankle, _ = start
    h, k, a, _ = current
    scale = math.dist(knee, ankle)
    return dict(drop=(h[1]-hip[1])/scale, retreat=(h[0]-hip[0])/scale,
                knee_forward=(knee[0]-k[0])/scale, ankle_travel=math.dist(ankle, a)/scale)


def difference(actual, expected):
    return {key: actual[key] - expected[key] for key in actual}


def compare_side(seq, bottom, side):
    hip, knee, ankle, shoulder = [joint + "." + side for joint in
                                  ("upperleg01", "lowerleg01", "foot", "upperarm01")]

    def project(points):
        return [(-points[k][2], -points[k][1]) for k in (hip, knee, ankle, shoulder)]

    high = project(seq[0][1])
    low = project(bottom)
    change = path_change(high, low)
    reference = {}
    for name in ("parallel", "deep"):
        other = VIDEO[name]
        reference[name] = dict(angles=difference(angles(low), angles(other)),
                               path=difference(change, path_change(VIDEO["high"], other)))
    return dict(high=angles(high), low=angles(low), per_standing_shank=change,
                minus_reference=reference)


def compare_front(seq, bottom):
    """Frontal separation in metres. The barbell photo has no metric scale."""
    result = {}
    for label, name in (("ankle", "foot"), ("knee", "lowerleg01"), ("wrist", "wrist")):
        def span(p):
            return p[name+".L"][0] - p[name+".R"][0]
        widths = [span(points) for _, points in seq]
        result[label] = dict(start_m=widths[0], bottom_m=span(bottom), end_m=widths[-1],
                             min_m=min(widths), max_m=max(widths))
    return result


def support(path, blob, seq, trace=None, *, bounds=None):
    """Track fixed material points. Reselecting the lowest vertices hides slip."""
    if not __debug__:
        raise RuntimeError("enable assertions to check the skinned surface")
    import numpy as np
    from check_motion_surface import Export

    model = Export(Path(path), blob=blob)
    # The native MotionReport subsamples this band. Use every point here.
    # Skinning only depends on the rows for those points and the shared rig.
    # Check the unfiltered positions first. A NaN in the height column
    # would remove a site from the very set being checked.
    if not all(np.isfinite(a).all() for a in (model.vertices, model.binds, *model.targets)):
        raise ValueError("non-finite surface data")
    keep = model.vertices[:, 1] < .004
    model.vertices = model.vertices[keep]
    model.indices = model.indices[keep]
    model.weights = model.weights[keep]
    model.targets = [target[keep] for target in model.targets]
    names = [model.nodes[i]["name"] for i in model.joints]
    hip, knee, ankle, shoulder = [names.index(name + ".L") for name in
                                  ("upperleg01", "lowerleg01", "foot", "upperarm01")]
    masks = {"L": model.vertices[:, 0] > 0, "R": model.vertices[:, 0] < 0}
    report = {}
    for side, mask in masks.items():
        if not mask.any():
            raise ValueError("missing sole: " + side)
        report[side] = {"vertices": int(mask.sum())}
        for phase in ("keys", "midpoints"):
            report[side][phase] = dict(samples=0, min_floor_m=math.inf, max_floor_m=-math.inf,
                                       peak_displacement_m=0., peak_horizontal_m=0.,
                                       peak_vertical_m=0.)
    start = None
    start_hip = None
    if bounds is not None:
        from sole_bounds import SoleIntervals
        audit = SoleIntervals(model, masks, FLOOR_LIMIT_M, SOLE_TRAVEL_LIMIT_M)
    for j in range(2*len(seq)-1):
        k, half = divmod(j, 2)
        phase = "midpoints" if half else "keys"
        points, joints = model.skin(k, half * .5)
        if bounds is not None:
            audit.observe(j, points)
        if not half:
            original = np.array([seq[k][1][name] for name in names])
            if np.linalg.norm(joints-original, axis=1).max() >= 1e-6:
                raise ValueError("joint readers disagree")
        if start is None:
            start = points
            start_hip = joints[hip].copy()
        if trace is not None:
            side = angles([(-joints[i, 2], -joints[i, 1]) for i in (hip, knee, ankle, shoulder)])
            trace.append(dict(time_s=(seq[k][0] + seq[k+half][0]) / 2, key=not half,
                              drop_m=float(start_hip[1]-joints[hip, 1]),
                              retreat_m=float(start_hip[2]-joints[hip, 2]),
                              floor_m=float(points[:, 1].min()),
                              sole_m=float(np.linalg.norm(points-start, axis=1).max()),
                              knee_deg=side["knee_flexion_deg"], trunk_deg=side["trunk_deg"]))
        for side, mask in masks.items():
            row = report[side][phase]
            delta = points[mask] - start[mask]
            floor = float(points[mask, 1].min())
            row["samples"] += 1
            row["min_floor_m"] = min(row["min_floor_m"], floor)
            row["max_floor_m"] = max(row["max_floor_m"], floor)
            for key, values in (("peak_displacement_m", delta),
                                ("peak_horizontal_m", delta[:, [0, 2]]),
                                ("peak_vertical_m", delta[:, 1:2])):
                row[key] = max(row[key], float(np.linalg.norm(values, axis=1).max()))
    if bounds is not None:
        bounds.update(audit.summary)
    return report, model.doc["asset"]["extras"].get("soleMotion")


def compare_report(measured, embedded):
    """Return the worst discrepancy from the exporter's pre-quantization estimate."""
    if not isinstance(embedded, dict):
        raise ValueError("missing sole report")
    if (embedded.get("kind") != "kinematic_before_f32_rounding" or
            embedded.get("travel_origin") != "first_key" or embedded.get("bind_band_m") != .004):
        raise ValueError("wrong sole report convention")
    peak = 0.
    for side, expected in measured.items():
        claimed = embedded.get(side)
        if (not isinstance(claimed, dict) or type(claimed.get("vertices")) is not int
                or claimed["vertices"] != expected["vertices"]):
            raise ValueError("wrong sole vertex count: " + side)
        for tag in ("keys", "midpoints"):
            row = claimed.get(tag)
            actual = expected[tag]
            if (not isinstance(row, dict) or type(row.get("samples")) is not int
                    or row["samples"] != actual["samples"]):
                raise ValueError(f"wrong sole sample count: {side} {tag}")
            for key in sorted(actual.keys() - {"samples"}):
                value = row.get(key)
                if (type(value) not in (int, float) or not math.isfinite(value)
                        or (key.startswith("peak_") and value < 0.)):
                    raise ValueError(f"invalid sole record: {side} {tag} {key}")
                error = abs(value-actual[key])
                if error >= 1e-6:
                    raise ValueError(f"sole estimate disagrees: {side} {tag} {key} {error} m")
                peak = max(peak, error)
            if row["min_floor_m"] > row["max_floor_m"]:
                raise ValueError(f"reversed floor range: {side} {tag}")
    return peak


def measure(path, blob, soles=False, *, trace=None, intervals=False):
    seq = list(frames(blob))
    first, last = seq[0][1], seq[-1][1]
    foot = ["foot.L","toe1-1.L","foot.R","toe1-1.R"]
    limb = ["upperleg01.L","lowerleg01.L","foot.L","upperarm01.L"]
    t, bottom = min(seq, key=lambda row: row[1][limb[0]][1])
    high = angles([(-first[k][2],-first[k][1]) for k in limb])
    low = angles([(-bottom[k][2],-bottom[k][1]) for k in limb])
    lengths = [(first[a],first[b]) for a,b in zip(limb,limb[1:3])]
    record = dict(file=Path(path).name,sha256=sha256(blob).hexdigest(),frames=len(seq),
                  duration_s=seq[-1][0],bottom_s=t,
                  drop_m=first[limb[0]][1]-bottom[limb[0]][1],
                  retreat_m=first[limb[0]][2]-bottom[limb[0]][2],
                  knee_forward_m=bottom[limb[1]][2]-first[limb[1]][2],
                  peak_foot_drift_m=max(math.dist(first[k],f[k]) for _,f in seq for k in foot),
                  endpoint_error_m=max(math.dist(first[k],last[k]) for k in first),
                  length_drift_m=max(abs(math.dist(*baseline)-math.dist(f[a],f[b]))
                                     for _,f in seq for (a,b),baseline in
                                     zip(zip(limb,limb[1:3]),lengths)),
                  high=high,low=low,
                  minus_parallel={k:v-angles(VIDEO["parallel"])[k] for k,v in low.items()})
    record["sides"] = {side: compare_side(seq, bottom, side) for side in ("L", "R")}
    record["front"] = compare_front(seq, bottom)
    record["retrace_m"] = max(math.dist(p[name], q[name])
                              for (_, p), (_, q) in zip(seq, reversed(seq)) for name in p)
    record["reverse_time_error_s"] = max(abs(a+b-seq[-1][0])
                                         for (a, _), (b, _) in zip(seq, reversed(seq)))
    if soles or trace is not None or intervals:
        bounds = {} if intervals else None
        record["support"], record["embedded"] = support(path, blob, seq, trace, bounds=bounds)
        if intervals:
            record["intervals"] = bounds
    return record


def violations(record, *, require_report=False):
    """Keep the floor, displacement and receipt checks independent of each other."""
    failures = []
    seq_end = record["duration_s"]
    t = record["bottom_s"]
    if not (0 < t < seq_end and record["drop_m"]>0 and record["retreat_m"]>0
            and record["knee_forward_m"]>0 and record["peak_foot_drift_m"]<0.002
            and record["endpoint_error_m"]<1e-6 and record["length_drift_m"]<1e-6):
        failures.append(f"inconsistent exported squat in {record['file']}")
    for side, result in record["sides"].items():
        if not all(result["per_standing_shank"][key] > 0 for key in ("drop", "retreat", "knee_forward")):
            failures.append("incorrect squat direction: " + side)
    if "support" in record:
        if record["retrace_m"] >= 1e-6 or record["reverse_time_error_s"] >= 1e-6:
            failures.append("squat preset fails to retrace")
        for side in ("L", "R"):
            for phase in ("keys", "midpoints"):
                row = record["support"][side][phase]
                if row["min_floor_m"] < -FLOOR_LIMIT_M or row["max_floor_m"] > FLOOR_LIMIT_M:
                    failures.append(f"sole outside contact band: {side} {phase}")
                if row["peak_displacement_m"] >= SOLE_TRAVEL_LIMIT_M:
                    failures.append(f"displaced sole: {side} {phase}")
    if "intervals" in record:
        audit = record["intervals"]
        if (audit["key_intervals"] != record["frames"]-1 or
                audit["pieces"] != 2*audit["key_intervals"] + audit["subdivisions"]):
            failures.append("incomplete sole intervals")
        for side in ("L", "R"):
            row = audit["sides"][side]
            if row["bounded"] + row["violated"] + row["unresolved"] != audit["pieces"]:
                failures.append(f"incomplete interval count: {side}")
            for state in ("violated", "unresolved"):
                if row[state]:
                    failures.append(f"sole intervals {state}: {side} {row[state]}")
            if row["bounded"] == audit["pieces"] and not (
                    -FLOOR_LIMIT_M <= row["lower_floor_m"] <= row["upper_floor_m"] <= FLOOR_LIMIT_M
                    and 0 <= row["observed_displacement_m"] <= row["upper_displacement_m"] < SOLE_TRAVEL_LIMIT_M):
                failures.append(f"invalid interval bounds: {side}")
    if require_report or record.get("embedded") is not None:
        if "support" not in record:
            failures.append("missing independent sole measurement")
        else:
            try:
                compare_report(record["support"], record.get("embedded"))
            except ValueError as error:
                failures.append(str(error))
    return failures


def verify(record, *, require_report=False):
    failures = violations(record, require_report=require_report)
    if failures:
        raise ValueError(", ".join(failures))


def independent(path, soles=False, require_report=False, intervals=False):
    file = Path(path)
    blob = None
    try:
        blob = file.read_bytes()
        record = measure(file, blob, soles or require_report, intervals=intervals)
        failures = violations(record, require_report=require_report)
        line = json.dumps(dict(record, passed=not failures, failures=failures), allow_nan=False)
    except (OSError, ValueError, AssertionError, KeyError, IndexError, TypeError, struct.error) as error:
        failures = [str(error) or type(error).__name__]
        digest = sha256(blob).hexdigest() if blob is not None else None
        line = json.dumps(dict(file=file.name, sha256=digest, passed=False, failures=failures))
    print(line, flush=True)
    return not failures


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("files", nargs="*", type=Path)
    cli.add_argument("--soles", action="store_true")
    cli.add_argument("--require-sole-report", action="store_true")
    cli.add_argument("--intervals", action="store_true",
                     help="check motion between key and midpoint samples as well")
    args = cli.parse_args()
    if not args.files and (args.soles or args.require_sole_report or args.intervals):
        cli.error("supply one or more clips to check the soles")
    for label,obs in VIDEO.items():
        points = [[(x+i,y+j) for i,j in product([-8,8],repeat=2)] for x,y in obs]
        candidates = [angles(row) for row in product(*points)]
        limits = {k:[min(c[k] for c in candidates),max(c[k] for c in candidates)] for k in angles(obs)}
        print(json.dumps(dict(reference=label,estimates=angles(obs),corner_sensitivity=limits)))
    failed = [file.name for file in args.files
              if not independent(file, args.soles, args.require_sole_report, args.intervals)]
    if failed:
        raise SystemExit(f"{len(failed)} of {len(args.files)} squat clips failed: " + ", ".join(failed))
