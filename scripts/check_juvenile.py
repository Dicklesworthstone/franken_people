"""Measure adjacent face angles, standing proportions and pose on real GLBs.

python3 scripts/check_juvenile.py out/growth out/measurements
python3 scripts/check_juvenile.py out/transitions --transitions
python3 scripts/check_juvenile.py out/arm-controls --arm-controls

The chart is indexed in millimetres on the source body. GLB coordinates
are in metres, X left, Y up and Z forward. Surface marks are proxies.
"""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import struct

import numpy as np

from arm_clearance import SurfaceWindows, axis_contacts
from check_motion_surface import Export, volume
from check_tapes import area, hull, perimeter, section
from measure_growth import AGES, ratios, read


# Independently check that each request is the documented
# synthetic fit. Neither the reference means nor an arbitrary GLB select it.
SIZES = {3: (.97, 15), 5: (1.10, 18), 8: (1.28, 26),
         11: (1.44, 37), 14: (1.61, 52), 17: (1.70, 63)}
# Extra ages and adult controls exercise the geometry only. No reference
# ratio is interpolated from neighbouring age bands.
TRANSITIONS = {
    2: (.87, 12), 2.5: (.92, 13.5), 3.5: (1.0025, 15.75), 4: (1.035, 16.5),
    6: (1.16, 20), 7: (1.22, 23), 9: (1.34, 30), 10: (1.39, 33),
    10.5: (1.415, 35), 12: (1.50, 42), 13: (1.55, 47), 15: (1.64, 56),
    16: (1.67, 59), 17.5: (1.7075, 64.125), 18: (1.715, 65.25),
    18.5: (1.7225, 66.375), 19: (1.73, 67.5), 19.5: (1.7375, 68.625),
    20: (1.745, 69.75), 20.5: (1.7525, 70.875), 21: (1.76, 72),
    28: (1.71, 64), 34: (1.80, 84), 42: (1.76, 72), 60: (1.76, 72),
    86: (1.76, 72), 110: (1.76, 72),
}
ALL_SIZES = SIZES | TRANSITIONS
# Age, height in metres, mass in kilograms, body fat in percent, muscularity.
# Both sexes exercise the same station and controls.
ARM_CONTROLS = {
    "lean": (28, 1.71, 60, None, None),
    "tall": (28, 1.8796, 55, None, None),
    "tall-18": (28, 1.8796, 55, 18., None),
    "short-95": (36, 1.6, 95, None, None),
    "short": (36, 1.6, 100, None, None),
    "short-38": (36, 1.6, 100, 38., None),
    "muscular": (29, 1.88, 107, 9., 1.),
}


def fixture(key):
    if key in ARM_CONTROLS:
        return ARM_CONTROLS[key]
    return key, *ALL_SIZES[key], None, None


def identity(key, sex, person):
    # Repeat fp-core's ordered request/1 encoding for these explicit
    # decimal fixtures. The report itself must not supply the expected ID.
    age, height, mass, fat, muscle = fixture(key)
    fields = "arms shoulders chest waist hips thigh calf neck torso".split()
    request = dict(sex=sex, age_years=float(age), height_m=height, mass_kg=float(mass),
                   legs="average", body_fat_percent=fat, muscularity=muscle,
                   build=dict.fromkeys(fields, 0.0))
    assert person["request"] == request and person["height_source"] == "supplied", "wrong controls"
    value = ["frankenpeople.request/1", request, height, "supplied"]
    data = json.dumps(value, separators=(",", ":")).encode("ascii")
    return "fp1_" + sha256(data).hexdigest()


def arm_endpoints(nodes, joints, side):
    suffix = ".R" if side == "right" else ".L"
    names = {node["name"]: i for i, node in enumerate(nodes)}
    return tuple(joints[names[key+suffix]] for key in ("upperarm01", "lowerarm01"))


def follow_ring(surface, edges, shoulder, elbow):
    """Follow edge fractions after skinning. The original loop can leave its plane."""
    first, second, fraction = zip(*edges, strict=True)
    a, b = surface[list(first)], surface[list(second)]
    points = a + np.asarray(fraction)[:, None]*(b-a) - (shoulder+elbow)/2
    axis = shoulder-elbow
    length = np.linalg.norm(axis)
    assert length > 0. and np.isfinite(points).all(), "invalid arm ring"
    axis = axis/length
    offset = points @ axis
    following = np.roll(points, -1, axis=0)
    # Orthogonal projection preserves the component of vector area along
    # the axis. Keep its sign so a fold or reversal cannot inflate the area.
    projected = np.cross(points, following).sum(axis=0) @ axis / 2
    return dict(signed_projected_area_m2=projected, axial_range_m=[offset.min(), offset.max()],
                length_m=np.linalg.norm(following-points, axis=1).sum())


