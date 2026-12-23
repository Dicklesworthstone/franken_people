"""Facial volumes and folds in cranial coordinates, shared by both meshes."""
from functools import lru_cache
from math import cos, hypot, sin, floor
from .engine import loft, bell, profile, stations, between
from .cranial import skull, azimuth
from .ocular import orbit
from .oral import lip_line
from .planes import sculpt

# A transverse family through the columella, tip, dorsum and glabella.
# Distances along the facial plane and elevations above it. Carry each
# ala into the tip in the same section so the domes meet tangentially.
RADII=(0,4,8,11,14,17,20,24,29)
BRIDGE=[
    (1631,0,0,0,0,0,0,0,0,0),
    (1635,.76,.34,.09,.31,.33,.07,0,0,0),
    (1637,2.38,1.26,.47,1.23,1.14,.19,0,0,0),
    (1639,6.31,3.41,1.76,3.16,3.61,.92,-.22,0,0),
    (1642,12.86,9.14,5.21,6.48,7.19,4.33,.17,.09,0),
    (1644,17.36,14.83,8.84,8.76,10.62,6.84,.31,.14,0),
    (1647,20.37,19.45,14.27,10.26,11.45,6.51,.57,.24,0),
    (1650,21.76,20.81,16.13,11.28,9.4,5.24,.77,.26,0),
    (1654,20.97,19.18,13.87,9.30,6.18,3.09,.68,.29,0),
    (1662,17.15,15.36,11.23,7.97,5.14,2.87,.91,.22,0),
    (1673,12.34,10.61,7.13,4.61,2.74,1.34,.35,0,0),
    (1683,8.13,6.41,3.36,1.59,.54,.19,0,0,0),
    (1691,5.47,4.29,2.14,1.06,.43,.08,0,0,0),
    (1700,4.74,4.12,2.78,1.86,1.15,.52,.21,.07,0),
    (1713,1.02,.92,.69,.48,.34,.21,.13,.04,0),
    (1724,0,0,0,0,0,0,0,0,0)]
NZ=stations((1566,1.4),(1595,1.1),(1606,.36),(1627,.68),(1637,.39),
            (1659,.97),(1677,.38),(1702,.9),(1715,2.1),(1778,1.43),(1797,.66),(1800,0))
# Keep the turn under the chin and the lower lip resolved even where
# the adult fit stretches the anterior neck into the jaw.
CLOSE=stations((1490,3.9),(1554,1.75),(1568,.76),(1589,.9),(1604,.37),
       (1616.95,.09),(1618.75,.09),(1620.55,.37),(1626,.72),
       (1638,.48),(1658,1.06),(1675,.47),(1681,.238),(1694,.46),(1702,1.18),(1723,2.36),(1779,1.4),
       (1797,.8),(1799.5,.5),(1800,0))
N=384


def mouth(x,z):
    r=hypot(x,1.56)
    seam=lip_line(x)
    d=z-seam
    w=between(r,31.4,10.5)**.71
    # Upper tubercle turns over at the fissure. The lower lip has
    # two pads and a deeper central labiomental sulcus.
    bow=2.18+.53*bell(r,7.4,4.5)-.41*bell(x,0,2)
    upper=(3.23+1.08*bell(x,0,4.4))*bell(d,(bow+.53)*w,2.31+1.73*w)
    lower=(5.91+.64*bell(r,7.1,6.1))*bell(d,-4.29*w,4.26+1.06*w)
    # The line between the lips ends where they do.
    fissure=(3.21+1.57*between(r,10,23))*bell(d,.12,.93)*between(r,27.3,22.6)
    groove=1.56*bell(d,-12.03+.0052*r*r,4.68)
    philtrum=bell(z,1630.75,7.59)*(.63*bell(r,4.47+.06*(1626-z),2.96)-.78*bell(x,0,3.))
    # A shallow round dimple takes over from the line at each corner.
    corner=.62*bell(r,25.7,3.1)*bell(d,-.5,3.1)
    # The skin of the upper lip leans forward from the base of the nose to the red margin.
    slope=2.1*bell(d,8.4,3.9)*between(r,28.,12.)
    # The lower lip rolls in towards the line, swells below it and eases into the fold of the chin.
    roll=(.95*bell(d,-4.6,2.4)-bell(d,-1.,1.6)+.95*bell(d,-10.6,2.7))*between(r,24.,9.)
    lower_arch=1.4*bell(d,-4.-.22*(r-25),4.87)*bell(r,25.8,6.96)
    fold=.74*bell(d,1.19,1.32)*bell(r,1.1,4.27)
    muzzle=2.09*bell(d,7.6,12.47)*bell(r,20.25,13.18)
    return (upper+lower-fissure-groove+fold)*w+philtrum-corner+lower_arch+muzzle+slope+roll


