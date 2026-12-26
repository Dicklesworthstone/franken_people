"""Export people in full detail and check, from the files alone, that head, body and nails are one skin.

python3 scripts/check_person.py target/release/people out/person-check
Requires NumPy. The folder must be new. Prints one JSON line per person and a summary.
"""
import argparse
from collections import Counter
from concurrent.futures import ProcessPoolExecutor
import hashlib
import json
from pathlib import Path
import struct
import subprocess

import numpy as np

PEOPLE=(("adult","stand",()),("woman","seated",()),("muscular","squat",()),("boy","reach",()),
        ("woman","stand",("corner_pull=0.8","right.brow_raise_outer=1","pucker=0.3","lid_close=0.4")))
SKIN=("body","nails","face","pinna_L","pinna_R")
MATERIAL={"body":"Body skin","face":"Epidermis","globe_L":"Corneal film and sclera","globe_R":"Corneal film and sclera",
          "hair":"Hair","nails":"Nail plate"}
KIND={5121:"u1",5123:"<u2",5125:"<u4",5126:"<f4"}
TOLERANCE_M=1e-6


class Fault(Exception):
    pass


def need(condition,message):
    if not condition:
        raise Fault(message)


def triangles(primitive,indices):
    """Recover oriented triangles, skipping the repeated ends between scalp ribbons."""
    mode=primitive.get("mode",4)
    i=indices.ravel().astype(np.int64)
    if mode==4:
        return i.reshape(-1,3)
    need(mode==5 and primitive.get("extras",{}).get("part")=="hair" and len(i)>=3,
         "unexpected portrait primitive")
    faces=np.column_stack((i[:-2],i[1:-1],i[2:]))
    faces[1::2,:2]=faces[1::2,1::-1].copy()
    a,b,c=faces.T
    return faces[(a!=b)&(a!=c)&(b!=c)]


def read(path):
    data=path.read_bytes()
    magic,version,total,length,kind=struct.unpack_from("<4s4I",data)
    need((magic,version,total,kind)==(b"glTF",2,len(data),0x4e4f534a),"not a packed glTF 2 file")
    doc,start=json.loads(data[20:20+length]),28+length
    def cells(part,kind,count,width):
        view=doc["bufferViews"][part["bufferView"]]
        need("byteStride" not in view,"unexpected accessor layout")
        at=start+view.get("byteOffset",0)+part.get("byteOffset",0)
        return np.frombuffer(data,KIND[kind],count*width,at).reshape(-1,width)
    def table(index):
        a=doc["accessors"][index]
        count,width=a["count"],{"SCALAR":1,"VEC2":2,"VEC3":3,"VEC4":4}[a["type"]]
        if "bufferView" in a:
            out=cells(a,a["componentType"],count,width)
        else:
            out=np.zeros((count,width),KIND[a["componentType"]])
        if "sparse" in a:
            # Pose corrections list only the points that they move.
            few=a["sparse"]
            where=cells(few["indices"],few["indices"]["componentType"],few["count"],1)[:,0]
            out=out.copy()
            out[where]=cells(few["values"],a["componentType"],few["count"],width)
        if a.get("normalized"):
            need(a["componentType"] in (5121,5123),"unexpected normalized attribute")
            out=out.astype(np.float32)/float(np.iinfo(out.dtype).max)
        return out
    meshes={}
    for mesh in doc["meshes"]:
        primitive,=mesh["primitives"]
        meshes[mesh.get("name") or "body"]={
            **{k:table(i) for k,i in primitive["attributes"].items()},
            "faces":triangles(primitive,table(primitive["indices"])),
            "targets":{name:np.hstack([table(t["POSITION"]),table(t["NORMAL"])]) for name,t in zip(
                (mesh.get("extras") or {}).get("targetNames") or map(str,range(256)),primitive.get("targets",[]))},
            "material":doc["materials"][primitive["material"]]["name"],
            "extras":primitive.get("extras",{}),
        }
    return doc["asset"]["extras"],meshes,hashlib.sha256(data).hexdigest()


def keys(points):
    """One hashable key per position. Shared points are written with the same bits."""
    return [p.tobytes() for p in np.ascontiguousarray(points)+0.]


def skin(meshes):
    """Names of the parts of the skin. What an expression moves is drawn apart, as name_moving_side."""
    return [n for part in SKIN for n in meshes if n==part or n.startswith(part+"_moving")]


