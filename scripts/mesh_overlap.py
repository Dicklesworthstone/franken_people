"""Use Blender's independent BVH to find nonadjacent intersections in a diagnostic OBJ.

blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/mesh_overlap.py -- shell.obj
"""
import collections
from hashlib import sha256
import json
from math import isfinite
import sys
from pathlib import Path
import struct

from mathutils.bvhtree import BVHTree


def regions():
    source=Path(__file__).resolve().parents[1]/'assets/body.fpsolid'
    pack=source.read_bytes()
    n=struct.unpack_from('<I',pack,8)[0]
    meta=json.loads(pack[12:12+n])
    ids=[None]*meta['vertices']
    for tag,ranges in meta['regions'].items():
        for low,high in ranges:
            for i in range(low,high):
                x,y,z=struct.unpack_from('<iii',pack,12+n+39*i)
                ids[i]=(tag,round(z/50000)*50)
    return ids


def check(path, ids):
    verts, faces = [], []
    digest = sha256()
    with path.open("rb") as stream:
        for raw in stream:
            digest.update(raw)
            line = raw.decode("utf-8")
            items=line.split()
            if items and items[0]=="v":
                verts.append(tuple(map(float,items[1:4])))
            elif items and items[0]=="f":
                faces.append(tuple(int(w.split("/")[0])-1 for w in items[1:]))
    if not verts or not faces or not all(len(p)==3 and all(map(isfinite,p)) for p in verts):
        raise ValueError(f"{path}: expected finite 3D vertices and faces")
    if not all(len(t)==3 and len(set(t))==3 and min(t)>=0 and max(t)<len(verts) for t in faces):
        raise ValueError(f"{path}: expected indexed triangles")
    unit_to_mm=1000 if max(v[2] for v in verts)<5 else 1
    bvh=BVHTree.FromPolygons(verts,faces,all_triangles=True,epsilon=0)
    hits=[(a,b) for a,b in bvh.overlap(bvh) if a<b and not set(faces[a]).intersection(faces[b])]
    groups=collections.Counter()
    parts=collections.Counter()
    if len(ids)==len(verts):
        for a,b in hits:
            pair=tuple(sorted((ids[faces[a][0]],ids[faces[b][0]])))
            parts[pair]+=1
    for a,b in hits:
        p,q=verts[faces[a][0]],verts[faces[b][0]]
        groups[tuple(round((x+y)*unit_to_mm/100) for x,y in zip(p,q))]+=1
    print(json.dumps(dict(file=str(path),sha256=digest.hexdigest(),vertices=len(verts),triangles=len(faces),
                          pairs=len(hits),bins_50mm=groups.most_common(20),by_rest_band=parts.most_common(30),
                          indices=hits[:5])),flush=True)
    return len(hits)


if __name__=="__main__":
    paths=[Path(arg) for arg in sys.argv[sys.argv.index("--")+1:]]
    if not paths:
        raise ValueError("supply at least one diagnostic OBJ")
    ids=regions()
    failures=[str(p) for p in paths if check(p,ids)]
    if failures:
        raise ValueError("Intersecting nonadjacent triangles in " + ", ".join(failures))
