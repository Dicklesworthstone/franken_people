"""Authored skeletal stations, local frames and weight fields in millimetres.

Left side first. Control names remain stable for programs using the public
pose language. Every rest point, parent, split and weight is built here.
"""
from .engine import between, mix, bell
from .oral import mandible

HEIGHT = 1800
HIP = (91, 4, 940)
KNEE = (96, -11, 501)
ANKLE = (101, 5, 76)
SHOULDER = (187, 3, 1470)
ELBOW = (319, 10, 1183)
WRIST = (423, -14, 930)
EYE = (32.1, -67.5, 1688.3)
# Mediolateral foot positions, ball and toe tip in the walking direction.
DIGITS = [(-33,-129,-196),(-7,-135,-197),(14,-132,-189),(32,-124,-179),(47,-114,-165)]
TOE_BASES = (7,9,12,15,18)
# Position relative to wrist, base knuckle distance and free finger length.
RAYS = [(-32,95,80),(-9,98,89),(13,95,84),(33,87,69)]


def hand_point(y, drop, lateral=0):
    return (WRIST[0]+0.23*drop+lateral, WRIST[1]+y-0.035*drop, WRIST[2]-drop)


def finger_point(i, t):
    if i == 0:
        return hand_point(-26-t*42,31+t*77, -9-18*t)
    y, base, length = RAYS[i-1]
    return hand_point(y+(i-2.3)*2.8*t, base+length*t, -4*t*t)


def mirror(p, sign):
    return (p[0]*sign, p[1], p[2])


def joints():
    bones = [None]*107
    def add(i, name, parent, p, q):
        if bones[i] or not -1 <= parent < i:
            raise ValueError(f'joint order {i} {name}')
        bones[i] = [name,parent,p,q]
    add(0,'pelvis',-1,(0,4,940),(0,35,1026))
    for side,s in enumerate([1,-1]):
        d = 20*side
        suffix = '.L' if s==1 else '.R'
        def put(i,n,parent,a,b):
            add(d+i,n+suffix,parent,mirror(a,s),mirror(b,s))
        put(1,'acetabulum',0,(0,4,940),HIP)
        put(2,'upperleg01',d+1,HIP,mix(HIP,KNEE,0.54))
        put(3,'upperleg02',d+2,mix(HIP,KNEE,0.54),KNEE)
        put(4,'lowerleg01',d+3,KNEE,mix(KNEE,ANKLE,0.46))
        put(5,'lowerleg02',d+4,mix(KNEE,ANKLE,0.46),ANKLE)
        put(6,'foot',d+5,ANKLE,(101,-124,28))
        k = 7
        for i,(x,y,tip) in enumerate(DIGITS):
            p, q = (101+x,y,24-i*1.4),(101+x,tip+4,14-i*1.35)
            division = [0,.56,1] if i==0 else [0,.49,.76,1]
            for j,(a,b) in enumerate(zip(division,division[1:])):
                put(k,f'toe{i+1}-{j+1}',d+(k-1 if j else 6),mix(p,q,a),mix(p,q,b))
                k+=1
    spine = [(0,35,1026),(0,28,1090),(0,17,1154),(0,30,1220),
             (0,46,1290),(0,57,1358),(0,49,1433),(0,36,1512)]
    for i,(a,b) in enumerate(zip(spine,spine[1:])):
        add(41+i,f'spine{i+1:02}',40+i if i else 0,a,b)
    for side,s in enumerate([1,-1]):
        d = 26*side
        suffix = '.L' if s==1 else '.R'
        def put(i,n,parent,a,b):
            add(d+i,n+suffix,parent,mirror(a,s),mirror(b,s))
        put(48,'clavicle',47,(14,-55,1453),(167,-7,1490))
        put(49,'glenoid',d+48,(167,-7,1490),SHOULDER)
        put(50,'upperarm01',d+49,SHOULDER,mix(SHOULDER,ELBOW,0.45))
        put(51,'upperarm02',d+50,mix(SHOULDER,ELBOW,0.45),ELBOW)
        put(52,'lowerarm01',d+51,ELBOW,mix(ELBOW,WRIST,0.52))
        put(53,'lowerarm02',d+52,mix(ELBOW,WRIST,0.52),WRIST)
        put(54,'wrist',d+53,WRIST,hand_point(0,83))
        for i in range(5):
            k=55+4*i
            div=[0,.43,.74,1] if i==0 else [0,.48,.76,1]
            for j,(a,b) in enumerate(zip(div,div[1:])):
                put(k+j,f'finger{i+1}-{j+1}',d+(k+j-1 if j else 54),
                    finger_point(i,a),finger_point(i,b))
            if i<4:
                put(k+3,f'metacarpal{i+2}',d+54,hand_point(RAYS[i][0]*.63,18),finger_point(i+1,0))
    neck = [(0,36,1512),(0,22,1545),(0,16,1581),(0,17,1618)]
    for i,(a,b) in enumerate(zip(neck,neck[1:])):
        add(100+i,f'neck{i+1:02}',99+i if i else 47,a,b)
    add(103,'head',102,neck[-1],(0,4,HEIGHT))
    add(104,'jaw',103,(0,-5,1638),(0,-86,1574))
    for side,s in enumerate([1,-1]):
        add(105+side,['eye.L','eye.R'][side],103,mirror(EYE,s),mirror((EYE[0],EYE[1]-12,EYE[2]),s))
    if not all(bones) or len(set(b[0] for b in bones))!=len(bones):
        raise ValueError('incomplete rest skeleton')
    return bones


