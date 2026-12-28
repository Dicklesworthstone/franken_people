"""Eye envelope, lid rolls, canthi and fluid boundary, in cranial coordinates."""
from math import sin, cos, pi, sqrt, hypot
from .engine import between, bell, insert_sheet, loft, profile
from .cranial import azimuth
from .skeleton import EYE



def aperture(u,side,*,pad=False):
    """Horizontal distance positive towards the temple, returned heights relative to joint."""
    w=12.63+.14*side
    t=u/w
    d=1-t*t
    # Use the exact margin only at the open eye. Continue each roll
    # past its end without carrying the point of the canthus into the cheek.
    s=.5*(d+hypot(d,.28)) if pad else max(0.,d)
    # The upper margin peaks medially. The low point of the lower arc
    # lies further out, then rises into the lateral canthus.
    tilt=.104*u-.76*t*t+.2*side
    upper=tilt+(3.46-.11*side)*s**.76*(1-.32*t)-.22*bell(t,.68,.36)*s
    lower=tilt-(4.72+.12*side)*s**.78*(1+.21*t)+.54*bell(t,-.76,.24)*s
    return upper,lower


RADIUS=12.10
RISE=1.08
EDGE=10.36


def cornea(r):
    """Local corneal relief on a rotationally symmetric sclera."""
    return RISE*(1.-(r/6.02)**2)*between(r,6.02,5.32)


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
    tip=(d-11.72)*.92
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
    arc=superior+3.46-1.12*bell(u,-9.6,5)+.38*bell(u,5.3,5)-.025*u+.13*side
    # Fade the crease before the inner corner. The lower roll is
    # fullest below the pupil and merges into the cheek towards the ear.
    rim=.39*bell(edge,.78,.82)
    crease=1.10*bell(v,arc,.64)
    hood=(1.41+.69*bell(u,5,10))*bell(v,arc+2.44,3.06)
    fan=between(u,-9.,-3.)*between(u,14.4,9.36)
    plate=fan*bell(v,arc-1.38,1.25)*between(edge,.78,1.86)
    crease+=fan*.84*bell(v,arc+.34,.72)
    hood+=fan*.33*bell(v,arc+3.77,2.61)
    roll=.34*bell(v,inferior-1.53,2.27)
    transition=.25*bell(v,inferior-3.44+.004*u*u-.12*u,1.39)*bell(u,-2,13.)
    bottom=between(u,-13.,-7.)*between(u,18.,12.)*between(inferior-v,1.42,3.12)
    roll+=.30*bottom*bell(v,inferior-2.82,2.18)
    transition+=.23*bottom*bell(v,inferior-4.95+.031*u+.009*u*u,1.67)
    fold=(crease+transition-roll-rim-hood-.44*plate)*along
    # Form narrow wells in the skin. The lacrimal lake and globe occupy
    # these wells. Their openings remain determined by the mobile lids.
    well=4.15*between(margin,.69,-.94)*between(d,11.61,10.14)
    weight=between(edge,11.4-3.8*top,-.82)*between(d,19.4,9.4)
    surface=y+(lid-y)*weight+fold
    # Turn the flexible upper fold down to the temporal corner.
    # It becomes a thin second crease just beyond the canthus.
    pad=between(u,-16.,-4.)*between(u,20.,9.)*between(edge,.48,1.61)
    surface-=.57*bell(v,arc+1.33,1.32)*pad
    surface+=.20*bell(v,arc-.37,.85)*bell(u,10.,6.2)*pad
    surface-=.71*bell(u,8.7,7.4)*bell(v,-9.1+.18*u,4.9)*between(edge,1.2,3.8)
    # The lateral lid is continuous with a smooth pad under the brow.
    surface-=1.46*bell(u,14.,7.8)*bell(v,6.1-.14*u,4.8)*between(edge,.4,4.)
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
    thickness=2.02+.15*top-.12*bell(u,-10.,3.)
    # Keep the lower bank broad as it turns into the lacrimal lake.
    lower=between(v,inferior+1.1,inferior-.17)
    thickness+=lower*(.20+.14*bell(u,-9.5,2.7))
    # The front of the plate is nearly upright. From the lashes,
    # turn it in, under the hood. Spread the other bank out into the
    # cheek. Only the centre has a distinct roll beneath the lid.
    h=v-superior
    upper_bank=optical(u,superior)-thickness
    upper_bank+=.17*h+.48*bell(v,arc,.57)
    lift=between(h,1.,2.1)*between(h,9.,3.5)*between(d,15.,8.5)
    surface+=lift*(upper_bank-surface)*.64
    h=inferior-v
    lower_bank=optical(u,inferior)-thickness
    lower_bank-=.39*bell(u,0.,7.4)*bell(h,2.2,1.68)
    lower_bank+=.13*bell(u,7.,5.2)*bell(h,4.4,1.55)
    descend=between(h,1.,1.72)*between(h,9.2,4.)*between(d,14.7,9.)
    surface+=descend*(lower_bank-surface)*.68
    edge=globe-thickness*margin/hypot(margin,.119)
    cover=between(margin,1.93,.71)*between(margin,-1.3,-.47)*between(d,11.92,10.2)
    if inspection:
        edge=min(edge,globe)
        outside=surface+(globe-surface)*between(margin,.52,-.68)*between(d,12.4,11.15)
    else:
        outside=surface+well*weight
    surface=outside+(edge-outside)*cover
    if not inspection and margin<-.30:
        # Behind the visible shelf the wall curves into one bowl. A
        # second terrace here folds when the margins come together.
        span=(superior-inferior)*.5
        inset=max(0.,-margin-.62)
        depth=2.25+.36*inset*(1.-.5*inset/max(.15,span-.62))
        bowl=between(-margin,.3,.62)*between(d,11.92,10.63)
        surface+=bowl*(globe+depth-surface)
    if not inspection:
        # Round the lining as it turns toward each ligament. Following
        # the steep equator all the way into the pocket pinches its
        # two walls together behind the corner of the eye.
        end=EYE[1]-3.98
        pocket=between(d,7.,9.8)*between(d,14.7,12.1)*between(margin,6.,2.)
        surface-=.5*(surface-end+hypot(surface-end,.72))*pocket
    # The nasal bridge supports the inner fold above the turning
    # cornea. Carry this extra depth over the edge into the cheek.
    lake=between(u,-7.95,-13.)*between(u,-20.,-14.)
    surface-=1.12*lake*bell(v,-1.8,5.7)
    # Let the two banks meet along an oblique crease. A vertical
    # return gives the visible white a square outer end.
    turn=between(u,9.46,10.49)*between(u,12.86,11.46)
    if turn:
        end=v-.5*(superior+inferior)-.28
        beyond=surface-globe-1.27*(11.38-u)+1.05*hypot(end,.23)-.13*end
        surface-=.5*(beyond+hypot(beyond,.63))*turn*between(abs(end),3.43,1.29)
    return surface


