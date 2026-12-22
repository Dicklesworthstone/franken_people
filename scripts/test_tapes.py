"""Verify chest separation and tape scaling on the six actual bind exports.

python3 scripts/test_tapes.py out/builds
python3 scripts/test_tapes.py out/builds --solid assets/body.fpsolid

A scaled copy of one mesh and a new fit at the scaled height and mass
are separate experiments. For each refit, hold the reference plane at
the same fraction of stature, then move it to the new landmarks.
"""
import argparse
from copy import deepcopy
from hashlib import sha256
import json
from math import asin, dist, fsum
from pathlib import Path

import numpy as np

from check_measurements import sites
from check_motion_surface import Export, volume
from check_tapes import chest_clearance, geometry, hull, perimeter, section


SITES = ["chest_m", "waist_m"] + [side+"."+site+"_m"
    for side in ("left", "right") for site in ("upper_arm", "thigh", "calf")]


def challenge(vertices, waist, heads, plane, path):
    """Keep the plane fixed when moving an arm. Alter only one elbow."""
    def reject(reason, points=heads, cut=plane, trace=path):
        try:
            chest_clearance(vertices, waist, points, cut, trace)
        except ValueError as exc:
            if str(exc) != reason:
                raise
            return reason
        raise AssertionError("missed damage: "+reason)

    broken = deepcopy(plane)
    broken["origin_m"][2] -= .01
    yield reject("chest station moved", cut=broken)
    yield reject("chest is not horizontal", cut=dict(plane, normal=[1, 0, 0]))
    center = plane["origin_m"]
    for side, i in [("left", 50), ("right", 76)]:
        points = deepcopy(heads)
        points[i+2][2] = center[2] + .01
        yield reject(side+" upper arm misses chest level", points=points)
        shoulder, elbow = heads[i], heads[i+2]
        f = (center[2]-shoulder[2])/(elbow[2]-shoulder[2])
        points[i+2] = [a+(b-a)/f for a,b in zip(shoulder, center, strict=True)]
        yield reject("chest tape includes "+side+" arm", points=points)
    # The original regression had a single valid ring enclosing all three
    # axes. No change to the landmarks or the reported chest height.
    yield reject("chest tape includes left arm", trace=[(3*x,y) for x,y in path])


def read_fit(file, measurements):
    model = Export(file)
    extras = model.doc["asset"]["extras"]
    assert measurements["posture"] == "fitted_bind"
    assert measurements["id"] == extras["id"] and measurements["model"] == extras["model"]
    assert measurements["basis_sha256"] == extras["shapeBasis"]
    assert len(model.joints) == 107 and not model.doc.get("animations")
    world = model.transforms(0, 0)
    heads = [[x, -z, y] for x,y,z in world[:, :3, 3].tolist()]
    vertices, faces, pivots = geometry(file, model.doc, with_heads=True)
    assert all(dist(a, b) < 1e-6 for a,b in zip(pivots, heads, strict=True)), "wrong bind frame"
    waist = measurements["waist_vertex_indices"]
    assert len(waist) == len(set(waist)) == 160
    center = [fsum(vertices[i][axis] for i in waist) / len(waist) for axis in range(3)]
    items = {item["name"]:item for item in measurements["sections"]}
    assert len(items) == len(measurements["sections"]) == 16
    for name, side, point, axis in sites(pivots, center):
        item = items[name]
        assert item["side"] == side, name
        assert dist(point, item["plane"]["origin_m"]) < 1e-6, name+" station"
        assert dist(axis, item["plane"]["normal"]) < 1e-6, name+" normal"
    plane = items["chest_m"]["plane"]
    path, = section(vertices, faces, plane)
    gaps = chest_clearance(vertices, waist, heads, plane, path)
    length = perimeter(hull(path))
    error = length - measurements["values"]["chest_m"]
    assert abs(error) < 1e-5
    rejected = list(challenge(vertices, waist, heads, plane, path))
    assert len(rejected) == 7
    print(json.dumps(dict(file=file.name, sha256=sha256(file.read_bytes()).hexdigest(),
                          chest_m=length, error_m=error, arm_axis_gaps_m=gaps,
                          rejected=rejected)), flush=True)
    return vertices, faces, items


