"""Trunk and legs. Each transverse station has its own anterior and posterior contour."""
from math import cos, sin, pi
from .engine import bell, between, power, profile, stations, loft

# Height, half width, anterior and posterior limits, superellipse exponent.
TRUNK = [
    (867,176,-91,120,.91),(894,181,-99,128,.89),(933,183,-108,120,.88),
    (971,178,-111,111,.90),(1013,170,-109,104,.95),(1050,164,-107,96,.96),
    (1092,157,-109,93,.94),(1133,154,-111,94,.94),(1175,157,-113,97,.94),
    (1227,166,-113,106,.96),(1270,175,-117,116,.95),(1310,182,-120,123,.95),
    (1358,185,-121,122,.90),(1396,187,-115,115,.87),(1437,188,-100,103,.88),
    (1472,185,-79,90,.89),(1498,175,-61,83,.89),(1510,154,-52,77,.92),
    (1523,101,-43,73,.95),(1544,63,-41,71,.98),
    (1565,54,-41,70,1.0),(1590,53,-43,70,1.)
]
CHEST_N=160
WAIST=1133
CHEST_Z = stations((867,7),(1013,8),(1133,5.5),(1344,5),(1506,4),(1546,4),(1564,0))
# The rib cage, pectoral margin, armpits and trapezius have different contours.
def trunk():
    rings=[]
    for z in CHEST_Z:
        half,front,back,e=profile(TRUNK,z)
        section=[]
        for i in range(CHEST_N):
            theta=2*pi*i/CHEST_N
            u=cos(theta)
            v=sin(theta)
            x=half*power(u,e)
            r=abs(x)
            y=(front+back)*.5+(back-front)*.5*power(v,e)
            if v<0:
                # Rectus columns with tendon inscriptions and central raphe.
                rectus=bell(r,37,31)*bell(z,1175,129)
                belly=4.9*rectus-1.8*bell(r,0,9)*bell(z,1175,151)
                for level in (1107,1171,1235):
                    belly-=1.9*rectus*bell(z,level-.0012*x*x,6)
                belly-=4.5*bell(r,0,7)*bell(z,1110,7)
                line=1309+.0016*(r-72)**2
                chest=(13*bell(r,76,75)*bell(z,1360,77)*between(z,line-10,line+18)
                       -3*bell(z,line,7)*bell(r,77,62)-5.2*bell(r,0,14)*bell(z,1360,74))
                clav=4.9*bell(z,1467-14*bell(r,45,36),8)*bell(r,87,63)
                tendon=4*bell(r,22+.38*(z-1480),7)*bell(z,1521,57)
                y-=(belly+chest+clav+tendon)*(-v)**.66
            else:
                furrow=(5.8*bell(r,0,18)*bell(z,1230,288)+
                        23*bell(r,0,16)*bell(z,879,64))
                backform=(10*bell(r,94,54)*bell(z,902,73)+
                          8*bell(r,83,55)*bell(z,1389,77)+
                          6*bell(r,41,28)*bell(z,1185,168))
                y+=(backform-furrow)*v
            x*=1-.026*bell(z,1096,40)*bell(y,59,38)
            section.append((x,y))
        rings.append((z,section))
    return loft(rings)


# Height, lateral centre, sagittal centre, transverse and sagittal radii.
LEG=[
    (95,101,8,32,40),(122,101,11,33,39),(154,101,12,35,41),(192,101,14,39,44),
    (233,100,17,44,48),(276,99,19,50,54),(321,99,18,56,59),
    (354,98,14,57,59),(385,97,8,54,57),(421,96,-1,49,53),
    (453,96,-9,49,52),(482,96,-10,51,54),(504,96,-10,53,56),
    (529,96,-11,54,55),(557,96,-12,57,57),(600,96,-12,64,62),
    (652,96,-11,71,69),(702,96,-10,77,76),(756,96,-8,82,83),
    (799,95,-2,86,90),(826,94,1,87,94),(850,93,5,90,99)
]
LEG_Z=stations((95,7),(350,7),(440,3.5),(568,7),(795,5),(850,0))
LEG_N=96


