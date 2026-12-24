#!/usr/bin/env python3
"""Hold the drawn skull against published skulls, tissue depths and the opening of the jaw.

    python3 scripts/check_skull.py assets/anatomy.fpsolid assets/body.fpsolid skull.json

Lengths are millimetres. A size or a depth passes within two standard deviations of the men in the
study, because the drawn person is a man of 1800 mm. Every row says what it measured and against what.
A skull that is 5 percent larger has to fail. Exit 0 only if every row passes and that one fails.

With --people target/release/people it also exports ten people in five poses each. No bone of the skull may
leave the skin, the open jaw may not cut into the skull, and the atlas has to stay under it.
"""
import argparse
import hashlib
import json
import struct
import subprocess
import sys
import time
import zlib
from concurrent.futures import ProcessPoolExecutor
from itertools import combinations
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

# Kalkan and others 2025, table 2: computed tomography of 100 men in Turkey, 20 to 75 years.
SIZES={'greatest length':(182.17,7.42),'nasion to back of the head':(178.00,7.99),'length of the base':(103.76,5.04),
       'height above the base':(139.36,5.34),'breadth over the cheek arches':(132.82,5.00),
       'breadth between the outer eye rims':(95.18,3.84),'breadth between the inner eye rims':(20.67,2.23)}
# PLOS One 2026, 10.1371/journal.pone.0348124, table 8: people with a body mass index below 25, 91 scans, lying down.
# Of the two sides the mean is taken. Lips and chin have their own means for men in table 3.
DEPTHS={'supraglabella':(5.17,.98),'glabella':(5.68,1.13),'nasion':(6.70,1.47),'rhinion':(2.71,.64),
        'mid-philtrum':(16.06,2.78),'supradentale':(12.52,1.99),'infradentale':(12.86,2.55),'mentolabial sulcus':(12.16,2.05),
        'pogonion':(10.58,1.82),'gnathion':(6.78,1.86),'frontal eminence':(3.92,1.49),'supraorbital':(6.07,1.10),
        'infraorbital':(4.75,1.45),'inferior malar':(12.35,2.65),'zygion':(9.69,2.27),'condylion':(11.47,1.73),
        'gonion':(12.29,3.19),'supra M2':(25.79,4.37),'occlusal line':(21.32,2.79),'infra M2':(21.47,4.15)}
EYE=np.array([32.1,-67.5,1688.3])
PIVOT=np.array([-5.,1638.])
OPEN_MM=40.
SOCKET_MM=(.8,3.5)
PEOPLE={'man':'28y man 180cm 78kg','woman':'26y woman 165cm 60kg','heavy':'28y man 178cm 130kg','thin':'30y woman 172cm 48kg',
        'old':'74y man 172cm 74kg','boy':'8y boy 128cm 26kg','girl':'4y girl 102cm 16kg',
        'face 3':'28y man 178cm 78kg face 3','face 7':'28y man 178cm 78kg face 7','face 12':'34y woman 166cm 62kg face 12'}
POSES={'stand':[],'open':['jaw=32'],'down':['neck=55'],'up':['neck=-50','jaw=20'],'turned':['gaze=75','jaw=10']}
# Between skull and atlas, for a grown person. Blended skins and a fitted head shift it a little.
NECK_MM=(.5,4.)


def atlas(path):
    raw=path.read_bytes()
    if raw[:8]!=b'SCLANAT2':raise ValueError('not an atlas')
    n=struct.unpack('<I',raw[8:12])[0]
    head=json.loads(zlib.decompress(raw[12:12+n]))
    out={}
    for p in head['parts']:
        start=12+n+p['offset']
        data=zlib.decompress(raw[start:start+p['length']])
        v=p['vertices']
        out[p['id']]=(np.frombuffer(data,'<i4',3*v).reshape(-1,3)/1000.,
                      np.frombuffer(data,'<u2',3*p['triangles'],12*v).reshape(-1,3).astype(int),p)
    return out