@lru_cache(maxsize=2048)
def dorsum(z):
    # Fair both directions of the control net before cutting the nares.
    rows=[profile(BRIDGE,z+c*1.55) for c in (-2,-1,0,1,2)]
    row=[(a+4*b+6*c+4*d+e)/16 for a,b,c,d,e in zip(*rows,strict=True)]
    ramp=[(-4,row[1]),*zip(RADII,row,strict=True),(32,0)]
    return [profile(ramp,abs(i)*2.4)[0] for i in range(-1,16)]


def nose(x,z):
    if abs(x)>31 or not 1627<z<1728:return 0
    z-=1.47*bell(z,1639.,13.25)
    r=abs(x-.54*bell(z,1652,16)+.46*bell(z,1676,16))
    side=2*between(x,-4,4)-1
    k=floor(r/2.4)
    t=r/2.4-k
    a,b,c,d=dorsum(z)[k:k+4]
    section=(a*(1-t)**3+b*(4-6*t*t+3*t**3)+c*(1+3*t+3*t*t-3*t**3)+d*t**3)/6
    wall=bell(r,20.41+.17*(1645-z),2.22)*bell(z,1646.,6.1)
    cap=bell(r,3.34,5.7)*bell(z,1651.,6.13)
    crest=bell(r,14.92,4.32)*bell(z,1644.51-.3*side,4.42)
    alar=bell(r,11.21+.42*(1650-z),1.84)*bell(z,1650.,3.62)
    return section-1.32*wall+1.12*cap+2.61*crest-.61*alar


def face(x,z,y,inspection=False):
    r=hypot(x,3.08)
    # The cheekbone travels backwards towards the temple. A shallower
    # pad continues down and medially towards the side of the nose.
    arch=bell(z,1650+.42*r,16.3)
    hollow=bell(z,1628+.54*(r-40),16.25)
    cheek=(10.36*bell(r,47.7,20.8)*arch+13.42*bell(r,30.,21.8)*bell(z,1657.2,22.4)
           -1.07*bell(r,44.6,14.)*hollow
           -1.28*bell(r,26.9,15.1)*bell(z,1679-.52*(r-21),4.2)
           +1.65*bell(r,32.1,17.)*bell(z,1677.+.012*(r-36)**2+.09*(r-36),4.1)
           -1.76*bell(r,50.,14.)*bell(z,1646.6+.29*(r-36),7.89))
    # Separate medial and lateral brow masses. Arch the upper limit
    # above the pupil and recede into the temporal plane at the tail.
    line=1697.2+3.36*bell(r,34.,14.2)+.013*x
    brow=(5.37*bell(r,21.,13.9)*bell(z,line,9.89)
          +4.71*bell(r,41.,14.7)*bell(z,line-.71,9.41)
          +2.17*bell(r,26.3,20.6)*bell(z,1721.,18.9)
          +1.82*bell(r,10.,6.2)*bell(z,1703.,13.5)
          -.51*bell(r,5.3+.14*(z-1699.)+.008*x,1.89)*bell(z,1704.,7.13))
    if 1705<z<1746:
        brow-=sum(.26*bell(z,h+.9*sin(.132*x)-.0018*r*r,1.18)*bell(r,19,22)
                  for h in [1714,1725,1735])
    orbit_depth=(3.32*bell(r,23.1,11.2)+.87*bell(r,46.2,11.6))*bell(z,1690.,8.13)
    mandible=(7.64*bell(r,9.14,18.42)*bell(z,1589.3,12.14)
              +3.32*bell(r,14.3,23.)*bell(z,1621.9,15.6)
              -1.24*bell(x,.79,3.78)*bell(z,1586.,6.13)
              -1.68*bell(r,27.9,8.7)*bell(z,1599,11.2)
              +3.11*bell(r,42.,13.2)*bell(z,1604.,17.3))
    fold=21.35+.64*(1647.-z)-.0108*(1638.-z)**2+.020*x
    smile=(.55*bell(r,fold,3.7)-2.6*bell(r,fold+6.11,10.41))*bell(z,1631.,17.96)
    smile+=.49*bell(r,34.9+.16*(z-1618),3.5)*bell(z,1610,12.91)
    smile+=.19*bell(r,32.24+.22*(z-1618),2.02)*bell(z,1614,8.37)
    y-=cheek+brow-orbit_depth+mandible+nose(x,z)+mouth(x,z)-smile
    if 1664<z<1714 and r<56:
        y=orbit(x,z,y,inspection)
    return y


def surface(a,z,inspection=False):
    x,y=skull(a,z)
    weight=between(cos(a),.08,.46)*between(z,1568,1582)*between(z,1756,1728)
    if weight:
        y+=weight*(face(x,z,y,inspection)-y)
    return sculpt(x,y,z)


def head(n=N,zs=NZ,*,inspection=False):
    angles=[azimuth(i,n) for i in range(n)]
    return loft([(z,[surface(a,z,inspection) for a in angles]) for z in zs])
