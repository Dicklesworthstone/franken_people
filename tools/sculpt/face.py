"""Sculpted facial planes, orbital transition, lips and ear landmarks in head space."""
from math import cos, sin, pi, sqrt, exp
from .engine import loft, bell, power, profile, stations, between, ellipse
from .skeleton import EYE

# The vault extends posterior to the neck. The forward transition below the
# mandible starts at the hyoid and turns sharply under the mental eminence.
HEAD = [
    (1567,53,-43,70,1.),(1570,53,-51,69,1.),(1574,53,-78,68,1.),
    (1578,53.3,-88,68,1.),(1585,54,-93,68,1.),(1591,55,-94,68,.99),
    (1599,57,-91,70,.98),(1609,60,-94,74,.96),(1620,63,-94,79,.92),
    (1634,64,-92,85,.90),(1649,66,-90,91,.85),(1664,69,-88,95,.81),
    (1677,70,-87,98,.81),(1692,70,-88,99,.82),(1703,71,-90,100,.86),
    (1719,74,-91,99,.90),(1741,74,-87,93,.94),(1755,70,-81,86,.95),
    (1773,60,-68,74,.98),(1784,48,-55,60,.99),
    (1793,34,-39,42,1.),(1798,18,-21,24,1.),(1800,3.7,-3.5,6.5,1.)]
# Bridge stand-off (in front of the maxilla), half width of the nasal dorsum.
BRIDGE=[(1626,0,3),(1631,3,3),(1635,9,4.8),(1638,15,6.5),(1642,26,8.5),
        (1648,29,9.6),(1655,24,8.8),(1664,19,8.1),(1675,13,8.7),
        (1684,8.5,9.9),(1694,5,11.5),(1704,0,12.8)]
NZ=stations((1567,2.3),(1594,1.3),(1604,.7),(1623,1.2),(1634,.83),
            (1655,1.4),(1673,.8),(1694,1.5),(1719,3.8),(1783,2.4),(1800,0))
N=192


def mouth(x,z):
    r=abs(x)
    horizontal=between(r,28,15)
    seam=1612.9+0.71*bell(r,6,4.2)-.42*bell(x,0,4)-.13*bell(r,22,6)-.02*x
    bow=seam+3.05+1.1*bell(r,6,4)-.15*bell(x,0,3)
    lip=(4.9*bell(z,bow,4.1)+5.35*bell(z,seam-3.9,4.4)
         -3.7*bell(z,seam,.72)-1.6*bell(z,seam-10.8,2.7))
    philtrum=bell(z,1625,6.8)*(1.62*bell(r,4.7,2.45)-.65*bell(x,0,2.9))
    corners=1.8*bell(r,26.1,2.9)*bell(z,seam,2.7)
    return lip*horizontal+philtrum-corners


def orbit(x,z,y):
    r=abs(x)
    u=r-EYE[0]
    v=z-EYE[2]-.067*u-.32*sin(x*.061)
    # Superior lid peak is slightly medial. The inner canthus sits below
    # the outer. Lid margins curve around the eye instead of flattening it.
    taper=max(0.,1-(u/13.7)**2)
    upper=6.0*taper**.69-.055*u*taper
    lower=-4.45*taper**.70-.045*u*taper
    edge=max(v-upper,lower-v,abs(u)-13.)
    sphere=1-(u/13.7)**2-((z-EYE[2])/12.3)**2
    globe=EYE[1]-12.25*sqrt(max(0.,sphere))
    fold=(0.98*bell(v,upper+4.5,1.12)-.65*bell(v,lower-2.8,2.))
    lid=globe-1.08-.35*bell(edge,.4,1.4)+fold
    dip=4.6*between(edge,1.17,-1.1)+1.2*bell(v,lower-5.2,1.3)
    w=between(edge,7.8,1.4)*between(abs(u),16,12.4)
    return y*(1-w)+(lid+dip)*w


def face(x,z,y):
    r=abs(x)
    # Cheek and temporal planes, infraorbital hollow, chin pad and buccal fat.
    cheek=(8.4*bell(r,39,21)*bell(z,1658+.18*r,23)
           +3.4*bell(r,22,19)*bell(z,1654,19)
           -4.2*bell(r,47,13)*bell(z,1631,22)
           -2.6*bell(r,30,14)*bell(z,1670,5.7))
    orbital=(4.0*bell(r,28,24)*bell(z,1697+3.4*bell(r,43,11),7.5)
             -3.8*bell(r,34,21)*bell(z,1684,12)
             -3.7*bell(r,62,10)*bell(z,1690,27))
    jaw=(3.2*bell(r,9,17)*bell(z,1588,8)+
         3.8*bell(r,4,25)*bell(z,1625,16)-
         4.6*bell(r,35,15)*bell(z,1588,17))
    nose,width=profile(BRIDGE,z)
    ala=bell(r,13.9,5.7)*bell(z,1640.8,6.15)
    pit=bell(r,9.7,3.95)*bell(z,1637.4+.19*(r-10),1.82)
    bridge=(nose*bell(x,0,width)+12.6*ala-6.8*pit+
            2.65*bell(r,7.8,7.9)*bell(z,1645,6.9)
            -1.52*bell(r,18.9,2)*bell(z,1640,6))
    sulcus=1.24*bell(r,20.3+(1638.-z)*.35,2.6)*bell(z,1623,18)
    y-=cheek+orbital+jaw+bridge+mouth(x,z)-sulcus
    if 1660<z<1708 and r<55:
        y=orbit(x,z,y)
    return y


def head():
    rings=[]
    for z in NZ:
        width,front,back,e=profile(HEAD,z)
        row=[]
        for i in range(N):
            # Give two thirds of the circumference's samples to the face.
            t=i/N
            a=-pi + (pi*.5*t*6 if t<1/6 else
                    pi*.5+(t-1/6)*1.5*pi if t<=5/6 else
                    1.5*pi+(t-5/6)*3*pi)
            # Measured from anterior through the left temporal region.
            x=sin(a)*width
            v=-cos(a)
            if v<0:
                # Broad cheek cross sections, narrowing toward the chin.
                y=(front+back)*.5 - (back-front)*.5*power(-v,2*e-1)
                weight=between(-v,.03,.45)*between(z,1567,1579)
                y+=weight*(face(x,z,y)-y)
            else:
                y=(front+back)*.5+v*(back-front)*.5
            # Turn the mandibular rim under the cheek, rising toward the ear.
            weight=between(-v,0.04,.44)
            angle=1593-.58*(y+38)
            x*=1.-.235*weight*between(z,angle+6,angle-18)*between(z,1567,1578)
            x*=1.-.06*between(z,1620,1573)*bell(y,1,36)
            y+=weight*bell(z,1583,18)*between(abs(x),16,43)*7.6
            row.append((x,y))
        rings.append((z,row))
    return loft(rings)


def attach_head(shell,parts,port):
    skull=shell.patch(parts['head'],N,'skull',top=True)
    shell.join(skull[0][0],port)