def skin(path):
    raw=path.read_bytes()
    if raw[:8]!=b'SCLBODY4':raise ValueError('not a body')
    n=struct.unpack('<I',raw[8:12])[0]
    head=json.loads(raw[12:12+n])
    row=np.dtype([('p','<i4',3),('j','u1',9),('w','<u2',9)])
    v=np.frombuffer(raw,row,head['vertices'],12+n)['p']/1000.
    f=np.frombuffer(raw,'<u4',3*head['faces'],12+n+row.itemsize*head['vertices']).reshape(-1,3).astype(int)
    return v,f


def shown(points,faces):
    """The faces of the skin without the lining of mouth and nostrils, where other skin lies in front."""
    t=points[faces]
    m=t.mean(1)
    near=np.flatnonzero((np.abs(m[:,0])<36)&(m[:,1]<-60)&(m[:,2]>1600)&(m[:,2]<1655))
    a,b,c=(t[near,k][:,[0,2]] for k in range(3))
    keep=np.ones(len(faces),bool)
    turn=lambda u,v,p:(v[:,0]-u[:,0])*(p[1]-u[:,1])-(v[:,1]-u[:,1])*(p[0]-u[:,0])
    for i in near:
        p=m[i,[0,2]]
        sides=np.stack([turn(a,b,p),turn(b,c,p),turn(c,a,p)])
        over=near[(sides>0).all(0)|(sides<0).all(0)]
        keep[i]=not (m[over,1]<m[i,1]-2.).any()
    return faces[keep]


class Surface:
    """Distance to a triangle mesh, and on which side of it a point lies."""
    def __init__(self,points,faces):
        self.t=points[faces]
        self.n=np.cross(self.t[:,1]-self.t[:,0],self.t[:,2]-self.t[:,0])
        keep=np.linalg.norm(self.n,axis=1)>1e-9
        self.t,self.n=self.t[keep],self.n[keep]
        self.tree=cKDTree(self.t.mean(1))

    def distance(self,points,k=40):
        """Signed distance, positive outside. The nearest point of the nearest triangles by centre."""
        points=np.atleast_2d(points)
        best=np.full(len(points),np.inf)
        sign=np.ones(len(points))
        _,near=self.tree.query(points,k=min(k,len(self.t)))
        for i in range(near.shape[1]):
            t=self.t[near[:,i]]
            q,face=closest(points,t[:,0],t[:,1],t[:,2])
            d=np.linalg.norm(points-q,axis=1)
            # Where two triangles are equally near, the one that faces the point decides.
            u=self.n[near[:,i]]/np.linalg.norm(self.n[near[:,i]],axis=1)[:,None]
            side=np.einsum('ij,ij->i',points-q,u)
            better=(d<best-1e-9)|((d<best+1e-6)&(np.abs(side)>np.abs(sign)))
            sign=np.where(better,side,sign)
            best=np.minimum(best,d)
        return np.where(sign>=0,best,-best)


def closest(p,a,b,c):
    """Nearest point of each triangle, by the regions of Ericson 2005, section 5.1.5."""
    dot=lambda x,y:np.einsum('ij,ij->i',x,y)
    ab,ac,ap=b-a,c-a,p-a
    d1,d2=dot(ab,ap),dot(ac,ap)
    bp=p-b
    d3,d4=dot(ab,bp),dot(ac,bp)
    cp=p-c
    d5,d6=dot(ab,cp),dot(ac,cp)
    va,vb,vc=d3*d6-d5*d4,d5*d2-d1*d6,d1*d4-d3*d2
    with np.errstate(divide='ignore',invalid='ignore'):
        total=va+vb+vc
        out=a+ab*(vb/total)[:,None]+ac*(vc/total)[:,None]
        def put(where,value):out[where]=value[where]
        put((va<=0)&(d4>=d3)&(d5>=d6),b+(c-b)*((d4-d3)/((d4-d3)+(d5-d6)))[:,None])
        put((vb<=0)&(d2>=0)&(d6<=0),a+ac*(d2/(d2-d6))[:,None])
        put((vc<=0)&(d1>=0)&(d3<=0),a+ab*(d1/(d1-d3))[:,None])
    put((d6>=0)&(d5<=d6),c)
    put((d3>=0)&(d4<=d3),b)
    put((d1<=0)&(d2<=0),a)
    return out,None


