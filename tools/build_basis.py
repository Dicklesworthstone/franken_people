"""Compile the independently distributable shape and rig basis from default Anny data.

Only needed for regeneration. See assets/README.md. Writes a fresh file.
"""

import argparse
from hashlib import sha256
from importlib.metadata import version
from itertools import product
import json
from pathlib import Path
import struct

import anny
from anny.anthropometry import Anthropometry
import numpy as np
import torch

SHAPE = (13718, 163, 27420)
GRID = ([0, 1], [0, 1 / 3, 2 / 3, 1], [0, .5, 1], [0, .5, 1])
MORPHS = [
    "upperleg-height", "lowerleg-height", "upperarm-length", "lowerarm-length",
    "waist-circ", "hips-circ", "shoulder-dist", "bust-circ", "calf-circ",
    "thigh-circ", "neck-circ", "napetowaist-dist",
]


def millimetres_20(positions):
    """Signed units of 1/20 mm. Snap numerical noise before rounding ties."""
    u = np.rint(np.round(positions * 20000, 6))
    if not np.isfinite(u).all() or np.abs(u).max() > 32767:
        raise ValueError("point outside format")
    return u.astype("<i2").tobytes()


@torch.no_grad()
def compile_basis(cache):
    if version("anny") != "0.6.1":
        raise ValueError("this basis requires anny==0.6.1")
    torch.set_num_threads(1)
    anny.paths.set_anny_cache_path(str(cache.resolve()))
    model = anny.create_fullbody_model(
        rig="default", topology="default", local_changes="all",
        remove_unattached_vertices=True, triangulate_faces=True,
        pose_parameterization="local-bone", bone_orientation="blender-rootidentity",
        skinning_method="lbs",
    ).eval()
    if (len(model.template_vertices), len(model.bone_labels), len(model.faces)) != SHAPE:
        raise ValueError("wrong topology")
    desc = json.dumps(dict(
        names=list(model.bone_labels), parents=list(map(int, model.bone_parents)),
        morphs=MORPHS, waist=Anthropometry(model).waist_vertex_indices,
    ), separators=(",", ":")).encode("ascii")
    result = bytearray(b"FPBASIS1" + struct.pack("<I", len(desc)) + desc)
    faces = model.faces.numpy()
    joints = model.vertex_bone_indices.numpy()
    weights = model.vertex_bone_weights.numpy()
    if not (faces.min() >= 0 and faces.max() < SHAPE[0] and joints.min() >= 0
            and joints.max() < SHAPE[1] and weights.shape == joints.shape == (SHAPE[0], 9)
            and weights.min() >= 0 and np.allclose(weights.sum(axis=1), 1)):
        raise ValueError("invalid faces or skin")
    order = np.argsort(-weights, axis=1, kind="stable")
    result.extend(faces.astype("<u2").tobytes())
    result.extend(np.take_along_axis(joints, order, axis=1).astype("u1").tobytes())
    result.extend(np.rint(np.take_along_axis(weights, order, axis=1) * 65535).astype("<u2").tobytes())

    for gender, age, muscle, weight in product(*GRID):
        parameters = model.get_phenotype_blendshape_coefficients(
            gender=float(gender), age=float(age), muscle=float(muscle), weight=float(weight))
        rest = model.get_rest_model(parameters)
        for key in ("rest_vertices", "rest_bone_heads", "rest_bone_tails"):
            result.extend(millimetres_20(rest[key][0].numpy()))

    for key in MORPHS:
        idx = model.local_change_labels.index("measure-" + key + "-incr")
        for sign in (0, 1):
            row = len(model.blendshape_labels) - 2 * len(model.local_change_labels) + 2 * idx + sign
            for data in (model.blendshapes, model.bone_heads_blendshapes, model.bone_tails_blendshapes):
                result.extend(millimetres_20(data[row].numpy()))
    return result


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("output", type=Path)
    args.add_argument("--cache", type=Path, default=Path("out/anny-cache"))
    options = args.parse_args()
    options.cache.mkdir(parents=True, exist_ok=True)
    data = compile_basis(options.cache)
    print(json.dumps(dict(size=len(data), sha256=sha256(data).hexdigest())))
    with options.output.open("xb") as out:
        out.write(data)
