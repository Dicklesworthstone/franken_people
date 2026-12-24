"""Paired labial margins turning posteriorly into the oral vestibule.

The two lips close to a narrow slit in rest pose. Their inner surfaces
remain distinct and the section closes behind the visible margins.
The portrait continues the same section around both anterior arches.
"""
from math import hypot,tanh
from .engine import bell,between,insert_sheet,mix,profile


def lip_line(x):
    r=hypot(x,1.32)
    return (1618.89+.62*bell(r,9.4,6.3)-.49*bell(x,.5,4.74)
            -.0006*r*r+.011*x+.41*bell(x,17.1,7.3)-.21*bell(x,-15.,6.7))


# Each station along a meridian gives depth behind the roll and height
# above the fissure in millimetres. At the back the chart turns twice.
SECTION=(
    (-7.4,1.1,-7.3),(-5.8,.22,-5.1),(-4.6,0.,-3.42),
    (-3.6,.24,-1.89),(-2.9,.78,-.92),(-2.36,1.62,-.24),
    (-1.87,3.12,.08),(-1.45,6.13,-.43),(-1.12,9.41,-.52),
    (-.76,13.56,-1.11),(-.36,16.8,-2.02),(0.,18.4,0.),
    (.36,16.94,2.14),(.74,13.28,1.28),(1.11,9.64,.48),
    (1.46,6.92,.11),(1.83,4.59,.13),(2.31,2.21,.51),
    (2.76,.86,.71),(3.32,.12,1.54),(4.13,0.,2.74),
    (5.72,1.16,5.08),(7.4,2.43,7.31))


# Height rises behind the lip seal, turns at the sulcus and descends to
# the back of the recess. These extra meridional knots are for close-ups.
VESTIBULE=(
    SECTION[6],(-1.62,5.4,-.23),(-1.45,7.9,-.47),
    (-1.29,10.35,-2.4),(-1.05,11.6,-9.8),(-.9,13.4,-13.4),
    (-.75,16.1,-14.1),(-.54,22.2,-13.8),(-.36,27.7,-12.7),
    (-.18,31.4,-8.4),(0.,32.2,-1.6),(.18,31.6,5.6),
    (.36,28.3,9.7),(.54,21.5,11.3),(.75,14.7,11.6),
    (.9,10.9,10.7),(1.05,9.4,7.9),(1.29,7.82,2.4),
    (1.46,6.92,.09),(1.62,5.86,-.07),SECTION[16])


# Continuation of the lower lining behind the incisors. The rounded
# surface moves with the mandible at the front, then recedes towards
# the roof. It models only the visible contour in the portrait.
FLOOR=(
    (-.72,16.91,-14.10),(-.54,22.31,-13.8),(-.45,25.41,-10.99),
    (-.36,26.14,-4.41),(-.27,26.98,.36),(-.18,29.74,2.85),
    (-.09,33.38,2.57),(0.,37.71,3.21),(.09,38.94,4.46),
    (.18,37.32,5.92),(.27,33.21,7.67),(.36,28.3,9.7))

FLOOR_BIND=(
    (-.54,1.),(-.45,1.),(-.36,.95),(-.27,.806),(-.18,.705),
    (-.09,.633),(0.,.5),(.09,.29),(.18,.109),(.27,0.))