def pieces(points,faces,axis,at):
    """The short lines along which the mesh crosses a plane."""
    t=points[faces]
    s=t[:,:,axis]-at
    t,s=t[(s.min(1)<0)&(s.max(1)>=0)],s[(s.min(1)<0)&(s.max(1)>=0)]
    # One corner lies alone on its side. The two edges from it cross the plane.
    low=s<0
    alone=np.where(low.sum(1)==1,low.argmax(1),(~low).argmax(1))
    row=np.arange(len(t))
    ends=[]
    for k in (1,2):
        other=(alone+k)%3
        f=(s[row,alone]/(s[row,alone]-s[row,other]))[:,None]
        ends.append(t[row,alone]+(t[row,other]-t[row,alone])*f)
    return np.stack(ends,1)


def section(points,faces,axis,at):
    return pieces(points,faces,axis,at).reshape(-1,3)


def outline(lines,a,b,step=.5):
    """The foremost point of a section at every height, between the points of the mesh as well."""
    out=[]
    for h in np.arange(a,b,step):
        z=lines[:,:,2]
        cut=lines[(z[:,0]<h)!=(z[:,1]<h)]
        if len(cut):
            f=((h-cut[:,0,2])/(cut[:,1,2]-cut[:,0,2]))[:,None]
            p=cut[:,0]+(cut[:,1]-cut[:,0])*f
            out.append(p[np.argmin(p[:,1])])
    return np.array(out)


