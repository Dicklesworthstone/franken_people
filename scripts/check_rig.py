"""Checks on the actual CLI and GLB transforms. Invoked by accept.py."""
from hashlib import sha256
import json
from math import dist
from pathlib import Path
import struct

from check_squat import quat, transform


def verify_rig(invoke, root, profile, model):
    pack = (Path(__file__).resolve().parents[1] / "assets/body.fpsolid").read_bytes()
    size, = struct.unpack_from("<I", pack, 8)
    source = json.loads(pack[12:12+size])["joints"]
    joins = [(parent, i) for i, (_, parent, head, _) in enumerate(source)
             if parent >= 0 and source[parent][3] == head]
    assert len(joins) == 75
    common = ["--example", profile]
    bind = invoke("joints", *common, "--bind")
    rest = bind["landmarks"]
    assert bind["frame"] == "fitted_bind" and bind["pose"] is None
    assert bind["basis_sha256"] == sha256(pack).hexdigest()
    assert len(rest) == len(source) == len({j["name"] for j in rest}) == 107
    result = []
    for stance in ["fitted_bind", "stand", "squat"]:
        info = bind if stance == "fitted_bind" else invoke("joints", *common, "--preset", stance)
        points = info["landmarks"]
        assert info["id"] == bind["id"] and info["units"] == "m"
        spans, offsets, rotations = [], [], []
        for i, (j, (name, parent, _, _)) in enumerate(zip(points, source, strict=True)):
            assert j["name"] == name and j["index"] == i
            assert j["parent"] == (parent if i else None) and parent < i
            assert j["side"] == {"L": "left", "R": "right"}.get(name.split(".")[-1])
            spans.append(abs(dist(j["head_m"], j["tail_m"]) -
                             dist(rest[i]["head_m"], rest[i]["tail_m"])))
            if i:
                assert j["local_translation_m"] == rest[i]["local_translation_m"]
                p = points[parent]
                offsets.append(dist(transform(p["world_xyzw"], j["local_translation_m"],
                                              p["head_m"]), j["head_m"]))
                rotations.append(dist(quat(p["world_xyzw"], j["local_xyzw"]), j["world_xyzw"]))
            else:
                assert j["local_translation_m"] == j["head_m"]
        gaps = [dist(points[a]["tail_m"], points[b]["head_m"]) for a,b in joins]
        assert max(spans + offsets + rotations + gaps) < 1e-11
        row = dict(pose=stance, segments=len(spans), offsets=len(offsets), joins=len(gaps),
                   max_segment_delta_m=max(spans), max_offset_error_m=max(offsets),
                   max_quaternion_error=max(rotations), max_gap_m=max(gaps))
        if stance != "fitted_bind":
            if stance == "squat":
                file = profile + "-bent.glb"
                invoke("pose", *common, "--preset", stance, "-o", file)
                blob = (root / file).read_bytes()
                n, = struct.unpack_from("<I", blob, 12)
                doc = json.loads(blob[20:20+n])
            else:
                doc = model
            assert doc["asset"]["extras"]["shapeBasis"] == info["basis_sha256"]
            assert doc["asset"]["extras"]["id"] == info["id"]
            world = {}
            def visit(index, rot, pos):
                node = doc["nodes"][index]
                assert index not in world and node["name"] == points[index]["name"]
                p = transform(rot, node["translation"], pos)
                q = quat(rot, node["rotation"])
                world[index] = (p[0], -p[2], p[1])
                for child in node.get("children", []):
                    assert points[child]["parent"] == index
                    visit(child, q, p)
            visit(doc["skins"][0]["skeleton"], (0,0,0,1), (0,0,0))
            assert len(world) == len(points)
            row["max_glb_head_delta_m"] = max(dist(world[i], p["head_m"]) for i,p in enumerate(points))
            assert row["max_glb_head_delta_m"] < 1e-10
        result.append(row)
    with (root / (profile + "-rig.json")).open("x") as stream:
        json.dump(dict(basis=bind["basis_sha256"], profile=profile, frames=result), stream, indent=2)
    return bind