def interior_arc(x,q,depth,h,datum):
    """Round the cheek return and turn the floor into the posterior wall."""
    r=abs(x)
    back=between(q,-.26,.065)*between(q,.39,.12)
    breadth=between(r,18.4,8.34)
    if -.72<q<.36:
        d,z=profile(FLOOR,q)
        dorsum=between(q,-.54,-.27)*between(q,.09,-.09)
        # The advancing edge rounds back on either side of the arch.
        d+=.026*r*r*between(q,-.67,-.46)*between(q,-.067,-.27)
        z-=dorsum*(.52*bell(x,.34,1.6)+.014*x*x)
        depth+=(d-depth)*breadth
        h+=(z-h)*breadth
    # A broad turn before the last fold breaks up the straight return
    # across the cheek without pulling the roof into the upper canines.
    s=r/18.
    arc=-59.13-3.04*s*s-.48*s**6-17.*(q-.067)**2
    # At the corners the cheek must take the turn with the lips. If
    # the posterior arch reaches those last columns the mobile margin
    # folds through the closed end of the slit when the mandible drops.
    cheek=between(q,-.54,-.04)*between(q,.45,.095)*between(r,11.45,21.24)
    side=depth-4.05*cheek
    depth=side+(depth+(arc-datum-depth)*back-side)*between(r,20.11,18.66)
    return depth,h


