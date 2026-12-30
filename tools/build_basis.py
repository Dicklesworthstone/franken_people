"""Compile the original, welded human inspection surface with native Sculta."""
import argparse
from math import dist
from pathlib import Path
import struct
import json
from sculpt.engine import Studio, between, digest
from sculpt.skeleton import ELBOW, SHOULDER, above, beside, finger_point, joints, thumb_bones, thumb_station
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


# Bone right under the skin on the left: the collarbone from its outer end
# inwards, then the edge of the shoulder roof and the spine of the blade.
RIDGES=[[(155.2,-28.5,1496.5),(132,-45,1483),(117,-53,1479),(103,-62,1474),
         (87,-70,1471),(71,-76,1468),(53,-82,1465),(35,-81,1465)],
        [(155.2,-28.5,1496.5),(178,-5,1508),(192,19,1504),(185.9,36.3,1499.5),
         (175,45,1496),(167,57,1486),(150,62,1474),(137,68,1465),(122,75,1459),
         (106,83,1454),(91,90,1448)]]
# The flat of the blade: its lower tip, the upper inner corner and its neck.
PLATE=[(95,83,1317),(92,60,1482),(138,42,1412)]


def ridge(p, lines=RIDGES):
    """Distance to the nearest bony ridge of the left shoulder girdle."""
    return min(beside(p,a,b) for line in lines for a,b in zip(line,line[1:]))


def girdle(p):
    """How far the skin follows the left collarbone and blade, from 0 to 1.

    Skin on bone goes along with it. The rest eases out over a long way.
    Behind the collarbone it starts farther from the neck, or a raised arm
    folds the skin there. Below the ridges the front fold of the armpit stays
    with chest and arm.
    """
    x,y,z=p
    if z<1150:return 0
    near=ridge(p)
    out=between(x,0,200)
    back=between(y,-50,0)
    late=between(x,50*back,200+70*back)
    over=between(near,200,6)*between(z,1400,1480)*(out+(late-out)*between(near,10,40))
    # The muscles on the blade carry the skin along, but not that of the armpit
    # in front of them.
    flat=between(above(p,PLATE),134,36)*between(z,1520,1400)*between(y,30,80)*out
    return max(over,flat)


def carry_arms(body):
    """Let each arm carry its own skin, and the shoulder girdle that on its bones.

    The collarbone held part of the skin of the upper arm to beyond its middle.
    The arm lost up to three quarters of its section when it hung or reached,
    and gained up to half when it rose to the side. Now it holds all of its
    skin from three fifths of its length on. Its share runs out evenly over
    the shoulder and the armpit, down to nothing on the bones of the girdle.
    On the chest it fades within a hand's breadth, because skin that follows
    a raised arm farther down sinks between the ribs.
    """
    length=dist(SHOULDER,ELBOW)
    way=[(b-a)/length for a,b in zip(SHOULDER,ELBOW)]
    # Joints 50 to 73 belong to the left arm and 76 to 99 to the right.
    for side,first in ((1,50),(-1,76)):
        def hold(tag,point):
            if tag not in ('arm','body') or side*point[0]<=0:return 0.
            left=(side*point[0],*point[1:])
            p=[a-b for a,b in zip(left,SHOULDER)]
            along=sum(a*b for a,b in zip(p,way))
            off=dist(p,[along*b for b in way])
            if tag=='arm':free=-.3<along/length<.6
            else:free=-.3<along/length<.9 and off<.8*length
            if not free:return float(tag=='arm' and along>0)
            # Beside the collarbone this would press the front of the armpit shut.
            return 0. if left[1]>-10 and ridge(left,RIDGES[1:])<6 else None
        shares=body.settle(hold,lambda tag:100 if tag=='body' else None)
        for i,value in enumerate(shares):
            point=body.points[i]
            if body.tags[i] not in ('arm','body') or side*point[0]<=0:continue
            row={j:w for j,w in body.weights[i].items() if w>0}
            own=sum(w for j,w in row.items() if first<=j<first+24)
            left=(side*point[0],*point[1:])
            bone=girdle(left)
            # An abrupt end over the blade would show the triangles there.
            value*=1-between(above(left,PLATE),90,24)*between(left[1],30,80)
            if own>=1 or value<=0 and bone<=0:continue
            # Keep the proportions among the joints of the arm and of the rest.
            now=own*(1-bone)
            now+=(1-now)*between(value,0,1)
            new={j:w*(now/own if first<=j<first+24 else (1-now)*(1-bone)/(1-own))
                 for j,w in row.items()}
            new[first-2]=new.get(first-2,0)+(1-now)*bone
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


