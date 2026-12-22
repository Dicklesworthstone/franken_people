"""Original upper limbs, digit webs, heels, arches and toes."""
from math import sin,cos,pi,sqrt
from .engine import stations, loft, bell, profile, between, power, sheet
from .skeleton import DIGITS, WRIST, RAYS, THUMB, hand_point, finger_point

# Axial offset from ground, transverse centre, sagittal centre, half widths.
ARM = [
    (844,443,-17,14.5,42),(861,438,-17,16.4,44),(886,433,-16,19.8,41),
    (911,427,-14,19,33),(925,425,-14,18.5,30),(947,416,-12,21,31),
    (980,402,-9,24,34),(1022,386,-5,29,38),(1068,367,1,38,44),
    (1115,347,6,44,47),(1149,332,8,42,43),(1179,320,10,39,40),
    (1199,310,9,39,40),(1232,294,6,43,46),(1279,274,4,49,54),
    (1315,257,4,51,55),(1345,245,4,52,54),(1375,234,3,55,56)
]
AZ = stations((844,1.7),(854,1.8),(904,1.8),(948,6),(1165,4),(1214,7),(1329,0))
AN=80
DN=48
FN=60


def palm(y,z):
    """Depth of the two surfaces of the metacarpal fan, in mm."""
    t=between(z,924,843)
    dorsal=0
    for j,(offset,base,_) in enumerate(RAYS):
        line=offset*(.54+.46*t)
        knuckle=WRIST[2]-base+12
        dorsal+=3.08*bell(y,offset,8.25)*bell(z,knuckle,12.9)
        dorsal+=1.34*bell(y,line,3.31)*bell(z,884.,33.8)
        if j:
            dorsal-=1.31*bell(y,line-10.,5.17)*bell(z,852.,17.3)
    dorsal+=2.28*bell(y,19.,8.)*bell(z,918.,9.4)
    thenar=6.72*bell(y,-17.+.27*(z-885.),14.4)*bell(z,887.,24.)
    outer=4.75*bell(y,22.,14.8)*bell(z,877.,31.9)
    cup=-4.71*bell(y,1.,17.7)*bell(z,872.,19.)
    pads=2.92*bell(z,851.+.065*y,9.5)*bell(y,0.,36.)
    line=1.43*bell(z,865.-.17*y+.003*y*y,1.88)*bell(y,9.,24.)
    line+=1.31*bell(y,-5.-.22*(z-880.)-.009*(z-880.)**2,2.1)*bell(z,885.,19.)
    line+=.89*bell(z,913.+.18*y,2.2)*bell(y,3.,23.)
    return dorsal,thenar+outer+cup+pads-line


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
            if z<956:
                x-=sign*between(z,925,862)*(3.7*v*v+1.1*max(v,0))
                dorsal,volar=palm(y-y0,z)
                x+=sign*(dorsal if s>0 else -volar)*s*s*between(z,956,920)
            row.append((x,y))
        rings.append((z,row))
    return loft(rings)


# Each row has a lateral, anterior/posterior and medial (x,z) guide
# followed by anterior and posterior depth. The inner guide ends at the
# axillary fold. Only the outer arc climbs over the shoulder.
SHOULDER=[
    (0,302,1337,249,1335,199,1331,55,56),
    (4,300,1365,243,1353,197,1337,60,62),
    (9,296,1401,233,1374,195,1341,67,69),
    (15,284,1442,220,1397,192,1345,73,76),
    (20,265,1477,203,1412,190,1346,77,81),
    (25,233,1501,185,1420,188,1346,79,82),
    (30,185,1513,164,1425,186,1345,78,82),
]
PLY=.04


def deltoid(sign):
    grid=[]
    for t in range(SHOULDER[-1][0]+1):
        xo,zo,xm,zm,xi,zi,anterior,posterior=profile(SHOULDER,t)
        for j in range(AN):
            a=2*pi*j/AN
            u,v=sign*cos(a),sin(a)
            x=xm+.5*u*((xo-xi)+u*(xo+xi-2*xm))
            z=zm+.5*u*((zo-zi)+u*(zo+zi-2*zm))
            y=4+v*(anterior if v<0 else posterior)
            grid.append((sign*x,y,z))
    return sheet(grid,AN,PLY)


