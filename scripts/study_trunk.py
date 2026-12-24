"""Reopen the three fitted trunk tapes and compare adult and control fits.

python3 -B scripts/study_trunk.py PEOPLE OUTPUT [--against EARLIER] [--clay]

Use an earlier run of this script from the same inspection basis. No surveys
or real people are inputs. See docs/references.md for the aggregate references.
"""
import argparse
import math
from pathlib import Path
import sys

import check_tapes as tape
from check_motion_surface import Export
from check_taper import require
from study_command import digest
from study_files import matches, read, store
from study_taper import ADULTS, CONTROLS, compare_mesh, export, shoot

MASS = (45, 60, 80, 100)
WOMEN = {f"woman-{kg}": f"26y woman 165cm {kg}kg" for kg in MASS}
CASES = WOMEN | {"man": ADULTS["man"], "man-70": ADULTS["man-70"]} | CONTROLS
TAPES = ("chest_m", "waist_m", "hips_m")
# Ratios of paired measurements. Each entry is n, mean and sample standard
# deviation of chest/waist, then mean and sample deviation of seat/waist.
# Keep the two small cohorts visible without fitting a distribution to them.
ANSUR = {
    "pooled": (1986, (1.105146, .069018), (1.193805, .083580)),
    45: (8, None, None),
    60: (326, (1.125736, .064717), (1.228590, .065635)),
    80: (218, (1.078730, .066042), (1.150171, .081931)),
    100: (9, None, None),
}
# SizeUSA, Table 1. Scaling girths like the square root of mass
# divided by height is a project estimate, separate from the data.
SCALE_M = .0254 * math.sqrt((60 / 1.65) / (142.65 * .45359237 / (64.03 * .0254)))
REFERENCE_M = dict(zip(TAPES, (x * SCALE_M for x in (38.62, 32.04, 41.09)), strict=True))


def ratios(chest, waist, hips, group):
    require(all(math.isfinite(x) and x > 0 for x in (chest, waist, hips)), "invalid tape")
    count, bust, seat = ANSUR[group]

    def compare(x, pair):
        z = None if pair is None else (x - pair[0]) / pair[1]
        return dict(ratio=x, mean_sd=None if pair is None else list(pair),
                    z=z, within_one_sd=None if z is None else abs(z) <= 1)

    return dict(n=count, chest_over_waist=compare(chest / waist, bust),
                hips_over_waist=compare(hips / waist, seat))


def cross_section(vertices, faces, plane):
    paths = tape.section(vertices, faces, plane)
    require(len(paths) == 1, "need exactly one enclosing trunk contour")
    path, = paths
    x, y = zip(*path, strict=True)
    return path, dict(plane=plane, width_m=max(x)-min(x), depth_m=max(y)-min(y),
                      tape_m=tape.perimeter(tape.hull(path)))


def analyse(file, glb, measurements, kg):
    meta = glb.doc["asset"]["extras"]
    require(measurements["schema"] == "frankenpeople.measurements/1"
            and measurements["posture"] == "fitted_bind", "wrong measurement frame")
    for key, other in (("id", "id"), ("model", "model"), ("shapeBasis", "basis_sha256")):
        require(meta[key] == measurements[other], f"different {key} in GLB and measurement")
    vertices, faces, heads = tape.geometry(file, glb.doc, with_heads=True)
    stations = {x["name"]: x for x in measurements["sections"]}
    require(len(stations) == len(measurements["sections"]), "duplicate station")
    result = {}
    for key in TAPES:
        station = stations[key]
        path, row = cross_section(vertices, faces, station["plane"])
        expected = measurements["values"][key]
        check = tape.compare_cut(vertices, measurements["waist_vertex_indices"],
                                 heads, station, expected, [path])
        require(not tape.failed_cut(check), f"cannot recover {key} from the inspection triangles")
        row["error_m"] = check["tape_error_m"]
        result[key] = row

    values = [result[k]["tape_m"] for k in TAPES]
    # Cross-sections at surveyed mean heights are an additional sensitivity
    # check. They do not move a material site or locate a person's navel.
    levels = {}
    for level in (.50, .512, .602, .63, .71):
        plane = dict(origin_m=[0., 0., 1.65 * level], normal=[0., 0., 1.])
        levels[str(level)] = cross_section(vertices, faces, plane)[1]
    out = dict(tapes=result, by_height=levels, pooled=ratios(*values, "pooled"),
               matched=ratios(*values, kg),
               survey_heights=ratios(values[0], levels["0.602"]["tape_m"],
                                     levels["0.512"]["tape_m"], kg))
    if kg == 60:
        delta = {k: result[k]["tape_m"] - REFERENCE_M[k] for k in TAPES}
        out["sizeusa"] = dict(estimate_m=REFERENCE_M, error_m=delta, limit_m=.03,
                              within_3cm=all(abs(v) <= .03 for v in delta.values()))
    return out


