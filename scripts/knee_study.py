"""Create a reproducible, explicitly illustrative Sculta knee from a fitted body."""
import argparse
from hashlib import sha256
import json
import math
from pathlib import Path
import re
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
SOURCES = dict(femur="FJ3259", tibia="FJ3282", patella="FJ3275", fibula="FJ3260",
               rectus="FJ1433M", medialis="FJ1443M", lateralis="FJ1442M",
               biceps="FJ1395M", semitendinosus="FJ1436M", calf_medial="FJ1397M",
               calf_lateral="FJ1394M")
# Identical proximal, knee-axis and ankle-axis landmarks to atlas/transfer.rs.
REFERENCE = math.dist((83.84, -79.28, 809.72), (76, -80, 382)) + math.dist((76, -80, 382), (72, -74, -1))
CREDIT = """BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International
https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/README_e.html
https://creativecommons.org/licenses/by/4.0/
Modified for this study by selecting the largest component, sectioning, scaling, coloring and optional reflection.
The authored ligaments, menisci and tendon routes are illustrations. No tissue, injury
or medical validation is implied by the geometry checks.
"""


def run(directory, *cmd, input_text=None):
    p = subprocess.run(cmd, cwd=directory, text=True, input=input_text,
                       capture_output=True, timeout=90)
    if p.returncode:
        raise RuntimeError((cmd, p.returncode, p.stderr[-1000:], p.stdout[-1000:]))
    obj = json.loads(p.stdout)
    if not obj["ok"]:
        raise ValueError(obj)
    return obj


def principal_component(source, target):
    """A reference OBJ can include isolated fragments and duplicate seam vertices.

    Preserve the raw OBJ. Only the study import removes detached components,
    connecting seam vertices by exact position, never by a proximity threshold.
    """
    vertices, faces, header = [], [], []
    edges = {}
    for line in source.read_text().splitlines():
        if line.startswith("v "):
            vertices.append(tuple(line.split()[1:]))
        elif line.startswith("f "):
            face = [int(i)-1 for i in line.split()[1:]]
            points = [vertices[i] for i in face]
            for p in points:
                edges.setdefault(p,set()).update(points)
            faces.append(face)
        elif line.startswith(("# ", "o ")):
            header.append(line)
    components = []
    remaining = set(edges)
    while remaining:
        seed = remaining.pop()
        island, stack = {seed}, [seed]
        while stack:
            fresh = edges[stack.pop()] - island
            stack.extend(fresh)
            island.update(fresh)
        remaining.difference_update(island)
        components.append(island)
    components.sort(key=len, reverse=True)
    if len(components[0]) < len(edges) * 0.97:
        raise ValueError("large distinct components need anatomical review")
    main = [f for f in faces if vertices[f[0]] in components[0]]
    indices = sorted({k for f in main for k in f})
    lookup = {k:i+1 for i,k in enumerate(indices)}
    with target.open("x") as stream:
        print(*header, sep="\n", file=stream)
        print("# Principal connected component only, for local sectioning.",file=stream)
        for k in indices:
            print("v", *vertices[k], file=stream)
        for f in main:
            print("f", *(lookup[k] for k in f),file=stream)
    return dict(source_components=[len(x) for x in components],
                reference_triangles=len(faces), study_triangles=len(main))


def check(parts, side, n):
    if len(parts) != n:
        raise ValueError("missing part in Sculta scene")
    for name, p in parts.items():
        if not (p["watertight"] and p["consistent_winding"] and p["surface_area"] > 0 and
                p["components"] == 1 and p["signed_volume"] > 0 and
                all(p[k] == 0 for k in ["non_manifold_edges", "non_manifold_verts",
                                         "boundary_edges", "degenerate_faces", "nan_verts"])):
            raise ValueError((name, p))

    def mid(k, j):
        return (parts[k]["bbox_min"][j] + parts[k]["bbox_max"][j]) / 2

    if mid("patella", 1) >= mid("femur", 1):
        raise ValueError("patella must be anterior to femur")
    direction = 1 if side == "left" else -1
    for medial, lateral in [("tibia","fibula"), ("medial_meniscus","lateral_meniscus"),
                            ("medial_collateral","lateral_collateral")]:
        if (mid(lateral, 0) - mid(medial, 0)) * direction <= 0:
            raise ValueError("unexpected laterality")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--people", default="people")
    parser.add_argument("--sculta", default="sculta")
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--example", default="adult", choices=["adult","woman","child","boy"])
    group.add_argument("--subject", help="Quoted description with explicit units")
    parser.add_argument("--out", required=True, type=Path, help="New study directory")
    args = parser.parse_args()

    def binary(name):
        return Path(shutil.which(name) or name).resolve(strict=True)

    people, sculta = binary(args.people), binary(args.sculta)
    source = [args.subject] if args.subject else ["--example", args.example]
    person = run(ROOT, people, "inspect", *source, "--json")["data"]
    ratio = person["fit"]["leg_length_m"] * 1000 / REFERENCE
    if not (0.1 < ratio < 3):
        raise ValueError("invalid scale")
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=False)
    (out/"CREDIT.txt").write_text(CREDIT)
    manifest = dict(id=person["person"]["id"], leg_length_m=person["fit"]["leg_length_m"],
                    reference_length_mm=REFERENCE, uniform_scale=ratio, units="mm",
                    illustrative=True, credit=CREDIT, inputs={}, scenes={})
    for name, key in SOURCES.items():
        filename = name + "-reference.obj"
        data = run(out, people, "anatomy", "--reference", "--id", key, "-o", filename,
                   "--json")["data"]
        if data["selection"]["count"] != 1 or ("\no " + key + "\n") not in (out/filename).read_text():
            raise ValueError("expected a single reference element")
        reduction = principal_component(out/filename, out/(name+".obj"))
        manifest["inputs"][filename] = dict(id=key, sha256=data["artifact"]["sha256"], **reduction)
    study = (ROOT/"studies/knee.sculta").read_text()
    names = re.findall(r"^([a-z_]+) = ", study, re.M)
    for side in ("left", "right"):
        transform = f"scale({ratio:.12g},{ratio:.12g},{ratio:.12g})"
        if side == "right":
            # Sculta mirror(x) retains the source and adds a copy.
            transform += " | scale(-1,1,1)"
        program = study + "\n" + "".join(f"{n} = {n} | {transform}\n" for n in names)
        (out/f"{side}.sculta").write_text(program)
        result = run(out, sculta, "eval", "--strict", "--scene", "--allow-import-dir",
                     str(out), "--json", "--view", "quad", "--size", "900", "--render",
                     f"{side}.png", "--out", f"{side}.glb", "-", input_text=program)
        (out/f"{side}.json").write_text(json.dumps(result,indent=2))
        check(result["parts"],side,len(names))
        manifest["scenes"][side] = dict(parts=len(names), watertight=len(names),
                                         sha256=sha256((out/f"{side}.glb").read_bytes()).hexdigest())
    lhs, rhs = (json.loads((out/(s+".json")).read_text())["parts"] for s in ("left","right"))
    for name in names:
        a,b = lhs[name],rhs[name]
        if not (math.isclose(a["volume"],b["volume"],rel_tol=1e-8)
                and abs(a["bbox_min"][0]+b["bbox_max"][0]) < 1e-8
                and abs(a["bbox_max"][0]+b["bbox_min"][0]) < 1e-8):
            raise ValueError("inconsistent reflected geometry")
    (out/"manifest.json").write_text(json.dumps(manifest,indent=2))
    print(json.dumps(dict(scale=ratio, scenes=manifest["scenes"], output=str(out))))


if __name__ == "__main__":
    main()
