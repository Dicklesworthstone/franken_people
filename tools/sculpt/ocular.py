"""Eye envelope, lid rolls, canthi and fluid boundary, in cranial coordinates."""
from math import sin, cos, pi, sqrt, hypot
from .engine import between, bell, loft
from .skeleton import EYE
from .solids import pipe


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
    tilt=.079*u-.85*t*t+.2*side
    upper=tilt+(3.72-.12*side)*s**.76*(1-.26*t)-.22*bell(t,.68,.36)*s
    lower=tilt-(5.24+.08*side)*s**.78*(1+.18*t)+.54*bell(t,-.76,.24)*s
    return upper,lower


RADIUS=15.26
EDGE=13.0


def cornea(r):
    """Local corneal relief on a rotationally symmetric sclera."""
    return .64*(1.-(r/6.02)**2)*between(r,6.02,5.32)


def optical(u,v):
    """Anterior envelope and its tangent continuation under the crease."""
    r=hypot(u,v)
    # The lid is defined a little past the projected limb. Continuing
    # the tangent avoids a vertical wall under the corner of the eye.
    pole=sqrt(RADIUS**2-min(r,EDGE)**2)
    delta=max(r-EDGE,0.)
    return EYE[1]-pole+delta*EDGE/(pole*(1.+.54*delta))-cornea(r)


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
    # The tarsal plate rolls back before the hood descends over it.
    # Keep some exposed lid between crease and lashes, narrowing to
    # nothing at the inner corner. Support over the globe is checked
    # again below, before cutting the aperture.
    arc=superior+3.28-.87*bell(u,-11,5)+.24*bell(u,6,5)-.018*u+.13*side
    # Fade the crease before the inner corner. The lower roll is
    # fullest below the pupil and merges into the cheek towards the ear.
    rim=.39*bell(edge,.78,.82)
    crease=1.69*bell(v,arc,.68)
    hood=(2.05+1.04*bell(u,5,10))*bell(v,arc+2.34,3.03)
    fan=between(u,-9.,-3.)*between(u,16.54,10.86)
    plate=fan*bell(v,arc-1.38,1.25)*between(edge,.78,1.86)
    crease+=fan*1.23*bell(v,arc+.49,.82)
    hood+=fan*.61*bell(v,arc+3.77,2.61)
    roll=.68*bell(v,inferior-1.64,2.13)
    transition=.46*bell(v,inferior-3.44+.004*u*u-.12*u,1.39)*bell(u,-2,13.)
    bottom=between(u,-13.,-7.)*between(u,18.,12.)*between(inferior-v,1.42,3.12)
    roll+=.70*bottom*bell(v,inferior-2.7,1.78)
    transition+=.63*bottom*bell(v,inferior-4.95+.031*u+.009*u*u,1.23)
    fold=(crease+transition-roll-rim-hood-.72*plate)*along
    # Form narrow wells in the skin. The lacrimal lake and globe occupy
    # these wells. Their openings remain determined by the mobile lids.
    well=4.15*between(margin,.69,-.94)
    weight=between(edge,12.6-4.2*top,-.82)*between(d,22.4,10.7)
    surface=y+(lid-y)*weight+fold
    # Turn the flexible upper fold down to the temporal corner.
    # It becomes a thin second crease just beyond the canthus.
    pad=between(u,-16.,-4.)*between(u,20.,9.)*between(edge,.48,1.61)
    surface-=1.05*bell(v,arc+1.33,1.32)*pad
    surface+=.32*bell(v,arc-.37,.85)*bell(u,10.,6.2)*pad
    surface-=.82*bell(u,8.7,7.4)*bell(v,-6.6+.18*u,4.2)*between(edge,.8,3.)
    # The lateral lid is continuous with a smooth pad under the brow.
    surface-=1.91*bell(u,14.,7.8)*bell(v,6.1-.14*u,4.8)*between(edge,.4,4.)
    surface-=1.32*bell(u,14.7,7.8)*bell(v,-5.,6.5)
    # Return the lower edge under the upper lid at the temple. Its
    # crease fades as the two shelves merge behind the last lashes.
    end=bell(u,15.6,3.13)*between(u,13.7,15.3)
    surface-=.72*end*bell(v,-.71,2.74)
    surface+=.48*end*bell(v,.31+.18*(u-14.),.71)
    # Support the fold from beneath. A crease added after the globe sag
    # can otherwise cut through it on the temporal side. Blend this smooth
    # minimum out beyond the projected equator, then carve the opening.
    radius=hypot(u,v)/RADIUS
    supported=globe-.48-.14*bell(edge,1,1.6)
    delta=surface-supported
    surface-=.5*(delta+hypot(delta,.67))*between(radius,1.27,1.)
    # Step from the wet edge to the skin of the lash row over roughly
    # two millimetres of depth. Follow the turn at each canthus
    # and fade into the soft tissue outside the opening.
    thickness=1.93+.14*top-.17*bell(u,-12.,3.)
    # Keep the lower bank broad as it turns into the lacrimal lake.
    lower=between(v,inferior+1.1,inferior-.17)
    thickness+=lower*(.21+.16*bell(u,-11.4,2.7))
    edge=globe+thickness*(1.-2.*between(margin,-.54,.54))
    cover=between(margin,1.93,.71)*between(margin,-1.3,-.47)*between(d,14.16,11.8)
    if inspection:
        edge=min(edge,globe)
        outside=surface+(globe-surface)*between(margin,.52,-.68)*between(d,15.2,13.42)
    else:
        outside=surface+well*weight
    surface=outside+(edge-outside)*cover
    if not inspection and margin<-.30:
        # Behind the visible shelf the wall curves into one bowl. A
        # second terrace here folds when the margins come together.
        span=(superior-inferior)*.5
        inset=max(0.,-margin-.62)
        depth=2.25+.36*inset*(1.-.5*inset/max(.15,span-.62))
        bowl=between(-margin,.3,.62)*between(d,14.2,12.9)
        surface+=bowl*(globe+depth-surface)
    # The nasal bridge supports the inner fold above the turning
    # cornea. Carry this extra depth over the edge into the cheek.
    lake=between(u,-8.,-13.5)*between(u,-22.,-16.)
    surface-=1.12*lake*bell(v,-1.8,5.7)
    return surface


