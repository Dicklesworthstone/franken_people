"""Eye envelope, lid rolls, canthi and fluid boundary, in cranial coordinates."""
from math import sin, cos, pi, sqrt, hypot
from .engine import between, bell, loft
from .skeleton import EYE
from .solids import pipe, oval


def aperture(u,side,*,pad=False):
    """Horizontal distance positive towards the temple, returned heights relative to joint."""
    w=14.63+.14*side
    t=u/w
    d=1-t*t
    # Use the exact margin only at the open eye. Continue each roll
    # past its end without carrying the point of the canthus into the cheek.
    s=.5*(d+hypot(d,.28)) if pad else max(0.,d)
    # The upper margin peaks medially. The low point of the lower arc
    # lies further out, then rises into the lateral canthus.
    tilt=.064*u-.95*t*t+.27*side
    upper=tilt+(3.56-.18*side)*s**.74*(1-.31*t)-.27*bell(t,.68,.36)*s
    lower=tilt-(3.71+.12*side)*s**.7*(1+.23*t)+.28*bell(t,-.76,.21)*s
    return upper,lower


def optical(u,v):
    """Sag from the eye pivot to the outer tear surface. No lighting baked in."""
    r2=u*u+v*v
    limbus=between(sqrt(r2),6.40,5.32)
    cap=(1.14-.0314*r2)*limbus
    return EYE[1]-12.04+.0345*r2+.000050*r2*r2+.00115*u**3-cap


def orbit(x,z,y,inspection=False):
    side=1 if x>=0 else -1
    u=abs(x)-EYE[0]
    v=z-EYE[2]
    superior,inferior=aperture(u,side)
    d=abs(u)
    bank=max(v-superior,inferior-v)
    tip=(d-14.24)*.92
    margin=.5*(bank+tip+hypot(bank-tip,.44))
    if margin>17 or d>25:return y
    superior,inferior=aperture(u,side,pad=True)
    edge=.5*(inferior-superior+hypot(2.*v-superior-inferior,1.38))
    lateral=between(d,25,17)
    # Taper the lateral ligament and the fan of folds at the canthus.
    tail=bell(u,16.74,6.14)*lateral
    y+=tail*(.29*bell(v,.13*u-2.8,1.02)+.24*bell(v,4.-.43*u,1.25)
             +.14*bell(v,6.45-.82*u,1.44))
    # The outer canthus recedes posteriorly. Turn the upper lid inward at
    # the crease then outward over the tarsal plate to the wet lash line.
    globe=optical(u,v)
    along=between(d,20.9,7.5)
    top=between(v,inferior-1.54,superior+1.54)
    # Continue the margin around the globe, then turn back out over
    # the lower orbital rim. Avoid a second hollow under the eye.
    lift=.5*(inferior-v+hypot(inferior-v,1.09))
    lid=globe-(1.13+.35*top+.25*bell(edge,1.,1.23))*along
    lid-=lift*(.60-.009*u)*between(lift,13.8,5.1)
    arc=superior+1.94+.39*bell(u,-7,8)-.054*u+.1*side
    crease=1.19*bell(v,arc,.85)
    hood=(3.13+1.45*bell(u,5,10))*bell(v,arc+2.53,4.09)
    roll=.96*bell(v,inferior-1.73,2.48)
    rim=.39*bell(edge,.78,.82)
    transition=.17*bell(v,inferior-4.73+.003*u*u-.082*u,2.32)*bell(u,1,13.)
    fold=(crease+transition-roll-rim-hood)*along
    # Form narrow wells in the skin. The lacrimal lake and globe occupy
    # these wells. Their openings remain determined by the mobile lids.
    well=4.15*between(margin,.69,-.94)
    weight=between(edge,12.6-4.2*top,-.82)*between(d,22.4,10.7)
    surface=y+(lid-y)*weight+fold
    # Turn the flexible upper fold down to the temporal corner.
    # It becomes a thin second crease just beyond the canthus.
    pad=between(u,-16.,-4.)*between(u,20.,9.)*between(edge,.48,1.61)
    surface-=.6*bell(v,arc+1.28,1.18)*pad
    surface+=.32*bell(v,arc-.37,.85)*bell(u,10.,6.2)*pad
    surface-=.82*bell(u,8.7,7.4)*bell(v,-6.6+.18*u,4.2)*between(edge,.8,3.)
    # The lateral lid is continuous with a smooth pad under the brow.
    surface-=1.91*bell(u,14.,7.8)*bell(v,6.1-.14*u,4.8)*between(edge,.4,4.)
    surface-=1.32*bell(u,14.7,7.8)*bell(v,-5.,6.5)
    # Support the fold from beneath. A crease added after the globe sag
    # can otherwise cut through it on the temporal side. Blend this smooth
    # minimum out beyond the projected equator, then carve the opening.
    radius=hypot(u/15.26,v/13.5)
    supported=globe-.48-.14*bell(edge,1,1.6)
    delta=surface-supported
    surface-=.5*(delta+hypot(delta,.67))*between(radius,1.27,1.)
    if inspection:
        return surface+(globe-surface)*between(margin,.52,-.68)*between(d,15.2,13.42)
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
        u=-12.76+j/59*25.86
        v=aperture(u,side)[0 if upper else 1]+(-.18 if upper else .17)
        path.append((side*(EYE[0]+u),optical(u,v)-.037,EYE[2]+v))
    return pipe(path,.091 if upper else .122,.105,n=10)


def caruncle(side):
    return oval((side*(EYE[0]-13.10),optical(-13.10,-2.)+.30,EYE[2]-2.04),
                 (2.14,.71,.69),n=44,rotation=(0,12*side,-28*side))
