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

PEOPLE=(("adult","stand"),("woman","seated"),("muscular","squat"),("boy","reach"))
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
        return out
    meshes={}
    for mesh in doc["meshes"]:
        primitive,=mesh["primitives"]
        meshes[mesh.get("name") or "body"]={
            **{k:table(i) for k,i in primitive["attributes"].items()},
            "faces":table(primitive["indices"]).reshape(-1,3).astype(np.int64),
            "targets":[table(t["POSITION"]) for t in primitive.get("targets",[])],
            "material":doc["materials"][primitive["material"]]["name"],
            "extras":primitive.get("extras",{}),
        }
    return doc["asset"]["extras"],meshes,hashlib.sha256(data).hexdigest()


def keys(points):
    """One hashable key per position. Shared points are written with the same bits."""
    return [p.tobytes() for p in np.ascontiguousarray(points)+0.]


def closed(meshes):
    """The parts share every edge, once in each direction."""
    edges=Counter()
    for name in SKIN:
        if name in meshes:
            key=keys(meshes[name]["POSITION"])
            for a,b,c in meshes[name]["faces"].tolist():
                a,b,c=key[a],key[b],key[c]
                edges.update(((a,b),(b,c),(c,a)))
    odd=sum(n!=1 or (b,a) not in edges for (a,b),n in edges.items())
    need(not odd,f"{odd} open or repeated edges")
    return len(edges)//2


def seams(meshes):
    """Where two parts meet, they agree on normal, rig and, between skin and skin, colour."""
    seen,shifted={},{}
    count=turn=tone=share=0
    for name in SKIN:
        if name not in meshes:
            continue
        m=meshes[name]
        moved=np.zeros(len(m["POSITION"]),bool)
        for delta in m["targets"]:
            moved|=np.abs(delta).max(1)>0
        own={}
        for i,key in enumerate(keys(m["POSITION"])):
            own[key]=i
            if key not in seen:
                continue
            other,k=seen[key]
            o=meshes[other]
            count+=1
            need(not moved[i] and not shifted[other][k],f"a pose correction parts {name} from {other}")
            turn=max(turn,float(np.abs(m["NORMAL"][i]-o["NORMAL"][k]).max()))
            rigs=[]
            for part,j in ((m,i),(o,k)):
                rig=np.zeros(256)
                np.add.at(rig,part["JOINTS_0"][j],part["WEIGHTS_0"][j])
                rigs.append(rig)
            share=max(share,float(np.abs(rigs[0]-rigs[1]).max()))
            if "nails" not in (name,other) and "COLOR_0" in m and "COLOR_0" in o:
                tone=max(tone,float(np.abs(m["COLOR_0"][i]-o["COLOR_0"][k]).max()))
        shifted[name]=moved
        for key,i in own.items():
            seen.setdefault(key,(name,i))
    need(count>200,f"only {count} shared points")
    need(turn<1e-6,f"normals differ by {turn}")
    need(share<1e-6,f"joint shares differ by {share}")
    need(tone<1/255,f"colour differs by {tone}")
    return {"shared_points":count,"normal":turn,"joint_share":share,"colour":tone}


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
        need(name in meshes and meshes[name]["material"]==material,f"{name} is not {material}")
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


def inspect(exe,folder,who,pose):
    """Export one person twice and check the pair. Returns the line to print."""
    paths=[folder/f"{who}-{detail}.glb" for detail in ("person","surface")]
    runs=[subprocess.Popen([exe,"pose","--example",who,"--preset",pose,"--detail",out.stem.split("-")[1],"-o",out],
                           stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True) for out in paths]
    for run in runs:
        _,problem=run.communicate()
        need(run.returncode==0,f"{who}: export failed: {problem.strip()}")
    (extras,meshes,digest),(other,plain,_)=map(read,paths)
    need(extras["id"]==other["id"],"appearance changed the person")
    plain,=plain.values()
    adult=who!="boy"
    result=check(meshes,plain,adult)
    refused=0
    for name,bad in faults(meshes,plain,adult):
        try:
            check(bad,plain,adult)
        except Fault:
            refused+=1
        else:
            raise Fault(f"{who}: accepted {name}")
    return {"person":who,"pose":pose,**result,"faults_refused":refused,"sha256":digest}


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("people",type=Path)
    parser.add_argument("folder",type=Path)
    args=parser.parse_args()
    exe=args.people.resolve()
    args.folder.mkdir(parents=True)
    with ProcessPoolExecutor(len(PEOPLE)) as pool:
        jobs=[pool.submit(inspect,exe,args.folder,who,pose) for who,pose in PEOPLE]
        for job in jobs:
            print(json.dumps(job.result()),flush=True)
    print(json.dumps({"ok":True,"people":len(PEOPLE),"tolerance_m":TOLERANCE_M}))


if __name__=="__main__":
    try:
        main()
    except Fault as fault:
        raise SystemExit(f"failed: {fault}")