def fade(pairs, x):
    if x<=pairs[0][0]:
        return {pairs[0][1]:1.0}
    for (a,i),(b,j) in zip(pairs,pairs[1:]):
        if x<=b:
            t=between(x,a,b)
            return {i:1.} if i==j else {i:1-t,j:t}
    return {pairs[-1][1]:1.0}


def influence(tag, p, lip=None):
    row=_influence(tag,p,lip)
    _,y,z=p
    if tag in ('leg','body') and 716<z<1020:
        # The saddle must stay behind the rotating thigh. Confine this
        # attachment to the seat itself. Extending pelvic influence down
        # the hamstrings leaves a bulge behind a deeply flexed leg.
        support=.42*between(y,51,103)*between(z,716,844)*between(z,1020,952)
        for j in (2,3,4,22,23,24):
            if j in row:
                carried=row[j]*support
                row[j]-=carried
                row[0]=row.get(0,0.)+carried
    return row


def _influence(tag,p,lip):
    x,y,z=p
    right=int(x<0)
    l,a=20*right,26*right
    if tag=='skull' or (tag=='body' and z>1532):
        # Blend the submandibular surface into neck joints before the jawline.
        # A tilted head shortens the throat and lengthens the back of the neck.
        t=z+26*between(-y,43,90)
        w=fade([(1529,100),(1558,101),(1585,102),(1610,103)],t)
        # Below the mouth, share rotation with a broader band of throat.
        # A steep front-to-back gradient pinches the underside of the chin
        # against the neck at full opening on short, broad fits. Fade back
        # to the cheek field before the mobile lip margins.
        cheek=between(-y,13,99)
        under=between(-y,-18,102)
        share=cheek+(under-cheek)*between(z,1612,1588)
        jaw=.76*between(z,1632,1599)*share*between(z,1532,1570)
        jaw=mandible(p,jaw)
        if lip is not None:
            target,fraction=lip
            jaw+=(target-jaw)*fraction
        return {**{j:u*(1-jaw) for j,u in w.items()},104:jaw}
    if tag=='body' or (tag=='leg' and z>610):
        spine=fade([(978,0),(1066,41),(1130,42),(1196,43),(1272,44),
                    (1350,45),(1408,46),(1466,47),(1529,100),
                    (1558,101),(1585,102),(1610,103)],z)
        if z<1170:
            # Let the anterior fold compress over the entire abdomen while
            # keeping the seat attached to the pelvis on the convex side.
            anterior=between(y,30,-89)
            r=82+142*anterior
            fraction=between(z,940+r,940-r)
            fraction*=1.-between(abs(x),124,4)*between(y,-50,94)*between(z,745,891)
            left=between(x,-132,132)
            row={k:v*(1-fraction) for k,v in spine.items()}
            if tag=='leg' and z<726:
                # Continue the knee flexion field to its posterior limit.
                # Ease into the shared proximal support across both thighs.
                # A single step here twists consecutive rings in turnout.
                r=61+164*between(y,-29,36)
                upper=between(z,501-r,501+r)
                proximal=between(z,610,716)
                row[4+l]=fraction*(1-upper)
                row[3+l]=fraction*upper*(1-proximal)
                fraction*=upper*proximal
            return {**row,2:left*fraction,22:(1-left)*fraction}
        clav=between(abs(x),55,176)*between(z,1344,1494)*.86
        return {**{k:v*(1-clav) for k,v in spine.items()},48+a:clav}
    if tag=='arm':
        if z<997:
            return {a+k:v for k,v in fade([(906,54),(955,53),(1130,52)],z).items()}
        d=(z-1183)*.909-(abs(x)-319)*.414
        r=48+114*between(y,26,-31)
        upper=between(d,-r,r)
        twist=between(z,1130,955)
        collar=between(z,1210,1370)*between(abs(x),278,188)
        # Reaching compresses the anterior axillary fold. Carry its
        # attachment transition along the oblique arm, over both sides
        # of the deltoid insertion. Stop before the elbow flexion band.
        h=z-.46*(abs(x)-SHOULDER[0])
        front=.61*between(y,0,-41)*between(z,1130,1250)*between(abs(x),142,193)
        collar+=front*between(abs(x),305,244)*(between(h,1130,1520)-collar)
        # The back of the shoulder crosses a much broader arc during
        # abduction. Keep the posterior transition shallow through it.
        back=.40*between(y,-5,38)*between(z,1150,1260)*between(abs(x),187,219)
        h=z-.60*(abs(x)-SHOULDER[0])
        collar+=back*between(abs(x),337,282)*(between(h,990,1660)-collar)
        return {a+48:upper*collar,a+51:upper*(1-collar),
                a+52:(1-upper)*(1-twist),a+53:(1-upper)*twist}
    if tag=='leg':
        if z<214:
            return {k+l:v for k,v in fade([(43,6),(116,5)],z).items()}
        r=61+164*between(y,-29,36)
        upper=between(z,501-r,501+r)
        return {4+l:1-upper,3+l:upper}
    if tag.startswith('digit'):
        i=int(tag[-1])
        k=55+4*i+a
        t=(z-finger_point(i,0)[2])/(finger_point(i,1)[2]-finger_point(i,0)[2])
        if i==0:
            return fade([(-.18,a+54),(.1,k),(.34,k),(.56,k+1),(.65,k+1),(.84,k+2)],t)
        # Overlap adjacent phalanx fields at the palmar crease.
        pip=between(t,.284,.658)
        dip=between(t,.606,.89)
        base=between(t,-.19,.14)
        return {a+54:1-base, k:base*(1-pip), k+1:base*pip*(1-dip), k+2:base*pip*dip}
    if tag.startswith('toe'):
        i=int(tag[-1])
        k=l+TOE_BASES[i]
        t=(y-DIGITS[i][1])/(DIGITS[i][2]-DIGITS[i][1])
        return fade([(-.16,l+6),(.21,k),(.34,k),(.63,k+1),(.68,k+1),
                     (.88,k+1 if i==0 else k+2)],t)
    if tag=='foot':
        # The plantar pad spans the flexion line. Keep its distal portion
        # with the toes as the heel rises instead of dragging all of it
        # around the ankle. The instep still follows the foot.
        pad=.44*between(-y,98,148)*between(z,28,6)
        if not pad:return {l+6:1.}
        bases=[(toe[0],j+l) for toe,j in zip(DIGITS,TOE_BASES,strict=True)]
        across=fade(bases,abs(x)-101)
        return {l+6:1.-pad,**{j:pad*w for j,w in across.items()}}
    raise ValueError('unknown skin field '+tag)
