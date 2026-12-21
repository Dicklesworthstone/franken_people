"""Smooth asymmetric sections through the neck, mandible and cranial vault (mm)."""
from functools import lru_cache
from math import sin, cos, pi, sqrt
from .engine import between, bell, profile

# z, half-width, front (before maxilla/nose/lip relief), back, point of
# maximum breadth, anterior flattening. Sparse upper rows describe the dome.
CRANIUM = (
    (1490,179.,-65,85,10,.025),(1506,161,-54,79,12,.02),
    (1523,105,-44,74,15,.025),(1544,63,-41,71,15,.015),
    (1555,56,-40,70,15,.017),(1567,53,-41,70,15,.02),
    (1574,52,-42,70.5,14,.025),(1585,51,-42,71,12,.10),
    (1596,52.4,-42,73,9,.145),(1611,58.2,-41,77,7,.19),
    (1629,62.2,-40,84,5,.21),(1645,64.7,-38,91.6,7,.23),
    (1662,68.8,-36,99,11,.28),(1674,70.0,-36,103,13,.260),
    (1690,70.3,-36,105.5,15,.195),(1705,72.4,-36,106,16,.23),
    (1720,74.4,-36,104.4,16,.213),(1734,74.4,-36,100.5,15,.18),
    (1751,70.8,-35,92.6,15,.155),(1765,64.4,-34,82.4,15,.115),
    (1779,52.0,-30,69.,15,.065),(1788,40.5,-25,56,14,.037),
    (1794,29.1,-16,44.5,14,.02),(1798,16.,-3,31.,14,.01),
    (1799.6,7.2,6.3,21.7,14,.003),(1800,2.,12,16,14,.001))
FRONT=(
    (1555,-40.),(1564,-42),(1568,-52),(1571,-64),
    (1574,-76),(1578,-82.4),(1585,-86.8),(1592,-87.4),
    (1601,-86.3),(1612,-89.8),(1624,-90.9),(1637,-89.9),
    (1655,-87.7),(1672,-86.2),(1683,-85.4),(1696,-89.3),
    (1705,-92.5),(1718,-93.6),(1734,-90.1),(1751,-82.3),
    (1765,-70.8),(1779,-54.3),(1788,-39.6),(1794,-23.5),
    (1798,-7.4),(1799.6,4.3),(1800,11.5))


@lru_cache(maxsize=4096)
def dimensions(z):
    """Convolve before adding local detail to avoid visible horizontal ridges."""
    w=5.4*between(z,1799,1776)*between(z,1565,1593)+.78*between(z,1798,1791)
    c=[0.]*7
    for t,wt in ((-1.5,1),(-1,6),(-.5,15),(0,20),(.5,15),(1,6),(1.5,1)):
        h=z+t*w
        values=list(profile(CRANIUM,h))+list(profile(FRONT,h))
        for j,k in enumerate(values):c[j]+=k*wt/64
    return c[:6]


def skull(a,z):
    """Section angle is signed from anterior, positive toward anatomical left."""
    width,throat,back,axis,k,front=dimensions(z)
    v=cos(a)
    x=width*sin(a)
    if z<1567:
        # Sternocleidomastoid and clavicular transition.
        tendon=4*bell(abs(x),22+.38*(z-1480),8)*bell(z,1529,59)
        throat-=tendon*between(z,1567,1551)
    if v<0:
        y=axis-(back-axis)*v
        x*=1+(.047*bell(z,1688,72)+.028*bell(z,1592,33))*v*(1+v)
    else:
        # Mandibular width lags the projecting tip of the chin. Even at
        # midline the cervical column is continuous below the mandible.
        l=v*(1+k*(1-v*v))
        line=1567.5+33*(1-v**1.4)
        outside=between(z,line-7,line+14)
        factor=between(z,1555,1569)
        f=throat+(front-throat)*factor
        f+=(throat-f)*(1-outside)*(1-bell(a,0,.52))
        y=axis-(axis-f)*l
        side=bell(abs(x),43,20)
        y+=5.5*side*bell(z,1591,24)*between(v,.04,.66)
        x*=1.-.065*bell(z,1582+20*(1-v),11)*bell(a,0,1.12)
    # Silhouette below the mandibular angle, masseter, temporal hollow.
    x*=1+(.031*bell(z,1612,16)-.030*bell(z,1690,25))*bell(y,-15,36)
    x+=(1.04*bell(z,1660,35)-.72*bell(z,1607,24))*bell(y,-17,64)
    return x,y


def azimuth(i,n):
    t=i/n
    # Concentrate sections on the face, retain regular occipital samples.
    return -pi + (3*pi*t if t<1/6 else
                  pi*.5+(t-1/6)*1.5*pi if t<=5/6 else
                  1.5*pi+(t-5/6)*3*pi)
