"""Verify chest separation and tape scaling on the six actual bind exports.

python3 scripts/test_tapes.py out/builds

A scaled copy of one mesh and a new fit at the scaled height and mass
are separate experiments. The latter is logged by check_physiques.cjs.
"""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import sys

from check_motion_surface import Export
from check_tapes import chest_clearance, geometry, hull, perimeter, section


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
    assert measurements["id"] == extras["id"]
    assert measurements["basis_sha256"] == extras["shapeBasis"]
    assert len(model.joints) == 107 and not model.doc.get("animations")
    world = model.transforms(0, 0)
    heads = [[x, -z, y] for x,y,z in world[:, :3, 3].tolist()]
    vertices, faces = geometry(file, model.doc)
    waist = measurements["waist_vertex_indices"]
    assert len(waist) == len(set(waist)) == 160
    items = {item["name"]:item for item in measurements["sections"]}
    assert len(items) == len(measurements["sections"]) == 16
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
    sites = ["chest_m", "waist_m"] + [side+"."+site+"_m"
        for side in ("left", "right") for site in ("upper_arm", "thigh", "calf")]
    reference = {}
    for cm in [188, 165, 200]:
        factor = cm / (100*height)
        points = [(x*factor, y*factor, z*factor) for x,y,z in vertices]
        errors = {}
        for name in sites:
            base = items[name]["plane"]
            plane = dict(base, origin_m=[x*factor for x in base["origin_m"]])
            path, = section(points, faces, plane)
            length = perimeter(hull(path))
            if cm == 188:
                assert abs(length-items[name]["ring"]["tape_m"]) < 1e-5
                reference[name] = length / height
            errors[name] = length/(cm/100) - reference[name]
        print(json.dumps(dict(scaled_copy_cm=cm, scale_error_by_site=errors)), flush=True)
        assert max(map(abs, errors.values())) < 1e-6


def main(root):
    for label in ["middle", "muscular"]:
        for cm in [188, 165, 200]:
            stem = f"{label}-{cm}"
            row = json.loads((root / (stem+".json")).read_text())
            data = read_fit(root / (stem+"-fitted_bind.glb"), row["measure"])
            if cm == 188:
                scale_copy(*data, row["info"]["person"]["request"]["height_m"])


if __name__ == "__main__":
    main(Path(sys.argv[1]))
