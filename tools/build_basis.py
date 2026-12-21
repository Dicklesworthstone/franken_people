"""Compile the original, welded human inspection surface with native Sculta."""
import argparse
from pathlib import Path
import struct
import json
from sculpt.engine import Studio, between, digest
from sculpt.skeleton import joints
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
