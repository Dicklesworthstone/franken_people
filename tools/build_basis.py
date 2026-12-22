"""Compile the original, welded human inspection surface with native Sculta."""
import argparse
from math import dist
from pathlib import Path
import struct
import json
from sculpt.engine import Studio, between, digest
from sculpt.skeleton import ELBOW, SHOULDER, finger_point, joints, thumb_station
from sculpt.trunk import trunk, leg, trunk_legs
from sculpt.extremities import arm_parts, hands, foot_parts, feet
from sculpt.temple import skull_parts, attach_head
from sculpt import nasal, oral, face
from sculpt.join import Shell
from sculpt import forms


def armpit(tag,point):
    """Where the arm meets the chest wall, clear of the cuff and the elbow."""
    if tag not in ('arm','body'):return 0
    x,_,z=point
    return (between(z,1210,1250)*between(z,1440,1400)
            *between(abs(x),155,185)*between(abs(x),320,290))


def carry_arms(body):
    """Let each arm carry its own skin.

    The collarbone held part of the skin of the upper arm to beyond its middle.
    The arm lost up to three quarters of its section when it hung or reached,
    and gained up to half when it rose to the side. Now it holds all of its
    skin from three fifths of its length on. Its share runs out evenly over
    the shoulder and the armpit. On the chest it fades within a hand's breadth,
    because skin that follows a raised arm farther down sinks between the ribs.
    """
    length=dist(SHOULDER,ELBOW)
    way=[(b-a)/length for a,b in zip(SHOULDER,ELBOW)]
    # Joints 50 to 73 belong to the left arm and 76 to 99 to the right.
    for side,first in ((1,50),(-1,76)):
        def hold(tag,point):
            if tag not in ('arm','body') or side*point[0]<=0:return 0.
            p=[side*point[0]-SHOULDER[0],point[1]-SHOULDER[1],point[2]-SHOULDER[2]]
            along=sum(a*b for a,b in zip(p,way))
            off=dist(p,[along*b for b in way])
            if tag=='arm':free=-.3<along/length<.6
            else:free=-.3<along/length<.9 and off<.8*length
            return None if free else float(tag=='arm' and along>0)
        shares=body.settle(hold,lambda tag:100 if tag=='body' else None)
        for i,value in enumerate(shares):
            row={j:w for j,w in body.weights[i].items() if w>0}
            own=sum(w for j,w in row.items() if first<=j<first+24)
            if value<=0 or own>=1:continue
            # Raise the share of the arm and keep the proportions on both sides.
            now=own+(1-own)*between(value,0,1)
            new={j:w*(now/own if first<=j<first+24 else (1-now)/(1-own)) for j,w in row.items()}
            if own==0:new[first+1]=now
            body.weights[i]=new


def palm(tag,point):
    """The palm, the first web and the root of the thumb, clear of the wrist.

    The roots of the fingers ease less, or a bent finger grows thin at its base.
    """
    x,y,z=point
    if tag=='digit0':return thumb_station((abs(x),y,z))<=.62 and between(z,918,898)
    if tag!='arm' and not tag.startswith('digit'):return 0
    return min(between(z,918,898),.45+.55*between(z,845,860))*between(z,814,822)


def webs(tag,point):
    """The web beside the thumb and the three between the fingers."""
    if tag!='arm' and not tag.startswith('digit'):return 0
    p=(abs(point[0]),*point[1:])
    thumb=0 if tag in ('digit2','digit3','digit4') else between(dist(p,(429,-53,847)),36,18)
    knuckles=[finger_point(i,0) for i in range(1,5)]
    return max(thumb,*(between(dist(p,((a[0]+b[0])/2,(a[1]+b[1])/2,832)),15,7)
                       for a,b in zip(knuckles,knuckles[1:])))