def attach(studio,solid,n,zs,*,lining,close_up=False):
    if len(solid.points)!=n*len(zs):raise ValueError('unexpected oral grid')
    rows=[i for i,z in enumerate(zs) if 1609<z<1628]
    span=n//8
    cols=range(n//2-span,n//2+span+1)
    mid=min(rows,key=lambda i:abs(zs[i]-1618.75))
    anchors={}
    for j in cols:
        x=solid.points[mid*n+j][0]
        z=lip_line(x)
        # Sample both peaks at fixed offsets from the curved fissure.
        # Choosing the nearest ring produces visible lateral steps.
        depths=[(zs[i],solid.points[i*n+j][1]) for i in rows]
        def depth(offset):
            return profile(depths,z+offset)[0]
        anchors[j]=x,z,depth(-2.5),depth(2.4)
    design=[]
    recess={}
    for i in rows:
        q=zs[i]-zs[mid]
        interior=close_up and -1.87<q<1.83
        depth,lip=profile(SECTION,q)
        inner,lining_z=profile(VESTIBULE,q) if interior else (depth,lip)
        for j in cols:
            k=i*n+j
            p=solid.points[k]
            x,z,low,high=anchors[j]
            r=abs(x)
            # Let the reflected inner wall become a monotone arc before
            # the port narrows at either commissure. The surrounding loft
            # changes height relative to the asymmetric line of the lips.
            w=between(r,29.1,22.84)*between(abs(q),7.8,4.1)
            fold=between(r,22.35,19.2)
            d,rise=interior_arc(x,q,inner,lining_z,.5*(low+high)) if interior else (inner,lining_z)
            h=lip+(rise-lip)*fold
            behind=depth+(d-depth)*fold
            turn=between(r,23.15,20.12)
            # Close the fissure laterally before blending to the outer
            # meridian. A full-height return leaves pinholes at both ends.
            tight=bell(r,23.35,4.4)*between(abs(q),5.4,2.)
            margin=.84-.695*tight
            height=h*turn+(q*margin+.12*tight*tanh(3.8*q))*(1.-turn)
            # Both surfaces of the lip seal turn downward together behind
            # the red margin. Keep the taper clear of the dental arches.
            setback=behind*(1.-.95*between(r,19.69,24.42))
            slope=.33*(.15+.85*between(r,14.,21.75))+.058*between(r,18.,21.7)
            # Anchor the deep lower sulcus independently of the lip tilt.
            # Setback alone cannot distinguish the roll and the inner wall.
            slope*=between(h,-13.4,-4.6)
            height-=slope*(setback-1.1)*between(setback,20.,6.)*between(r,24.,22.5)
            # Both margins roll over the lower lip and then tuck under
            # the upper one. Shear the two surfaces together in depth
            # so they overlap in projection without welding the slit.
            roll_in=bell(setback,3.13,1.35)-.86*bell(setback,5.91,1.6)
            height+=.53*roll_in*between(r,22.,18.3)
            corner_turn=between(r,20.18,21.58)*between(r,24.,23.)
            height-=.07*corner_turn*between(setback,7.,3.)*(setback-1.1)
            # Use a shared depth datum at the seal. The projected peaks
            # of the upper and lower rolls lie at different depths.
            peak=between(abs(q),1.95,3.69)*between(r,24.,19.)
            y=low+(high-low)*(.5+.5*peak*(1 if q>0 else -1))
            y+=setback
            # Near the commissure the recess shortens, and the rolls
            # have different setbacks. Bend both at the same *physical*
            # depth. A shear in that coordinate preserves their order
            # and closes the view from above without joining the lips.
            roll_zone=between(r,16.,20.4)*between(r,24.83,22.36)*between(abs(q),6.3,3.52)
            distance=y-(low+high)*.5
            side=between(r,20.76,22.45)
            pivot=2.3-.62*side
            width=.84-.2*side
            height-=.92*roll_zone*tanh((distance-pivot)/width)*between(distance,14.,5.)
            if w:
                # A point on the inner roof has different attachment from
                # a nearby point on the mobile lip. Preserve its chart.
                arch=between(q,.28,-.25)
                if interior:
                    # The underside goes with the jaw. Let the crest
                    # trail it as the floor turns towards the rear wall.
                    arch+=(profile(FLOOR_BIND,q)[0]-arch)*between(r,17.8,9.2)
                aperture=max(0.,1.-(r/25.8)**2)**.72
                corner=.53*between(q,8.,-8.)
                roll=corner+(.69*between(q,1.,-1.)-corner)*aperture
                blend=between(abs(q),1.81,.98) if close_up else 0.
                # Keep following the chart through the corner turn. At
                # one height the two sides of the fold can be moving in
                # opposite directions when the jaw opens.
                weight=between(r,23.3,16.5)*between(abs(q),8.1,2.7)
                lining[k]=(roll+(arch-roll)*blend,max(weight,fold*blend))
            # At the end of the slit, taper the return on both lips
            # together. The forward margin rolls back into the cheek.
            u,v,h=mix(p,(x,y,z+height),w)
            outer=between(r,15.7,21.3)*between(r,24.45,22.24)
            h-=.56*outer*between(abs(h-1618.65),8.4,2.2)*between(distance,5.,2.39)
            tip=between(r,22.3,23.91)*between(r,28.,23.91)
            h+=.23*tip*between(abs(q),7.,4.1)*between(distance,3.8,1.7)
            if interior and r<22.6:
                # Flare the sides behind the canines, then carry the
                # cheek back round the jaw. Both lips keep their seal.
                lateral=between(r,12.8,20.23)*between(r,22.6,21.54)
                swing=between(v,-80.4,-74.8)*between(v,-57.,-67.)
                u+=(4.24 if x>0 else -4.24)*lateral*swing
                v+=1.42*lateral*between(v,-68.,-63.)
                v+=1.87*bell(r,16.9,5.1)*bell(q,-.47,.215)*between(v,-74.,-68.5)
            design.append((u,v,h))
            amount=w*between(behind,1.48,6.4)*between(r,22.6,18.2)
            if amount>.001:recess[k]=amount
    insert_sheet(studio,'oral_folds','vestibule',solid,rows,cols,n,design)
    return recess


def mandible(p,base):
    """Let the lower roll follow the jaw and keep the central upper lip still."""
    x,y,z=p
    if abs(x)>37 or y>-48 or not 1592<z<1629:return base
    d=z-lip_line(x)
    spread=.17+1.84*between(y,-87.,-72.)
    # The middle separates into two mobile margins. Through the corners
    # these become one continuous sheet pulling on the surrounding cheek.
    roll=.69*between(d,spread,-spread)
    corner=.56*between(d,9.,-9.)
    opening=max(0.,1.-(x/25.3)**2)**.83*between(abs(x),24.1,18.5)
    lower=corner+(roll-corner)*opening
    w=between(abs(x),37.,16.)*between(y,-48.,-73.)
    w*=between(z,1592.,1608.)*between(z,1629.,1621.)
    return base+(lower-base)*w