def closed(meshes):
    """The parts share every edge, once in each direction."""
    edges=Counter()
    for name in skin(meshes):
        key=keys(meshes[name]["POSITION"])
        for a,b,c in meshes[name]["faces"].tolist():
            a,b,c=key[a],key[b],key[c]
            edges.update(((a,b),(b,c),(c,a)))
    odd=sum(n!=1 or (b,a) not in edges for (a,b),n in edges.items())
    need(not odd,f"{odd} open or repeated edges")
    return len(edges)//2


def seams(meshes):
    """Where two parts meet, they agree on normal, rig, shapes and, between skin and skin, colour."""
    seen={}
    count=turn=tone=share=moving=0
    for name in skin(meshes):
        m=meshes[name]
        own={}
        for i,key in enumerate(keys(m["POSITION"])):
            own[key]=i
            if key not in seen:
                continue
            other,k=seen[key]
            o=meshes[other]
            count+=1
            # A shape that only one of them has must leave the join alone.
            still=np.zeros((1,6))
            for shape in {**m["targets"],**o["targets"]}:
                here,there=m["targets"].get(shape,still),o["targets"].get(shape,still)
                here,there=here[i%len(here)],there[k%len(there)]
                need(np.array_equal(here,there),f"{shape} parts {name} from {other}")
                moving+=bool(here[:3].any())
            turn=max(turn,float(np.abs(m["NORMAL"][i]-o["NORMAL"][k]).max()))
            rigs=[]
            for part,j in ((m,i),(o,k)):
                rig=np.zeros(256)
                np.add.at(rig,part["JOINTS_0"][j],part["WEIGHTS_0"][j])
                rigs.append(rig)
            share=max(share,float(np.abs(rigs[0]-rigs[1]).max()))
            if "nails" not in (name,other) and "COLOR_0" in m and "COLOR_0" in o:
                tone=max(tone,float(np.abs(m["COLOR_0"][i]-o["COLOR_0"][k]).max()))
        for key,i in own.items():
            seen.setdefault(key,(name,i))
    need(count>200,f"only {count} shared points")
    need(turn<1e-6,f"normals differ by {turn}")
    need(share<1e-6,f"joint shares differ by {share}")
    need(tone<1/255,f"colour differs by {tone}")
    return {"shared_points":count,"shared_moves":moving,"normal":turn,"joint_share":share,"colour":tone}


def same_body(meshes,plain):
    """Match both position and four-lane rig below the neck, including the nails."""
    parts=[meshes[n] for n in ("body","nails") if n in meshes]
    have=np.concatenate([part["POSITION"] for part in parts]).astype(float)
    want=plain["POSITION"].astype(float)
    # The body is drawn up to the lowest ring that the head shares with it.
    face={k for k in keys(meshes["face"]["POSITION"])}
    ring=[p for p,k in zip(meshes["body"]["POSITION"],keys(meshes["body"]["POSITION"])) if k in face]
    below=want[:,1]<min(p[1] for p in ring)-.012
    want=want[below]
    rig=[(np.concatenate([part[k] for part in parts]),plain[k][below]) for k in ("JOINTS_0","WEIGHTS_0")]
    left=np.ones(len(want),bool)
    unrigged=left.copy()
    # Two points this close share a cell in at least one of eight shifted grids.
    for shift in np.ndindex(2,2,2):
        cell=lambda p:np.floor(p/(4*TOLERANCE_M)+np.array(shift)/2).astype(np.int64)
        table=dict(zip(map(tuple,cell(have)),range(len(have))))
        near=np.array([table.get(tuple(c),-1) for c in cell(want)])
        gap=np.where(near>=0,np.linalg.norm(want-have[near],axis=1),np.inf)
        left&=gap>TOLERANCE_M
        match=gap<=TOLERANCE_M
        for actual,expected in rig:
            match&=np.all(actual[near]==expected,axis=1)
        unrigged&=~match
        if not unrigged.any():
            break
    need(not left.any(),f"{left.sum()} of {len(want)} points of the body moved")
    need(not unrigged.any(),f"{unrigged.sum()} of {len(want)} points changed their skinning")
    return len(want)


def check(meshes,plain,adult):
    for name,material in MATERIAL.items():
        if name in ("body","nails") and not adult:
            continue
        need(name in meshes and all(m["material"]==material for n,m in meshes.items()
                                    if n==name or n.startswith(name+"_moving")),f"{name} is not {material}")
    need(adult or "nails" not in meshes and meshes["body"]["material"]=="Neutral anatomical inspection",
         "a young body is not plain")
    return {"edges":closed(meshes),"body_points":same_body(meshes,plain),**seams(meshes)}