def segment_faces(points, faces, start, end):
    """Return indices of every triangle touched by the closed segment.

    The middle ring can contain its own centre even when the shaft has
    already crossed the medial wall twice. Include the trunk and all
    faces spanning the seam. Count faces, not distinct entry points.
    """
    return [hit["face"] for hit in axis_contacts(points, faces, start, end)["hits"]]


class Chart:
    def __init__(self, path):
        raw = path.read_bytes()
        self.digest = sha256(raw).hexdigest()
        magic, size = struct.unpack_from("<8sI", raw)
        assert magic == b"SCLBODY4"
        header = json.loads(raw[12:12+size])
        n = header["vertices"]
        p = np.ndarray((n, 3), dtype="<i4", buffer=raw, offset=12+size,
                       strides=(39, 4)) / 1000.
        self.faces = f = np.frombuffer(raw, dtype="<u4", offset=12+size+39*n,
                                      count=3*header["faces"]).reshape(-1, 3)
        tags = np.full(n, "", dtype="U12")
        for name, intervals in header["regions"].items():
            for start, end in intervals:
                assert (tags[start:end] == "").all()
                tags[start:end] = name
        assert (tags != "").all() and f.max() < n
        self.points_mm, self.regions = p, tags
        # Match the two directed incidences of each manifold edge.
        edges = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
        key = edges[:, 0].astype("i8") * n + edges[:, 1]
        reverse = edges[:, 1].astype("i8") * n + edges[:, 0]
        i, j = np.argsort(key), np.argsort(reverse)
        assert np.array_equal(key[i], reverse[j]) and (np.diff(key[i]) > 0).all()
        assert (key != reverse).all(), "collapsed edge"
        one = key[i] < reverse[i]
        a, b = i[one], j[one]
        self.edge = edges[a]
        self.adjacent = np.column_stack((a, b)) % len(f)
        xyz = self.midpoint_mm = p[self.edge].mean(axis=1)
        x, _, z = xyz.T
        # Include both sides of each branch and edges crossing the join.
        self.windows = {
            "axilla": (z > 1220) & (z < 1540) & (abs(x) > 90) & (abs(x) < 266),
            "pelvis": (z > 760) & (z < 976) & (abs(x) < 225) &
                      np.isin(tags[self.edge], ["leg", "body"]).all(axis=1),
        }
        self.cap = (tags == "arm") & (p[:, 2] >= 1290)
        # A torso ring around the joint cannot stand in for an arm.
        self.arms = {}
        for side, sign in (("right", -1), ("left", 1)):
            mask = (tags == "arm") & (p[:, 0]*sign > 0.)
            faces = f[mask[f].all(axis=1)]
            indices = np.flatnonzero(mask)
            self.arms[side] = indices, np.searchsorted(indices, faces).tolist()
        for keep in self.windows.values():
            assert x[keep].min() < 0 < x[keep].max(), "missing side of junction"
        self.surface = SurfaceWindows(self)
        # Centre of the lower chin, upper sternum, right outer hip.
        self.marks = {}
        for name, tag, target in [("chin", "skull", [0, -64.2, 1571.5]),
                                  ("notch", "body", [0, -81, 1468]),
                                  ("hip", "body", [-180, 0, 940])]:
            dist = np.linalg.norm(p-target, axis=1)
            k = int(np.argmin(np.where(tags == tag, dist, np.inf)))
            assert dist[k] < 5., (name, dist[k])
            self.marks[name] = k

    def angles(self, points):
        a, b, c = points[self.faces].transpose(1, 0, 2)
        n = np.cross(b-a, c-a)
        lengths = np.linalg.norm(n, axis=1)
        assert np.isfinite(lengths).all() and (lengths > 0.).all(), "bad triangle"
        n /= lengths[:, None]
        report = {}
        for window, keep in self.windows.items():
            i, j = self.adjacent[keep].T
            cosine = np.einsum("ij,ij->i", n[i], n[j])
            degrees = np.degrees(np.arccos(np.clip(cosine, -1., 1.)))
            worst = np.flatnonzero(keep)[np.argmax(degrees)]
            report[window] = dict(edges=len(i), max_deg=float(degrees.max()),
                                  over_60=int(np.count_nonzero(degrees > 60.)),
                                  edge=self.edge[worst].tolist(),
                                  source_mm=self.midpoint_mm[worst].tolist())
        return report

    def arm(self, surface, nodes, joints, side="right", *, lowered=True, errors=None,
            save_edges=False):
        """With an error ledger, retain independent readings from the other plane."""
        indices, faces = self.arms[side]
        shoulder, elbow = arm_endpoints(nodes, joints, side)
        axis = shoulder - elbow
        length = np.linalg.norm(axis)
        if not (length > 0. and (not lowered or axis[1] > 0.)):
            reason = f"invalid {side} upper arm axis"
            if errors is None:
                raise AssertionError(reason)
            errors["arm_circumference"] = reason
            if lowered:
                errors["arm_depth"] = reason
            return {}
        origin = (shoulder + elbow) / 2
        points = surface[indices].tolist()

        def cut(normal):
            try:
                rings = section(points, faces, dict(origin_m=origin, normal=normal), with_edges=True)
            except KeyError as error:
                # An edge can leave the arm-only patch at the seam. The
                # missing successor invalidates this cut, not the other side.
                raise AssertionError(f"open {side} upper arm section") from error
            assert len(rings) == 1, f"missing or ambiguous {side} upper arm section"
            return rings[0]

        # Protocol 39 uses a tape perpendicular to the arm. Protocol 40
        # uses a horizontal caliper at the same level. No pressure model.
        result = {}
        planes = [("arm_circumference", axis/length)]
        if lowered:
            planes.append(("arm_depth", [0., 1., 0.]))
        for field, normal in planes:
            try:
                ring, crossings = cut(normal)
                if field == "arm_depth":
                    result[field] = np.ptp(np.array(ring)[:, 1])
                    continue
                # Check every segment, including the closing segment. A
                # nearest vertex alone overestimates clearance on coarse rings.
                p = np.asarray(ring)
                d = np.roll(p, -1, axis=0) - p
                dd = np.sum(d*d, axis=1)
                t = np.divide(-np.sum(p*d, axis=1), dd, out=np.zeros_like(dd), where=dd > 0.)
                clearance = np.linalg.norm(p + np.clip(t, 0., 1.)[:, None]*d, axis=1).min()
                assert clearance > 0., f"{side} upper arm touches axis"
                # The tape bridges concavities. Area follows the skin itself.
                skin = area(ring)
                assert 0. < skin < float("inf"), f"invalid {side} upper arm area"
                result.update(axis_clearance=clearance, arm_circumference=perimeter(hull(ring)),
                              arm_area_m2=skin)
                if save_edges:
                    result["edges"] = [(int(indices[i]), int(indices[j]), t)
                                       for i, j, t in crossings]
            except AssertionError as error:
                if errors is None:
                    raise
                errors[field] = str(error) or f"invalid {side} upper arm section"
        return result

    def measurements(self, standing, calipers):
        floor, crown = standing[:, 1].min(), standing[:, 1].max()
        height = {name: standing[k, 1]-floor for name, k in self.marks.items()}
        return dict(stature=crown-floor, head=crown-floor-height["chin"],
                    shoulders=np.ptp(calipers[self.cap, 0]),
                    suprasternale=height["notch"], trochanter=height["hip"])


