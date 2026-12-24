"""Build independent, searchable Sculta solids using the same joint stations as the shell."""
import argparse
import collections
import io
import json
import struct
import zlib
from concurrent.futures import ProcessPoolExecutor
from math import dist
from pathlib import Path
from sculpt.engine import Studio, digest
from sculpt.join import area2, pairs
from sculpt.skeleton import joints
from sculpt.solids import remesh,settle

CREDIT="Original FrankenPeople solids authored with Sculta"


def encode(solid):
    """A solid is a closed oriented two-manifold, including after rounding."""
    points=[tuple(round(x*1000) for x in p) for p in solid.points]
    if len(points)>65535 or len(points)!=len(set(points)):
        raise ValueError('invalid vertex count or coincident vertices')
    triangles=[]
    edges=set()
    data=io.BytesIO()
    for v in points:
        data.write(struct.pack('<3i',*v))
    for f in solid.faces:
        if len(f)==4:
            u,v,w,x=map(points.__getitem__,f)
            if dist(u,w)>dist(v,x):f=f[1:]+f[:1]
        for i in range(2,len(f)):
            t=(f[0],f[i-1],f[i])
            if area2(*(points[k] for k in t))<1:raise ValueError('collapsed triangle')
            for e in pairs(t):
                if e in edges:raise ValueError('double edge')
                edges.add(e)
            triangles.append(t)
            data.write(struct.pack('<3H',*t))
    if any((q,p) not in edges for p,q in edges):
        raise ValueError('unsealed solid')
    return len(points),len(triangles),zlib.compress(data.getvalue(),6)


# Sculta refuses a merged skin that crosses itself. Where two parts meet at a flat angle that depends on
# how the grid falls, so these shares of the wanted grid are tried in order.
GRIDS=(1.,1.04,.96,1.08,.92)


def blend(studio,name,skins):
    """All skins in one job, or each alone with the first grid that passes Sculta's checks."""
    try:
        return studio.run(name,{uid:tries[0] for uid,tries in skins.items()})
    except (RuntimeError,ValueError):
        found={}
    for uid,tries in skins.items():
        for i,expr in enumerate(tries):
            try:
                found.update(studio.run(f'{name}_{uid}_{i}',{uid:expr}))
                break
            except (RuntimeError,ValueError) as exc:
                refusal=exc
        else:
            raise ValueError(f'{uid} has no clean skin with any grid') from refusal
    return found


def finish(work):
    settle(*work)
    return work[0]


class Catalog:
    def __init__(self):
        self.expr={}
        self.parts={}
        self.groups={}
        self.job={}
        self.skin={}
        self.soft={}
        self.rig=joints()
        self.side=None
        self.region='axial'
        self.serial=0
        self.later=[]

    def pair(self,side,region):
        self.side=side
        self.region=region

    def add(self,key,name,layer,expr,joint,groups=(),span=None,origin=None,skin=None):
        """Key is a concept until qualified by laterality. Spans bind two ends.
        `skin` holds a voxel size, a turn and how far to soften, and blends the joined parts of the solid."""
        concept=key.upper()
        uid=concept
        if self.side:
            uid+='_'+self.side
            name=('Left ' if self.side=='L' else 'Right ')+name
        if uid in self.parts:raise ValueError('duplicate id '+uid)
        if span:
            end,a,b=span
            if end==joint or dist(a,b)<1:raise ValueError('invalid span '+uid)
            span=[end,[[x*.001 for x in p] for p in (a,b)]]
        self.parts[uid]=dict(id=uid,name=name,layer=layer,concept=concept,
                             main_joint=joint,span=span)
        if origin:self.parts[uid]['origin']=origin
        self.expr[uid]=expr
        if skin:
            self.skin[uid]=[remesh(expr,skin[0]*k,skin[1]) for k in GRIDS]
            self.soft[uid]=skin[2] if len(skin)>2 else None
        self.job.setdefault(self.region,[]).append(uid)
        for g in groups:
            self.groups.setdefault(g.upper(),dict(name=g.replace('_',' '),members=[]))['members'].append(uid)

    def after(self,fn):
        """fn(catalog, built) adds parts drawn from parts already built: built maps id to (points, layer), the
        points as stored. It runs once every region added before it is packed."""
        self.later.append(fn)

    def build(self,studio,jobs=8):
        with ProcessPoolExecutor(jobs) as pool:
            return self.pack(studio,pool)

    def pack(self,studio,pool):
        chunks=io.BytesIO()
        index=[]
        built={}
        done=set()
        for fn in [None,*self.later]:
            if fn:
                fn(self,built)
            for name,keys in list(self.job.items()):
                keys=[k for k in keys if k not in done]
                done.update(keys)
                self.region_pack(studio,pool,name,keys,index,chunks,built)
        header=json.dumps(dict(parts=index,groups=self.groups,credit=CREDIT),sort_keys=True,
                          separators=(',',':')).encode()
        head=zlib.compress(header,6)
        result=b'SCLANAT2'+struct.pack('<I',len(head))+head+chunks.getvalue()
        info=dict(bytes=len(result),sha256=digest(result),parts=len(index),groups=len(self.groups),
                  layers=dict(collections.Counter(p['layer'] for p in index)),
                  vertices=sum(p['vertices'] for p in index),triangles=sum(p['triangles'] for p in index))
        return result,info

    def region_pack(self,studio,pool,name,keys,index,chunks,built):
        for batch in range(0,len(keys),36):
            batch_keys=keys[batch:batch+36]
            solids=studio.run(name+str(batch//36),{k:self.expr[k] for k in batch_keys})
            blended={k:self.skin[k] for k in batch_keys if k in self.skin}
            if blended:
                skins=blend(studio,name+str(batch//36)+'_skin',blended)
                work=[(skins[k],solids[k],self.soft[k]) for k in blended]
                solids.update(zip(blended,pool.map(finish,work)))
            for uid in batch_keys:
                try:
                    nv,nt,block=encode(solids[uid])
                except ValueError as exc:
                    raise ValueError(uid+' '+str(exc)) from exc
                index.append(dict(self.parts[uid],vertices=nv,triangles=nt,
                                  offset=chunks.tell(),length=len(block)))
                chunks.write(block)
                built[uid]=([tuple(round(x*1000)/1000 for x in p) for p in solids[uid].points],
                            self.parts[uid]['layer'])


def design():
    from sculpt.lower import lower
    atlas=Catalog()
    lower(atlas)
    from sculpt.axial import axial
    axial(atlas)
    from sculpt.pelvis import pelvis
    pelvis(atlas)
    from sculpt.upper import upper
    upper(atlas)
    from sculpt.palm import hand
    hand(atlas)
    from sculpt.skull import skull
    skull(atlas)
    from sculpt.viscera import viscera
    atlas.after(viscera)
    return atlas


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory',type=Path)
    parser.add_argument('--sculta',type=Path)
    parser.add_argument('--jobs',type=int,default=8,help='bones to smooth at the same time')
    args=parser.parse_args()
    studio=Studio(args.directory,args.sculta)
    data,receipt=design().build(studio,args.jobs)
    print(json.dumps(receipt))
    with (studio.path/'anatomy.fpsolid').open('xb') as out:out.write(data)
    with (studio.path/'anatomy.json').open('x') as out:
        json.dump(dict(receipt,**studio.receipt()),out,sort_keys=True,indent=2)
        out.write('\n')