def leg(sign):
    rings=[]
    for z in LEG_Z:
        center,cy,rx,ry=profile(LEG,z)
        row=[]
        for i in range(LEG_N):
            a=2*pi*i/LEG_N
            u,v=cos(a),sin(a)
            # Medial vastus over the distal knee, lateral sweep, patellar cap,
            # tibial ridge, asymmetrical calf heads and Achilles transition.
            f=(.084*bell(z,558,42)*bell(u,-.63,.28)*max(0,-v)
               +.053*bell(z,679,101)*bell(u,.8,.4)*max(0,-v)
               +.055*bell(z,694,112)*bell(u,.03,.36)*max(0,-v)
               +.14*bell(z,495,33)*bell(u,0,.49)*max(0,-v)
               -.105*bell(z,499,20)*max(0,v)**2
               +.064*bell(z,333,104)*bell(u,-.27,.16)*max(0,-v)
               +.12*bell(z,305,73)*bell(u,-.48,.42)*max(0,v)
               +.065*bell(z,344,49)*bell(u,.43,.33)*max(0,v)
               +.135*bell(z,143,63)*bell(u,0,.32)*max(0,v))
            x=center+rx*u*(1+f)
            y=cy+ry*v*(1+f)
            # The back of the thigh has a broad medial mass, a longer
            # lateral belly and an outer cord which rounds the knee.
            # Leave the hollow between the two tendons at joint height.
            posterior=(7.25*bell(u,.26,.57)*bell(z,611,80)
                       +4.8*bell(u,.02,.64)*bell(z,682,88)
                       +8.5*bell(u,-.69,.49)*bell(z,698,97))
            lateral=4.4*bell(u,.91,.32)*bell(z,562,62)
            dr=(posterior*between(v,.03,.74)+lateral*between(v,-.15,.25))
            dr*=between(z,488,539)*between(z,812,742)
            # Round the upper calf below the hollow of the knee.
            cap=between(z,490.,450.)*between(z,332.,385.)
            dr+=2.1*bell(z,429.,47.)*cap*between(y,0.,31.)
            x+=u*dr
            y+=v*dr
            x+=(4.31*bell(y,16.,15.7)*bell(z,66.,18.3)*between(u,.46,.9)
                -2.76*bell(y,3.,17.)*bell(z,77.,22.)*between(u,-.46,-.9))
            # The medial seam is a saddle. Its anterior and posterior margins
            # meet the front and rear of the pelvic loft respectively.
            t=between(z,774,855)
            if u<-.2:
                x-=t*min(x-1.7,(1.0+u)*52)
            row.append((sign*x,y))
        rings.append((z,row))
    return loft(rings)


def trunk_legs(shell,solids):
    low,high=CHEST_Z.index(1344),CHEST_Z.index(1506)
    span=round(11*CHEST_N/96)
    sides=(0,CHEST_N//2)
    ports=[(low,high,i-span,span*2) for i in sides]
    rows=shell.patch(solids['trunk'],CHEST_N,'body',holes=ports)
    shell.waist=rows[CHEST_Z.index(WAIST)]
    ankles=[]
    legs=[]
    for sign,side in [(1,'L'),(-1,'R')]:
        rings=shell.patch(solids['thigh_shank_'+side],LEG_N,'leg')
        ankles.append(rings[0][0])
        legs.append(rings[-1])
    # Search in world space, independent of winding reversal on the right.
    def inside(row):
        return min(range(len(row)),key=lambda i:shell.points[row[i]][0]**2+shell.points[row[i]][1]**2)
    shell.web(legs[0],legs[1],inside(legs[0]),inside(legs[1]),LEG_N//8)
    outer=max(legs[0],key=lambda v:shell.points[v][0])
    shell.join(rows[0][0],outer)
    return rows[-1][0],ankles,[rows[high][i] for i in sides]
