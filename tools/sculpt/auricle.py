"""Pinna and attached lobule. The ridges and depressions share a continuous surface."""
from bisect import bisect
from math import sin,cos,pi,hypot
from .engine import profile,between,bell,loft

# z-height relative to the centre, anterior limit, posterior limit, lateral axis.
OUTLINE=[
    (-33.35,7.1,9.15,68.8),(-32,2.7,14.2,68.9),
    (-28.8,-1.4,17.8,68.8),(-23.4,-3.2,22.65,68.3),
    (-15.5,-3.1,29.0,68.),(-4,-2.6,34.7,69.),
    (2,-3.7,36.6,70.2),(12,-4.17,38.34,71.),
    (18,-2.4,38.16,71.5),(24,1.42,36.8,72.6),
    (29,7.1,33.62,74.1),(32.5,13.34,29.05,75.7),
    (34.45,18.56,24.6,76.1),(34.85,21.02,22.47,76.1)]


def pinna(h,t):
    anterior,posterior,centre=profile(OUTLINE,h)
    u=cos(t)
    s=sin(t)
    y=(anterior+posterior)*.5+s*(posterior-anterior)*.5
    # Tilt the helix away from the head. Keep a rounded free margin
    # even where the bowl is thin. The root curls in behind the tragus.
    width=between(h,-34.1,-27.)**.35*between(h,35.45,30.5)**.38
    spread=between(h,-31,-6)
    radius=4.42+1.27*bell(h,-23.1,8.31)
    x=centre+(.20+.133*spread)*(y-14.)+width*radius*u
    root=between(y,17.7,-1)*bell(h,2.45,18.)
    x-=root*(1.75+5.35*between(u,.44,-.55))
    # Keep the medial attachment inside the temporal plane while the
    # anterior edge turns outward. Round the superior free margin.
    x+=3.2*bell(y,4.,8.)*bell(h,13.,10.)*between(u,-.4,.54)
    x-=2.8*bell(y,11.,8.)*bell(h,9.,15.)*between(u,0.,-.55)
    if u<=0:
        x-=7.45*bell(y,13,10.8)*bell(h,-5.5,19.1)*(-u)
    else:
        # Free helical rim curls back over the scapha. Its crus continues
        # anteriorly into the concha and is progressively less prominent.
        def rounded(a,b):
            return .5*(a+b-hypot(a-b,3.2))
        edge=rounded(rounded(posterior-y,34.7-h),y-anterior+15*between(h,15,3))
        helix=3.73*bell(edge,2.61,3.36)*between(h,-23,-8)
        scapha=-2.09*bell(edge,7.75,2.72)*between(h,-24,-8)
        crus=2.85*bell(h,6.1+.022*(y-14)**2,2.32)*bell(y,8,8.06)
        # Paired crura divide above the bowl of the concha.
        track=22.98+.16*h- .018*(h+3)**2
        stem=3.72*bell(y,track,3.77)*between(h,-20,-11)*between(h,20,11)
        lower=2.52*bell(h,12.5-.24*(y-20),2.38)*bell(y,14,8.91)
        upper=2.99*bell(y,21.6-.13*(h-12),3.86)*bell(h,19,7.18)
        concha=-4.65*bell(y,13.56,7.26)*bell(h,-1.92,10.)
        meatus=-1.9*bell(y,9.69,3.39)*bell(h,-5.2,4.0)
        tragus=5.9*bell(y,4.63,5.25)*bell(h,-5.43,6.32)
        knob=3.34*bell(y,14.8,3.9)*bell(h,-14.61,4.05)
        x+=(helix+scapha+crus+stem+lower+upper+concha+meatus+tragus+knob)*between(u,0,.41)*width
    return x,y


def ear(side,n,rows,surface):
    """Fit the root against this temple, leaving the rim free.

    Tabulate the lateral face at each station. Interpolate in sagittal
    distance so both resolutions use the same attachment surface.
    """
    rings=[]
    low,high=OUTLINE[0][0],OUTLINE[-1][0]
    for i in range(rows+1):
        h=low+(high-low)*(.5-.5*cos(pi*i/rows))
        z=1667.4+h*(1+.009*side)+.73*side
        plane=[surface((1.29+j*.008)*side,z) for j in range(97)]
        ys=[y for x,y in plane]
        if any(a>=b for a,b in zip(ys,ys[1:])):
            raise ValueError('temporal surface turns back on itself')
        ring=[]
        for k in range(n):
            # Start a cap fan at the end of its long axis. Starting on
            # the flat lateral margin can make the first three samples
            # collinear at micrometre precision.
            a=(pi/2 if n%4==0 else 0)+k*side*2*pi/n
            x,y=pinna(h,a)
            y+=.35*side
            j=bisect(ys,y)
            if not 0<j<len(ys):
                raise ValueError('pinna outside temple')
            (u,v),(w,t)=plane[j-1:j+1]
            bone=abs(u+(w-u)*(y-v)/(t-v))
            x+=side*.26*bell(h,14,9)+5.4*bell(y,5.,13.)*bell(h,1.,21.)
            x+=1.74*bell(y,29.,8.)*bell(h,14.,14.)
            # The lobule rolls into the cheek above the free lower margin.
            # Its medial root tapers inside the low temporal port.
            root=between(h,-10.,-29.)*between(y,23.,10.)
            x-=1.95*root*between(cos(a),.55,-.52)
            floor=1.52-.98*root
            gap=x-bone-floor
            x=bone+floor+.5*(gap+hypot(gap,2.38-1.06*root))
            ring.append((side*x,y))
        rings.append((z,ring))
    return loft(rings)
