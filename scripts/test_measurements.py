"""Damage real tape reports after decoding the source GLB and bind report.

python3 scripts/test_measurements.py out/tapes
"""
from copy import deepcopy
import json
from pathlib import Path
import struct
import sys

from check_measurements import check_site, inputs, metadata, path_error, projection, sites
from check_tapes import geometry, perimeter


def challenge(file, fit, measurements, bind, pack):
    with file.open("rb") as stream:
        stream.seek(12)
        size, = struct.unpack("<I", stream.read(4))
        stream.seek(20)
        model = json.loads(stream.read(size))
    vertices, _, heads = geometry(file, model, with_heads=True)
    waist = measurements["waist_vertex_indices"]
    center = [sum(vertices[i][j] for i in waist)/len(waist) for j in range(3)]
    table = list(sites(heads, center))
    metadata(fit, measurements, bind, model, pack)
    for site, item in zip(table, measurements["sections"], strict=True):
        check_site(item, site, measurements["values"][item["name"]])

    def reject(reason, function, *args):
        try:
            function(*args)
        except AssertionError as error:
            if str(error) != reason:
                raise
            return reason
        raise AssertionError("accepted damage: "+reason)

    bad_waist = waist[:]
    bad_waist[1:3] = reversed(bad_waist[1:3])
    yield reject("waist order", metadata, fit, dict(measurements, waist_vertex_indices=bad_waist),
                 bind, model, pack)
    yield reject("joint units", metadata, fit, measurements, dict(bind, units="mm"), model, pack)
    yield reject("wrong wearer", metadata, fit, dict(measurements, id="other"), bind, model, pack)
    yield reject("model revision", metadata, fit, dict(measurements, model="other"), bind, model, pack)
    swapped = deepcopy(model)
    ids = swapped["skins"][0]["joints"]
    ids[50], ids[76] = ids[76], ids[50]
    yield reject("joint order", metadata, fit, measurements, bind, swapped, pack)

    item = measurements["sections"][4]
    value = measurements["values"]["left.thigh_m"]
    site = table[4]
    assert item["side"] == "left" and item["name"] == "left.thigh_m" and value > 0
    yield reject("site order or side", check_site, dict(item, side="right"), site, value)
    yield reject("tape method", check_site, dict(item, method="contour"), site, value)
    absent = dict(item, ring=None, candidates=0, reason="no_enclosing_contour")
    check_site(absent, site, None)
    yield reject("missing measurement", check_site, absent, site, 0)
    yield reject("missing measurement", check_site, dict(absent, reason=None), site, None)
    moved = deepcopy(item)
    moved["plane"]["origin_m"][2] += .02
    yield reject("station", check_site, moved, site, value)
    rotated = deepcopy(item)
    rotated["plane"]["normal"] = [0, 0, -1]
    yield reject("axis", check_site, rotated, site, value)
    for key, reason in [("path_m", "contour order"), ("taut_m", "taut order")]:
        crossed = deepcopy(item)
        trace = crossed["ring"][key]
        j = len(trace)//2
        trace[1], trace[j] = trace[j], trace[1]
        yield reject(reason, check_site, crossed, site, value)
    # The complete closed curve must match even if the two readers choose
    # opposite directions, different starting points or extra edge splits.
    real = projection(item["ring"]["path_m"], item["plane"])
    j = len(real)//2
    changed = real[j:] + real[:j]
    changed.insert(0, [(a+b)/2 for a,b in zip(changed[-1], changed[0], strict=True)])
    assert path_error(real, changed[::-1]) < 1e-10
    shifted = [(x+.003, y) for x,y in real]
    assert abs(perimeter(real)-perimeter(shifted)) < 1e-10
    assert path_error(real, shifted) > 1e-5
    yield "same perimeter in the wrong place"


def main(root):
    if not __debug__:
        raise RuntimeError("Run with assertions enabled")
    pack = (Path(__file__).resolve().parents[1] / "assets/body.fpsolid").read_bytes()
    for profile, fit, m, bind in inputs(root):
        errors = list(challenge(root / (profile+".glb"), fit, m, bind, pack))
        assert len(errors) == 14
        print(json.dumps(dict(profile=profile, rejected=len(errors), errors=errors)), flush=True)


if __name__ == "__main__":
    main(Path(sys.argv[1]))
