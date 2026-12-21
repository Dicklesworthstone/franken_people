"""Independently measure a FrankenPeople squat GLB and compare projected landmarks.

Run with one or more *.glb files. Only reads the known, trusted exporter dialect.
The video reference, phase selection and uncertainty are in docs/references.md.
"""
from hashlib import sha256
from itertools import product
import json
import math
from pathlib import Path
import struct
import sys

# Hand-marked approximate projected hip, knee, ankle, shoulder. Left-facing.
# Contact sheet cells are 640 by 480. These are points on a silhouette.
VIDEO = {
    "high": [(350,259),(357,319),(363,380),(369,192)],
    "parallel": [(376,318),(332,320),(361,380),(367,248)],
    "deep": [(384,347),(334,322),(360,380),(365,278)]
}


def quat(a,b):
    x,y,z,w = a
    u,v,r,s = b
    return (w*u+x*s+y*r-z*v,w*v-x*r+y*s+z*u,w*r+x*v-y*u+z*s,w*s-x*u-y*v-z*r)


def transform(q,p,t):
    x,y,z,w = q
    d = quat(quat(q,(*p,0)),(-x,-y,-z,w))
    return tuple(a+b for a,b in zip(d,t))


def frames(blob):
    n, = struct.unpack_from("<I",blob,12)
    doc = json.loads(blob[20:20+n])

    def get(i):
        a = doc["accessors"][i]
        v = doc["bufferViews"][a["bufferView"]]
        if a["componentType"] != 5126 or v.get("byteStride"):
            raise ValueError("expected packed f32")
        stride = {"SCALAR":1,"VEC3":3,"VEC4":4}[a["type"]]
        begin = 28+n+v.get("byteOffset",0)+a.get("byteOffset",0)
        end = begin+stride*a["count"]*4
        return list(struct.iter_unpack(f"<{stride}f",blob[begin:end]))

    anim = doc["animations"][0]
    seq = {}
    times = None
    for c in anim["channels"]:
        s = anim["samplers"][c["sampler"]]
        t = get(s["input"])
        if times is not None and t != times:
            raise ValueError("expected a shared time grid")
        times = t
        ch = c["target"]
        seq[ch["node"],ch["path"]] = get(s["output"])
    joints = doc["skins"][0]["joints"]
    for k, (time,) in enumerate(times):
        points = {}

        def visit(i, r, p):
            node = doc["nodes"][i]

            def value(prop, default):
                if (i,prop) in seq:
                    return seq[i,prop][k]
                return node.get(prop, default)

            pos = transform(r, value("translation",(0,0,0)), p)
            orientation = quat(r, value("rotation",(0,0,0,1)))
            if i in joints:
                points[node["name"]] = pos
            for child in node.get("children",[]):
                visit(child,orientation,pos)
        visit(joints[0], (0,0,0,1), (0,0,0))
        yield time,points


def angles(p):
    h,k,a,s = p
    shank = math.atan2(a[0]-k[0],a[1]-k[1])
    thigh = math.atan2(h[0]-k[0],k[1]-h[1])
    spine = math.atan2(h[0]-s[0],h[1]-s[1])
    return dict(trunk_deg=math.degrees(spine),shank_deg=math.degrees(shank),
                knee_flexion_deg=math.degrees(shank+thigh),
                hip_above_knee_over_shank=(k[1]-h[1])/math.dist(k,a))


def independent(path):
    blob = Path(path).read_bytes()
    seq = list(frames(blob))
    first, last = seq[0][1], seq[-1][1]
    foot = ["foot.L","toe1-1.L","foot.R","toe1-1.R"]
    limb = ["upperleg01.L","lowerleg01.L","foot.L","upperarm01.L"]
    t, bottom = min(seq, key=lambda row: row[1][limb[0]][1])
    high = angles([(-first[k][2],-first[k][1]) for k in limb])
    low = angles([(-bottom[k][2],-bottom[k][1]) for k in limb])
    lengths = [(first[a],first[b]) for a,b in zip(limb,limb[1:3])]
    record = dict(file=Path(path).name,sha256=sha256(blob).hexdigest(),frames=len(seq),
                  duration_s=seq[-1][0],bottom_s=t,
                  drop_m=first[limb[0]][1]-bottom[limb[0]][1],
                  retreat_m=first[limb[0]][2]-bottom[limb[0]][2],
                  knee_forward_m=bottom[limb[1]][2]-first[limb[1]][2],
                  peak_foot_drift_m=max(math.dist(first[k],f[k]) for _,f in seq for k in foot),
                  endpoint_error_m=max(math.dist(first[k],last[k]) for k in first),
                  length_drift_m=max(abs(math.dist(*baseline)-math.dist(f[a],f[b]))
                                     for _,f in seq for (a,b),baseline in
                                     zip(zip(limb,limb[1:3]),lengths)),
                  high=high,low=low,
                  minus_parallel={k:v-angles(VIDEO["parallel"])[k] for k,v in low.items()})
    print(json.dumps(record,allow_nan=False))
    if not (0 < t < seq[-1][0] and record["drop_m"]>0 and record["retreat_m"]>0
            and record["knee_forward_m"]>0 and record["peak_foot_drift_m"]<0.002
            and record["endpoint_error_m"]<1e-6 and record["length_drift_m"]<1e-6):
        raise ValueError(f"inconsistent exported squat in {path}")


if __name__ == "__main__":
    for label,obs in VIDEO.items():
        points = [[(x+i,y+j) for i,j in product([-8,8],repeat=2)] for x,y in obs]
        candidates = [angles(row) for row in product(*points)]
        limits = {k:[min(c[k] for c in candidates),max(c[k] for c in candidates)] for k in angles(obs)}
        print(json.dumps(dict(reference=label,estimates=angles(obs),corner_sensitivity=limits)))
    for file in sys.argv[1:]:
        independent(file)
