"""Original upper limbs, digit webs, heels, arches and toes."""
from math import sin,cos,pi,sqrt
from .engine import stations, loft, bell, profile, between, power, ellipse
from .skeleton import DIGITS, WRIST, RAYS, hand_point, finger_point

# Axial offset from ground, transverse centre, sagittal centre, half widths.
ARM = [
    (844,443,-17,14.5,42),(861,438,-17,16.4,44),(886,433,-16,19.8,41),
    (911,427,-14,19,33),(925,425,-14,18.5,30),(947,416,-12,21,31),
    (980,402,-9,24,34),(1022,386,-5,29,38),(1068,367,1,38,44),
    (1115,347,6,44,47),(1149,332,8,42,43),(1179,320,10,39,40),
    (1199,310,9,39,40),(1232,294,6,43,46),(1279,274,4,49,54),
    (1315,257,4,51,55),(1345,245,4,52,54),(1375,234,3,55,56)
]
AZ = stations((844,5),(854,5),(904,6),(948,9),(1165,7),(1214,9),(1329,0))
AN=40
DN=16
FN=40


def arm(sign):
    rings=[]
    for z in AZ:
        x0,y0,rx,ry=profile(ARM,z)
        row=[]
        for i in range(AN):
            a=2*pi*i/AN
            u,v=cos(a),sin(a)
            s=sign*u
            f=(.104*bell(z,1318,84)*bell(v,-1,.4)+.045*bell(z,1270,91)*bell(v,.96,.55)
               +.08*bell(z,1171,19)*bell(v,1,.25)+.08*bell(z,1084,85)*bell(s,.65,.36)
               +.07*bell(z,922,9)*bell(v,.85,.3)+.034*bell(z,991,65)*bell(v,.02,.19)
               +.21*bell(z,881,24)*bell(v,-.58,.34)*max(0,-s))
            e=1-.34*between(z,924,861)
            x=sign*x0+rx*power(u,e)*(1+f)
            y=y0+ry*power(v,e)*(1+f)
            if z<925:
                x-=sign*between(z,925,862)*(3.7*v*v+1.1*max(v,0))
            row.append((x,y))
        rings.append((z,row))
    return loft(rings)


def deltoid(sign):
    # Inclined section through the axilla. Outer contour climbs over the
    # acromion while the medial margin folds into the chest.
    ranks=[(0,51,54),(14,54,58),(30,66,62),(48,77,67),
           (61,83,70),(73,83,72),(85,78,73)]
    def section(t,r,d):
        # Ease the anterior and posterior axillary folds into the rib cage.
        k=between(t,0,84)*.74
        return [(x*(1-k*between(sign*x,0,-55)),y) for x,y in ellipse(6*sign,0,r,d,AN,.92)]
    return loft([(t,section(t,r,d)) for t,r,d in ranks])+(
        f' | rot(0,{-42*sign},0) | move({235*sign},3,1379)')


def digit(i, sign):
    n=DN
    k=[12.4,10.0,10.1,9.45,8.25][i]
    base=finger_point(i,0)
    end=finger_point(i,1)
    limit=867 if i==0 else 834
    rings=[]
    for z in stations((end[2],1.3),(end[2]+8,4),(limit,0)):
        t=(z-base[2])/(end[2]-base[2])
        x0,y0,_=finger_point(i,t)
        if i==0:
            x0+=between(z,844,884)*4
            y0-=between(z,844,870)*1
        tip=between(t,.88,1.13)
        f=1-.16*t-.047*bell(t,.24,.12)+.078*bell(t,.49,.064)-.049*bell(t,.62,.11)+.031*bell(t,.78,.043)
        f*=sqrt(max(.028,1-max(0,1-(z-end[2])/(.93*k))**2))
        row=[]
        for j in range(n):
            a=2*pi*j/n
            u,v=cos(a),sin(a)
            x=sign*x0+u*k*f*(1+.1*max(0,-sign*u))
            y=y0+v*k*.932*f
            if i>0:
                x-=sign*(1.2*bell(t,.51,.03)+.8*bell(t,.765,.024))*max(0,sign*u)
                x-=sign*tip*max(0,u*sign)**3*.85
            row.append((x,y))
        rings.append((z,row))
    return loft(rings)


def arm_parts():
    pieces={}
    for sign,side in [(1,'L'),(-1,'R')]:
        pieces['arm_'+side]=arm(sign)
        pieces['shoulder_'+side]=deltoid(sign)
        for i in range(5):pieces[f'digit{i}_{side}']=digit(i,sign)
    return pieces