def faults(meshes,plain,adult):
    """Break the export in known ways. Each must be refused."""
    def broken(**parts):
        return {**{k:v for k,v in meshes.items()},**parts}
    face=meshes["face"]
    lifted=face["POSITION"].copy()
    lifted[:,1]+=2e-6
    body=meshes["body"]
    pushed=body["POSITION"].copy()
    pushed[np.argmin(pushed[:,1])]+=3e-6
    yield "a head 2 um too high",broken(face={**face,"POSITION":lifted})
    yield "one point of the sole 3 um off",broken(body={**body,"POSITION":pushed})
    sole=np.argmin(body["POSITION"][:,1])
    joints=body["JOINTS_0"].copy()
    joints[sole,0]=(int(joints[sole,0])+1)%107
    yield "a different foot joint",broken(body={**body,"JOINTS_0":joints})
    shares=body["WEIGHTS_0"].copy()
    shares[sole,0]-=.0625
    shares[sole,1]+=.0625
    yield "different foot weights",broken(body={**body,"WEIGHTS_0":shares})
    yield "a missing triangle",broken(body={**body,"faces":body["faces"][1:]})
    if adult:
        yield "no nails",{k:v for k,v in meshes.items() if k!="nails"}
        paler=face["COLOR_0"].copy()*.97
        yield "a head 3% darker",broken(face={**face,"COLOR_0":paler})
    for name in skin(meshes):
        if "_moving" not in name:
            continue
        part=meshes[name]
        for what,axes in (("shape",slice(0,3)),("shading",slice(3,6))):
            bent={k:v.copy() for k,v in part["targets"].items()}
            for delta in bent.values():
                delta[:,axes]*=.9
            yield f"a {what} that stops short in {name}",broken(**{name:{**part,"targets":bent}})


def inspect(exe,folder,who,pose,face):
    """Compare a posed person and a plain surface. Also check the relaxed control for each preset."""
    paths=[folder/f"{who}-{pose}-{detail}.glb" for detail in ("person","surface")]
    acts=[a for f in face for a in ("--express",f)]
    runs=[subprocess.Popen([exe,"pose","--example",who,"--preset",pose,"--detail",out.stem.split("-")[-1],"-o",out,
                            *(acts if out==paths[0] else [])],
                           stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True) for out in paths]
    for run in runs:
        _,problem=run.communicate()
        need(run.returncode==0,f"{who}: export failed: {problem.strip()}")
    other,plain,_=read(paths[1])
    plain,=plain.values()
    args=(other["id"],plain,who!="boy")
    result=validate(paths[0],*args,active=True)
    if not face:
        # These four presets now include resting tone. Explicit zero removes it.
        relaxed=folder/f"{who}-{pose}-relaxed.glb"
        run=subprocess.run([exe,"pose","--example",who,"--preset",pose,"--detail","person",
                            "--express","pucker=0","-o",relaxed],stdout=subprocess.DEVNULL,
                           stderr=subprocess.PIPE,text=True,timeout=300)
        need(run.returncode==0,f"{who}: relaxed export failed: {run.stderr.strip()}")
        result["relaxed"]=validate(relaxed,*args,active=False)
    return {"person":who,"pose":pose,**result}


def validate(path,identity,plain,adult,*,active):
    extras,meshes,digest=read(path)
    need(extras["id"]==identity,"appearance changed the person")
    result=check(meshes,plain,adult)
    need(bool(result["shared_moves"])==active,f"{path.name}: expression and moving joins do not go together")
    if not active:
        need(not any(m["targets"] for k,m in meshes.items() if k!="body"),
             f"{path.name}: a relaxed portrait still has facial shapes")
    refused=0
    for name,bad in faults(meshes,plain,adult):
        try:
            check(bad,plain,adult)
        except Fault:
            refused+=1
        else:
            raise Fault(f"{path.name}: accepted {name}")
    return {**result,"faults_refused":refused,"sha256":digest}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("people",type=Path)
    parser.add_argument("folder",type=Path)
    args=parser.parse_args()
    exe=args.people.resolve()
    args.folder.mkdir(parents=True)
    with ProcessPoolExecutor(len(PEOPLE)) as pool:
        jobs=[pool.submit(inspect,exe,args.folder,*person) for person in PEOPLE]
        for job in jobs:
            print(json.dumps(job.result()),flush=True)
    print(json.dumps({"ok":True,"people":len(PEOPLE),"tolerance_m":TOLERANCE_M}))


if __name__=="__main__":
    try:
        main()
    except Fault as fault:
        raise SystemExit(f"failed: {fault}")