def verify_pose(nodes, transforms, study):
    points = transforms[:, :3, 3]
    names = {node["name"]: i for i, node in enumerate(nodes)}
    for side, sign in (("L", 1), ("R", -1)):
        a, b, c = (points[names[j+"."+side]] for j in ("upperarm01", "lowerarm01", "wrist"))
        angle = np.degrees(np.arctan2(sign*(b[0]-a[0]), a[1]-b[1]))
        expected = {"stand": 10., "raised": 90., "calipers": 0.}[study]
        assert abs(angle-expected) < .001, "wrong arm elevation"
        if study == "calipers":
            assert (c[2]-b[2]) / np.linalg.norm(c-b) > .99999, "forearm not forward"


def decode(path, report, blob, chart, key, sex, study):
    fit, person = report["fit"], report["person"]
    request = person["request"]
    assert report["file"] == path.name and report["study"] == study, "incorrect study"
    assert sha256(blob).hexdigest() == report["sha256"], "changed GLB"
    age, height, mass, _, _ = fixture(key)
    assert (request["age_years"], request["sex"]) == (age, sex), "wrong subject"
    assert (request["height_m"], request["mass_kg"]) == (height, mass), "wrong size"
    assert request["height_m"] == person["height_m"], "inconsistent stature"
    assert fit["density_assumption_kg_m3"] == 980., "wrong density"
    assert abs(fit["height_m"]-height) < 1.e-10, "wrong fitted height"
    assert abs(fit["mass_proxy_kg"]-mass) < 1.e-6, "wrong fitted mass"
    model = Export(path, blob=blob)
    extras = model.doc["asset"]["extras"]
    assert extras["id"] == person["id"] == identity(key, sex, person), "mixed models"
    assert extras["model"] == fit["model"], "mixed models"
    assert extras["shapeBasis"] == chart.digest == fit["basis_sha256"], "different basis"
    assert np.array_equal(model.faces, chart.faces), "different topology"
    verify_pose(model.nodes, model.transforms(0, 0.), study)
    return model