def scale_copy(vertices, faces, items, height):
    reference = {}
    for cm in [188, 165, 200]:
        factor = cm / (100*height)
        points = [(x*factor, y*factor, z*factor) for x,y,z in vertices]
        errors = {}
        for name in SITES:
            base = items[name]["plane"]
            plane = dict(base, origin_m=[x*factor for x in base["origin_m"]])
            path, = section(points, faces, plane)
            length = perimeter(hull(path))
            if cm == 188:
                assert abs(length-items[name]["ring"]["tape_m"]) < 1e-5
                reference[name] = length / height
            errors[name] = length/(cm/100) - reference[name]
        print(json.dumps(dict(scaled_copy_cm=cm, scale_error_by_site=errors), allow_nan=False), flush=True)
        assert max(map(abs, errors.values())) < 1e-6
    return reference


def refit(vertices, faces, items, row, base, reference):
    """Change the surface first, the plane second, using the same cut routine."""
    height = row["info"]["person"]["height_m"]
    initial = base["info"]["person"]["height_m"]
    planes = {item["name"]:item["plane"] for item in base["measure"]["sections"]}
    changes = {}
    for name in SITES:
        old = planes[name]
        fixed = dict(old, origin_m=[p * height / initial for p in old["origin_m"]])
        moved = items[name]["plane"]
        path, = section(vertices, faces, fixed)
        at_reference = perimeter(hull(path)) / height
        path, = section(vertices, faces, moved)
        actual = perimeter(hull(path))
        value = row["measure"]["values"][name]
        assert value == items[name]["ring"]["tape_m"] and abs(actual - value) < 1e-5, name
        recorded = row["scale_error_by_site"][name]
        reported = value / height - base["measure"]["values"][name] / initial
        assert abs(reported - recorded) < 1e-12, name+" scale log"
        surface = at_reference - reference[name]
        station = actual / height - at_reference
        assert abs(surface + station - recorded) < 1e-6, name+" replay"
        changes[name] = dict(surface=surface, station=station, reported=recorded,
                             origin_shift_m=dist(fixed["origin_m"], moved["origin_m"]),
                             normal_turn_rad=2*asin(dist(fixed["normal"], moved["normal"])/2))
    print(json.dumps(dict(refit=row["key"], reference=base["key"],
                          scale_limit_passed=row["max_scale_error"] < 1e-6,
                          change_per_stature=changes), allow_nan=False), flush=True)


def check_request(row, label, cm, base):
    wearer, fit = row["info"]["person"], row["info"]["fit"]
    request, height = wearer["request"], cm / 100
    assert row["key"] == f"{label}-{cm}" and wearer["id"] == row["measure"]["id"], "wrong wearer"
    assert wearer["height_m"] == request["height_m"] == height, "stature"
    assert abs(request["mass_kg"] - 107*(height/1.88)**3) < 1e-6, "mass scaling"
    assert request["muscularity"] == (.5 if label == "middle" else 1.), "muscularity"
    assert request["body_fat_percent"] == 9, "fat"
    assert fit["basis_sha256"] == row["measure"]["basis_sha256"] == base["measure"]["basis_sha256"]
    assert fit["model"] == row["measure"]["model"] == base["measure"]["model"]
    assert dict(request, height_m=1.88, mass_kg=107) == base["info"]["person"]["request"], "controls"
    assert set(row["scale_error_by_site"]) == set(SITES), "sites"
    assert row["max_scale_error"] == max(map(abs, row["scale_error_by_site"].values())), "maximum"
    if cm == 188:
        assert row["max_scale_error"] == 0., "reference"


def swept_volume(a, b, faces):
    """Signed volume change by moving vertex on a matched triangulation."""
    def twice_area(x):
        p, q, r = x[faces].transpose(1, 0, 2)
        return np.cross(q-p, r-p)

    # Along a straight vertex displacement, oriented area is quadratic
    # and its integral is exact by Simpson's rule. The mean velocity over
    # a face is the mean of its three vertex velocities.
    area = (twice_area(a)+4*twice_area((a+b)/2)+twice_area(b))/36
    movement = b-a
    change = np.zeros(len(a))
    for ids in faces.T:
        np.add.at(change, ids, np.einsum("ij,ij->i", movement[ids], area))
    return change


def check_sweep():
    # A unit tetrahedron expands around a fixed corner. Only the three
    # moving vertices should contribute and symmetry makes them equal.
    a = np.vstack((np.zeros(3), np.eye(3)))
    f = np.array([[1, 2, 3], [0, 3, 2], [0, 1, 3], [0, 2, 1]])
    expected = np.array([0., 7/18, 7/18, 7/18])
    assert np.max(np.abs(swept_volume(a, 2*a, f)-expected)) < 1e-12
    assert np.max(np.abs(swept_volume(2*a+3, a+3, f)+expected)) < 1e-12
    assert abs(swept_volume(a, a+1, f).sum()) < 1e-12


