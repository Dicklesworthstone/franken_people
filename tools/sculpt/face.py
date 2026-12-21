"""Sculta facial planes in cranial coordinates. Use the same relief at both resolutions."""
from math import cos, sin, pi
from functools import lru_cache
from .engine import loft, bell, profile, stations, between
from .cranial import skull, azimuth
from .ocular import orbit

# Angle of the columella, tip and taper towards the glabella.
BRIDGE=[(1625,0,3),(1631,1.4,3),(1634,6.75,4),(1637,12,6.2),
        (1642,21.9,9.5),(1647,23.2,10.3),(1655,19.25,8.9),(1668,14.6,8.4),
        (1678,11.2,9.6),(1686,7.3,10.5),(1696,3.4,11.3),(1709,0,12.6)]
NZ=stations((1567,2.3),(1594,1.3),(1604,.7),(1623,1.2),(1634,.83),
            (1655,1.4),(1673,.8),(1694,1.5),(1719,3.8),(1783,2.4),(1800,0))
CLOSE=stations((1490,3.9),(1554,1.75),(1589,1.17),(1603,.37),(1625,.72),
       (1633,.48),(1653,1.06),(1670,.42),(1697,1.18),(1723,2.36),(1779,1.4),
       (1797,.8),(1799.5,.5),(1800,0))
N=192


def lip_line(x):
    r=abs(x)
    return 1613.65+.71*bell(r,6.3,4.9)-.33*bell(x,0,4)+.53*bell(r,24,6)-.022*x


def mouth(x,z):
    r=abs(x)
    w=between(r,27.4,12.1)
    seam=lip_line(x)
    bow=seam+3.12+1.03*bell(r,6.4,4.7)-.26*bell(x,0,2)
    lip=(4.05*bell(z,bow,4.25)+5.07*bell(z,seam-4.25,4.8)
         -2.84*bell(z,seam,.84)-.96*bell(z,seam-11.8,3.25))
    middle=.67*bell(z,seam-1.27,2.4)*bell(x,0,4.)
    philtrum=bell(z,1626,7.5)*(1.24*bell(r,4.57,2.88)-.62*bell(x,0,2.98))
    corners=1.65*bell(r,26.1,3.55)*bell(z,seam,2.7)
    return lip*w+middle+philtrum-corners


@lru_cache(maxsize=2048)
def dorsum(z):
    return profile(BRIDGE,z)


def nose(x,z):
    u=x-.72*bell(z,1652,18)+.43*bell(z,1677,13)
    r=abs(u)
    height,width=dorsum(z)
    if not height:return 0
    side=1 if x>0 else -1
    ala=bell(r,13.5,5.12)*bell(z,1640.7-.25*side,6.05)
    # Oblique nostril sill, alar crease and paired domes of the tip.
    pit=bell(r,9.8,3.43)*bell(z,1636.75+.38*(r-10)-.21*side,1.96)
    wall=bell(r,18+.17*(1639-z),2.44)*bell(z,1640,6.41)
    return (height*bell(u,0,width)+10.25*ala-7.92*pit-1.25*wall+
            2.74*bell(r,5.9,5.76)*bell(z,1644.5,6.27)+
            1.45*bell(r,8.1,6.4)*bell(z,1659,17.66))


def face(x,z,y):
    r=abs(x)
    # Cheek and temporal planes, infraorbital hollow, chin pad and buccal fat.
    cheek=(6.7*bell(r,41,21.5)*bell(z,1654+.22*r,19.8)
           +3.2*bell(r,22,19)*bell(z,1650,19)
           -1.7*bell(r,48,15.4)*bell(z,1625,24.6)
           -1.86*bell(r,27,16)*bell(z,1662+.27*r,4.56))
    orbital=(4.7*bell(r,26.4,23.3)*bell(z,1697+3.6*bell(r,42,13.05)-.018*x,7.1)
             -3.11*bell(r,34,21)*bell(z,1685,11.87)
             -2.24*bell(r,60,9)*bell(z,1690,25.5))
    jaw=(2.47*bell(r,5,19)*bell(z,1588,10.7)+
         2.92*bell(r,6,24)*bell(z,1623,16)-
         1.65*bell(r,33,15)*bell(z,1591,16))
    sulcus=1.04*bell(r,20.3+(1638.-z)*.40,2.83)*bell(z,1626,14.1)
    y-=cheek+orbital+jaw+nose(x,z)+mouth(x,z)-sulcus
    if 1660<z<1708 and r<55:
        y=orbit(x,z,y)
    return y


def surface(a,z):
    x,y=skull(a,z)
    weight=between(cos(a),.08,.49)*between(z,1568,1584)*between(z,1750,1715)
    if weight:
        y+=weight*(face(x,z,y)-y)
    return x,y


def head(n=N,zs=NZ):
    angles=[azimuth(i,n) for i in range(n)]
    return loft([(z,[surface(a,z) for a in angles]) for z in zs])


def attach_head(shell,parts,port):
    skull=shell.patch(parts['head'],N,'skull',top=True)
    shell.join(skull[0][0],port)
