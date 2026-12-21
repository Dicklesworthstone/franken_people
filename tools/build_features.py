"""Build fitted MakeHuman head attachments. Keep CC0 texture bytes unmodified."""
import argparse
import hashlib
from hmac import compare_digest
import json
from pathlib import Path
import re
import struct
import zipfile
from functools import lru_cache
import numpy as np

from build_basis import anny, torch, version

SOURCE = "b542127a8e25547c7c29c19f2d1d2adb9a664c80396ecd694095dbc8028a0107"
ITEMS = ["hair/short01", "hair/bob02", "hair/afro01", "eyebrows/eyebrow001",
         "hair/ponytail01","eyelashes/eyelashes01"]


def attachment(source, name, lookup, base):
    root = name + "/" + name.split("/")[-1]
    config = source.read(root + ".mhclo").decode("utf8")
    geometry = source.read(root + ".obj").decode("utf8")
    if "CC0" not in config or "CC0" not in geometry:
        raise ValueError("unverified rights")
    scale = {axis: [lookup[int(a)], lookup[int(b)], float(k)] for axis, a, b, k in
             re.findall(r"([xyz])_scale\s+(\d+)\s+(\d+)\s+(\S+)", config)}
    original = np.asarray(list(lookup))
    span = np.array([abs(base[original[a], i] - base[original[b], i])/s
                     for i, (a,b,s) in enumerate(scale[k] for k in "xyz")])
    @lru_cache(maxsize=None)
    def anchor(q):
        if q in lookup:
            return lookup[q], np.zeros(3)
        # Some hair and eyelash anchors refer to MPFB helper shells omitted
        # in the default Anny surface. Retain their rest offset from the
        # nearest retained head vertex, in this accessory's scale frame.
        nearest = np.argmin(np.sum((base[original]-base[q])**2,axis=1))
        delta = (base[q] - base[original[nearest]]) / span
        if np.linalg.norm(delta) > 0.6:
            raise ValueError("helper anchor too far from fitted surface")
        return int(nearest), delta
    mapping = []
    for line in config.split("verts 0", 1)[1].splitlines():
        row = line.split()
        if len(row)==1 and row[0].isdigit():
            row = row*3+["1","0","0","0","0","0"]
        if len(row)==9 and row[0].isdigit():
            points, offsets = zip(*(anchor(int(i)) for i in row[:3]))
            weights = [float(x) for x in row[3:6]]
            offset = np.array(list(map(float,row[6:9]))) + np.asarray(weights) @ np.array(offsets)
            mapping.append(dict(vertices=points,weights=weights,
                                offset=[offset[0], -offset[2], offset[1]]))
    if len(mapping) != sum(l.startswith("v ") for l in geometry.splitlines()):
        raise ValueError("missing attachment mapping")
    uv, corners, indices = [], {}, []
    for line in geometry.splitlines():
        if line.startswith("vt "):
            _, u, v, *_ = line.split()
            uv.append([float(u), 1-float(v)])
        if line.startswith("f "):
            tri = []
            for token in line.split()[1:]:
                vi, ti = [int(i)-1 for i in token.split("/")[:2]]
                tri.append(corners.setdefault((vi, ti), len(corners)))
            for j in range(2, len(tri)):
                indices.append([tri[0], tri[j-1], tri[j]])
    vertices = [dict(mapping=mapping[i], uv=uv[j]) for i, j in corners]
    material = source.read(root + ".mhmat").decode("utf8")
    texture = re.search(r"^diffuseTexture\s+(\S+)", material, flags=re.M)[1]
    image = source.read(name + "/" + texture)
    obj = dict(name=root.split("/")[-1], scale=[scale[k] for k in "xzy"],
               vertices=vertices, triangles=indices)
    metadata = json.dumps(obj, separators=(",", ":")).encode("utf8")
    return struct.pack("<II", len(metadata), len(image)) + metadata + image


def compile_features(path, cache, vertex_map):
    with path.open("rb") as source:
        if not compare_digest(hashlib.file_digest(source, "sha256").hexdigest(), SOURCE):
            raise ValueError("MakeHuman archive digest mismatch")
    if version("anny") != "0.6.1":
        raise ValueError("expected anny 0.6.1")
    torch.set_num_threads(1)
    cache.mkdir(parents=True, exist_ok=True)
    anny.paths.set_anny_cache_path(str(cache.resolve()))
    m = anny.create_fullbody_model(
        rig="default", topology="default", local_changes="all",
        remove_unattached_vertices=True, triangulate_faces=True,
        pose_parameterization="local-bone", bone_orientation="blender-rootidentity",
        skinning_method="lbs")
    lookup = {int(q): i for i, q in enumerate(m.base_mesh_vertex_indices.tolist())}
    if vertex_map:
        with vertex_map.open("x") as output:
            json.dump(list(lookup),output)
    obj=Path(anny.__file__).parent/"data/mpfb2/3dobjs/base.obj"
    base=np.array([list(map(float,l.split()[1:4])) for l in obj.read_text().splitlines() if l.startswith("v ")])
    with zipfile.ZipFile(path) as source:
        return b"FPSTYLE1" + b"".join(attachment(source, item, lookup,base) for item in ITEMS)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cache", default=Path("out/anny-cache"), type=Path)
    parser.add_argument("--vertex-map", type=Path, help="Write compact-to-MPFB vertex indices")
    args = parser.parse_args()
    data = compile_features(args.source, args.cache, args.vertex_map)
    print(len(data), hashlib.sha256(data).hexdigest())
    with args.output.open("xb") as out:
        out.write(data)
