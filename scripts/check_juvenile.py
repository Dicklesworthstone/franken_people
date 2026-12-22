"""Measure adjacent face angles, standing proportions and pose on real GLBs.

python3 scripts/check_juvenile.py out/growth out/measurements

The chart is indexed in millimetres on the source body. GLB coordinates
are in metres, X left, Y up and Z forward. Surface marks are proxies.
"""
from hashlib import sha256
import json
from pathlib import Path
import struct
import sys

import numpy as np

from check_motion_surface import Export, volume
from check_tapes import hull, perimeter, section
from measure_growth import AGES, ratios, read


# Independently check that each of the twelve requests is the documented
# synthetic fit. Neither the reference means nor an arbitrary GLB select it.
SIZES = {3: (.97, 15), 5: (1.10, 18), 8: (1.28, 26),
         11: (1.44, 37), 14: (1.61, 52), 17: (1.70, 63)}


def identity(age, sex, person):
    # Repeat fp-core's ordered request/1 encoding for these twelve explicit
    # decimal fixtures. The report itself must not supply the expected ID.
    height, mass = SIZES[age]
    fields = "arms shoulders chest waist hips thigh calf neck torso".split()
    request = dict(sex=sex, age_years=float(age), height_m=height, mass_kg=float(mass),
                   legs="average", body_fat_percent=None, muscularity=None,
                   build=dict.fromkeys(fields, 0.0))
    assert person["request"] == request and person["height_source"] == "supplied", "wrong controls"
    value = ["frankenpeople.request/1", request, height, "supplied"]
    data = json.dumps(value, separators=(",", ":")).encode("ascii")
    return "fp1_" + sha256(data).hexdigest()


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
        # In the body chart the anatomical right arm is at negative X.
        right = (tags == "arm") & (p[:, 0] < 0.)
        faces = f[right[f].all(axis=1)]
        self.right_arm = np.flatnonzero(right)
        self.arm_faces = np.searchsorted(self.right_arm, faces).tolist()
        for keep in self.windows.values():
            assert x[keep].min() < 0 < x[keep].max(), "missing side of junction"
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

    def arm(self, surface, nodes, joints):
        names = {node["name"]: i for i, node in enumerate(nodes)}
        shoulder, elbow = (joints[names[name+".R"]] for name in ("upperarm01", "lowerarm01"))
        axis = shoulder - elbow
        length = np.linalg.norm(axis)
        assert length > 0. and axis[1] > 0., "invalid right upper arm axis"
        origin = (shoulder + elbow) / 2
        points = surface[self.right_arm].tolist()

        def cut(normal):
            rings = section(points, self.arm_faces, dict(origin_m=origin, normal=normal))
            assert len(rings) == 1, "missing or ambiguous right upper arm section"
            return rings[0]

        # Protocol 39 uses a tape perpendicular to the arm. Protocol 40
        # uses a horizontal caliper at the same level. No pressure model.
        tape = perimeter(hull(cut(axis/length)))
        horizontal = cut([0., 1., 0.])
        return dict(arm_circumference=tape, arm_depth=np.ptp(np.array(horizontal)[:, 1]))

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


def decode(path, report, blob, chart, age, sex, study):
    fit, person = report["fit"], report["person"]
    request = person["request"]
    assert report["file"] == path.name and report["study"] == study, "incorrect study"
    assert sha256(blob).hexdigest() == report["sha256"], "changed GLB"
    assert (request["age_years"], request["sex"]) == (age, sex), "wrong subject"
    assert (request["height_m"], request["mass_kg"]) == SIZES[age], "wrong size"
    assert request["height_m"] == person["height_m"], "inconsistent stature"
    model = Export(path, blob=blob)
    extras = model.doc["asset"]["extras"]
    assert extras["id"] == person["id"] == identity(age, sex, person), "mixed models"
    assert extras["model"] == fit["model"], "mixed models"
    assert extras["shapeBasis"] == chart.digest == fit["basis_sha256"], "different basis"
    assert np.array_equal(model.faces, chart.faces), "different topology"
    verify_pose(model.nodes, model.transforms(0, 0.), study)
    return model


def measure(root, chart, age, sex, reference):
    label = "girl" if sex == "female" else "boy"
    shared = bind = None
    points, files, checks, arms = {}, {}, {}, {}
    for study in ("stand", "raised", "calipers"):
        path = root / f"{label}-{age}-{study}.glb"
        report = json.loads(path.with_suffix(".glb.json").read_bytes())
        fit, person = report["fit"], report["person"]
        blob = path.read_bytes()
        model = decode(path, report, blob, chart, age, sex, study)
        files[path.name] = report["sha256"]
        if shared is None:
            shared, bind = (person, fit), model.vertices
            checks["bind"] = chart.angles(bind)
        assert shared == (person, fit) and np.array_equal(bind, model.vertices), "mixed fits"
        points[study], joints = model.skin(0, 0.)
        if study != "raised":
            arms[study] = chart.arm(points[study], model.nodes, joints)
        checks[study] = chart.angles(points[study])
    assert abs(fit["height_error_m"]) < 1.e-10
    assert abs(fit["mass_error_kg"]) < 1.e-6
    proxy = volume(bind, chart.faces) * fit["density_assumption_kg_m3"]
    assert abs(proxy-person["request"]["mass_kg"]) < .001, "bind mass mismatch"
    assert abs(np.ptp(bind[:, 1])-person["height_m"]) < 1.e-6, "bind height mismatch"
    dimensions = chart.measurements(points["stand"], points["calipers"])
    dimensions.update(arms["calipers"])
    observed = ratios(dimensions)
    residual = {k: observed[k]-reference["ratio"][k] for k in observed}
    return dict(age=age, sex=sex, files=files, person=person, fit=fit, edges=checks,
                pass_angles=all(v["over_60"] == 0 for q in checks.values() for v in q.values()),
                marks=chart.marks, measured_m=dimensions, ratio=observed, reference=reference,
                residual=residual, arm_by_pose_m=arms, decoded_mass_kg=proxy)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("enable assertions for these checks")
    models, tables = map(Path, sys.argv[1:])
    refs = read(tables)
    basis = Chart(Path(__file__).resolve().parents[1] / "assets/body.fpsolid")
    passed = True
    for year in AGES:
        for group in ("female", "male"):
            row = measure(models, basis, year, group, refs[year, group])
            print(json.dumps(row, allow_nan=False), flush=True)
            passed &= row["pass_angles"]
    if not passed:
        raise SystemExit("edge angles exceed 60 degrees")