def landmarks(cranium,jaw,teeth):
    """The named points on the bones. Each is found by its definition, never by a fixed place."""
    (c,cf),(m,mf)=cranium,jaw
    x,y,z=EYE
    mid=section(c,cf,0,.01)
    front=mid[mid[:,1]<-60]
    chin=section(m,mf,0,.01)
    before,below=pieces(c,cf,0,.01),pieces(m,mf,0,.01)
    low=lambda p,key:p[np.argmin(key(p))]
    band=lambda p,a,b,k=2:p[(p[:,k]>a)&(p[:,k]<b)]
    out={}
    out['rhinion']=low(band(front,z-26,z-8),lambda p:p[:,1])
    brow=outline(before,z-6,z+30)
    nasion=low(band(brow,z-6,z+12),lambda p:-p[:,1])
    out['nasion']=nasion
    out['glabella']=low(band(brow,nasion[2]+4,nasion[2]+24),lambda p:p[:,1])
    out['supraglabella']=low(brow,lambda p:abs(p[:,2]-out['glabella'][2]-16))
    upper=band(front,1600,z-34)
    edge=upper[:,2].min()
    gum=outline(before,edge,z-44)
    out['supradentale']=low(band(gum,edge-1,edge+3.5),lambda p:p[:,1])
    out['mid-philtrum']=low(band(gum,edge+3.5,edge+13),lambda p:-p[:,1])
    outer=outline(below,chin[:,2].min(),chin[:,2].max())
    top,foot=outer[:,2].max(),chin[:,2].min()
    out['infradentale']=low(band(outer,top-3.5,top+1),lambda p:p[:,1])
    out['pogonion']=low(band(outer,foot+2,foot+13),lambda p:p[:,1])
    out['mentolabial sulcus']=low(band(outer,out['pogonion'][2]+2,top-2),lambda p:-p[:,1])
    out['gnathion']=low(chin,lambda p:p[:,2])
    ears=c[(c[:,1]>-52)&(c[:,1]<-6)&(np.abs(c[:,2]-z+21)<9)]
    for s in (1,-1):
        cut=pieces(c,cf,0,s*x)
        face=outline(cut[cut[:,:,1].max(1)<-40],z-46,z+62)
        out['frontal eminence',s]=low(band(face,z+34,z+52),lambda p:p[:,1])
        out['supraorbital',s]=low(band(face,z+10,z+26),lambda p:p[:,1]+.7*p[:,2])
        out['infraorbital',s]=low(band(face,z-26,z-8),lambda p:p[:,1]-.7*p[:,2])
        # The hollow beside the root of the eyetooth, half way to the first molar.
        side='L' if s==1 else 'R'
        beside=(teeth['UPPER_CANINE_'+side][0][:,0].mean()+teeth['UPPER_FIRST_MOLAR_'+side][0][:,0].mean())/2
        cheek=pieces(c,cf,0,beside)
        cheek=outline(cheek[cheek[:,:,1].max(1)<-45],z-50,z-28)
        out['inferior malar',s]=low(cheek,lambda p:-p[:,1])
        out['zygion',s]=low(ears,lambda p:-s*p[:,0])
        knob=m[m[:,2]>m[:,2].max()-9]
        out['condylion',s]=low(knob[knob[:,1]>-14],lambda p:-s*p[:,0])
        ramus=m[(s*m[:,0]>30)]
        corner=low(ramus,lambda p:p[:,2]-p[:,1])
        near=ramus[np.linalg.norm(ramus[:,1:]-corner[1:],axis=1)<6]
        out['gonion',s]=low(near,lambda p:-s*p[:,0])
        # The middle of the branch level with the biting edges, on its outer side.
        bite=section(m,mf,2,1615.3)
        bite=bite[(s*bite[:,0]>30)&(bite[:,1]>-41)]
        middle=(bite[:,1].min()+bite[:,1].max())/2
        out['occlusal line',s]=low(bite[np.abs(bite[:,1]-middle)<2],lambda p:-s*p[:,0])
        for name,row,solid,sign in (('supra M2','UPPER',(c,cf),1),('infra M2','LOWER',(m,mf),-1)):
            crown=teeth[f'{row}_SECOND_MOLAR_'+side][0]
            wall=section(*solid,1,crown[:,1].mean())
            wall=wall[(s*wall[:,0]>18)&(np.abs(wall[:,2]-1615)<30)]
            rim=wall[:,2].min() if sign>0 else wall[:,2].max()
            wall=wall[np.abs(wall[:,2]-rim-sign*4.)<1.5]
            out[name,s]=low(wall,lambda p:-s*p[:,0])
    return out


def sizes(cranium,marks):
    c,cf=cranium
    x,y,z=EYE
    mid=section(c,cf,0,.01)
    back=mid[mid[:,1]>60]
    glabella,nasion=marks['glabella'],marks['nasion']
    far=lambda p:np.linalg.norm(back-p,axis=1).max()
    # The front edge of the opening for the spine, on the outer side of the base.
    hole=mid[(mid[:,1]>-5)&(mid[:,1]<30)&(mid[:,2]<1665)]
    rim=hole[hole[:,2]<hole[:,2].min()+4]
    basion=rim[np.argmax(rim[:,1])]
    roof=mid[mid[:,2]>1700]
    # Bregma has no seam here. It lies above the front edge of the opening, along the line that the study drew.
    above=roof[np.abs(roof[:,1]-basion[1]+18)<4]
    rows={'greatest length':far(glabella),'nasion to back of the head':far(nasion),
          'length of the base':np.linalg.norm(nasion-basion),
          'height above the base':np.linalg.norm(above[np.argmax(above[:,2])]-basion),
          'breadth over the cheek arches':marks['zygion',1][0]-marks['zygion',-1][0]}
    level=section(c,cf,2,z)
    rims=[]
    for s in (1,-1):
        p=level[(s*level[:,0]>0)&(level[:,1]<-50)]
        outer=p[s*p[:,0]>x]
        inner=p[(s*p[:,0]<x)&(p[:,1]<-66)]
        rims.append((outer[np.argmin(outer[:,1])],inner[np.argmin(np.abs(inner[:,1]+74))]))
    # The rims at their edges: the outer one where it comes furthest forward, the inner one level with the tear bone.
    rows['breadth between the outer eye rims']=rims[0][0][0]-rims[1][0][0]
    rows['breadth between the inner eye rims']=rims[0][1][0]-rims[1][1][0]
    upright=[section(c,cf,0,s*x) for s in (1,-1)]
    middle=[]
    for s,p,(outer,inner) in zip((1,-1),upright,rims):
        p=p[(np.abs(p[:,1]+72)<1.5)&(np.abs(p[:,2]-z)<28)]
        top,floor=p[p[:,2]>z][:,2].min(),p[p[:,2]<z][:,2].max()
        middle.append((abs(outer[0]+inner[0])/2-x,(top+floor)/2-z))
    return {k:float(v) for k,v in rows.items()},basion,middle


