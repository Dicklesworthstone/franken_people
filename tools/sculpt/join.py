"""Assemble Sculta patches along their ports, preserving handedness and station IDs."""
from collections import defaultdict
from math import dist, sqrt
from .skeleton import influence


def area2(p,q,r):
    x,y,z=(b-a for a,b in zip(p,q))
    u,v,w=(b-a for a,b in zip(p,r))
    return sqrt((y*w-z*v)**2+(z*u-x*w)**2+(x*v-y*u)**2)


def pairs(row):
    return zip(row,row[1:]+row[:1])


class Shell:
    def __init__(self):
        self.points=[]
        self.tags=[]
        self.faces=[]
        self.free=set()
        self.seams=set()
        self.waist=[]
        self.lip_weights={}
        self.stations={}

    def patch(self, part, cols, tag, bottom=False, top=False, holes=(), reverse=False):
        """Retain sidewalls, requested caps and deliberate rectangular ports."""
        base=len(self.points)
        self.points.extend(part.points)
        self.tags.extend([tag]*len(part.points))
        rings=[list(range(i,i+cols)) for i in range(base,len(self.points),cols)]
        if len(part.points)%cols or len(part.faces)!=cols*(len(rings)-1)+2:
            raise ValueError('unexpected loft structure')
        for k,f in enumerate(part.faces):
            if k==len(part.faces)-2:
                if not bottom:continue
            elif k==len(part.faces)-1:
                if not top:continue
            elif any(low <= k//cols < high and ((k%cols - start)%cols) < count
                     for low,high,start,count in holes):
                continue
            indices=[idx+base for idx in f]
            if reverse: indices.reverse()
            self.face(indices)
        return rings

    def face(self, f):
        for a,b in pairs(f):
            if (b,a) in self.free:
                self.free.remove((b,a))
            elif (a,b) in self.free:
                raise ValueError(f'inconsistent winding {a} {b}')
            else:
                self.free.add((a,b))
        self.faces.append(f)

    def band(self, part, cols, tag, thickness):
        """Close a native sheet around the limb at its mid-surface.

        The two ports remain open. The outside of a bent joint travels
        farther than the inside, so a row need not be a plane.
        """
        base=len(self.points)
        if len(part.points)%(2*cols):raise ValueError('unexpected band stations')
        for a,b in zip(part.points[::2],part.points[1::2],strict=True):
            if abs(dist(a,b)-thickness)>.000005:
                raise ValueError('band ply order or thickness changed')
            self.points.append(tuple((x+y)*.5 for x,y in zip(a,b)))
            self.tags.append(tag)
        rows=[list(range(i,i+cols)) for i in range(base,len(self.points),cols)]
        for lower,upper in zip(rows,rows[1:]):
            for (a,b),(d,c) in zip(pairs(lower),pairs(upper),strict=True):
                self.face([a,b,c,d])
        return rows

    def loops(self):
        chain=dict(self.free)
        if len(chain)!=len(self.free):
            raise ValueError('branching boundary')
        while chain:
            loop=[next(iter(chain))]
            while (i:=chain.pop(loop[-1]))!=loop[0]:loop.append(i)
            yield loop

    def border(self, anchor):
        return next(loop for loop in self.loops() if anchor in loop)

    def nearest(self,p):
        return min((i for i,j in self.free),key=lambda i:dist(p,self.points[i]))

    def web(self, a, b, i, j, half):
        # Bridge the facing arcs of adjacent digit roots. The two remaining
        # boundary arcs become the dorsal and palmar edges of the web.
        n=len(a)
        direct=1 if (a[i],a[(i+1)%n]) in self.free else -1
        other=1 if (b[j],b[(j+1)%n]) in self.free else -1
        for t in range(-half,half):
            f=[a[(i+direct*(t+1))%n],a[(i+direct*t)%n],
               b[(j-other*t)%n],b[(j-other*(t+1))%n]]
            self.face(f)
            self.seams.update(f)

    def join(self, first, second):
        """Connect ports of unlike resolutions with minimum cyclic edge cost."""
        a=self.border(first)
        b=self.border(second)[::-1]
        n,m=len(a),len(b)
        if second in a:raise ValueError('self-join')
        def cost(shift):
            return sum(dist(self.points[p],self.points[b[(round(k*m/n)+shift)%m]])**2
                       for k,p in enumerate(a))
        s=min(range(m),key=cost)
        b=b[s:]+b[:s]
        i=j=0
        self.seams.update(a+b)
        while i<n or j<m:
            f=[a[i%n],b[j%m]]
            di=(i+1)*m
            dj=(j+1)*n
            if dj<=di:
                j+=1
                f.append(b[j%m])
            if di<=dj:
                i+=1
                f.append(a[i%n])
            self.face(f)

    def finish(self, iterations=6, *, vertex_limit=65535):
        if self.free:raise ValueError(f'open surface {len(self.free)}')
        used=sorted({v for f in self.faces for v in f})
        remap={v:i for i,v in enumerate(used)}
        self.waist=[remap[k] for k in self.waist]
        weights=[influence(tag,p,self.lip_weights.get(i))
                 for i,(tag,p) in enumerate(zip(self.tags,self.points,strict=True))]
        # Harmonic relaxation is local to stitching bands. Do not smooth away
        # the authored landmarks on the rest of the surface or the waist ring.
        neighbors=defaultdict(set)
        for f in self.faces:
            for a,b in pairs(f):
                neighbors[a].add(b)
                neighbors[b].add(a)
        active={i:.54 for i in sorted(self.seams)}
        for k in [.42,.26,.10]:
            for i in list(active):
                for v in sorted(neighbors[i]):
                    if v not in self.waist: active.setdefault(v,k)
        for _ in range(iterations):
            changes={}
            for i,f in active.items():
                pts=sorted(neighbors[i])
                if not pts:continue
                point=tuple(x*(1-f)+sum(self.points[q][j] for q in pts)*f/len(pts)
                            for j,x in enumerate(self.points[i]))
                w=defaultdict(float,{j:x*(1-f) for j,x in weights[i].items()})
                for q in pts:
                    for j,x in weights[q].items(): w[j]+=f*x/len(pts)
                changes[i]=point,w
            for i,(point,w) in changes.items():
                self.points[i]=point
                weights[i]=w
        self.weights=[weights[i] for i in used]
        self.tags=[self.tags[i] for i in used]
        self.points=[self.points[i] for i in used]
        self.tris=[]
        for f in self.faces:
            row=[remap[i] for i in f]
            if len(row)==4:
                u,v,w,x=map(self.points.__getitem__,row)
                if dist(u,w)>dist(v,x):row=row[1:]+row[:1]
            for i in range(2,len(row)):
                self.tris.append((row[0],row[i-1],row[i]))
        self.validate(vertex_limit)
        return used

    def spread(self, share, steps, rate=.8, near=False, keep=None):
        """Ease skin weights across the surface without moving a point.

        `share(tag, point)` is 1 where a point takes the full rate and 0
        where its weights stay as authored. With `near`, a neighbor counts
        less the longer the edge to it, so rows of thin triangles leave no
        streaks. `keep` limits the joints of a vertex after every step. The
        compact export holds four, and dropping the rest there moves the skin.
        """
        mask={i:k for i,(tag,p) in enumerate(zip(self.tags,self.points,strict=True))
              if (k:=share(tag,p))>0}
        neighbors=defaultdict(set)
        for tri in self.tris:
            for a,b in pairs(tri):
                if a in mask:neighbors[a].add(b)
                if b in mask:neighbors[b].add(a)
        rings={}
        for i in mask:
            ring=sorted(neighbors[i])
            pull=[1/dist(self.points[i],self.points[q]) if near else 1 for q in ring]
            rings[i]=[(q,v/sum(pull)) for q,v in zip(ring,pull,strict=True)]
        for _ in range(steps):
            changes={}
            for i,k in mask.items():
                f=k*rate
                w=defaultdict(float,{j:x*(1-f) for j,x in self.weights[i].items()})
                for q,v in rings[i]:
                    for j,x in self.weights[q].items():w[j]+=f*x*v
                if keep and len(w)>keep:
                    top=sorted(w.items(),key=lambda it:(-it[1],it[0]))[:keep]
                    total=sum(x for _,x in top)
                    w=defaultdict(float,{j:x/total for j,x in top})
                changes[i]=w
            for i,w in changes.items():self.weights[i]=w

    def settle(self, hold, fade, step=1e-5):
        """Let a value run evenly over the skin between the points that hold it.

        `hold(tag, point)` gives the value of a fixed point and None where the
        surface decides. A free point takes the mean of its neighbors, each
        counted by the inverse length of its edge. `fade(tag)` is the distance
        in millimetres over which the value dies away by itself, or None.
        Successive over-relaxation, until no point moves by more than `step`.
        """
        value=[hold(tag,p) for tag,p in zip(self.tags,self.points,strict=True)]
        rings={i:set() for i,v in enumerate(value) if v is None}
        for tri in self.tris:
            for a,b in pairs(tri):
                if a in rings:rings[a].add(b)
                if b in rings:rings[b].add(a)
        rows=[]
        for i,ring in rings.items():
            value[i]=0.
            ring=sorted(ring)
            size=[dist(self.points[i],self.points[q]) for q in ring]
            reach=fade(self.tags[i])
            total=sum(1/v for v in size)+(sum(size)/(4*reach**2) if reach else 0)
            rows.append((i,[(q,1/v/total) for q,v in zip(ring,size,strict=True)]))
        for _ in range(2000):
            most=0.
            for i,ring in rows:
                change=1.9*(sum(value[q]*v for q,v in ring)-value[i])
                value[i]+=change
                most=max(most,abs(change))
            if most<step:return value
        raise ValueError('the value did not settle')

    def validate(self, vertex_limit):
        n=len(self.points)
        if n>vertex_limit:raise ValueError(f'{n} vertices exceed profile limit {vertex_limit}')
        oriented=set()
        for tri in self.tris:
            if area2(*(self.points[i] for i in tri))<1e-7:
                raise ValueError(f'degenerate triangle {tri}')
            for edge in pairs(tri):
                if edge in oriented:raise ValueError(f'duplicate oriented edge {edge}')
                oriented.add(edge)
        if len(self.tris)!=2*n-4 or any((j,i) not in oriented for i,j in oriented):
            raise ValueError('expected one closed genus zero surface')
        print(f'{n} vertices, {len(self.tris)} triangles, {len(oriented)//2} edges')