def face_support(chart):
    """Authored head/neck displacement and possible spread through fairing."""
    x, _, z = chart.points_mm.T
    direct = np.isin(chart.regions, ["skull", "body"]) & (z > 1498) & (abs(x) < 120)
    shoulder = np.isin(chart.regions, ["arm", "body"]) & (z > 1240) & (z < 1542) & (abs(x) > 83)
    # Face::shift acts before the 16 simultaneous neighbour updates in
    # Junctions::apply. Include every potentially reached shoulder vertex.
    f = chart.faces
    edges = np.concatenate([f[:, [0, 1]], f[:, [1, 2]], f[:, [2, 0]]])
    dest, src = edges[shoulder[edges[:, 0]]].T
    reached = direct.copy()
    for _ in range(16):
        reached[dest[reached[src]]] = True
    return direct, reached


def normalized_fit(chart, row, vertices, faces):
    fit = row["info"]["fit"]
    assert chart.digest == fit["basis_sha256"], "wrong chart"
    assert np.array_equal(chart.faces, faces), "changed topology"
    points = np.asarray(vertices) * (1.88/row["info"]["person"]["height_m"])
    assert points.shape == chart.points_mm.shape and np.isfinite(points).all(), "invalid surface"
    assert fit["density_assumption_kg_m3"] == 980
    assert abs(980*volume(points, chart.faces)-107) < .001, "normalized mass"
    return points, fit["transverse_correction"]


def explain_volume(chart, label, fits):
    direct, reached = face_support(chart)
    v, scale = zip(*(fits[k] for k in (165, 188, 200)), strict=True)
    reference = v[1]
    changes = {}
    for cm, other in [(165, v[0]), (200, v[2])]:
        swept = swept_volume(reference, other, chart.faces)
        delta = volume(other, chart.faces) - volume(reference, chart.faces)
        assert abs(swept.sum()-delta) < 1e-11, "volume accounting"
        changes[cm] = dict(total_m3=delta, direct_m3=swept[direct].sum(),
                           neighbours_m3=swept[reached & ~direct].sum(),
                           outside_m3=swept[~reached].sum(),
                           regions_m3={tag:swept[chart.regions == tag].sum() for tag in np.unique(chart.regions)})
    # Interpolate in the reported transverse correction, never in stature.
    # Equal corrections need no interpolation. Retain the error either way.
    assert np.isfinite(scale).all(), "invalid correction"
    assert min(scale[0], scale[2]) <= scale[1] <= max(scale[0], scale[2]), "unbracketed correction"
    t = .5 if scale[0] == scale[2] else (scale[1]-scale[0])/(scale[2]-scale[0])
    residual = np.linalg.norm(reference-((1-t)*v[0]+t*v[2]), axis=1)
    print(json.dumps(dict(build=label, basis_sha256=chart.digest, normalized_height_m=1.88,
                          transverse_correction=dict(zip((165, 188, 200), scale, strict=True)),
                          swept=changes, direct_vertices=int(direct.sum()),
                          neighbour_vertices=int((reached & ~direct).sum()), outside_vertices=int((~reached).sum()),
                          outside_max_error_m=residual[~reached].max(),
                          inside_max_error_m=residual[reached].max()), allow_nan=False), flush=True)


def main(root, solid=None):
    if not __debug__:
        raise RuntimeError("enable assertions for the tape checks")
    if solid:
        from check_juvenile import Chart
        check_sweep()
        chart = Chart(solid)
    for label in ["middle", "muscular"]:
        base = json.loads((root / f"{label}-188.json").read_text())
        check_request(base, label, 188, base)
        data = read_fit(root / f"{label}-188-fitted_bind.glb", base["measure"])
        reference = scale_copy(*data, 1.88)
        if solid:
            fits = {188: normalized_fit(chart, base, *data[:2])}
        for cm in [165, 200]:
            stem = f"{label}-{cm}"
            row = json.loads((root / (stem+".json")).read_text())
            check_request(row, label, cm, base)
            data = read_fit(root / (stem+"-fitted_bind.glb"), row["measure"])
            refit(*data, row, base, reference)
            if solid:
                fits[cm] = normalized_fit(chart, row, *data[:2])
        if solid:
            explain_volume(chart, label, fits)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--solid", type=Path, help="also trace the change in volume by chart region")
    args = parser.parse_args()
    main(args.root, args.solid)
