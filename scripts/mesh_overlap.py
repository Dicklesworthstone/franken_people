"""Use Blender's independent BVH to find nonadjacent intersections in a diagnostic OBJ.

blender -b -noaudio --factory-startup -t 2 -P scripts/mesh_overlap.py -- shell.obj
"""
import collections
import json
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


def check(path):
    verts, faces = [], []
    with open(path, encoding="utf-8") as stream:
        for line in stream:
            items=line.split()
            if items and items[0]=="v":
                verts.append(tuple(map(float,items[1:4])))
            elif items and items[0]=="f":
                faces.append(tuple(int(w.split("/")[0])-1 for w in items[1:]))
    assert verts and faces and all(len(t)==3 for t in faces)
    unit_to_mm=1000 if max(v[2] for v in verts)<5 else 1
    bvh=BVHTree.FromPolygons(verts,faces,all_triangles=True,epsilon=0)
    hits=[(a,b) for a,b in bvh.overlap(bvh) if a<b and not set(faces[a]).intersection(faces[b])]
    groups=collections.Counter()
    ids=regions()
    parts=collections.Counter()
    if len(ids)==len(verts):
        for a,b in hits:
            pair=tuple(sorted((ids[faces[a][0]],ids[faces[b][0]])))
            parts[pair]+=1
    for a,b in hits:
        p,q=verts[faces[a][0]],verts[faces[b][0]]
        groups[tuple(round((x+y)*unit_to_mm/100) for x,y in zip(p,q))]+=1
    print(json.dumps(dict(file=path,vertices=len(verts),triangles=len(faces),
                          pairs=len(hits),bins_50mm=groups.most_common(20),by_rest_band=parts.most_common(30),indices=hits[:5])))


for arg in sys.argv[sys.argv.index("--")+1:]:
    check(arg)