def hands(shell,parts,holes):
    for sign,side,port in zip([1,-1],['L','R'],holes):
        thumb_port=26 if sign==1 else 34
        low,high=AZ.index(854),AZ.index(904)
        tube=shell.patch(parts['arm_'+side],AN,'arm',holes=[(low,high,thumb_port-4,8)])
        cap=shell.patch(parts['shoulder_'+side],AN,'arm')
        shell.join(cap[-1][0],port)
        shell.join(tube[-1][0],cap[0][0])
        rows=[shell.patch(parts[f'digit{i}_{side}'],DN,'digit'+str(i),bottom=True)[-1]
              for i in range(5)]
        shell.join(rows[0][0],tube[high][thumb_port])
        for a,b in zip(rows[1:],rows[2:]):
            shell.web(a,b,DN//4,DN*3//4,2)
        shell.join(tube[0][0],rows[1][0])

# Station toward toes, lateral offset, width radius, sole and dorsum.
FOOT = [
    (-67,-3,4,28,39),(-63,-3,13,15,55),(-56,-3,22,7,68),
    (-48,-3,27,2,73),(-34,-2,31,0,79),(-17,-2,34,0,87),
    (5,0,35,1,93),(26,1,36,3,87),(51,3,37,4,79),
    (70,4,41,2,68),(91,5,46,0,55),(112,4,51,0,46),
    (129,2,52,0,40),(138,1,51,0,37)
]
FZ=stations((-67,4),(-47,6),(49,6),(117,4),(138,0))


def foot(sign):
    rings=[]
    for d in FZ:
        x0,w,lower,upper=profile(FOOT,d)
        row=[]
        for j in range(FN):
            a=2*pi*j/FN
            u,v=cos(a),sin(a)
            # An inclined plantar arch, flatter laterally and over the heel.
            x=sign*(101+x0)+w*power(u,.87)
            x+=sign*4*bell(d,110,22)*bell(u*sign,.98,.32)
            arch=(14*bell(d,53,35)*between(-sign*u,-.4,.72)+1.7*bell(d,56,23))
            ground=lower+arch
            h=.5*((upper+ground)+(upper-ground)*power(v,.78))
            if v<0:h=max(0,h-.7)
            if v>0:h-=7*bell(d,102,37)*between(u*sign,-.3,1)
            row.append((x,h))
        rings.append((d,row))
    return loft(rings)+' | rot(90,0,0)'


def toe(i,sign):
    x0,y,tip=DIGITS[i]
    root=144
    length=-tip-root
    w=[13.3,10.,8.65,7.65,6.9][i]
    h=[15.4,11.8,10.7,9.8,8.7][i]
    rings=[]
    for d in stations((root,3.3),(-tip-7,1.5),(-tip,0)):
        t=(d-root)/length
        rx=(1-.117*bell(t,.35,.18)+.035*bell(t,.65,.15))
        rx*=sqrt(max(.03,1-max(0,1-(-tip-d)/w)**2))
        z=h*(1.02+.22*(1-t)+.11*bell(t,.37,.17))
        x=101+x0-2.7*t
        # The hallux has a broad, flatter distal plantar pad.
        row=ellipse(sign*x,z,w*rx,h*rx,DN,.87)
        rings.append((d,row))
    return loft(rings)+' | rot(90,0,0)'


def foot_parts():
    pieces={}
    for sign,side in [(1,'L'),(-1,'R')]:
        pieces['foot_'+side]=foot(sign)
        for i in range(5):pieces[f'toe{i}_{side}']=toe(i,sign)
    return pieces


def feet(shell,parts,ankles):
    for sign,side,port in zip([1,-1],['L','R'],ankles):
        low,high=FZ.index(-47),FZ.index(49)
        rows=shell.patch(parts['foot_'+side],FN,'foot',bottom=True,
                         holes=[(low,high,2,16)])
        shell.join(rows[low][10],port)
        toes=[shell.patch(parts[f'toe{i}_{side}'],DN,'toe'+str(i),top=True)[0]
              for i in range(5)]
        right,left=(0,DN//2) if sign==1 else (DN//2,0)
        for a,b in zip(toes,toes[1:]):
            shell.web(a,b,right,left,2)
        shell.join(rows[-1][0],toes[0][DN//4])