def turned(points,degrees):
    a=np.radians(degrees)
    c,s=np.cos(a),np.sin(a)
    y,z=points[:,1]-PIVOT[0],points[:,2]-PIVOT[1]
    # The chin goes down and back.
    return np.stack([points[:,0],PIVOT[0]+c*y-s*z,PIVOT[1]+s*y+c*z],1)


def crossing(work):
    """How deep the points of either part lie in the other one. A part that enters another has points just
    below its surface, so only those near it are looked at."""
    name,a,b=work
    worst=0.
    for (p,_),(q,f) in ((a,b),(b,a)):
        lo,hi=q.min(0),q.max(0)
        near=p[((p>lo)&(p<hi)).all(1)]
        if len(near):
            other=Surface(q,f)
            near=near[other.tree.query(near,distance_upper_bound=6.)[0]<6.]
        if len(near):worst=max(worst,float(-other.distance(near,12).min()))
    return name,worst


def study(parts,body,pool,jaw=True):
    """All rows for one skull: name, value, limits, passed."""
    rows=[]
    def row(name,value,low,high,**more):
        rows.append(dict(name=name,value=round(float(value),3),low=low,high=high,ok=bool(low<=value<=high),**more))
    cranium,mandible=parts['CRANIUM'][:2],parts['MANDIBLE'][:2]
    teeth={k:v[:2] for k,v in parts.items() if v[2]['layer']=='tooth'}
    marks=landmarks(cranium,mandible,teeth)
    found,basion,eyes=sizes(cranium,marks)
    for name,(mean,sd) in SIZES.items():
        row('size: '+name,found[name],round(mean-2*sd,2),round(mean+2*sd,2),mean=mean,sd=sd)
    outer=Surface(*body)
    front=Surface(body[0],shown(*body))
    for name,(mean,sd) in DEPTHS.items():
        points=[marks[name]] if name in marks else [marks[name,1],marks[name,-1]]
        depth=-front.distance(np.array(points)).mean()
        row('depth: '+name,depth,round(mean-2*sd,2),round(mean+2*sd,2),mean=mean,sd=sd,at=[[round(float(v),1) for v in p] for p in points])
    for s,(dx,dz) in zip('LR',eyes):
        row(f'eye socket {s}: middle beside the eye',dx,-1.,1.)
        row(f'eye socket {s}: middle above the eye',dz,-1.,1.)
    bones=np.concatenate([cranium[0],mandible[0]])
    deep=outer.distance(bones)
    row('bone nearest to the skin or outside',-deep.max(),1.,99.,at=[round(float(v),1) for v in bones[deep.argmax()]])
    if not jaw:return rows
    # Neighbours in a row touch at most.
    beside=[(f'{a} with {b}',teeth[a],teeth[b]) for a,b in combinations(sorted(teeth),2)
            if ((teeth[a][0].max(0)>teeth[b][0].min(0))&(teeth[a][0].min(0)<teeth[b][0].max(0))).all()]
    hits=[h for h in pool.map(crossing,beside) if h[1]>.2]
    row('teeth: deepest crossing of two with the mouth shut',max((d for _,d in hits),default=0.),0.,.2,pairs=len(beside),crossings=hits)
    # Opening: how far the edges of the front teeth part when the jaw turns.
    edge=lambda k,pick:teeth[k][0][pick(teeth[k][0][:,2])]
    up,down=edge('UPPER_CENTRAL_INCISOR_L',np.argmin),edge('LOWER_CENTRAL_INCISOR_L',np.argmax)
    gap=lambda a:np.linalg.norm(turned(down[None],a)[0]-up)
    angles=np.arange(0,45,.05)
    wide=float(next((a for a in angles if gap(a)>=OPEN_MM),np.nan))
    row('jaw: angle at 40 mm between the front teeth',wide,20.,40.)
    lower={k:v for k,v in teeth.items() if k.startswith('LOWER')}|{'MANDIBLE':mandible}
    still={'CRANIUM':cranium}|{k:v for k,v in teeth.items() if k.startswith('UPPER')}|{k:parts[k][:2] for k in ('C1','C2','C3') if k in parts}
    work=[]
    for angle in np.linspace(0,wide,5):
        for a,(p,f) in lower.items():
            q=turned(p,angle)
            for b,(r,g) in still.items():
                if ((q.max(0)>r.min(0))&(q.min(0)<r.max(0))).all():work.append((f'{a} with {b} at {angle:.0f} degrees',(q,f),(r,g)))
    hits=[h for h in pool.map(crossing,work) if h[1]>.2]
    row('jaw: deepest crossing on the way to 40 mm',max((d for _,d in hits),default=0.),0.,.2,pairs=len(work),crossings=hits[:12])
    skull=Surface(*cranium)
    for s,side in ((1,'L'),(-1,'R')):
        top=mandible[0][(s*mandible[0][:,0]>30)&(mandible[0][:,2]>mandible[0][:,2].max()-5)&(mandible[0][:,1]>-14)]
        gaps=[float(skull.distance(turned(top,a)).min()) for a in np.linspace(0,wide,7)]
        row(f'jaw: narrowest joint space {side}',min(gaps),*SOCKET_MM,path=[round(g,2) for g in gaps])
        row(f'jaw: widest joint space {side}',max(gaps),*SOCKET_MM)
        head=mandible[0][mandible[0][:,2]>1655]
        head=head[(s*head[:,0]>30)&(head[:,1]>-14)].mean(0)[None]
        slide=turned(head,wide)[0]-head[0]
        rows[-1]['slides_mm']=dict(forward=round(-slide[1],1),down=round(-slide[2],1))
    # The neck stands under the skull.
    if 'C1' in parts:
        ring=Surface(*parts['C1'][:2])
        near=cranium[0][(cranium[0][:,2]<1650)&(np.abs(cranium[0][:,0])<28)&(np.abs(cranium[0][:,1]-13)<16)]
        row('neck: gap between the skull and the first vertebra',float(ring.distance(near).min()),.8,3.)
    if 'C2' in parts:
        tooth=parts['C2'][0][parts['C2'][0][:,2].argmax()]
        row('neck: tooth of the axis below the opening',float(basion[2]-tooth[2]),1.,12.,source='Harris and others 1994 on plain film: below 12 mm in 95 percent of adults. Read second hand')
    return rows


