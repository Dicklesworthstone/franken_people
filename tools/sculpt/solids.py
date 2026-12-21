"""Shared Sculta primitives in millimetres. No mesh or image readers."""
from math import atan2, cos, degrees, dist, hypot, pi, sin, sqrt
from .engine import ellipse, loft, number, profile, power


def triple(p):
    return '('+','.join(map(number,p))+')'


def oval(p, radii, n=24, rotation=None):
    expr=f'sphere(1,segs={n},rings={max(n//2,8)}) | scale'+triple(radii)
    if rotation:
        expr+=' | rot'+triple(rotation)
    return expr+' | move'+triple(p)


def pipe(path, width, depth=None, n=12):
    """Oriented elliptical cross section transported around a path."""
    pts=','.join(triple(p) for p in path)
    section=','.join(triple(p) for p in ellipse(0,0,width,depth or width,n))
    return f'sweep([{section}],[{pts}])'


def sections(table, n=24, step=5, shape=None):
    """Profile = z, centre x,y, radii, optional squareness. End caps must be convex."""
    out=[]
    for i,(z,*_) in enumerate(table):
        count=max(1,round((table[i+1][0]-z)/step)) if i<len(table)-1 else 1
        for j in range(count):
            height=z+(table[i+1][0]-z)*j/count if j else z
            x,y,rx,ry,*exp=profile(table,height)
            row=[]
            for k in range(n):
                t=2*pi*k/n
                dx,dy=power(cos(t),exp[0] if exp else 1),power(sin(t),exp[0] if exp else 1)
                if shape:dx,dy=shape(height,dx,dy)
                row.append((x+rx*dx,y+ry*dy))
            out.append((height,row))
    return loft(out)


# Axial distance, two normalized radii and local x/y offsets.
SPINDLE=[(0,.10,.10,0,0),(.06,.31,.27,0,0),(.18,.68,.58,0,0),(.37,.97,.97,0,0),
         (.51,1,1,0,0),(.69,.82,.79,0,0),(.87,.51,.43,0,0),(.96,.26,.21,0,0),
         (1,.09,.09,0,0)]
SHAFT=[(0,.36,.40,0,0),(.03,.85,.91,0,0),(.085,1,1,0,0),(.16,.79,.77,0,0),
       (.32,.61,.57,0,0),(.61,.57,.53,0,0),(.79,.68,.69,0,0),(.89,.94,.85,0,0),
       (.94,.98,.87,0,0),(.99,.62,.55,0,0),(1,.32,.26,0,0)]


def axis(a,b,width,depth=None,curve=SPINDLE,offset=(0.,0.),twist=0,n=16):
    """Draw curved elliptical sections along the local +Z axis, then place them."""
    dx,dy,dz=(q-p for p,q in zip(a,b))
    d=dist(a,b)
    beta=degrees(atan2(hypot(dx,dy),dz))
    azimuth=degrees(atan2(dy,dx))
    rings=[]
    for t,r,s,x,y in curve:
        f=sin(pi*t)
        rings.append((t*d,ellipse(x+offset[0]*f,y+offset[1]*f,width*r,(depth or width)*s,n)))
    expr=loft(rings)
    if twist:expr+=' | rot'+triple((0,0,twist))
    return expr+' | rot'+triple((0,beta,0))+' | rot'+triple((0,0,azimuth))+' | move'+triple(a)


def rounded(a,b,rx,ry,steps=16,n=24):
    curve=[((1-cos(pi*i/steps))/2,max(.028,sin(pi*i/steps)),
            max(.028,sin(pi*i/steps)),0,0) for i in range(steps+1)]
    return axis(a,b,rx,ry,curve,n=n)