def nail(d,k,transverse,dorsal,length):
    """Dorsal relief of a nail, its paired folds and distal margin.

    The plate and pulp share the same closed skin. d runs proximally
    from the tip, k is the local transverse radius.
    """
    if dorsal<=0 or d>k*(length+.5):return 0.
    a=abs(transverse)
    t=d/k
    edge=.61+.046*bell(t,.68,.44)-.16*between(t,1.1,length)
    distal=.19+.36*a*a
    proximal=length-.57*a*a
    width=between(a,edge+.12,edge-.085)
    extent=between(t,distal-.09,distal+.08)*between(t,proximal+.10,proximal-.07)
    plate=(.112+.11*a*a-.071*between(t,.48,1.1))*extent*width
    fold=(.059*bell(a,edge+.125,.099)-.061*bell(a,edge,.078))*extent
    cuticle=(.054*bell(t,proximal+.095,.10)-.055*bell(t,proximal,.059))*width
    free=.078*bell(t,distal,.061)*width
    return k*dorsal*between(t,0.,.16)*(plate+fold+cuticle-free)


def digit(i, sign):
    n=DN
    k=[12.4,10.0,10.1,9.45,8.25][i]
    base=finger_point(i,0)
    end=finger_point(i,1)
    limit=857 if i==0 else 834
    rings=[]
    for z in stations((end[2],.52),(end[2]+19,1.32),(limit,0)):
        t=(z-base[2])/(end[2]-base[2])
        x0,y0,_=finger_point(i,t)
        if i==0:
            x0-=between(z,829,864)*3
            y0-=between(z,829,861)*7
        d=z-end[2]
        # Each phalanx narrows between its joints.
        near,far=THUMB[1:3] if i==0 else (.48,.76)
        f=(1-.178*t-.067*bell(t,.26,.13)+.049*bell(t,near-.01,.075)
           -.061*bell(t,(near+far)/2,.11)+.037*bell(t,far-.003,.051))
        f*=sqrt(max(.015,1-max(0,1-d/(.87*k))**2))
        row=[]
        for j in range(n):
            a=2*pi*j/n
            u,v=cos(a),sin(a)
            # Turn the thumb plate toward the radial border. The other
            # nails face out from the back of the hand.
            c,s=(.28,-.96) if i==0 else (1.,0.)
            outward=sign*u*c+v*s
            across=-sign*u*s+v*c
            plate=nail(d,k,across,outward,1.51 if i else 1.32)
            knuckle=crease=0.
            for joint,width in ((near,.075),(far,.047)):
                q=t-joint
                knuckle+=1.35*bell(q,-.008,width)*bell(across,0.,.68)
                knuckle-=.63*bell(q,.022+.014*across**2,.014)
                crease+=1.37*bell(q,.018*across**2,.019)
                crease+=.57*bell(q,.036+.018*across**2,.017)
            pad=(1.03*bell(t,.32,.14)+.94*bell(t,(near+far)/2,.09)
                 +1.37*bell(d,.81*k,.58*k))*between(d,0.,.45*k)
            relief=(knuckle*max(0,outward)**2-(pad-crease)*min(0,outward)**2+plate)
            x=sign*x0+u*k*f+sign*c*relief
            y=y0+v*k*.924*f+s*relief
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
        thumb_port=round(AN*(.65 if sign==1 else .85))
        half=AN//10
        low,high=AZ.index(854),AZ.index(904)
        tube=shell.patch(parts['arm_'+side],AN,'arm',holes=[(low,high,thumb_port-half,2*half)])
        cap=shell.band(parts['shoulder_'+side],AN,'arm',PLY)
        shell.join(cap[-1][0],port)
        shell.join(tube[-1][0],cap[0][0])
        rows=[shell.patch(parts[f'digit{i}_{side}'],DN,'digit'+str(i),bottom=True)[-1]
              for i in range(5)]
        shell.join(rows[0][0],tube[high][thumb_port])
        for a,b in zip(rows[1:],rows[2:]):
            shell.web(a,b,DN//4,DN*3//4,DN//8)
        shell.join(tube[0][0],rows[1][0])

# Station toward toes, lateral offset, width radius, sole and dorsum.
FOOT = [
    (-67,-3,4,28,39),(-63,-3,13,15,55),(-56,-3,22,7,68),
    (-48,-3,27,2,73),(-34,-2,31,0,79),(-17,-2,34,0,87),
    (5,0,35,1,93),(26,1,36,3,87),(51,3,37,4,79),
    (70,4,41,2,68),(91,5,46,0,55),(112,4,51,0,46),
    (129,2,52,0,40),(138,1,51,0,37)
]
FZ=stations((-67,2.2),(-47,3),(49,2.6),(117,1.8),(138,0))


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
            if v>0:
                h-=7*bell(d,102,37)*between(u*sign,-.3,1)
                # The extensor fan spreads over the instep, between
                # the ankle and the five differently placed toe roots.
                r=sign*x-101
                for k,(toe_x,ball,_) in enumerate(DIGITS):
                    line=toe_x*(.43+.57*between(d,37,129))
                    tendon=(2.63 if not k else 1.87)*bell(r,line,4.8)*bell(d,92.,43.)
                    mound=3.4*bell(r,toe_x,11.)*bell(d,-ball,14.)
                    h+=(tendon+mound)*v**1.5
                h-=1.54*bell(d,136.-.16*r,3.2)*between(d,117,130)*v
            # Carry the two ankle prominences across the rim of the foot
            # loft. The lateral one sits lower and farther back. Preserve
            # the sole and leave the front of the flexion crease mobile.
            outer=4.31*bell(d,-16.,15.7)*bell(h,66.,18.3)
            inner=2.76*bell(d,-3.,17.)*bell(h,77.,22.)
            x+=sign*(outer*between(sign*u,.46,.9)-inner*between(sign*u,-.46,-.9))
            row.append((x,h))
        rings.append((d,row))
    return loft(rings)+' | rot(90,0,0)'


def toe(i,sign):
    x0,_,tip=DIGITS[i]
    root=[154,155,152,148,143][i]
    length=-tip-root
    w=[13.3,10.,8.65,7.34,6.54][i]
    h=[15.4,11.8,10.7,9.8,8.7][i]
    rings=[]
    for d in stations((root,1.45),(-tip-1.45*w,.48),(-tip,0)):
        t=(d-root)/length
        rx=1-.091*bell(t,.28,.18)+.049*bell(t,.62,.15)
        run=-tip-d
        rx*=sqrt(max(.018,1-max(0,1-run/(.87*w))**2))
        z=h*(1.025+.20*(1-t)+.11*bell(t,.37,.17))
        # Use one longitudinal coordinate across the fan. Normalizing
        # separately by toe length makes the short toes cross their
        # neighbours before they reach the distal pad.
        x=101+x0-2.4*between(d,143,196)
        # The hallux has a broad, flatter distal plantar pad.
        row=[]
        for j in range(DN):
            a=2*pi*j/DN
            u,v=cos(a),sin(a)
            pad=h*rx*power(v,.81)
            crease=.82*bell(t,.4+.03*u*u,.033)
            ridge=1.42*bell(t,.31,.108)
            # Fade relief into a convex terminal cap as the ring closes.
            dorsal=(ridge-crease-h*.11*between(t,.39,.84))*max(v,0)**2*between(run,0.,.76*w)
            plate=nail(run,w,u,v,1.22 if not i else .97)
            row.append((sign*x+w*rx*power(u,.89),z+pad+dorsal+plate))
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
                         holes=[(low,high,FN//20,2*FN//5)])
        shell.join(rows[low][FN//4],port)
        toes=[shell.patch(parts[f'toe{i}_{side}'],DN,'toe'+str(i),top=True)[0]
              for i in range(5)]
        right,left=(0,DN//2) if sign==1 else (DN//2,0)
        for a,b in zip(toes,toes[1:]):
            shell.web(a,b,right,left,DN//8)
        shell.join(rows[-1][0],toes[0][DN//4])