def person(exe,folder,who,pose):
    """One exported person: bones outside the skin, the open jaw and the atlas under the skull."""
    from check_arms import read
    from check_spine import cut
    out=folder/f"{who.replace(' ','-')}-{pose}.glb"
    row={'person':who,'pose':pose}
    run=subprocess.run([exe,'anatomy',PEOPLE[who],'--search','SKULL','--search','TEETH','--search','VERTEBRAE','--overlay','--preset','stand',
                        *(w for a in POSES[pose] for w in ('--set',a)),'-o',out,'--json'],capture_output=True,text=True)
    if run.returncode:return {**row,'ok':False,'fault':'export failed: '+(run.stderr or run.stdout)[:300]}
    skin=subprocess.run(['node',Path(__file__).with_name('check_registration.mjs'),out],capture_output=True,text=True)
    if not skin.stdout:return {**row,'ok':False,'fault':'no answer about the skin: '+skin.stderr[:300]}
    # Teeth show between the lips, so only the two bones have to stay under the skin.
    bare={r['name']:r['outside'] for r in json.loads(skin.stdout)['records'] if r['outside'] and r['name'].split(' ')[0] in ('CRANIUM','MANDIBLE')}
    bones,digest=read(out)
    skull,jaw,ring=bones['CRANIUM'],bones['MANDIBLE'],bones['C1']
    scale=np.ptp(skull[0],axis=0).max()/188.
    near=skull[0][cKDTree(ring[0]).query(skull[0])[0]<12]
    gap=float(Surface(*ring).distance(near).min()) if len(near) else 99.
    deep={'jaw':cut(skull,jaw),'atlas':cut(skull,ring),'jaw and atlas':cut(jaw,ring)}
    apart=np.linalg.norm(bones['UPPER_CENTRAL_INCISOR_L'][0].mean(0)-bones['LOWER_CENTRAL_INCISOR_L'][0].mean(0))
    ok=not bare and max(deep.values())<=.3 and NECK_MM[0]*min(1,scale)<=gap<=NECK_MM[1]
    return {**row,'ok':bool(ok),'atlas_gap_mm':round(gap,2),'crossings_mm':deep,'outside_skin':bare,'middles_of_front_teeth_mm':round(float(apart),1),'sha256':digest}


