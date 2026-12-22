"""Challenge the independent comparison after all byte digests have matched.

python3 scripts/test_sections.py out/replay/first/body
"""
import argparse
from copy import deepcopy
import json
from pathlib import Path
import struct

from check_sections import compare, inputs


def check(folder, spec_path):
    raw, spec, youth, solids = inputs(folder, spec_path)

    def reject(label, reason, pack=raw, controls=youth, models=solids):
        try:
            list(compare(pack, spec, controls, models))
        except ValueError as error:
            if reason not in str(error):
                raise
            print(json.dumps(dict(damage=label, rejected=True, reason=str(error))))
            return
        raise AssertionError("accepted " + label)

    # Exercises common to both the historical adult pack and the new one.
    reject("trailing byte", "unconsumed section data", pack=raw + b"!")
    legacy = bytearray(raw)
    struct.pack_into("<H", legacy, 8, 0)
    reject("wrong adult height", "station sequence", pack=legacy)
    if youth is None:
        results = list(compare(raw, spec, youth, solids))
        rays = sum(row["packed"]["n"] for row in results)
        if len(results) != 6 or rays != 18432:
            raise AssertionError("incomplete adult comparison")
        print(json.dumps(dict(unaltered=True, groups=len(results), rays=rays, juvenile=False)))
        return

    reject("different units", "coordinate system", controls={**youth, "normalization_mm": 180})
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
    station_size = 14 + 64 * 6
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
    results = list(compare(raw, spec, youth, solids))
    counts = [row["packed"]["n"] for row in results]
    if len(results) != 9 or sum(counts) != 43456 or sum(counts[-3:]) != 25024:
        raise AssertionError("incomplete packed comparison")
    print(json.dumps(dict(unaltered=True, groups=len(results), rays=sum(counts))))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("build", type=Path)
    cli.add_argument("--spec", type=Path,
                     default=Path(__file__).resolve().parents[1] / "tools/sculpt/sections.json")
    args = cli.parse_args()
    check(args.build, args.spec)
