"""Pose the detailed head with every facial action and check the skin of the exported files.

python3 scripts/check_face.py target/release/people out/face-check [--example man | --person "26y woman 165cm 60kg face 256"]
Requires NumPy. The folder must be new. The clips hold each action and every pair of actions at
half and full strength, common groups of three, and whole expressions. One more file plays the
`face` motion, and every frame of it counts as a pose. The check applies the exported shapes,
strengths and joints itself, and measures what LIMITS names. It writes report.json
with the inputs, limits, all measured values and the verdict, and exits with 1 after a fault.
scripts/test_face.py plants faults that this check must find.

Lengths are in mm on a head with eyes 64.2 mm apart. The model has no skull. "sink" says how far
skin over bone goes in below its resting place, against published thicknesses. The numbers describe
a surface. They are no measure of tissue or force, and no substitute for looking at the pictures.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from functools import cached_property
from hashlib import sha256
from itertools import combinations
import json
import os
from pathlib import Path
import struct
import subprocess
import sys

import numpy as np

EYES=(0.,-67.5,1688.3)
HEAD,JAW=103,104
KIND={5121:"u1",5123:"<u2",5125:"<u4",5126:"<f4"}
WIDTH={"SCALAR":1,"VEC2":2,"VEC3":3,"VEC4":4,"MAT4":16}
TEETH=[f"{arch}_{n}_{side}" for arch in ("upper","lower") for n in (1,2,3,4) for side in "LR"]
# Whole expressions, with the jaw in degrees.
FACES={
    "smile":(0,dict(corner_pull=.8,cheek_raise=.5)),
    "laugh":(11,dict(corner_pull=.9,cheek_raise=.8,lips_part=.6,upper_lip_raise=.4)),
    "frown":(0,dict(brow_lower=.8,corner_depress=.8,chin_raise=.4)),
    "sad":(0,dict(brow_raise_inner=.9,brow_lower=.3,corner_depress=.7,chin_raise=.5)),
    "surprise":(14,dict(brow_raise_inner=1,brow_raise_outer=1,lid_raise=.8)),
    "disgust":(0,dict(nose_wrinkle=1,upper_lip_raise=.7,brow_lower=.4,cheek_raise=.4)),
    "fear":(5,dict(brow_raise_inner=1,brow_raise_outer=.6,brow_lower=.5,lid_raise=1,lip_stretch=.8)),
    "half blink":(0,dict(lid_close=.5)),
    "wink":(0,{"left.lid_close":1,"left.cheek_raise":.7,"left.corner_pull":.4}),
    "smirk":(0,{"right.corner_pull":.8,"right.dimple":.6}),
    "ah":(20,dict(lips_part=.3)),
    "ee":(4,dict(lip_stretch=.7,corner_pull=.3,lips_part=.6)),
    "oo":(5,dict(pucker=.7,funnel=.5)),
    "mm":(6,dict(lip_seal=1)),
    "mm, jaw at half":(3,dict(lip_seal=1)),
    "jaw at half":(3,{}),
    "jaw":(6,{}),
}
# Actions that people often use together, all at full strength.
GROUPS=[
    ("corner_pull","cheek_raise","lips_part"),("corner_pull","cheek_raise","lid_close"),
    ("corner_pull","cheek_raise","upper_lip_raise"),("corner_pull","cheek_raise","dimple"),
    ("corner_pull","dimple","lip_press"),("corner_pull","brow_raise_inner","brow_raise_outer"),
    ("corner_depress","chin_raise","lip_press"),("corner_depress","chin_raise","brow_lower"),
    ("corner_depress","brow_raise_inner","brow_lower"),("brow_lower","lid_tighten","lip_press"),
    ("brow_lower","nose_wrinkle","upper_lip_raise"),("brow_lower","lid_raise","lip_stretch"),
    ("brow_raise_inner","brow_raise_outer","lid_raise"),
    ("brow_raise_inner","brow_raise_outer","lid_close"),
    ("brow_raise_inner","brow_lower","lip_stretch"),("pucker","funnel","lips_part"),
    ("pucker","cheek_raise","lid_close"),("pucker","brow_lower","lid_tighten"),
    ("funnel","lips_part","lower_lip_depress"),("lip_stretch","lips_part","lower_lip_depress"),
    ("upper_lip_raise","lower_lip_depress","lips_part"),("nose_wrinkle","cheek_raise","lid_close"),
]
LIMITS={
    "torn":.001,     # gap between points that are one at rest
    "folds":0,       # triangles turned against the skin around them
    "overlap":.05,   # one lip inside the other, or one lid
    "bitten":.1,     # a tooth inside a lip
    "volume":.05,    # change in the volume of a lip, as a share
    "poke":0,        # columns in which the eye shows through a lid
    "shut":.1,       # free height of the eye when its lids are told to close
    "astray":.1,     # movement outside the region of a single action
    "step":2.,       # change of slope of the skin between the lower lip and the chin
    "brow":1.3,      # height of the brow against its height at rest
    # Speed of any point of the skin in the motion, in mm/s. The lids of 25 adults reached this much
    # on average when they shut (Kwon and others, 2013, doi 10.1098/rsif.2013.0227).
    "speed":243.,
}
# How far skin may sink where bone lies under it: the published mean thickness less one standard
# deviation. Over the upper rim of the orbit 7.0-2.0, at the end of the nasal bone 3.0-1.0, on the
# cheekbone 7.5-3.0 and below the orbit 6.5-3.0 (Hona and Stephan 2023, table 3). On the forehead
# 4.0-1.5 (Sultanova et al. 2026, table 3, the thinner of men and women). The rim lies about 15 mm
# above the middle of the eye.
BONE={
    "rim":(5.,lambda x,z:(z>=1704)&(z<1712)&(x>10)&(x<45)),
    "forehead":(2.5,lambda x,z:z>=1712),
    "nose":(2.,lambda x,z:(x<8)&(z>1672)&(z<1700)),
    "cheekbone":(4.5,lambda x,z:(x>34)&(z>1652)&(z<1674)),
    "cheek below the eye":(3.5,lambda x,z:(x>20)&(x<=34)&(z>1652)&(z<1666)),
}
# Region of each action on its own side: nearest and farthest from the middle, lowest and highest.
# Then the least that its strongest point must move. Lips are one piece, so an action on one side
# carries a little skin across the middle. Nothing behind the cheeks moves.
BROW,LID,LIPS=(-8,75,1680,1765),(12,52,1674,1702),(-26,70,1555,1690)
ACTS={
    "brow_raise_inner":(BROW,4.),"brow_raise_outer":(BROW,4.),"brow_lower":(BROW,3.),
    "lid_raise":(LID,1.5),"lid_follow":(LID,5.),"lid_close":(LID,5.),"lid_tighten":(LID,1.5),
    "cheek_raise":((0,75,1605,1725),4.),"nose_wrinkle":((-8,40,1605,1728),3.),
    "upper_lip_raise":(LIPS,3.),"corner_pull":(LIPS,6.),"corner_depress":(LIPS,4.),
    "dimple":(LIPS,3.),"lip_stretch":(LIPS,4.),"lower_lip_depress":(LIPS,3.),
    "lips_part":(LIPS,3.),"lip_press":(LIPS,2.),"pucker":(LIPS,6.),"funnel":(LIPS,5.),
    "chin_raise":(LIPS,3.),
    # This one only acts on an open jaw. The pose "mm" shows whether it works.
    "lip_seal":(LIPS,0.),
}
OTHERS=["brows","globe_L","globe_R"]


class Fault(Exception):
    pass


def need(condition,message):
    if not condition:
        raise Fault(message)


class File:
    """Accessors of a packed glTF 2 file."""
    def __init__(self,path):
        self.data=path.read_bytes()
        magic,version,total,length,kind=struct.unpack_from("<4s4I",self.data)
        need((magic,version,total,kind)==(b"glTF",2,len(self.data),0x4e4f534a),"not a packed glTF 2 file")
        self.doc,self.start=json.loads(self.data[20:20+length]),28+length

    def cells(self,part,kind,count,width):
        view=self.doc["bufferViews"][part["bufferView"]]
        need("byteStride" not in view,"unexpected accessor layout")
        at=self.start+view.get("byteOffset",0)+part.get("byteOffset",0)
        return np.frombuffer(self.data,KIND[kind],count*width,at).reshape(count,width)

    def table(self,index):
        a=self.doc["accessors"][index]
        count,width=a["count"],WIDTH[a["type"]]
        out=np.zeros((count,width),KIND[a["componentType"]])
        if "bufferView" in a:
            out=self.cells(a,a["componentType"],count,width)
        if "sparse" in a:
            few=a["sparse"]
            where=self.cells(few["indices"],few["indices"]["componentType"],few["count"],1)[:,0]
            out=out.copy()
            out[where]=self.cells(few["values"],a["componentType"],few["count"],width)
        if a.get("normalized"):
            out=out/np.iinfo(out.dtype).max
        return out


def matrix(turn,move):
    x,y,z,w=turn
    out=np.eye(4)
    out[:3,:3]=[[1-2*(y*y+z*z),2*(x*y-z*w),2*(x*z+y*w)],
                [2*(x*y+z*w),1-2*(x*x+z*z),2*(y*z-x*w)],
                [2*(x*z-y*w),2*(y*z+x*w),1-2*(x*x+y*y)]]
    out[:3,3]=move
    return out


class Mesh:
    def __init__(self,file,index):
        mesh=file.doc["meshes"][index]
        only,=mesh["primitives"]
        get=lambda k:file.table(only["attributes"][k])
        self.name=mesh.get("name")
        self.corners=only.get("extras",{}).get("mouthCorners",{})
        self.points=get("POSITION").astype(float)
        self.faces=file.table(only["indices"]).reshape(-1,3).astype(int)
        self.joints=get("JOINTS_0").astype(int)
        self.weights=get("WEIGHTS_0").astype(float)
        self.shapes=[file.table(t["POSITION"]).astype(float) for t in only.get("targets",[])]
        self.actions=(mesh.get("extras") or {}).get("targetNames",[])
        need(len(self.actions)==len(self.shapes),f"{self.name}: unnamed shapes")
        self.strengths=np.array(mesh.get("weights",[]),float)

    def at(self,strengths,joints):
        points=self.points.copy()
        for s,shape in zip(strengths,self.shapes):
            if s:
                points+=s*shape
        out=np.zeros_like(points)
        for k in range(self.joints.shape[1]):
            m=joints[self.joints[:,k]]
            out+=self.weights[:,k:k+1]*(np.einsum("nij,nj->ni",m[:,:3,:3],points)+m[:,:3,3])
        return out


def crowns(names):
    """Read either historical anterior arches or complete extended arches."""
    found=sorted(n for n in names if n and n.startswith(("lower_", "upper_")))
    if len(found)==12:
        expected=[n for n in TEETH if "_4_" not in n]
    else:
        expected=TEETH
    need(found==sorted(expected),"incomplete or duplicate crowns")
    return expected


# End of the mouth-width measurement on each native head, before fitting.
# A vertex number alone is not stable between versions of the sculpture.
MOUTH_CORNER_MM={
    "frankenpeople.body/17.2":(23.4,-89.7,1619.),
    "frankenpeople.body/18":(25.8,-91.1,1619.),
}


class Head:
    """The exported head at every key, in the frame of the resting authored head."""
    def __init__(self,path):
        file=File(path)
        doc=file.doc
        self.extras=doc["asset"].get("extras",{})
        self.size=len(doc["skins"][0]["joints"])
        self.bind=file.table(doc["skins"][0]["inverseBindMatrices"]).astype(float).reshape(-1,4,4).transpose(0,2,1)
        self.nodes=doc["nodes"][:self.size]
        self.parent={c:i for i,n in enumerate(self.nodes) for c in n.get("children",[])}
        self.meshes,where={},{}
        for i,node in enumerate(doc["nodes"]):
            if "mesh" in node:
                where[i]=doc["meshes"][node["mesh"]].get("name")
                if where[i]!="hair":
                    self.meshes[where[i]]=Mesh(file,node["mesh"])
        self.tracks,self.strengths={},{}
        clip,=doc["animations"]
        self.times=None
        for c in clip["channels"]:
            s=clip["samplers"][c["sampler"]]
            times,values=file.table(s["input"])[:,0],file.table(s["output"]).astype(float)
            need(s.get("interpolation","LINEAR")=="LINEAR","unsupported interpolation")
            if self.times is None:
                need(len(times)>0 and np.isfinite(times).all() and (np.diff(times)>0).all(),
                     "invalid frame times")
                self.times=times
            need(np.array_equal(times,self.times),"animation channels use different frame times")
            node,kind=c["target"]["node"],c["target"]["path"]
            if kind=="weights":
                name=where[node]
                need(name not in self.strengths,f"duplicate shape channel for {name}")
                self.strengths[name]=values.reshape(len(times),-1)
            else:
                need(kind in ("rotation","translation") and len(values)==len(times)
                     and (node,kind) not in self.tracks,f"invalid {kind} channel for node {node}")
                self.tracks[node,kind]=values
        need(self.times is not None,"missing animation channels")
        # Skin that moves is drawn apart from the skin that stays.
        self.skin=[n for n in self.meshes if n=="face" or n.startswith("face_moving")]
        self.teeth=crowns(where.values())
        self.names=[*self.skin,*OTHERS,*self.teeth]

    @cached_property
    def mouth(self):
        """Joined input indices and stable identities of the two authored corners.

        A different set of actions can split the skin differently. Accept
        copies of the same bind vertex, never two competing material sites.
        """
        model=self.extras.get("model")
        need(isinstance(model,str) and model in MOUTH_CORNER_MM,
             f"unknown mouth landmark chart {model!r}")
        left,y,z=MOUTH_CORNER_MM[model]
        indices,sites={},{}
        offset=0
        for name in self.skin:
            mesh=self.meshes[name]
            need(isinstance(mesh.corners,dict),f"{name}: malformed mouth corners")
            for side,mark in mesh.corners.items():
                need(side in ("left","right") and isinstance(mark,dict),f"{name}: invalid corner {side}")
                i,source,p=(mark.get(k) for k in ("vertex","source","restMm"))
                need(type(i) is int and 0<=i<len(mesh.points) and (mesh.faces==i).any(),
                     f"{name}: missing {side} corner vertex")
                need(type(source) is int and source>=0 and isinstance(p,list) and len(p)==3
                     and all(type(x) in (int,float) for x in p),f"{name}: invalid {side} corner source")
                # The mouth-width landmark in the native Sculta chart, before fitting.
                x=left if side=="left" else -left
                need(np.linalg.norm(np.subtract(p,[x,y,z]))<1.5,
                     f"{name}: wrong {side} mouth landmark")
                site=dict(model=model,source=source,rest_mm=p,bind_m=mesh.points[i].tolist())
                need(sites.setdefault(side,site)==site,f"{name}: conflicting {side} mouth corners")
                indices[side]=offset+i
            offset+=len(mesh.points)
        need(len(sites)==2,"missing authored mouth corners")
        need(sites["left"]["source"]!=sites["right"]["source"]
             and sites["left"]["bind_m"]!=sites["right"]["bind_m"],"coincident mouth corners")
        return [indices["left"],indices["right"]],sites

    def jaw(self,key):
        """Opening of the jaw in degrees."""
        turn=self.tracks[JAW,"rotation"][key] if (JAW,"rotation") in self.tracks else self.nodes[JAW].get("rotation",[0,0,0,1])
        return float(np.degrees(2*np.arctan2(np.linalg.norm(turn[:3]),abs(turn[3]))))

    def rest(self):
        """Recover the fitted bind pose, even if the first key is already moving."""
        world=np.linalg.inv(self.bind)
        eyes=world[105:107,:3,3]
        unit=np.linalg.norm(eyes[0]-eyes[1])/64.2
        need(np.isfinite(unit) and unit>0,"missing fitted eye spacing")
        out={}
        for name in self.names:
            p=(self.meshes[name].points-eyes.mean(0))@world[HEAD,:3,:3]/unit
            out[name]=np.column_stack([p[:,0],-p[:,2],p[:,1]])+EYES
        return out

    def skeleton(self,key):
        """Joint transforms in glTF coordinates at a delivered key."""
        world=np.empty((self.size,4,4))
        for i,node in enumerate(self.nodes):
            get=lambda k,none:self.tracks[i,k][key] if (i,k) in self.tracks else node.get(k,none)
            local=matrix(get("rotation",[0,0,0,1]),get("translation",[0,0,0]))
            world[i]=world[self.parent[i]]@local if i in self.parent else local
        return world

    def pose(self,key):
        """Points of the meshes that are measured, at one key."""
        world=self.skeleton(key)
        joints=world@self.bind
        eyes=world[105:107,:3,3]
        unit=np.linalg.norm(eyes[0]-eyes[1])/64.2
        out={}
        for name in self.names:
            mesh=self.meshes[name]
            strengths=self.strengths[name][key] if name in self.strengths else mesh.strengths
            p=(mesh.at(strengths,joints)-eyes.mean(0))@world[HEAD,:3,:3]/unit
            out[name]=np.column_stack([p[:,0],-p[:,2],p[:,1]])+EYES
        return out


def rectangles(wide,tall):
    """Rectangle index and zero-based grid offsets, in input order."""
    count=wide*tall
    t=np.repeat(np.arange(len(count)),count)
    k=np.arange(len(t))-(np.cumsum(count)-count)[t]
    i,j=np.divmod(k,tall[t])
    return t,i,j


def ray_blocks(i0,j0,wide,tall,weights):
    """Cover each triangle's window, in triangle order, omitting only proven misses.

    In an eye study a few long triangles on the underside of the head
    can receive more candidate rays than the entire face. Each weight
    is monotone along either grid axis. Its extrema in a rectangle are
    at the corners, even with the same rounding as the final test.
    """
    size=8
    split=wide*tall>256
    if not split.any():
        return np.arange(len(wide)),i0,j0,wide,tall
    ni=np.where(split,(wide+size-1)//size,1)
    nj=np.where(split,(tall+size-1)//size,1)
    t,i,j=rectangles(ni,nj)
    i*=size
    j*=size
    w=np.where(split[t],np.minimum(wide[t]-i,size),wide[t])
    h=np.where(split[t],np.minimum(tall[t]-j,size),tall[t])
    i+=i0[t]
    j+=j0[t]
    check=np.flatnonzero(split[t])
    corners=[weights(t[check],x,y) for x in (i[check],i[check]+w[check]-1)
                                  for y in (j[check],j[check]+h[check]-1)]
    u,v=np.asarray(corners).transpose(1,0,2)
    keep=np.ones(len(t),bool)
    keep[check]=~((u.max(0)<0)|(v.max(0)<0)|(u.min(0)+v.min(0)>1))
    return t[keep],i[keep],j[keep],w[keep],h[keep]


def crossings(points,faces,axis,lo,hi,step):
    """Where lines along one axis cross the triangles: line, depth and side of each crossing, the
    number of lines each way, and the triangle with the place in it."""
    u,v=[i for i in range(3) if i!=axis]
    # A triangle misses the window if all its points lie beyond the same side.
    a,b=points[:,u],points[:,v]
    beyond=(a<lo[0])*np.uint8(1)|(a>hi[0])*np.uint8(2)|(b<lo[1])*np.uint8(4)|(b>hi[1])*np.uint8(8)
    near=np.flatnonzero((beyond[faces[:,0]]&beyond[faces[:,1]]&beyond[faces[:,2]])==0)
    q=points[faces[near]]
    a,b=q[:,:,u],q[:,:,v]
    n=[int(round((hi[k]-lo[k])/step[k]))+1 for k in range(2)]
    first=lambda low,k:np.clip(np.ceil((low-lo[k])/step[k]),0,n[k]).astype(int)
    last=lambda high,k:np.clip(np.floor((high-lo[k])/step[k]),-1,n[k]-1).astype(int)
    least=lambda a:np.minimum(np.minimum(a[:,0],a[:,1]),a[:,2])
    most=lambda a:np.maximum(np.maximum(a[:,0],a[:,1]),a[:,2])
    i0,j0=first(least(a)-1e-4,0),first(least(b)-1e-4,1)
    wide,tall=np.maximum(last(most(a),0)-i0+1,0),np.maximum(last(most(b),1)-j0+1,0)
    x0,y0=a[:,0],b[:,0]
    dx1,dy1=a[:,1]-x0,b[:,1]-y0
    dx2,dy2=a[:,2]-x0,b[:,2]-y0
    area=dx1*dy2-dy1*dx2
    good=np.abs(area)>1e-12
    safe=np.where(good,area,1.)
    def weights(t,i,j):
        # Shift the lines slightly so they don't run along edges.
        x=lo[0]+i*step[0]+1.3e-5-x0[t]
        y=lo[1]+j*step[1]+.7e-5-y0[t]
        return (x*dy2[t]-y*dx2[t])/safe[t],(dx1[t]*y-dy1[t]*x)/safe[t]

    tiles,i0,j0,wide,tall=ray_blocks(i0,j0,wide,tall,weights)
    tile,i,j=rectangles(wide,tall)
    i+=i0[tile]
    j+=j0[tile]
    t=tiles[tile]
    w1,w2=weights(t,i,j)
    ok=good[t]&(w1>=0)&(w2>=0)&(w1+w2<=1)
    t,w1,w2=t[ok],w1[ok],w2[ok]
    d=q[t,:,axis]
    depth=d[:,0]+w1*(d[:,1]-d[:,0])+w2*(d[:,2]-d[:,0])
    # The axes left when casting along y form a left-handed pair.
    side=np.sign(area[t])*(-1 if axis==1 else 1)
    line=i[ok]*n[1]+j[ok]
    order=np.lexsort((depth,line))
    place=near[t[order]],np.column_stack([1-w1-w2,w1,w2])[order]
    return line[order],depth[order],side[order],n,place


def spans(line,depth,side):
    """Stretches between two crossings: line, start, end, and in how many layers of flesh."""
    inside=np.cumsum(-side)
    first=np.r_[True,line[1:]!=line[:-1]]
    start=np.maximum.accumulate(np.where(first,np.arange(len(line)),0))
    inside=inside-inside[start]-side[start]
    same=line[1:]==line[:-1]
    return line[:-1][same],depth[:-1][same],depth[1:][same],inside[:-1][same]


def foremost(points,faces,lo,hi,step):
    """Smallest y on every line from the front. Infinite where the line meets nothing."""
    line,depth,_,n,_=crossings(points,faces,1,lo,hi,step)
    out=np.full(n[0]*n[1],np.inf)
    np.minimum.at(out,line,depth)
    return out.reshape(n)


def normals(points,faces):
    a,b,c=(points[faces[:,i]] for i in range(3))
    return np.cross(b-a,c-a)


class Lip:
    """A slab of one lip between its front and its inner wall, followed as the lip moves.

    A grid of lines from the front marks pairs of points on the two walls at rest. The slab is
    closed by straight cuts between the pairs along its border."""
    ACROSS,HIGH,THICK=(-19.,19.,1.),(1.5,8.5,1.),15.

    def __init__(self,rest,faces,seam,sign):
        x=np.arange(self.ACROSS[0],self.ACROSS[1]+.1,self.ACROSS[2])
        d=np.arange(self.HIGH[0],self.HIGH[1]+.1,self.HIGH[2])
        self.shape=len(x),len(d)
        self.walls=[]
        # The vertical offset of the mouth from the eyes varies by fit.
        # Keep every row of the same slab and the quarter-mm lattice.
        base=np.array([seam(xi) for xi in x])
        lo=(x[0],np.floor(base.min()-d[-1]))
        hi=(x[-1],np.ceil(base.max()+d[-1]))
        line,depth,side,n,(which,where)=crossings(rest,faces,1,lo,hi,(1.,.25))
        need(len(line)>0,"no lip at rest")
        first=np.flatnonzero(np.r_[True,line[1:]!=line[:-1]])
        start=np.full(n[0]*n[1],-1)
        start[line[first]]=first
        for wall in (0,1):
            grid=np.empty(self.shape,int)
            for i in range(len(x)):
                for j,e in enumerate(d):
                    row=int(round((base[i]+sign*e-lo[1])/.25))
                    need(0<=row<n[1],"lip outside measuring window")
                    k=start[i*n[1]+row]
                    need(0<=k<len(side)-1 and side[k]<0 and side[k+1]>0 and line[k]==line[k+1],"no lip at rest")
                    grid[i,j]=k+wall
            self.walls.append((faces[which[grid]],where[grid]))
        # A line that misses the wall of the mouth runs on to the back of the neck.
        front,back=(np.einsum("ijkl,ijk->ijl",rest[f],w) for f,w in self.walls)
        need((back-front)[...,1].max()<self.THICK,"a line passes behind the lip at rest")

    def volume(self,p):
        return self.between(*(np.einsum("ijkl,ijk->ijl",p[f],w) for f,w in self.walls))

    @staticmethod
    def between(front,back):
        """Volume between two walls of points that belong together."""
        middle=front.mean((0,1))
        front,back=front-middle,back-middle
        def sheet(q):
            a,b,c,d=q[:-1,:-1],q[1:,:-1],q[1:,1:],q[:-1,1:]
            return sum(np.einsum("...i,...i->...",u,np.cross(v,w)).sum() for u,v,w in ((a,b,c),(a,c,d)))
        strip=lambda q,r:sheet(np.stack([q,r]))
        total=sheet(front)-sheet(back)
        total+=strip(front[:,0],back[:,0])-strip(front[:,-1],back[:,-1])
        total-=strip(front[0],back[0])-strip(front[-1],back[-1])
        return abs(total)/6


class Skin:
    """Joined skin of the head, with its places at rest."""
    # Where the skin can meet itself: lines along z over x and y, and the heights that count.
    MEETS={"lip":((-32.,-114.),(32.,-80.),(.4,.4),(1590.,1650.)),
           "left lid":((12.,-88.),(52.,-50.),(.2,.2),(1674.,1702.)),
           "right lid":((-52.,-88.),(-12.,-50.),(.2,.2),(1674.,1702.))}
    TEETH=((-20.,1600.),(20.,1640.),(.5,.5))
    EYE=((-17.,-9.),(17.,11.),(.25,.1))
    OVER_BONE=((-60.,1650.),(60.,1760.),(1.,1.))

    def __init__(self,head,rest):
        self.head=head
        self.parts=head.skin
        joined=np.vstack([head.meshes[n].points for n in self.parts])
        _,self.one,self.back=np.unique(joined.view("V24") if joined.dtype==float else joined,
                                       return_index=True,return_inverse=True)
        self.back=self.back.ravel()
        offsets=np.cumsum([0]+[len(head.meshes[n].points) for n in self.parts])
        self.faces=self.back[np.vstack([head.meshes[n].faces+o for n,o in zip(self.parts,offsets)])]
        good=(self.faces[:,0]!=self.faces[:,1])&(self.faces[:,1]!=self.faces[:,2])&(self.faces[:,2]!=self.faces[:,0])
        self.faces=self.faces[good]
        jaw=np.concatenate([(m.weights*(m.joints==JAW)).sum(1) for m in (head.meshes[n] for n in self.parts)])
        self.jaw=jaw[self.one]
        self.rest,self.torn=self.join(rest)
        self.brows=rest["brows"]
        # Triangles thinner than this have no side worth naming.
        self.sound=facing(self.rest,self.faces)>.5
        self.flat=self.sound&(height(self.rest,self.faces)>.03)
        self.seam=self.find_seam(np.vstack([rest["upper_1_"+side] for side in "LR"]))
        self.lips={k:Lip(self.rest,self.faces,self.seam,s) for k,s in (("upper",1),("lower",-1))}
        self.volume={k:lip.volume(self.rest) for k,lip in self.lips.items()}
        self.globe={}
        for side,sign in (("left",1),("right",-1)):
            m=head.meshes["globe_"+side[0].upper()]
            middle=np.array([sign*32.1,0.,1688.3])
            lo,hi,step=self.EYE
            lo,hi=((middle[0]+e[0],middle[2]+e[1]) for e in (lo,hi))
            self.globe[side]=(m,lo,hi,step)
        self.lid={}
        self.open={}
        self.rims={}
        for side in self.globe:
            self.open[side]=lids(self,rest,self.rest,side,self.rims)[0]
            need(self.rims[side] is not None,f"missing centre of resting {side} eye")
        self.front=foremost(self.rest,self.faces,*self.OVER_BONE)
        # Rays outside the silhouette miss, so adjacent infinities
        # have no slope. sink() ignores those non-finite estimates.
        with np.errstate(invalid="ignore"):
            a,b=np.gradient(self.front)
        self.lean=1/np.sqrt(1+a*a+b*b)
        self.brow=strands(head.meshes["brows"],rest["brows"])
        self.brow_edges,self.brow_lengths=brow_edges(head.meshes["brows"],self.brow,self.brows)

    @cached_property
    def corners(self):
        return self.back[self.head.mouth[0]]

    def join(self,posed):
        """Points of the joined skin, and the widest gap between points that were one at rest."""
        p=np.vstack([posed[n] for n in self.parts])
        out=p[self.one]
        return out,float(np.abs(out[self.back]-p).max())

    def find_seam(self,incisors):
        """Height at which the lips meet, from the slit seen between them at rest."""
        x=np.arange(-19.,19.5,1.)
        z=np.full(len(x),np.nan)
        # Trace the two margins outward from the centre. A vertical
        # ray can also see a disconnected pocket above the lip. Follow
        # the same slit across neighbouring columns, including when its
        # depth turns away from the camera near a corner.
        front=incisors[:,1].min()
        edge=incisors[:,2].min()
        centre=len(x)//2
        minimum=35
        candidates=[[] for _ in x]

        def trace(y,missing_only):
            ray,height,side,_,(which,w)=crossings(self.rest,self.faces,2,(-19.,y),(19.,y),(1.,1.))
            if len(ray)<2:
                return
            line,lo,hi,inside=spans(ray,height,side)
            # A groove on one lip has the same lip on both banks. The
            # actual slit separates the lip carried by the jaw from the
            # upper one. Use the midpoint of the lip blend in mouth.rs.
            jaw=np.einsum("ij,ij->i",self.jaw[self.faces[which]],w)
            lower=np.flatnonzero(ray[1:]==ray[:-1])
            separate=(jaw[lower]>.29)&(jaw[lower+1]<.29)
            slit=(inside==0)&separate&(lo>edge-5)&(hi<edge+13)
            for k in np.flatnonzero(slit):
                if not missing_only or not candidates[line[k]]:
                    candidates[line[k]].append(((lo[k]+hi[k])*.5,hi[k]-lo[k]))

        for offset in range(-9,-4):
            trace(front+offset,False)
        # A corner can turn around the teeth behind the sampled planes.
        # If the visible slit is too short, look for the missing columns
        # nearer the incisors. Preserve the original points elsewhere.
        if not candidates[centre] or sum(map(bool,candidates))<minimum:
            for offset in range(-4,-1):
                trace(front+offset,True)
        need(bool(candidates[centre]),"no central slit between the lips")
        z[centre]=min(candidates[centre],key=lambda item:item[1])[0]
        for side in (-1,1):
            last=centre
            for i in range(centre+side,centre+side*(centre+1),side):
                if candidates[i]:
                    z[i]=min(candidates[i],key=lambda item:abs(item[0]-z[last]))[0]
                    last=i
        need(np.isfinite(z).sum()>=minimum,"no slit between the lips")
        ok=np.isfinite(z)
        return lambda at:float(np.interp(at,x[ok],z[ok]))


def overlap(skin,p):
    """Deepest place where one lip or one lid is inside the other, and where."""
    out={}
    for name,(low,high,step,(bottom,top)) in Skin.MEETS.items():
        line,lo,hi,n,_=crossings(p,skin.faces,2,low,high,step)
        line,lo,hi,inside=spans(line,lo,hi)
        near=(hi>bottom)&(lo<top)&(inside>=2)
        k=np.argmax(np.where(near,hi-lo,0)) if near.any() else None
        out[name]=(0.,None) if k is None else (float(hi[k]-lo[k]),[
            round(low[0]+step[0]*int(line[k]//n[1]),1),round(low[1]+step[1]*int(line[k]%n[1]),1),round(float(lo[k]),1)])
    return out


def opening(skin,p):
    """Most height seen between the lips from the front, where the sight goes past both of them."""
    lo,hi,step=(-26.,1590.),(26.,1640.),(1.,.1)
    now=foremost(p,skin.faces,lo,hi,step)
    above=np.minimum.accumulate(now[:,::-1],1)[:,::-1]
    below=np.minimum.accumulate(now,1)
    # A place between the lips is deep behind the skin above it and below it.
    deep=now-np.maximum(above,below)>6
    return float(deep.sum(1).max()*step[1])


def bitten(skin,posed,p):
    """Deepest place where a tooth is inside a lip, on lines from the front."""
    teeth=skin.head.teeth
    points=np.vstack([posed[n] for n in teeth])
    offsets=np.cumsum([0]+[len(posed[n]) for n in teeth])
    faces=np.vstack([skin.head.meshes[n].faces+o for n,o in zip(teeth,offsets)])
    tooth=foremost(points,faces,*Skin.TEETH).ravel()
    line,lo,hi,inside=spans(*crossings(p,skin.faces,1,*Skin.TEETH)[:3])
    at=tooth[line]
    hit=np.isfinite(at)&(inside>=1)&(lo<at)&(hi>at)&(lo<-86)
    return float(np.where(hit,hi-at,0).max(initial=0))


def facing(points,faces):
    """Cosine between each triangle and the skin around it."""
    n=normals(points,faces)
    around=np.zeros_like(points)
    for k in range(3):
        for i in range(3):
            around[:,i]+=np.bincount(faces[:,k],n[:,i],len(points))
    around/=np.maximum(np.linalg.norm(around,axis=1),1e-30)[:,None]
    near=around[faces].sum(1)
    size=np.linalg.norm(n,axis=1)*np.linalg.norm(near,axis=1)
    return np.einsum("ij,ij->i",n,near)/np.maximum(size,1e-30)


def height(points,faces):
    """Shortest height of each triangle."""
    longest=np.max([np.linalg.norm(points[faces[:,i]]-points[faces[:,i-1]],axis=1) for i in range(3)],0)
    return np.linalg.norm(normals(points,faces),axis=1)/np.maximum(longest,1e-30)


def folds(skin,p,against):
    """Triangles that lay in the skin at rest and now face against the skin around them."""
    turned=skin.flat&against
    where=p[skin.faces[turned]].mean((0,1)).round(1).tolist() if turned.any() else None
    return int(turned.sum()),where,turned


def fold_patches(skin,p,turned):
    """Locate each reversal on the joined skin, before and after motion.

    A folded strip often alternates with triangles that still face out.
    Connect triangles through a shared vertex, even across a material seam.
    """
    ids=np.flatnonzero(turned).tolist()
    incident={}
    for i in ids:
        for v in skin.faces[i]:
            incident.setdefault(v,[]).append(i)
    patches=[]
    seen=set()
    for start in ids:
        if start in seen:
            continue
        group=[]
        pending=[start]
        seen.add(start)
        while pending:
            i=pending.pop()
            group.append(i)
            for v in skin.faces[i]:
                for j in incident.pop(v,()):
                    if j not in seen:
                        seen.add(j)
                        pending.append(j)
        group.sort()
        faces=skin.faces[group]
        patches.append(dict(triangles=group,
                            rest_mm=skin.rest[faces].mean((0,1)).tolist(),
                            posed_mm=p[faces].mean((0,1)).tolist()))
    return patches


def lids(skin,posed,p,side,rims=None):
    """Free height of the eye, and the columns in which it shows in two places."""
    mesh,lo,hi,step=skin.globe[side]
    # Reuse the ray grid only while the globe really holds that pose.
    points=posed[mesh.name]
    if side not in skin.lid or not np.array_equal(skin.lid[side][0],points):
        skin.lid[side]=(points.copy(),foremost(points,mesh.faces,lo,hi,step))
    globe=skin.lid[side][1]
    cover=foremost(p,skin.faces,lo,hi,step)
    seen=np.isfinite(globe)&(globe<cover)
    if rims is not None:
        # Track the two margins separately at the eye axis. Free height
        # alone cannot tell a downward glance from a partial blink.
        centre=np.flatnonzero(seen[len(seen)//2])
        rims[side]=[float(lo[1]+j*step[1]) for j in centre[[0,-1]]] if len(centre) else None
    # Every column shows one stretch of the eye. A second one is an eye that pokes through a lid.
    starts=(np.diff(np.pad(seen,((0,0),(1,0))).astype(int),axis=1)>0).sum(1)
    return float(seen.sum(1).max()*step[1]),int((starts>1).sum())


def strands(mesh,points):
    """Points of the hairs of the brows, without the lashes, which stand on the edges of the lids."""
    _,one=np.unique(points.round(4),axis=0,return_inverse=True)
    one=one.ravel()
    name=np.arange(one.max()+1)
    ends=one[np.vstack([mesh.faces[:,[0,1]],mesh.faces[:,[1,2]]])]
    while True:
        least=np.minimum(name[ends[:,0]],name[ends[:,1]])
        before=name.copy()
        np.minimum.at(name,ends[:,0],least)
        np.minimum.at(name,ends[:,1],least)
        name=name[name]
        if (name==before).all():
            break
    hair=name[one]
    low,high=np.full(len(name),np.inf),np.full(len(name),-np.inf)
    np.minimum.at(low,hair,points[:,2])
    np.maximum.at(high,hair,points[:,2])
    return (low[hair]>1693.8)&(high[hair]>1695.5)


def brow_edges(mesh,mask,points):
    """Keep the longest rest edge of each brow triangle, along the ribbon.

    The short edges measure hair diameter. Always remeasure the very same
    two vertices, even when their edge ceases to be the longest.
    """
    faces=mesh.faces[mask[mesh.faces].all(axis=1)]
    need(len(faces)>0,"no brow hair triangles")
    pairs=np.stack((faces,np.roll(faces,-1,axis=1)),axis=2)
    lengths=np.linalg.norm(points[pairs[:,:,0]]-points[pairs[:,:,1]],axis=2)
    take=np.arange(len(faces)),lengths.argmax(axis=1)
    need((lengths[take]>0.).all(),"collapsed brow hair at rest")
    return pairs[take].T,lengths[take]


def brow_stretch(skin,posed):
    a,b=skin.brow_edges
    points=posed["brows"]
    now=np.linalg.norm(points[a]-points[b],axis=1)
    return float(np.max(now/skin.brow_lengths))


def brow_height(skin,posed):
    """Most growth of the band of brow hair, over columns at rest. Height counts square to the
    brow, because a brow that only slants is no taller."""
    rest,now=skin.brows,posed["brows"]
    def tall(p,m):
        x,z=p[m,0],p[m,2]
        slope=np.polyfit(x,z,1)[0]
        return np.ptp(np.percentile(z-slope*x,[3,97]))/np.hypot(1,slope)
    columns=[skin.brow&(np.abs(rest[:,0]-x)<1) for x in (-42,-30,-18,18,30,42)]
    return float(max(tall(now,m)/tall(rest,m) for m in columns))


def sink(skin,p):
    """How far the skin over each stretch of bone goes in, square to its resting surface."""
    lo,hi,_=skin.OVER_BONE
    x,z=np.meshgrid(np.abs(np.arange(lo[0],hi[0]+.5)),np.arange(lo[1],hi[1]+.5),indexing="ij")
    now=foremost(p,skin.faces,*skin.OVER_BONE)
    seen=np.isfinite(skin.front)&np.isfinite(skin.lean)&np.isfinite(now)&(skin.front<-40)
    with np.errstate(invalid="ignore"):
        deep=np.where(seen,(now-skin.front)*skin.lean,0)
    return {name:float(np.where(where(x,z),deep,0).max()) for name,(_,where) in BONE.items()}


def step(skin,p):
    """Sharpest bend of the front between the lower lip and the chin, over 1.5 mm."""
    # Keep the 1.5 mm baseline. Also test the same sections starting
    # 0.5 and 1 mm higher. A ledge halfway between two rows can look like
    # a ramp on one grid. The original grid is every third column here.
    y=foremost(p,skin.faces,(-12.,1572.),(12.,1604.),(2.,.5))
    slope=(y[:,3:]-y[:,:-3])/1.5
    return float(np.abs(slope[:,3:]-slope[:,:-3]).max())


def astray(skin,p,name):
    """Most movement outside the region of an action, and most movement at all."""
    side,_,action=name.rpartition(".")
    (near,far,low,high),_=ACTS[action]
    x=skin.rest[:,0]*{"left":1,"right":-1,"":1}[side]
    if not side:
        x=np.abs(x)
    z=skin.rest[:,2]
    inside=(x>=near)&(x<=far)&(z>=low)&(z<=high)&(skin.rest[:,1]<-25)
    moved=np.linalg.norm(p-skin.rest,axis=1)
    return float(moved[~inside].max()),float(moved.max())


def measure(skin,posed,key):
    """Everything this check knows about one pose."""
    name,jaw,strengths=key
    p,torn=skin.join(posed)
    against=facing(p,skin.faces)<0
    turned,middle,mask=folds(skin,p,against)
    thin=skin.sound&~skin.flat&against
    rims={}
    out=dict(key=name,jaw=jaw,strengths=strengths,torn=torn,folds=turned,fold_at=middle,
             thin_folds=int(thin.sum()),overlap=overlap(skin,p),open=opening(skin,p),
             bitten=bitten(skin,posed,p),
             volume={k:float(lip.volume(p)/skin.volume[k])-1 for k,lip in skin.lips.items()},
             eyes={s:lids(skin,posed,p,s,rims) for s in ("left","right")},
             sink=sink(skin,p),brow=brow_height(skin,posed),brow_stretch=brow_stretch(skin,posed),
             # Up and outward, left and right.
             corners=[[float(m[2]),float(m[0]*s)] for m,s in zip((p-skin.rest)[skin.corners],(1,-1))])
    if turned:
        out["fold_patches"]=fold_patches(skin,p,mask)
    if out["thin_folds"]:
        out["thin_fold_patches"]=fold_patches(skin,p,thin)
    if len(strengths)==1 and next(iter(strengths)).split(".")[-1]=="lid_follow":
        out["lid_drop_mm"]={side:([round(r-v,6) for r,v in zip(skin.rims[side],now)] if now else None)
                            for side,now in rims.items()}
    # An open jaw takes the chin out of the window of this measure.
    if jaw<=6:
        out["step"]=step(skin,p)
    if len(strengths)==1 and jaw==0 and name in strengths and strengths[name]==1:
        out["astray"],out["most"]=astray(skin,p,name)
    return out


def speed(skin,before,after,seconds):
    """Fastest point of the skin between two frames, in mm/s."""
    way=skin.join(after)[0]-skin.join(before)[0]
    return float(np.linalg.norm(way,axis=1).max()/seconds)


def smile(row):
    return min(up for up,_ in row["corners"])>=4 and min(out for _,out in row["corners"])>=3


def rounded(row):
    return max(out for _,out in row["corners"])<=-3


# What the motion shows, in this order.
PARTS=[
    ("blink",lambda r:shut(r)),
    ("smile",smile),
    ("frown",lambda r:max(up for up,_ in r["corners"])<=-2),
    ("second blink",lambda r:shut(r)),
    ("ah",lambda r:r["open"]>=5),
    ("oo",rounded),
    ("ee",lambda r:min(out for _,out in r["corners"])>=3),
    ("rest at the end",lambda r:max(abs(v) for c in r["corners"] for v in c)<=.1 and not shut(r)),
]


def shut(row):
    return max(free for free,_ in row["eyes"].values())<=LIMITS["shut"]


def played(rows):
    """The parts of the motion must come in order, and its two blinks take their time."""
    at,bad=0,[]
    # One good key on the way into an expression can pass the order
    # check even if one side lets go during the hold. Compare times
    # at the precision of the samples stored in glTF.
    for name,here,begin,end in (("smile",smile,1.985,2.885),("oo",rounded,6.92,7.07)):
        held=[r for r in rows if np.float32(begin)<=r["time_s"]<=np.float32(end)]
        if not held:
            bad.append(f"face motion: no samples of the held {name}")
        for r in held:
            if not here(r):
                bad.append(f"face motion: lost the held {name} at {r['time_s']:.4f} s")
    for name,here in PARTS:
        found=next((i for i in range(at,len(rows)) if here(rows[i])),None)
        if found is None:
            bad.append(f"face motion: no {name} after {rows[at]['time_s']:.2f} s")
        else:
            at=found
    if not bad and at!=len(rows)-1:
        after=[r for r in rows[at:] if not PARTS[-1][1](r)]
        if after:
            bad.append(f"face motion: moves again at {after[0]['time_s']:.2f} s")
    spells,start=[],None
    for r in rows:
        if shut(r):
            start=r["time_s"] if start is None else start
            end=r["time_s"]
        elif start is not None:
            spells.append(end-start)
            start=None
    if len(spells)!=2 or not all(.04<=s<=.1 for s in spells):
        bad.append(f"face motion: eyes shut for {[round(s,3) for s in spells]} s, not twice for 0.04 to 0.1 s")
    return bad


def faults(skin_open,row):
    """What is wrong with one pose, in words."""
    bad=[]
    def limit(name,value,most,unit=" mm"):
        if not value<=most:
            bad.append(f"{row['key']}: {name} {value:.3g}{unit}, limit {most:g}{unit}")
    limit("torn skin",row["torn"],LIMITS["torn"])
    limit("folded triangles",row["folds"],LIMITS["folds"],"")
    for name,(deep,_) in row["overlap"].items():
        limit(f"{name} inside {name.split()[-1]}",deep,LIMITS["overlap"])
    limit("tooth inside lip",row["bitten"],LIMITS["bitten"])
    for k,v in row["volume"].items():
        limit(f"volume change of the {k} lip",abs(v),LIMITS["volume"],"")
    for side,(free,poke) in row["eyes"].items():
        limit(f"columns of the {side} eye that show twice",poke,LIMITS["poke"],"")
        asked=row["strengths"]
        if "lid_drop_mm" in row:
            drop=row["lid_drop_mm"][side]
            if asked.get("lid_follow") or asked.get(side+".lid_follow"):
                if drop is None or not 0<drop[0]<drop[1]:
                    bad.append(f"{row['key']}: wrong follow travel of the {side} lids {drop} mm")
            elif drop!=[0.,0.]:
                bad.append(f"{row['key']}: follow moved the uncommanded {side} lids {drop} mm")
        if 1 in (asked.get("lid_close"),asked.get(side+".lid_close")):
            limit(f"free height of the shut {side} eye",free,LIMITS["shut"])
        elif list(asked)==[{"left":"right","right":"left"}[side]+".lid_close"]:
            limit(f"change of the {side} eye",abs(free-skin_open[side]),LIMITS["shut"])
    for name,(most,_) in BONE.items():
        limit(f"skin sinks at the {name}",row["sink"][name],most)
    limit("growth of the brow",row["brow"],LIMITS["brow"],"")
    limit("growth of the brow hairs",row["brow_stretch"],LIMITS["brow"],"")
    if "speed" in row:
        limit("speed of the skin",row["speed"],LIMITS["speed"]," mm/s")
    if "step" in row:
        limit("step below the lips",row["step"],LIMITS["step"],"")
    if "astray" in row:
        limit("movement outside the region",row["astray"],LIMITS["astray"])
        least=ACTS[row["key"].split(".")[-1]][1]
        if not row["most"]>=least:
            bad.append(f"{row['key']}: moves only {row['most']:.3g} mm, at least {least:g} mm")
    return bad


def seals(rows):
    """The seal must keep the lips together on a jaw that parts them without it."""
    at={r["key"]:r for r in rows}
    bad=[]
    for shut,free in (("mm","jaw"),("mm, jaw at half","jaw at half")):
        if not at[shut]["open"]<=LIMITS["shut"]:
            bad.append(f"{shut}: lips {at[shut]['open']:.3g} mm apart, limit {LIMITS['shut']:g} mm")
        if not at[free]["open"]>=1:
            bad.append(f"{free}: lips only {at[free]['open']:.3g} mm apart, so the seal proves nothing")
    return bad


def plan():
    """Name, jaw and strengths of every pose, in clips that all start at rest."""
    names=[a["name"] for a in ACTIONS]
    both=list(dict.fromkeys(n.split(".")[-1] for n in names))
    need(set(both)==set(ACTS),f"actions without a region: {sorted(set(both)^set(ACTS))}")
    pairs=list(combinations(both,2))
    first=[(n,0,{n:1}) for n in names]
    first+=[(n,0,{n:1}) for n in both if n not in names]
    first+=[(f"{a} + {b}",0,{a:1,b:1}) for a,b in pairs]
    first+=[(n,jaw,s) for n,(jaw,s) in FACES.items()]
    first+=[(f"{n} 0.5",0,{n:.5}) for n in both]
    mixed=[(" + ".join(g),0,dict.fromkeys(g,1)) for g in GROUPS]
    for s,r in ((.5,1),(1,.5),(.5,.5)):
        mixed+=[(f"{a} {s:g} + {b} {r:g}",0,{a:s,b:r}) for a,b in pairs]
    keys=first+mixed
    # A clip holds 256 poses. They are dealt out in turn, so that every clip uses every action and
    # all files split the face into the same meshes.
    n=-(-len(keys)//255)
    return [[("rest",0,{}),*keys[i::n]] for i in range(n)]


def spread(strengths):
    out={}
    names=[a["name"] for a in ACTIONS]
    for name,s in strengths.items():
        matched={n:s for n in names if n==name or n.split(".")[-1]==name}
        need(matched,f"no face action matches {name!r}")
        out.update(matched)
    return out


def run(program,*args):
    p=subprocess.run([str(program),*args],capture_output=True,text=True,timeout=600)
    need(p.returncode==0,f"exit {p.returncode}: {p.stderr[-600:]}")
    return p.stdout


ACTIONS=[]
HEADS={}
FILM="face motion "


def subject(example):
    """Pass a named example or a complete synthetic description as one argument."""
    return ("--example",example) if example in ("man","woman") else (example,)


def export(program,example,keys,out,name):
    clip=dict(easing="linear",keys=[dict(time_s=round(.4*i,3),pose=dict(
        support="free",angles_deg={"jaw":float(jaw)},expression=spread(s))) for i,(_,jaw,s) in enumerate(keys)])
    file=out/f"{name}.json"
    file.write_text(json.dumps(clip))
    glb=out/f"{name}.glb"
    run(program,"portrait",*subject(example),"--hair","none","--clip",str(file),"--fps","1","-o",str(glb))
    return glb


def play(program,example,out):
    """A file with the `face` motion."""
    glb=out/"motion.glb"
    run(program,"portrait",*subject(example),"--hair","none","--motion","face","--fps","24","-o",str(glb))
    return glb


def load(glb,actions):
    """Head and resting skin of one file, once in each process."""
    global HEADS
    ACTIONS[:]=actions
    HEADS={}
    for path in glb:
        head=Head(path)
        need(len(head.teeth)==16,"expected 16 crowns on the current portrait")
        HEADS[path]=head,Skin(head,head.rest())


def one(job):
    path,i,key=job
    head,skin=HEADS[path]
    posed=head.pose(i)
    row=measure(skin,posed,key)
    if key[0].startswith(FILM):
        row["time_s"]=float(head.times[i])
        if i:
            row["speed"]=speed(skin,head.pose(i-1),posed,float(head.times[i]-head.times[i-1]))
    return row


def main():
    ask=argparse.ArgumentParser(description=__doc__,formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("program",type=Path)
    ask.add_argument("out",type=Path)
    who=ask.add_mutually_exclusive_group()
    who.add_argument("--example",choices=("man","woman"),default="man")
    who.add_argument("--person",metavar="DESCRIPTION",help="synthetic description, also saved in the report")
    ask.add_argument("--jobs",type=int,default=min(8,os.cpu_count() or 1))
    args=ask.parse_args()
    if args.person is not None:
        if not args.person.strip() or args.person.lstrip().startswith("-") or args.person in ("man","woman"):
            ask.error("provide a complete synthetic description or use --example")
        args.example=args.person
    if args.jobs<1:
        ask.error("--jobs must be positive")
    args.program=args.program.resolve(strict=True)
    if not args.program.is_file() or not os.access(args.program,os.X_OK):
        ask.error("supply a trusted executable people binary")
    digest=sha256(args.program.read_bytes()).hexdigest()
    args.out.mkdir(parents=True)
    limits=json.loads(run(args.program,"limits","--json"))
    ACTIONS.extend(limits.get("data",limits)["face"])
    clips=plan()
    with ThreadPoolExecutor(min(args.jobs,len(clips)+1)) as pool:
        film=pool.submit(play,args.program,args.example,args.out)
        glb=list(pool.map(export,*zip(*((args.program,args.example,keys,args.out,f"clip{n+1}")
                                       for n,keys in enumerate(clips)))))
        glb.append(film.result())
    load(glb[:1],ACTIONS)
    head,skin=HEADS[glb[0]]
    def samples(path):
        h=head if path==glb[0] else Head(path)
        need(h.mouth[1]==head.mouth[1],f"{path.name}: mouth corners changed between clips")
        return len(h.times)
    for path,keys in zip(glb,clips):
        times=samples(path)
        need(times==len(keys),f"{times} samples for {len(keys)} poses in {path.name}")
    film=Head(glb[-1])
    need(film.mouth[1]==head.mouth[1],"mouth corners changed in face motion")
    clips.append([(f"{FILM}{t:.3f} s",film.jaw(i),{}) for i,t in enumerate(film.times)])
    jobs=[(path,i,key) for path,keys in zip(glb,clips) for i,key in enumerate(keys)
          if i or path in (glb[0],glb[-1])]
    with ProcessPoolExecutor(args.jobs,initializer=load,initargs=(glb,ACTIONS)) as pool:
        rows=list(pool.map(one,jobs,chunksize=4))
    frames=[r for r in rows if "time_s" in r]
    bad=[f for r in rows for f in faults(skin.open,r)]+seals(rows)+played(frames)
    seen=dict(poses=len(rows)-len(frames),frames=len(frames),actions=len(ACTIONS),points=len(skin.rest),triangles=len(skin.faces),
              thinner_than_30_um=int((skin.sound&~skin.flat).sum()),
              against_their_surroundings_at_rest=int((~skin.sound).sum()))
    worst=dict(
        torn=max(r["torn"] for r in rows),folds=sum(r["folds"] for r in rows),
        overlap={k:max(r["overlap"][k][0] for r in rows) for k in Skin.MEETS},bitten=max(r["bitten"] for r in rows),
        volume=max(abs(v) for r in rows for v in r["volume"].values()),
        shut=max((e[0] for r in rows if r["strengths"].get("lid_close")==1 for e in r["eyes"].values())),
        astray=max(r["astray"] for r in rows if "astray" in r),
        step=max(r["step"] for r in rows if "step" in r),brow=max(r["brow"] for r in rows),
        brow_stretch=max(r["brow_stretch"] for r in rows),
        sink={k:max(r["sink"][k] for r in rows) for k in BONE},
        speed=max(r.get("speed",0) for r in frames),
        thin_folds=max(r["thin_folds"] for r in rows))
    version=run(args.program,"--version").strip()
    need(sha256(args.program.read_bytes()).hexdigest()==digest,"people executable changed during study")
    report=dict(command=sys.argv,program=str(args.program),version=version,example=args.example,
                program_sha256=digest,mouth_corners=head.mouth[1],
                files={g.name:dict(sha256=sha256(g.read_bytes()).hexdigest(),poses=k)
                       for g,k in zip(glb,clips)},units="mm",
                limits=LIMITS,sink_limits={k:v[0] for k,v in BONE.items()},
                regions={k:dict(region=v[0],least=v[1]) for k,v in ACTS.items()},
                counted=seen,worst=worst,faults=bad,exit=int(bool(bad)),rows=rows)
    (args.out/"report.json").write_text(json.dumps(report,indent=1))
    short=lambda v:{k:short(e) for k,e in v.items()} if isinstance(v,dict) else round(v,3)
    print(json.dumps(dict(example=args.example,**seen)))
    print(json.dumps(dict(worst=short(worst))))
    for f in bad[:40]:
        print("FAULT",f)
    print(f"{len(bad)} faults in {len(rows)-len(frames)} poses and {len(frames)} frames. Report: {args.out/'report.json'}")
    raise SystemExit(int(bool(bad)))


if __name__=="__main__":
    try:
        main()
    except Fault as error:
        raise SystemExit(f"check_face.py: {error}")