def compare_previous(root, prior, name, record, glb):
    before = prior["subjects"][name]
    path = root/name/"stand.glb"
    require(all(before[k] == record[k] for k in ("id", "basis_sha256", "description"))
            and matches(path, before["surface_sha256"]), "different or changed comparison input")
    other = Export(path)
    if name not in WOMEN:
        # This includes skin weights, ordered faces and joint bindings.
        compare_mesh(other, glb, True)
        return dict(unchanged_bind=True)
    raw = root/name/"measure.log"
    require(matches(raw, before["measure_sha256"]), "changed reference tapes")
    previous = analyse(path, other, read(raw)["data"], int(name.split("-")[1]))
    require(previous == before["result"], "cannot reproduce previous result")
    return dict(delta_m={k: record["result"]["tapes"][k]["tape_m"] -
                         previous["tapes"][k]["tape_m"] for k in TAPES})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("program", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("--against", type=Path)
    parser.add_argument("--clay", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("enable assertions for the independent tape checks")
    args.out.mkdir(parents=True)
    program = args.program.resolve(strict=True)
    sources = [program, Path(__file__)]
    if program.with_suffix(".elf").is_file():
        sources.append(program.with_suffix(".elf"))
    for name in ("check_tapes", "check_motion_surface", "study_taper"):
        sources.append(Path(__file__).with_name(name+".py"))
    prior = None
    if args.against:
        index = args.against/"report.json"
        prior = read(index)
        require(prior["complete"] and set(prior["subjects"]) == set(CASES), "incomplete baseline")
        sources.append(index)
    log = dict(command=sys.argv, inputs={str(k): digest(k) for k in sources},
               frame="fitted_bind", units="metres, kilograms, dimensionless ratios",
               subjects={}, complete=False)
    try:
        for name, description in CASES.items():
            folder = args.out/name
            folder.mkdir()
            path = folder/"stand.glb"
            data = export(folder, program, description, "pose", "--detail", "surface",
                          "--preset", "stand", "-o", path)
            glb = Export(path)
            who = data["person"]["id"]
            fit = data["fit"]
            require(not glb.doc.get("images") and not glb.targets
                    and glb.doc["asset"]["extras"]["id"] == who, "wrong inspection surface")
            record = dict(id=who, description=description, model=fit["model"],
                          basis_sha256=fit["basis_sha256"], surface_sha256=digest(path),
                          mass_error_kg=fit["mass_error_kg"], height_error_m=fit["height_error_m"])
            log["subjects"][name] = record
            if name in WOMEN:
                kg = int(name.split("-")[1])
                request = data["person"]["request"]
                require((request["sex"], request["height_m"], request["mass_kg"]) ==
                        ("female", 1.65, kg), "wrong survey case")
                measurements = export(folder, program, description, "measure")
                record["measure_sha256"] = digest(folder/"measure.log")
                record["result"] = analyse(path, glb, measurements, kg)
            if prior:
                record["comparison"] = compare_previous(args.against, prior, name, record, glb)
            if args.clay and name not in CONTROLS:
                record["clay"] = shoot(folder, path, False)
            print(name, who, flush=True)

        require(all(matches(Path(k), v) for k, v in log["inputs"].items()), "input changed")
        log["complete"] = True
        # A baseline can miss the target. Preserve the measured miss in either run.
        log["within_3cm"] = log["subjects"]["woman-60"]["result"]["sizeusa"]["within_3cm"]
        if prior:
            require(log["within_3cm"], "60 kg example outside the SizeUSA estimate by over 3 cm")
        log["exit"] = 0
    except Exception as exc:
        log.update(exit=1, failure=str(exc))
        raise
    finally:
        store(args.out/"report.json", log)


if __name__ == "__main__":
    main()