def pose_weights(model):
    """Identify the static displacements used by Export.skin before joint transforms."""
    assert not model.channels, "expected a still pose"
    mesh, = model.doc["meshes"]
    names = mesh.get("extras", {}).get("targetNames", [])
    assert isinstance(names, list) and all(isinstance(name, str) and name.strip() for name in names), \
        "invalid pose target"
    assert len(names) == len(set(names)) == len(model.default), "unnamed or duplicate pose target"
    assert np.isfinite(model.default).all(), "non-finite pose weight"
    node, = (n for n in model.nodes if "mesh" in n)
    assert np.array_equal(node.get("weights", model.default), model.default), "node overrides pose weights"
    return dict(zip(names, model.default.tolist(), strict=True))


def measure(root, chart, key, sex, reference):
    age, *_ = fixture(key)
    if key in TRANSITIONS or key in ARM_CONTROLS:
        assert reference is None, "unexpected reference for a control"
        label = sex
    else:
        assert reference is not None, "missing reference"
        label = "girl" if sex == "female" else "boy"
    if key in ARM_CONTROLS:
        failure = root / f"{label}-{key}.error.json"
        if failure.exists():
            error = json.loads(failure.read_bytes())["error"]
            raise ValueError(f"{error['code']}: {error['message']}")
    shared = bind = None
    points, files, checks = {}, {}, {}
    arms, gaps, tapes, contacts, surfaces = {}, {}, {}, {}, {}
    locations, areas, weights, rings = {}, {}, {}, {}
    failures = {}

    def inspect_arms(name, surface, nodes, heads):
        surfaces[name] = chart.surface.measure(surface, name)
        lowered = name in ("stand", "calipers")
        gaps[name] = {}
        tapes[name] = {}
        areas[name] = {}
        contacts[name] = {}
        locations[name] = {}
        for side in ("right", "left"):
            start, end = arm_endpoints(nodes, heads, side)
            axis = axis_contacts(surface, chart.faces, start, end)
            contacts[name][side] = [hit["face"] for hit in axis["hits"]]
            locations[name][side] = axis
            errors = {}
            dimensions = chart.arm(surface, nodes, heads, side, lowered=lowered, errors=errors,
                                   save_edges=name == "bind")
            if errors:
                failures.setdefault(name, {})[side] = errors
            if "arm_circumference" in dimensions:
                gaps[name][side] = dimensions.pop("axis_clearance")
                tapes[name][side] = dimensions["arm_circumference"]
                areas[name][side] = dimensions["arm_area_m2"]
                if name == "bind":
                    rings[side] = dict(edges=dimensions["edges"], poses={})
            # The posed cut can fail independently of the bind ring.
            if side in rings:
                ring = rings[side]
                trace = follow_ring(surface, ring["edges"], start, end)
                if name == "bind" and trace["signed_projected_area_m2"] < 0.:
                    # Set the positive winding once, before posing.
                    ring["edges"].reverse()
                    trace["signed_projected_area_m2"] *= -1.
                ring["poses"][name] = trace
            if lowered and side == "right":
                arms[name] = {k: dimensions.get(k) for k in ("arm_circumference", "arm_depth")}

    for study in ("stand", "raised", "calipers"):
        path = root / f"{label}-{key}-{study}.glb"
        report = json.loads(path.with_suffix(".glb.json").read_bytes())
        fit, person = report["fit"], report["person"]
        blob = path.read_bytes()
        model = decode(path, report, blob, chart, key, sex, study)
        weights[study] = pose_weights(model)
        files[path.name] = report["sha256"]
        if shared is None:
            shared, bind = (person, fit), model.vertices
            checks["bind"] = chart.angles(bind)
            inspect_arms("bind", bind, model.nodes, np.linalg.inv(model.binds)[:, :3, 3])
        assert shared == (person, fit) and np.array_equal(bind, model.vertices), "mixed fits"
        points[study], joints = model.skin(0, 0.)
        inspect_arms(study, points[study], model.nodes, joints)
        checks[study] = chart.angles(points[study])
    assert abs(fit["height_error_m"]) < 1.e-10
    assert abs(fit["mass_error_kg"]) < 1.e-6
    proxy = volume(bind, chart.faces) * fit["density_assumption_kg_m3"]
    assert abs(proxy-person["request"]["mass_kg"]) < .001, "bind mass mismatch"
    assert abs(np.ptp(bind[:, 1])-person["height_m"]) < 1.e-6, "bind height mismatch"
    row = dict(age=age, case=key, sex=sex, files=files, person=person, fit=fit, edges=checks,
               arm_axis_faces=contacts, arm_axis_clearance_m=gaps, upper_arm_tape_m=tapes,
               upper_arm_area_m2=areas, upper_arm_bind_ring=rings,
               pose_weights=weights, arm_axis_contacts=locations,
               surface_windows=surfaces, pass_surface_windows=all(s["clear"] for s in surfaces.values()),
               pass_arm_axes=not failures and not any(
                   hits for pairs in contacts.values() for hits in pairs.values()),
               pass_angles=all(v["over_60"] == 0 for q in checks.values() for v in q.values()),
               marks=chart.marks, reference=reference, decoded_mass_kg=proxy)
    if failures:
        reasons = [f"{pose}: {reason} ({field})" for pose, pair in failures.items()
                   for side in pair.values() for field, reason in side.items()]
        row.update(error=", ".join(reasons), arm_errors=failures, basis=chart.digest)
    dimensions = chart.measurements(points["stand"], points["calipers"])
    dimensions.update(arms["calipers"])
    observed = ratios(dimensions, allow_missing_arm=bool(failures))
    residual = None if reference is None else {
        k: None if value is None else value-reference["ratio"][k] for k, value in observed.items()}
    return dict(row, measured_m=dimensions, ratio=observed, residual=residual, arm_by_pose_m=arms)


