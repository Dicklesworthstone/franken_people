"""Challenge the independent comparison after all byte digests have matched.

python3 scripts/test_sections.py out/replay/first/body
"""
import argparse
from copy import deepcopy
import json
from math import sqrt
from pathlib import Path
import struct

from check_sections import compare, inputs, read_object, reference_section


def check_json():
    for data, reason in (
        (b'{"a":', "Expecting value"),
        (b'[]', "expected a JSON object"),
        (b'{"a":{"x":0,"x":1}}', "duplicate key"),
        (b'{"a":NaN}', "non-finite number"),
        (b'{"a":1e999}', "non-finite number"),
    ):
        try:
            read_object(data, "input.json")
        except ValueError as error:
            assert str(error).startswith("input.json: ") and reason in str(error)
        else:
            raise AssertionError("accepted invalid input")


def check_sectors():
    """An off-axis diamond has known distances at vertices and between them."""
    controls = {0: [3, -2], 10: [3, -2]}
    for seam in (0., 1e-15, -1e-15):
        diamond = [(3, -1), (2, -2), (3, -3), (4, -2+seam)]
        larger = [(3+3*(x-3), -2+3*(y+2)) for x, y in diamond]
        grid = controls, (0., 10.), [diamond, larger]
        for z, r in [(0., 1.), (5., 2.), (10., 3.)]:
            x, y, at = reference_section("arm", z, grid)
            assert (x, y) == (3., -2.)
            for i in range(0, 64, 8):
                assert abs(at(i) - (r if i % 16 == 0 else r/sqrt(2))) < 1e-12


def check(folder, spec_path):
    check_json()
    check_sectors()
    raw, spec, youth, solids, references = inputs(folder, spec_path)

    def reject(label, reason, pack=raw, controls=youth, models=solids, refs=references, adult=spec):
        try:
            list(compare(pack, adult, controls, models, refs))
        except ValueError as error:
            if reason not in str(error):
                raise
            print(json.dumps(dict(damage=label, rejected=True, reason=str(error))))
            return
        raise AssertionError("accepted " + label)

    # Exercises common to both the historical adult pack and the new one.
    reject("trailing byte", "unconsumed section data", pack=raw + b"!")
    reject("swapped arm directions", "adult coordinate system",
           adult={**spec, "angular_order": "lateral anterior medial posterior"})
    reject("adult radius units", "adult coordinate system",
           adult={**spec, "units": [u.replace("radius_tenth_mm", "radius_mm") for u in spec["units"]]})
    legacy = bytearray(raw)
    struct.pack_into("<H", legacy, 8, 0)
    reject("wrong adult height", "station sequence", pack=legacy)
    station_size = 14 + 64 * 6

    def alter(label, station, offset, code, delta, reason):
        address = 8 + station*station_size + offset
        pack = bytearray(raw)
        value, = struct.unpack_from(code, pack, address)
        struct.pack_into(code, pack, address, value + delta)
        reject(label, reason, pack=pack)

    alter("trunk ray +10 mm", 0, 14, "<H", 1000, "reference radius")
    alter("leg centre +3 mm", 57, 2, "<i", 3000, "reference origin")
    alter("last arm ray", 287, 14+63*6, "<H", -2, "reference radius")
    alter("trunk sagittal centre", 144, 6, "<i", -2, "reference origin")
    controls, heights, rows = references["torso"]
    flipped = [row[::-1] for row in rows]
    reject("reversed ring order", "ambiguous reference sector",
           refs={**references, "torso": (controls, heights, flipped)})
    shifted = [[(x*1.01, y) for x, y in row] for row in rows]
    reject("expanded reference solid", "reference radius",
           refs={**references, "torso": (controls, heights, shifted)})
    results = list(compare(raw, spec, youth, solids, references))
    rays = sum(row["packed"]["n"] for row in results)
    for row in results:
        assert row["reference"]["n"] == row["packed"]["n"] == 64*row["stations"]
        assert row["origin_components"]["n"] == 2*row["stations"]
    if youth is None:
        if len(results) != 6 or rays != 18432:
            raise AssertionError("incomplete adult comparison")
        print(json.dumps(dict(unaltered=True, groups=len(results), rays=rays, juvenile=False)))
        return

    reject("different units", "coordinate system", controls={**youth, "normalization_mm": 180})
    reject("swapped shoulder centre axes", "coordinate system",
           controls={**youth, "cap_chart_order": ["height_mm", "centre_y_mm", "centre_x_mm",
                                                  "lateral_radius_mm", "depth_mm"]})
    for key, column, delta, reason in (
        ("shoulder", 1, 1, "sleeve and shoulder"),
        ("torso", 4, 2, "offset"),
        ("leg", 3, 1, "section recovery"),
        ("cap_chart", 3, 1, "shoulder chart solid"),
    ):
        controls = deepcopy(youth)
        controls[key][0][column] += delta
        reject(key, reason, controls=controls)
    for key in ("leg", "cap_chart"):
        controls = deepcopy(youth)
        controls[key].insert(1, controls[key][0])
        reject("repeat " + key, "control", controls=controls)

    # Each adult has 57 torso, 69 leg and 18 arm stations. In the last
    # family the cap begins after 129 torso, 151 leg and 72 arm stations.
    alter("juvenile arm ray -1 mm", 288+129+151, 14, "<H", -100, "reference radius")
    alter("juvenile shoulder centre", 288+129+151+72, 6, "<i", 15, "reference origin")
    start = 8 + 2 * (57 + 69 + 18) * station_size
    cap = start + (129 + 151 + 72) * station_size
    for name, offset, reason in (
        ("shifted height", start, "station sequence"),
        ("wrong reference", cap + 14, "shoulder chart reference"),
        ("wrong target", start + 16, "section recovery"),
        ("adult relief", start + 18, "section recovery"),
    ):
        pack = bytearray(raw)
        value, = struct.unpack_from("<H", pack, offset)
        struct.pack_into("<H", pack, offset, value + 10)
        reject(name, reason, pack=pack)
    scene = solids["juvenile"]
    head, point = scene.split(b"\nv ", 1)
    _, rest = point.split(b" ", 1)
    reject("invalid solid", "non-finite point",
           models={**solids, "juvenile": head + b"\nv nan " + rest})
    counts = [row["packed"]["n"] for row in results]
    if len(results) != 9 or sum(counts) != 43456 or sum(counts[-3:]) != 25024:
        raise AssertionError("incomplete packed comparison")
    print(json.dumps(dict(unaltered=True, groups=len(results), rays=sum(counts))))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("build", type=Path)
    cli.add_argument("--spec", type=Path, help="sections.json beside the original control tables")
    args = cli.parse_args()
    check(args.build, args.spec)