def construct(studio):
    body=Shell()
    parts=studio.run("torso",dict(trunk=trunk(),thigh_shank_L=leg(1),thigh_shank_R=leg(-1)))
    neck,ankles,sockets=trunk_legs(body,parts)
    arms=studio.run("hands",arm_parts())
    hands(body,arms,sockets)
    feet(body,studio.run("feet",foot_parts()),ankles)
    skull=studio.run("skull",skull_parts())
    nasal.attach(studio,skull['head'],face.N,face.NZ)
    lining={}
    oral.attach(studio,skull['head'],face.N,face.NZ,lining=lining)
    attach_head(body,skull,neck,lining)
    body.finish(vertex_limit=400_000)
    # The arm and chest weights met in a few millimetres here, so a raised arm
    # pushed its inner side through itself.
    body.spread(armpit,60)
    carry_arms(body)
    # The first web is wide and thin. Its share of the thumb has to change slowly.
    body.spread(palm,60,near=True,keep=4)
    # Where two digits part, the skin has to fold without crossing itself.
    body.spread(webs,120,near=True,keep=4)
    return body,forms.build(studio,parts,arms)


def pack(shell,fields):
    ranges={}
    for i,tag in enumerate(shell.tags):
        if tag not in ranges or ranges[tag][-1][1]!=i:
            ranges.setdefault(tag,[]).append([i,i+1])
        else:
            ranges[tag][-1][1]=i+1
    header=json.dumps(dict(joints=joints(),waist=shell.waist,regions=ranges,
                           vertices=len(shell.points),faces=len(shell.tris)),
                      sort_keys=True,separators=(',',':')).encode()
    data=bytearray(b'SCLBODY4'+struct.pack('<I',len(header))+header)
    for point,weights in zip(shell.points,shell.weights,strict=True):
        row=sorted(((j,w) for j,w in weights.items() if w>0),key=lambda it:(-it[1],it[0]))
        active=row[:9]
        total=sum(w for _,w in active)
        if total<.999 or total>1.000001:raise ValueError(f'weight coverage {total}')
        quant=[round(w/total*65535) for _,w in active]
        quant[0]+=65535-sum(quant)
        # Compensating for the last unit of rounding can swap near-equal
        # influences. Preserve decoder order and the complete 16-bit budget.
        pairs=sorted(((j if q else 0,q) for (j,_),q in zip(active,quant)),
                     key=lambda it:(-it[1],it[0]))
        order,quant=zip(*pairs)
        if sum(quant)!=65535 or min(quant)<0:
            raise ValueError('invalid influence quantization')
        data.extend(struct.pack('<iii9B9H',*[round(x*1000) for x in point],
                                *order,*([0]*(9-len(active))),*quant,*([0]*(9-len(active)))))
    for tri in shell.tris:
        data.extend(struct.pack('<3I',*tri))
    data.extend(fields)
    return data


def write_obj(path,shell):
    with path.open('x') as out:
        out.write('# FrankenPeople original Sculta assembly, mm\no skin\n')
        for x,y,z in shell.points:out.write(f'v {x:.4f} {y:.4f} {z:.4f}\n')
        for a,b,c in shell.tris:out.write(f'f {a+1} {b+1} {c+1}\n')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory',type=Path,help='New output directory')
    parser.add_argument('--sculta',type=Path)
    args=parser.parse_args()
    studio=Studio(args.directory,args.sculta)
    shell,(fields,metadata)=construct(studio)
    write_obj(studio.path/'shell.obj',shell)
    payload=pack(shell,fields)
    with (studio.path/'body.fpsolid').open('xb') as out:out.write(payload)
    receipt=studio.receipt()
    receipt.update(sha256=digest(payload),vertices=len(shell.points),triangles=len(shell.tris),forms=metadata,
                   joints=len(joints()),length_unit='micrometre')
    with (studio.path/'body.json').open('x') as out:
        json.dump(receipt,out,sort_keys=True,indent=2)
        out.write('\n')
    print(receipt['sha256'])
