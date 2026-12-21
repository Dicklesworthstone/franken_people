"""Oblique underside of the nose, sampled as a native Sculta sheet.

The parameters of the surrounding skull are longitude and height. At a
nostril the surface doubles back in height. Put the recess in a separate
chart and retain the longitudinal order, including across that turn.
"""
from functools import lru_cache
from math import exp, floor, hypot
from .engine import bell, between, insert_sheet, profile

# A meridian is indexed by the nominal loft station (relative to 1643
# mm). Each pair is anterior distance and actual height above that
# datum. Lateral knots are 2.5 mm apart, starting at the midline.
DATUM=1643.
SECTIONS=(
    (-10, 93.4,-10, 93.8,-10, 93.7,-10, 92.6,-10, 92.2,-10, 91.8,-10, 91.3,-10, 90.4,-10, 89,-10),
    (-7, 93.8,-7, 94,-7, 93.4,-7, 92.3,-7, 92.1,-7, 91.9,-7, 91.3,-7, 90.1,-7, 88.4,-7),
    (-5, 94.4,-5, 94.5,-5, 93.8,-5, 92.8,-5, 92.4,-5, 92.5,-5, 92.1,-5, 90.4,-5, 88,-5),
    (-3, 96.2,-4.3, 96.2,-4.1, 95.3,-3.4, 94,-3, 93.7,-2.6, 94.2,-2.7, 94.1,-3, 92.2,-3.2, 88.3,-3),
    (-1, 99.6,-4.4, 99.7,-4, 98.5,-2.4, 96.9,-1.6, 96.1,-1.1, 96.2,-1.5, 96.8,-2, 94.7,-1.9, 89,-1),
    (1, 104.5,-4.1, 104.6,-3.8, 102.8,-2.1, 100.7,-.8, 99.3,-.3, 99.2,-.8, 99.1,-1.7, 96.9,-1.1, 91.4,1),
    (2.5, 108.4,-3.1, 108.4,-2.7, 107.3,-1.6, 105.2,-.1, 103.3,.9, 102.4,1, 101.3,.5, 98.3,1.1, 93.3,2.5),
    (4, 111.1,-1.2, 111.2,-1.1, 110.4,-.5, 108.7,.7, 106.2,2.6, 103.4,3.4, 102.2,3.8, 98.9,3.5, 93.8,4),
    (6, 112.3,2.8, 112.3,2.7, 111.8,2.9, 110,3.5, 106.7,5.1, 103.6,5.4, 101.8,5.8, 98.6,5.8, 93.4,6),
    (8, 112.1,6.7, 112,6.6, 111.5,6.8, 109.4,7, 105.9,7.3, 103.2,7.8, 100.4,8, 97.1,8, 93,8),
    (11, 110.3,11, 110,11, 109,11, 106.8,11, 104.2,11, 101.3,11, 98.4,11, 95.2,11, 92.3,11),
    (14, 108.2,14, 108,14, 106.7,14, 104.9,14, 102.3,14, 99.1,14, 96.6,14, 94.3,14, 91.9,14),
    (20, 105.3,20, 105.1,20, 103.9,20, 102.1,20, 99.5,20, 97.3,20, 95.9,20, 94.1,20, 92.5,20),
)


@lru_cache(maxsize=512)
def section(t):
    # Mirror the centre knot and extend the outer tangent. Cubic B-spline
    # weights in the transverse direction soften the paired domes.
    width=.28+.56*between(t,2.,7.5)
    samples=[profile(SECTIONS,t+i*width) for i in (-2,-1,0,1,2)]
    row=[(a+4*b+6*c+4*d+e)/16 for a,b,c,d,e in zip(*samples,strict=True)]
    p=list(zip(row[::2],row[1::2],strict=True))
    return [p[1],*p,p[-1],p[-1]]


def naris(r,t,side):
    """Elliptical distance in the oblique chart and fractional recess."""
    along=t-.28+.28*(r-9.1)+.017*(r-9.1)**2+.15*side
    d=hypot((r-9.48)/5.41,along/(1.87+.12*side))
    return d,exp(-(d/.71)**2.56)


def underside(point):
    x,y,z=point
    if y>-76:return point
    r=abs(x-.41)
    t=z-DATUM
    cover=between(r,22.6,16.7)*between(t,-10,-6)*between(t,19,7)
    if not cover:return point
    u=r/2.5
    k=floor(u)
    a=u-k
    weights=((1-a)**3,4-6*a*a+3*a**3,1+3*a+3*a*a-3*a**3,a**3)
    curve=section(t)
    depth,h=(sum(weights[i]*curve[min(k+i,len(curve)-1)][j] for i in range(4))/6 for j in (0,1))
    # The medial end runs forward along the foot of the columella.
    # Advance both walls along the same inward direction, so a deep
    # recess stays single valued in the oblique chart.
    side=between(x,-3.,3.)-.5
    d,recess=naris(r,t,side)
    lip=bell(d,1.1,.42)
    # Roll the wings around the opening. The base of the septum is
    # lower and further forward than the outer ends of the sills.
    ala=bell(r,15.2,3.9)*bell(t,4.,4.7)
    groove=bell(r,12.2-.45*(t-6.),1.94)*bell(t,6.,3.69)
    dome=bell(r,1.4,7.1)*bell(t,6.26,4.81)
    # A rounded triangular tip with a high lateral turn. The narrow
    # septal base continues below it between the two nostrils.
    crest=bell(r,7.36,5.68)*bell(t,6.32,5.57)
    septum=bell(r,0.,5.4)*bell(t,.63,4.1)
    depth+=.39*lip-1.82*recess+.18*side+.29*ala-.23*groove-.72*dome
    depth+=.46*crest+.4*septum-.87*bell(r,2.1,9.8)*bell(t,14.,9.5)
    h+=3.97*recess-.26*lip-.28*side+.65*bell(r,2.,9.2)*bell(t,1.,6.)
    # Raise the tip without compressing the columella or opening a gap
    # at the transition to the superior nasal bridge.
    h+=1.21*bell(t,1.,10.8)+2.13*bell(r,0.,11.4)*bell(t,6.38,5.7)
    h+=.57*bell(r,15.,6.4)*bell(t,1.6,7.7)-.44*septum
    return x,y+cover*(-depth-y),z+cover*(h-t)


def attach(studio,solid,n,zs):
    """Substitute the exterior ply of a sheet for the matching loft patch."""
    if len(solid.points)!=n*len(zs):raise ValueError('unexpected nasal grid')
    rows=[i for i,z in enumerate(zs) if 1631<z<1665]
    span=n//11
    cols=range(n//2-span,n//2+span+1)
    port=[i*n+j for i in rows for j in cols]
    design=[underside(solid.points[k]) for k in port]
    recesses={}
    for k in port:
        x,y,z=solid.points[k]
        if y<-76:
            _,recess=naris(abs(x-.41),z-DATUM,between(x,-3.,3.)-.5)
            if recess>0.001:recesses[k]=recess
    insert_sheet(studio,'base_of_nose','alar',solid,rows,cols,n,design)
    return recesses