def globe(side,n=144,rows=90):
    """Scleral cap with a central corneal bulge and closed posterior pole."""
    rings=[]
    for j in range(rows+1):
        # Stop 0.07 radians short of the poles. The closed planar cap then
        # retains a resolvable arc at the pack's one-micrometre precision.
        a=(j/rows-.5)*(pi-.14)
        v=RADIUS*sin(a)
        row=[]
        for i in range(n):
            b=2*pi*i/n
            u=RADIUS*sin(b)*cos(a)
            # Rotate the sclera around the same centre as the eye joint.
            # Only the anterior pole carries the raised corneal surface.
            forward=cos(b)*cos(a)
            cap=cornea(hypot(u,v)) if forward>0. else 0.
            row.append((side*EYE[0]+u,EYE[1]-RADIUS*forward-cap))
        rings.append((v+EYE[2],row))
    return loft(rings)


def boundary(side,upper=False):
    path=[]
    for j in range(60):
        u=-12.76+j/59*25.86
        v=aperture(u,side)[0 if upper else 1]+(-.044 if upper else .026)
        path.append((side*(EYE[0]+u),optical(u,v)-.085-1.12*between(u,-8.,-13.5)*bell(v,-1.8,5.7),EYE[2]+v))
    return pipe(path,.1 if upper else .146,.115,n=10)


def caruncle(side):
    """The medial fold broadens into the lid and tapers towards the lake."""
    rings=[]
    for i in range(21):
        a=pi*(i/20-.5)*.955
        # Fill the medial recess before turning towards the lower lid.
        # Widen the base and trail a narrow wing into the lower meniscus.
        v=-1.98+1.37*sin(a)
        edge=-13.91-.85*sin(a)
        row=[]
        for j in range(44):
            b=2*pi*j/44
            height=cos(a)
            u=edge+side*(2.17-.38*sin(a))*height*cos(b)
            # Keep the foot below the skin. Follow the globe with a
            # thin layer, a rounded ridge and a shallow oblique furrow.
            along=between(u,-13.65,-11.4)
            mound=bell(u,-13.16-.3*(v+1.8),.70)*bell(v,-1.92,.87)
            fold=bell(u,-12.31-.24*(v+1.8),.20)*bell(v,-1.75,1.06)
            # The corneal dome sweeps under the upper wing in adduction.
            # Leave the medial insertion buried and clear the dome at
            # the lateral edge, even at full combined turn and vergence.
            wing=between(u,-13.68,-12.94)
            rise=wing*(.25+.26*along+.21*between(v,-2.55,-1.25))
            front=optical(u,v)-.71+.24*along-.19*mound+.09*fold-rise
            row.append((side*(EYE[0]+u),front+(.28-.16*along)*height*sin(b)))
        rings.append((EYE[2]+v,row))
    return loft(rings)