def thumb_web(body):
    """Ease the pull on the saddle in millimetres of the resting hand.

    The rows converge in the first web. An equal vote per vertex gives
    the short inside arc far more say than the long arc round the ball
    of the thumb. Give a patch a share in proportion to its area. Read
    all the old weights before applying any of the new ones.
    """
    from sculpt.join import area2
    radius=21.
    centre=(425.,-54.,855.)
    reach=34.
    active=[]
    for i,(tag,p) in enumerate(zip(body.tags,body.points,strict=True)):
        if tag=='arm' or tag.startswith('digit'):
            distance=dist((abs(p[0]),*p[1:]),centre)
            if distance<reach+radius:
                active.append((i,p,between(distance,reach,20.)))
    area={i:0. for i,_,_ in active}
    for tri in body.tris:
        if any(i in area for i in tri):
            piece=area2(*(body.points[i] for i in tri))/6
            for i in tri:
                if i in area:area[i]+=piece
    changes={}
    for right in (False,True):
        points=[(i,p,w) for i,p,w in active if (p[0]<0)==right]
        for i,p,share in points:
            if share<=0:continue
            total=0.
            row={}
            for j,q,_ in points:
                d=dist(p,q)/radius
                if d>=1:continue
                amount=area[j]*(1-d*d)**3
                total+=amount
                for k,w in body.weights[j].items():
                    row[k]=row.get(k,0.)+amount*w
            for k in row:row[k]*=share/total
            for k,w in body.weights[i].items():row[k]=row.get(k,0.)+(1-share)*w
            # Ease the share going to the thumb without spreading its
            # knuckle and tip rotations over the palm. Resolve that
            # share again on the same axis as the free part of the digit.
            first=81 if right else 55
            owned=sum(row.get(k,0.) for k in range(first,first+3))
            q=(abs(p[0]),*p[1:])
            for j,w in thumb_bones(q,owned,web=True).items():
                k=first+j-55
                row[k]=row.get(k,0.)*(1-share)+w*share
            # At the first web the wrist carries the palm. Let the
            # pull from the far fingers fade before it can displace
            # one of the thumb's joints in the four compact slots.
            for k in sorted(row):
                if k>=first+5:
                    carry=row[k]*share
                    row[k]-=carry
                    row[first-1]=row.get(first-1,0.)+carry
            # Where the two blends overlap, transfer their common
            # part to the middle joint. Keep the total thumb share.
            common=min(row[first],row[first+2])
            row[first]-=common
            row[first+1]+=2*common
            row[first+2]-=common
            top=sorted(row.items(),key=lambda it:(-it[1],it[0]))[:4]
            total=sum(w for _,w in top)
            changes[i]={k:w/total for k,w in top if w>0.}
    for i,row in changes.items():body.weights[i]=row


def carry_thumb(body):
    """Seat the skin of the first ray on the moving metacarpal.

    Spreading over the web also gives the wrist a share on the outer
    side of the thumb knuckle. Leaving it there draws the skin through
    the bone when the thumb lifts. Return that share to the first bone
    on this side, easing out toward the index, back and free digit.
    """
    for p,row in zip(body.points,body.weights,strict=True):
        first=81 if p[0]<0 else 55
        wrist=first-1
        # Taper off while the palm still has a share of both joints.
        # Keep a four-link row on the free digit and at the first web.
        if row.get(wrist,0.)<=0 or row.get(first,0.)<=0:continue
        q=(abs(p[0]),*p[1:])
        t=thumb_station(q)
        if not -.32<t<.64:continue
        centre=finger_point(0,t)
        x,y=q[0]-centre[0],q[1]-centre[1]
        across=between(y,18.,-3.)*between(x,8.,-7.)
        along=between(t,-.32,.21)*between(t,.64,.44)
        share=row[wrist]*along*across*between(dist((x,y),(0.,0.)),28.,10.)
        share*=between(row[first],0.,.18)
        if share>0:
            row[wrist]-=share
            row[first]+=share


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
    thumb_web(body)
    carry_thumb(body)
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
