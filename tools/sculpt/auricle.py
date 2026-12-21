"""Pinna and attached lobule. The ridges and depressions share a continuous surface."""
from math import sin,cos,pi,hypot
from .engine import profile,between,bell,loft

# z-height relative to the centre, anterior limit, posterior limit, lateral axis.
OUTLINE=[
    (-33.35,8.4,10.48,71.1),(-32,4.45,14.2,70),
    (-28.8,1.25,18,69.),(-23.4,-1.8,23,68.3),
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
    width=between(h,-34.8,-28)*between(h,35.5,31.5)**.56
    spread=between(h,-31,-6)
    radius=4.42+1.84*bell(h,-24.1,7.36)
    x=centre+(.24+.198*spread)*(y-14.)+width*radius*u
    root=between(y,17.7,-1)*bell(h,2.45,18.)
    x-=root*(1.75+5.35*between(u,.44,-.55))
    # Keep the medial attachment inside the temporal plane while the
    # anterior edge turns outward. Round the superior free margin.
    x+=3.5*bell(y,4.,8.)*bell(h,13.,10.)*between(u,-.4,.54)
    x-=2.8*bell(y,11.,8.)*bell(h,9.,15.)*between(u,0.,-.55)
    if u<=0:
        x-=7.45*bell(y,13,10.8)*bell(h,-5.5,19.1)*(-u)
    else:
        # Free helical rim curls back over the scapha. Its crus continues
        # anteriorly into the concha and is progressively less prominent.
        def rounded(a,b):
            return .5*(a+b-hypot(a-b,3.2))
        edge=rounded(rounded(posterior-y,34.7-h),y-anterior+15*between(h,15,3))
        helix=3.82*bell(edge,2.61,3.)*between(h,-23,-8)
        scapha=-2.32*bell(edge,7.75,2.39)*between(h,-24,-8)
        crus=3.25*bell(h,6.7+.014*(y-11)**2,2.12)*bell(y,8,8.24)
        # Paired crura divide above the bowl of the concha.
        track=22.98+.16*h- .018*(h+3)**2
        stem=3.72*bell(y,track,3.77)*between(h,-20,-11)*between(h,20,11)
        lower=2.52*bell(h,12.5-.24*(y-20),2.38)*bell(y,14,8.91)
        upper=2.99*bell(y,21.6-.13*(h-12),3.86)*bell(h,19,7.18)
        concha=-4.65*bell(y,13.56,7.26)*bell(h,-1.92,10.)
        meatus=-1.9*bell(y,9.69,3.39)*bell(h,-5.2,4.0)
        tragus=6.2*bell(y,4.63,4.05)*bell(h,-5.43,5.32)
        knob=2.12*bell(y,14.8,3.8)*bell(h,-14.61,3.68)
        x+=(helix+scapha+crus+stem+lower+upper+concha+meatus+tragus+knob)*between(u,0,.41)*width
    return x,y


def ear(side,n=128,rows=116):
    rings=[]
    low,high=OUTLINE[0][0],OUTLINE[-1][0]
    for i in range(rows+1):
        h=low+(high-low)*(.5-.5*cos(pi*i/rows))
        ring=[]
        for k in range(n):
            a=k*side*2*pi/n
            x,y=pinna(h,a)
            ring.append((side*(x+side*.26*bell(h,14,9)),y+.35*side))
        rings.append((1667.4+h*(1+.009*side)+.73*side,ring))
    return loft(rings)
