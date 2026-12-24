"""Shared Sculta primitives in millimetres. No mesh or image readers."""
from itertools import product
from math import atan2, cos, degrees, dist, floor, hypot, pi, sin, sqrt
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


def remesh(expr,voxel,turn=None):
    """Merge joined parts into one even skin. `turn` lays a thin plate along the grid meanwhile."""
    if turn:expr+=' | rot'+triple(turn)
    expr+=f' | remesh(voxel_size={number(voxel)})'
    return expr+' | rot'+triple([-a for a in turn]) if turn else expr


def relax(points,near,rounds,back=-.53):
    """Each pass pulls the points together and then pushes them apart a little more, so edges soften
    while the whole keeps its size (Taubin 1995)."""
    for step in ((.5,back) if back else (.5,))*rounds:
        points=[tuple(x+step*(sum(points[j][k] for j in around)/len(around)-x) for k,x in enumerate(p))
                for p,around in zip(points,near)]
    return points


def soften(points,faces,near,inner,outer,rounds):
    """Fill inner corners until they curve with a radius of at least `inner`, and round outer edges to
    `outer`. Whatever is curved more gently, such as a canal or a joint face, stays where it is."""
    points=[list(p) for p in points]
    triangles=[(f[0],f[i-1],f[i]) for f in faces for i in range(2,len(f))]
    size=[]
    for p,around in zip(points,near):
        size.append(sum(sum((points[j][k]-p[k])**2 for k in range(3)) for j in around)/len(around))
    for _ in range(rounds):
        normal=[[0.,0.,0.] for _ in points]
        for a,b,c in triangles:
            p,q,r=points[a],points[b],points[c]
            ux,uy,uz=q[0]-p[0],q[1]-p[1],q[2]-p[2]
            vx,vy,vz=r[0]-p[0],r[1]-p[1],r[2]-p[2]
            n=(uy*vz-uz*vy,uz*vx-ux*vz,ux*vy-uy*vx)
            for i in (a,b,c):
                m=normal[i]
                m[0]+=n[0];m[1]+=n[1];m[2]+=n[2]
        pull,rise,axes=[],[],[]
        for p,n,around in zip(points,normal,near):
            c=len(around)
            d=[sum(points[j][k] for j in around)/c-p[k] for k in range(3)]
            long=sqrt(n[0]*n[0]+n[1]*n[1]+n[2]*n[2]) or 1.
            u=(n[0]/long,n[1]/long,n[2]/long)
            pull.append(d)
            axes.append(u)
            rise.append(d[0]*u[0]+d[1]*u[1]+d[2]*u[2])
        out=[]
        for i,(p,d,u,around,h) in enumerate(zip(points,pull,axes,near,size)):
            # A ring of neighbours at distance h lies h*h/4 times the summed curvature off the point.
            # The mean over the neighbours leaves out single bumps, so these vanish.
            bend=(rise[i]+sum(rise[j] for j in around))/(len(around)+1)
            bend=min(h/4/inner,max(-h/4/outer,bend))
            out.append([p[k]+.5*(d[k]-bend*u[k]) for k in range(3)])
        points=out
    return [tuple(p) for p in points]


def nearest(p,a,b,c):
    """Closest point of a triangle (Ericson 2005, section 5.1.5)."""
    def dot(u,v):return u[0]*v[0]+u[1]*v[1]+u[2]*v[2]
    def minus(u,v):return (u[0]-v[0],u[1]-v[1],u[2]-v[2])
    def along(o,u,f,v=(0,0,0),g=0):return tuple(o[k]+u[k]*f+v[k]*g for k in range(3))
    ab,ac,ap=minus(b,a),minus(c,a),minus(p,a)
    d1,d2=dot(ab,ap),dot(ac,ap)
    if d1<=0 and d2<=0:return a
    bp=minus(p,b)
    d3,d4=dot(ab,bp),dot(ac,bp)
    if d3>=0 and d4<=d3:return b
    vc=d1*d4-d3*d2
    if vc<=0 and d1>=0 and d3<=0:return along(a,ab,d1/(d1-d3))
    cp=minus(p,c)
    d5,d6=dot(ab,cp),dot(ac,cp)
    if d6>=0 and d5<=d6:return c
    vb=d5*d2-d1*d6
    if vb<=0 and d2>=0 and d6<=0:return along(a,ac,d2/(d2-d6))
    va=d3*d6-d5*d4
    if va<=0 and d4>=d3 and d5>=d6:return along(b,minus(c,b),(d4-d3)/(d4-d3+d5-d6))
    f=1/(va+vb+vc)
    return along(a,ab,vb*f,ac,vc*f)


def settle(skin,exact,soft=None,rounds=(6,6,6),even=4,cell=4.):
    """Lay the stepped skin of `remesh` back on the exact solid and round only its seams. `soft` holds
    the smallest radius of inner corners and of outer edges, and the passes to reach them."""
    near=[set() for _ in skin.points]
    for f in skin.faces:
        for a,b in zip(f,f[1:]+f[:1]):
            near[a].add(b)
            near[b].add(a)
    near=[sorted(v) for v in near]
    cells={}
    for f in exact.faces:
        for i in range(2,len(f)):
            t=[exact.points[k] for k in (f[0],f[i-1],f[i])]
            lo,hi=([floor(end(q[k] for q in t)/cell) for k in range(3)] for end in (min,max))
            for key in product(*(range(a,b+1) for a,b in zip(lo,hi))):cells.setdefault(key,[]).append(t)
    ring=sorted(product((-1,0,1),repeat=3),key=lambda d:sum(map(abs,d)))
    def lay(p):
        """Nearest point of the exact solid within one cell. Cells beyond the best so far are skipped."""
        home=[floor(v/cell) for v in p]
        best,far=p,cell
        for step in ring:
            gap=0.
            for v,h,d in zip(p,home,step):
                if d:gap+=((v-h*cell) if d<0 else ((h+1)*cell-v))**2
            if gap>=far*far:continue
            for t in cells.get((home[0]+step[0],home[1]+step[1],home[2]+step[2]),()):
                q=nearest(p,*t)
                d=dist(p,q)
                if d<far:best,far=q,d
        return best
    for n in rounds[:-1]:skin.points=[lay(p) for p in relax(skin.points,near,n)]
    if soft:
        skin.points=soften(relax(skin.points,near,rounds[-1]),skin.faces,near,*soft)
        return
    # Points crowd on sharp edges. Plain averaging spreads them, at the cost of about .1 mm of a ball.
    skin.points=relax(relax(skin.points,near,even,0),near,rounds[-1])