def attach(studio,solid,n,zs,surface):
    """Run native sheet rows along both wet margins of the close-up head.

    A level ring can land anywhere across a steep lash bank. Keep the
    actual surface equation and the perimeter of the port, but give each
    bank the same samples through its turn all the way along the lid.
    """
    def row(v):
        return min(range(len(zs)),key=lambda i:abs(zs[i]-EYE[2]-v))
    foot,top=row(-15.),row(15.)
    low,high=row(-4.18),row(3.26)
    rows=range(foot,top+1)
    for side,name in [(1,'left'),(-1,'right')]:
        at=row(0.)*n
        u=[side*p[0]-EYE[0] for p in solid.points[at:at+n]]
        cols=[i for i in range(n//3,2*n//3) if abs(u[i])<17.]
        if not cols or cols!=list(range(min(cols),max(cols)+1)):
            raise ValueError('unexpected eyelid port')
        paths={}
        for i in cols:
            if abs(u[i])>=15.6:continue
            # Continue the outermost course laterally and then ease
            # into level rows. Drawing the turn backwards over the
            # aperture twists the plies in the corner of the eye.
            a,b=aperture(max(-11.48,min(u[i],11.48)),side)
            path=[(foot,zs[foot]-EYE[2]),(low-9,b-2.23),(low-5,b-.58),
                  (low-3,b-.22),(low,b),(low+3,b+.22),(low+5,b+.58),
                  (high-5,a-.58),(high-3,a-.22),(high,a),(high+3,a+.22),
                  (high+5,a+.58),(high+9,a+2.23),(top,zs[top]-EYE[2])]
            if any(l>=r or v>=w for (l,v),(r,w) in zip(path,path[1:])):
                raise ValueError('reversed eyelid course')
            paths[i]=path
        design=[]
        for k in rows:
            for i in cols:
                p=solid.points[k*n+i]
                if i in paths and k not in (foot,top):
                    v=profile(paths[i],k)[0]
                    z=p[2]+(v+EYE[2]-p[2])*between(abs(u[i]),15.6,11.48)
                    p=(*surface(azimuth(i,n),z),z)
                design.append(p)
        insert_sheet(studio,'lids_'+name,'lids',solid,rows,cols,n,design,wall=.008)


def globe(side,n=144,rows=90):
    """Scleral cap with a central corneal bulge and closed posterior pole."""
    rings=[]
    for j in range(rows+1):
        # Leave a cap roughly 1.05 mm in radius. A smaller ring can
        # lose consecutive turns at the pack's one-micrometre precision.
        a=(j/rows-.5)*(pi-2*.087)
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
    """The fluid tapers along the edge. Its centre stays on the turning bank.

    Loft ten points at each of sixty stations, from nose to temple on both
    sides. In this chart Z runs along the margin, before rotating into place.
    """
    rings=[]
    for j in range(60):
        u=-9.58+j/59*19.55
        # A little more liquid at the nasal end of the lower lid. Leave
        # the tip of each sweep small as the two margins come together.
        ends=between(abs(u),10.,7.4)
        nasal=bell(u,-5.9,3.9)
        waviness=.055*sin(1.24*u+.8*side)+.029*sin(2.73*u-side)
        level=(.034 if upper else .055+.02*nasal)*ends+.019*(1.-ends)
        level*=1.+1.7*waviness
        v=aperture(u,side)[0 if upper else 1]+(-level if upper else level)
        y=optical(u,v)-.10-1.12*between(u,-7.95,-13.)*bell(v,-1.8,5.7)
        depth=(.092 if upper else .107)*(.64+.36*ends+waviness)
        height=(.102 if upper else .113+.017*nasal)*(.7+.3*ends+waviness)
        row=[]
        for k in range(10):
            a=2*pi*k/10
            dv=-side*height*cos(a)
            dy=depth*sin(a)+.14*dv
            row.append((-side*(EYE[2]+v+dv),y+dy))
        rings.append((EYE[0]+u,row))
    return loft(rings)+f' | rot(0,{side*90},0)'


def caruncle(side):
    """The medial fold broadens into the lid and tapers towards the lake."""
    rings=[]
    for i in range(21):
        a=pi*(i/20-.5)*.955
        # Fill the medial recess before turning towards the lower lid.
        # Widen the base and trail a narrow wing into the lower meniscus.
        v=-1.93+1.41*sin(a)
        edge=-11.29-.69*sin(a)
        row=[]
        for j in range(44):
            b=2*pi*j/44
            height=cos(a)
            u=edge+side*(1.94-.32*sin(a))*height*cos(b)
            # Keep the foot below the skin. Follow the globe with a
            # thin layer, a rounded ridge and a shallow oblique furrow.
            along=between(u,-11.07,-9.1)
            mound=bell(u,-10.62-.3*(v+1.8),.70)*bell(v,-1.92,.87)
            fold=bell(u,-9.93-.24*(v+1.8),.20)*bell(v,-1.75,1.06)
            # The corneal dome sweeps under the upper wing in adduction.
            # Leave the medial insertion buried and clear the dome at
            # the lateral edge, even at full combined turn and vergence.
            # The sphere through the corneal pole bounds every rigid
            # turn. Blend into that envelope before reaching the wing.
            pole=EYE[1]-sqrt(max(0.,(RADIUS+RISE)**2-u*u-v*v))
            base=optical(u,v)-.71+.24*along
            front=base+min(0.,pole-.28-base)*between(u,-12.8,-11.65)
            front+=-.19*mound+.09*fold
            row.append((side*(EYE[0]+u),front+(.28-.16*along)*height*sin(b)))
        rings.append((EYE[2]+v,row))
    return loft(rings)
