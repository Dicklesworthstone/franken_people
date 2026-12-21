"""Eye envelope, lid rolls, canthi and fluid boundary, in cranial coordinates."""
from math import sin, cos, pi, sqrt, hypot
from .engine import between, bell, loft
from .skeleton import EYE
from .solids import pipe, oval


def aperture(u,side):
    """Horizontal distance positive towards the temple, returned heights relative to joint."""
    w=14.35+.19*side
    t=u/w
    s=max(0.,1-t*t)
    tilt=.075*u-.43*t*t+.11*side
    upper=tilt+(4.75-.14*side)*s**.78*(1-.23*t)
    lower=tilt-(4.05+.09*side)*s**.68*(1+.09*t)+.58*bell(t,-.94,.16)
    return upper,lower


def optical(u,v):
    """Sag from the eye pivot to the outer tear surface. No lighting baked in."""
    r2=u*u+v*v
    limbus=between(sqrt(r2),6.40,5.32)
    cap=(1.14-.0314*r2)*limbus
    return EYE[1]-12.04+.0345*r2+.000050*r2*r2+.00115*u**3-cap


def orbit(x,z,y):
    side=1 if x>=0 else -1
    u=abs(x)-EYE[0]
    v=z-EYE[2]
    superior,inferior=aperture(u,side)
    d=abs(u)
    edge=max(v-superior,inferior-v,(d-14)*.78)
    if edge>11.5 or d>20:return y
    # The outer canthus recedes posteriorly. Turn the upper lid inward at
    # the crease then outward over the tarsal plate to the wet lash line.
    globe=optical(u,v)
    depth=min(globe,EYE[1]+2.65+.33*u)
    lid=depth-(1.07+.43*bell(edge,1.,1.8))*between(d,16.6,9)
    crease=1.18*bell(v,superior+3.72+.69*bell(u,5,6),1.14)
    roll=.68*bell(v,inferior-3.25,1.6)
    rim=.38*bell(edge,.25,.54)
    fold=(crease-roll-rim)*between(d,15,10)
    # Form narrow wells in the skin. The lacrimal lake and globe occupy
    # these wells. Their openings remain determined by the mobile lids.
    well=3.7*between(edge,.64,-.92)
    lid+=fold
    weight=between(edge,8.2,1.36)*between(d,16.2,12.7)
    surface=y+(lid-y)*weight
    # Support the fold from beneath. A crease added after the globe sag
    # can otherwise cut through it on the temporal side. Blend this smooth
    # minimum out beyond the projected equator, then carve the opening.
    radius=hypot(u/15.26,v/13.5)
    supported=globe-.62-.18*bell(edge,1,1.6)
    delta=surface-supported
    surface-=.5*(delta+hypot(delta,.67))*between(radius,1.27,1.)
    return surface+well*weight


def globe(side,n=144,rows=90):
    """Scleral cap with a central corneal bulge and closed posterior pole."""
    rings=[]
    for j in range(rows+1):
        # Stop 0.07 radians short of the poles. The closed planar cap then
        # retains a resolvable arc at the pack's one-micrometre precision.
        a=(j/rows-.5)*(pi-.14)
        v=13.5*sin(a)
        row=[]
        for i in range(n):
            b=2*pi*i/n
            u=15.26*sin(b)*cos(a)
            x=side*EYE[0]+u
            # The front lens is a graph over x,z only inside the visible
            # region. Continue around a rounded equator and poles instead
            # of folding that graph onto itself at the last longitude.
            forward=cos(b)*cos(a)
            y=EYE[1]+.24*side*u-12.1*forward
            y+=(optical(side*u,v)-y)*between(forward,.04,.37)
            row.append((x,y))
        rings.append((v+EYE[2],row))
    return loft(rings)


def boundary(side,upper=False):
    path=[]
    for j in range(60):
        u=-12.85+j/59*26.33
        v=aperture(u,side)[0 if upper else 1]+(-.23 if upper else .23)
        path.append((side*(EYE[0]+u),optical(u,v)-.31,EYE[2]+v))
    return pipe(path,.105 if upper else .165,.12,n=8)


def caruncle(side):
    return oval((side*(EYE[0]-12.6),optical(-12.6,-1.8)-.48,EYE[2]-1.73),
                 (1.74,1.09,.86),n=36,rotation=(0,-7*side,8*side))
