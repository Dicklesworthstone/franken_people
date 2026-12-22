"""Verify chest separation and tape scaling on the six actual bind exports.

python3 scripts/test_tapes.py out/builds

A scaled copy of one mesh and a new fit at the scaled height and mass
are separate experiments. For each refit, hold the reference plane at
the same fraction of stature, then move it to the new landmarks.
"""
from copy import deepcopy
from hashlib import sha256
import json
from math import asin, dist, fsum
from pathlib import Path
import sys

from check_measurements import sites
from check_motion_surface import Export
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


def main(root):
    if not __debug__:
        raise RuntimeError("enable assertions for the tape checks")
    for label in ["middle", "muscular"]:
        base = json.loads((root / f"{label}-188.json").read_text())
        check_request(base, label, 188, base)
        reference = scale_copy(*read_fit(root / f"{label}-188-fitted_bind.glb", base["measure"]), 1.88)
        for cm in [165, 200]:
            stem = f"{label}-{cm}"
            row = json.loads((root / (stem+".json")).read_text())
            check_request(row, label, cm, base)
            data = read_fit(root / (stem+"-fitted_bind.glb"), row["measure"])
            refit(*data, row, base, reference)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
