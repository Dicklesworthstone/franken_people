"""Convert the public BodyParts3D 4.0 IS-A distribution into an indexed offline atlas.

The upstream attribution and details of the transformation are in assets/README.md.
No mesh is downloaded, executed or unpacked into the file system by this script.
"""
import argparse
import collections
import csv
import hashlib
from hmac import compare_digest
import io
import json
from pathlib import Path
import re
import struct
import zipfile
import zlib

import numpy as np

FILES = {
    "isa_element_parts.txt": "a3de74423f943b0d724ae8f59b3a817f87c423a544f8db98113b1980817cbeaf",
    "isa_BP3D_4.0_obj_99.zip": "ac7d9ab0b3d75b4c75445f0f39e3782f309bbb321d2191f449773107ae504793",
}
CREDIT = "BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International"
# Match the upstream groups in the inclusion table. Use a fallback label for
# elements with no membership in the chosen general-purpose display groups.
GROUPS = [
    ("bone", "5018"), ("tooth", "12516"), ("disc", "10446"),
    ("cartilage", "55107"), ("cartilage", "7538"), ("tendon", "9721"),
    ("ligament", "21496"), ("ligament", "86375"), ("muscle", "5022"),
    ("muscle", "10474"), ("artery", "86187"), ("vein", "86188"),
    ("nerve", "65132"), ("nerve", "5913"),
]


def parse_obj(text):
    """Read only the pinned source dialect. Retain winding and atomic identity."""
    v = np.fromstring(" ".join(re.findall(r"^v (.+)$", text, re.M)), sep=" ").reshape(-1, 3)
    entries = re.findall(r"^f (.+)$", text, re.M)
    t = np.fromstring(re.sub(r"//[0-9]+", "", " ".join(entries)), dtype=np.int64, sep=" ")
    if t.size != 3 * len(entries) or t.min() < 1 or t.max() > len(v):
        raise ValueError("unexpected face or index")
    t = t.reshape(-1, 3) - 1
    # Shift the origin to keep all coordinates representable on a signed grid.
    points = np.rint((v - [0., 0., 800.]) * 32)
    if not np.isfinite(points).all() or abs(points).max() > 32767:
        raise ValueError("unrepresentable atlas coordinate")
    # Delta code positions and indices along their own axes before compression.
    # Split into byte planes for compression of the many short edges.
    pv = np.diff(points.astype("<i2"), axis=0, prepend=np.zeros((1, 3), dtype="<i2")).astype("<i2")
    dt = "<u2" if len(v) <= 65535 else "<u4"
    pt = np.diff(t, axis=0, prepend=np.zeros((1, 3), dtype=np.int64)).astype(dt)
    raw = b"".join(np.ascontiguousarray(a).view("u1").T.tobytes() for a in (pv, pt))
    return len(v), len(t), zlib.compress(raw, 6)


def convert(directory):
    for name, expected in FILES.items():
        with (directory/name).open("rb") as source:
            if not compare_digest(hashlib.file_digest(source, "sha256").hexdigest(), expected):
                raise ValueError(f"source mismatch in {name}")
    kinds = collections.defaultdict(list)
    groups = {}
    with (directory/"isa_element_parts.txt").open(encoding="utf8") as source:
        rows = csv.reader(source, delimiter="\t")
        next(rows)
        for fma, name, file_id in rows:
            kinds[file_id].append(fma)
            groups.setdefault(fma, dict(name=name, members=[]))["members"].append(file_id)
    info, chunks = [], io.BytesIO()
    with zipfile.ZipFile(directory/"isa_BP3D_4.0_obj_99.zip") as z:
        for member in sorted(z.namelist()):
            if not member.endswith(".obj"):
                continue
            key = Path(member).stem
            obj = z.read(member).decode("ascii")

            def header(tag):
                return re.search(r"^# " + tag + r" : (.*)$", obj, re.M)[1].strip()
            concept, name = header("Concept ID"), header("English name")
            if key != header("File ID") or key not in kinds:
                raise ValueError("unrecognized atomic element")
            fallback = not concept
            if fallback:
                concept = min(kinds[key], key=lambda x: (len(groups[x]["members"]), x))
                name = groups[concept]["name"]
            layer = next((label for label, fma in GROUPS if "FMA"+fma in kinds[key]), "other")
            if name == "Skin":
                layer = "skin"
            vertices, triangles, compressed = parse_obj(obj)
            info.append(dict(id=key, concept=concept, name=name, group_label=fallback,
                             layer=layer, vertices=vertices, triangles=triangles,
                             offset=chunks.tell(), length=len(compressed)))
            chunks.write(compressed)
    if len(info) != len(kinds) or len(kinds) != 2234:
        raise ValueError("element set mismatch")
    header = json.dumps(dict(credit=CREDIT, parts=info, groups=groups), separators=(",", ":"),
                        sort_keys=True).encode("utf8")
    index = zlib.compress(header, 6)
    print(dict(vertices=sum(p["vertices"] for p in info), triangles=sum(p["triangles"] for p in info),
               max_vertices=max(p["vertices"] for p in info), groups=len(groups),
               group_labels=sum(p["group_label"] for p in info), index_size=len(header)))
    print(dict(collections.Counter(p["layer"] for p in info)))
    return b"FPATLAS1" + struct.pack("<I", len(index)) + index + chunks.getvalue()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path)
    options = parser.parse_args()
    data = convert(options.source)
    print(dict(sha256=hashlib.sha256(data).hexdigest(), size=len(data), zlib=zlib.ZLIB_RUNTIME_VERSION))
    with options.output.open("xb") as dest:
        dest.write(data)