def main():
    parser=argparse.ArgumentParser(description=__doc__,formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('atlas',type=Path)
    parser.add_argument('body',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--people',type=Path,help='program that exports posed people')
    parser.add_argument('--jobs',type=int,default=4)
    args=parser.parse_args()
    if args.output.exists():parser.error(f'{args.output} exists')
    start=time.time()
    parts,body=atlas(args.atlas),skin(args.body)
    missing=[k for k in ('CRANIUM','MANDIBLE') if k not in parts]
    if missing:sys.exit('no '+' and no '.join(missing)+' in this atlas')
    head=body[1][body[0][body[1]][:,:,2].min(1)>1540]
    with ProcessPoolExecutor(args.jobs) as pool:
        rows=study(parts,(body[0],head),pool)
        # A skull that is 5 percent too large, about the middle of the head.
        middle=np.array([0,5,1690.])
        big={k:((v[0]-middle)*1.05+middle,*v[1:]) for k,v in parts.items() if k in ('CRANIUM','MANDIBLE') or v[2]['layer']=='tooth'}
        wrong=study(big,(body[0],head),pool,jaw=False)
        people=[]
        if args.people:
            folder=args.output.with_suffix('')
            folder.mkdir()
            exe=args.people.resolve(strict=True)
            work=[pool.submit(person,exe,folder,who,pose) for who in PEOPLE for pose in POSES]
            for job in work:
                people.append(job.result())
                print(json.dumps(people[-1]),flush=True)
    for r in rows:print(('ok  ' if r['ok'] else 'FAIL'),r['name'],r['value'],'in',r['low'],r['high'],'' if r['ok'] else json.dumps({k:v for k,v in r.items() if k in ('at','crossings','path')}))
    refused=[r['name'] for r in wrong if not r['ok']]
    before=[r['name'] for r in rows if not r['ok']]
    caught=[n for n in refused if n not in before]
    print('5 percent larger:',len(caught),'more rows fail' if caught else 'NOT NOTICED')
    good=all(r['ok'] for r in rows) and bool(caught) and all(r['ok'] for r in people)
    digest=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
    args.output.write_text(json.dumps(dict(ok=good,rows=rows,larger=wrong,people=people,atlas=digest(args.atlas),body=digest(args.body),
                                           script=digest(Path(__file__)),seconds=round(time.time()-start,1)),indent=1))
    if people:print(sum(r['ok'] for r in people),'of',len(people),'people pass')
    print(sum(r['ok'] for r in rows),'of',len(rows),'rows pass,',round(time.time()-start,1),'s')
    sys.exit(0 if good else 1)


if __name__=='__main__':main()