def main(pack):
    if not __debug__:
        raise RuntimeError("enable assertions for these checks")
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("models", type=Path)
    parser.add_argument("tables", type=Path, nargs="?")
    variants = parser.add_mutually_exclusive_group()
    variants.add_argument("--transitions", action="store_true",
                          help="check the 54 additional fits without survey comparisons")
    variants.add_argument("--arm-controls", action="store_true",
                          help="check the adult arm poses without survey comparisons")
    args = parser.parse_args()
    if (args.transitions or args.arm_controls) == (args.tables is not None):
        parser.error("supply the aggregate tables directory, --transitions or --arm-controls")
    refs = read(args.tables) if args.tables else {}
    basis = Chart(pack)
    failed = []
    cases = ARM_CONTROLS if args.arm_controls else TRANSITIONS if args.transitions else AGES
    for key in cases:
        for group in ("female", "male"):
            try:
                row = measure(args.models, basis, key, group, refs.get((key, group)))
                report = json.dumps(row, allow_nan=False)
            except (AssertionError, ValueError, FileNotFoundError) as error:
                # A missing ring must fail the run without hiding later fits.
                failed.append((key, group))
                print(json.dumps(dict(age=fixture(key)[0], case=key, sex=group, basis=basis.digest,
                                      error=str(error) or type(error).__name__)), flush=True)
                continue
            print(report, flush=True)
            if ("error" in row or not row["pass_angles"] or not row["pass_arm_axes"]
                    or not row["pass_surface_windows"]):
                failed.append((key, group))
    if failed:
        raise SystemExit(f"invalid exports, edge turns over 60 degrees, arm axis or surface failures: {failed}")


if __name__ == "__main__":
    main(Path(__file__).resolve().parents[1] / "assets/body.fpsolid")
