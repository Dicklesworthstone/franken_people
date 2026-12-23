"""Attach the auricles to open ports in the temporal surface."""
from math import pi, hypot, dist, atan2, tau
from .face import N, NZ, head, surface
from .auricle import ear
from .join import pairs

COLUMNS=38
ROWS=36
LOW=5
HIGH=26
BACK=18
FRONT=29


def skull_parts():
    return dict(head=head(inspection=True),ear_L=ear(1,COLUMNS,ROWS,surface),
                ear_R=ear(-1,COLUMNS,ROWS,surface))


def ports(n,zs):
    row=lambda z: min(range(len(zs)),key=lambda i: abs(z-zs[i]))
    low,high=row(1637.25),row(1692.)
    a,b=round(308*n/N),round(326*n/N)
    return [(low,high,a,b),(low,high,n-b,n-a)]


def attach_ear(shell,part,anchor,side,cols,rows):
    start=round((BACK if side==1 else -FRONT)*cols/COLUMNS)
    if cols%4==0:start-=side*cols//4
    start%=cols
    width=round((FRONT-BACK)*cols/COLUMNS)
    low,high=round(LOW*rows/ROWS),round(HIGH*rows/ROWS)
    rings=shell.patch(part,cols,'skull',bottom=True,top=True,
                      holes=[(low,high,start,width)])
    # The heights of head rings are concentrated at the lids and nares.
    # Matching *indices* to the much more uniform ear grid makes a diagonal
    # crease over the attachment. Match by distance around each port.
    def perimeter(loop):
        k=min(range(len(loop)),key=lambda i:
              dist(shell.points[loop[i]][1:],(-4.,1666.)))
        loop=loop[k:]+loop[:k]
        s=[0.]
        for a,b in pairs(loop):
            s.append(s[-1]+dist(shell.points[a],shell.points[b]))
        return loop+loop[:1],[v/s[-1] for v in s]
    a,u=perimeter(shell.border(anchor))
    b,v=perimeter(shell.border(rings[low][start])[::-1])
    shell.seams.update(a+b)
    i=j=0
    while i<len(a)-1 or j<len(b)-1:
        face=[a[i],b[j]]
        if j==len(b)-1 or (i<len(a)-1 and u[i]+u[i+1]<v[j]+v[j+1]):
            i+=1
            face.append(a[i])
        else:
            j+=1
            face.append(b[j])
        shell.face(face)


def meridian(points,anchors):
    """Retain the authored 3D turns even on very short arcs of the lips.

    The error bound concerns this column of the native loft. It is
    independent of body mass and of the camera used to inspect it.
    """
    keep=set(anchors)
    stack=list(zip(anchors,anchors[1:]))
    while stack:
        i,j=stack.pop()
        if j==i+1:continue
        x,y,z=points[i]
        u,v,w=points[j]
        length=dist(points[i],points[j])
        err,index=0.,0
        for k in range(i+1,j):
            a,b,h=points[k]
            # In the nasal chart a meridian can turn back on itself
            # vertically. Interpolate by grid parameter on that arc.
            if y < -53 and 1605<z<1666 and abs(x)<33:
                t=(NZ[k]-NZ[i])/(NZ[j]-NZ[i])
            else:
                t=(h-z)/(w-z)
            miss=hypot(a-x-t*(u-x),b-y-t*(v-y),h-z-t*(w-z))
            if miss>err:err,index=miss,k
        detail=(y<-52 and 1580<z<1714)
        if err<(.044 if detail else .133):
            if length<(2.92 if detail else 6.6):continue
            index=(i+j)//2
        keep.add(index)
        stack.extend([(i,index),(index,j)])
    return sorted(keep)


def cranium(shell,solid,holes,lining):
    # Concentrate the index budget on the face. Stitch along every pair
    # of meridians without splitting or interpolating a native vertex.
    if N!=384 or len(solid.points)!=N*len(NZ):
        raise ValueError('unexpected cranial grid')
    anchors=sorted({0,len(NZ)-1,*[i for a,b,c,d in holes for i in (a,b)]})
    def stride(i):
        d=abs(i-N//2)
        return 1 if d<=72 else 2 if d<=136 else 4
    columns=[i for i in range(N) if i%stride(i)==0]
    grid={}
    for col in columns:
        pts=solid.points[col::N]
        strip={}
        for k in meridian(pts,anchors):
            strip[k]=len(shell.points)
            if k*N+col in lining:
                shell.lip_weights[strip[k]]=lining[k*N+col]
            shell.points.append(pts[k])
            shell.tags.append('skull')
        grid[col]=strip
    for left,right in pairs(columns):
        a,b=grid[left],grid[right]
        i=j=0
        rows=sorted(set(a)|set(b))
        for k in rows[1:]:
            face=[a[i],b[j]]
            if k in b:
                face.append(b[k])
                j=k
            if k in a:
                face.append(a[k])
                i=k
            if not any(c<=left<d and low<k<=high for low,high,c,d in holes):
                shell.face(face)
    shell.face([grid[i][len(NZ)-1] for i in columns])
    return grid


def neck_join(shell,head,neck):
    """Synchronize the two differently sampled borders by physical angle."""
    a,b=shell.border(head),shell.border(neck)[::-1]
    def angle(i):
        x,y,_=shell.points[i]
        return atan2(x,14.-y)
    direction=1 if (angle(a[1])-angle(a[0]))%tau<pi else -1
    def ordered(row):
        start=min(range(len(row)),key=lambda i:abs(angle(row[i])))
        row=row[start:]+row[:start]
        turns=[direction*angle(row[0])]
        for p,q in pairs(row):
            turns.append(turns[-1]+(direction*(angle(q)-angle(p)))%tau)
        if abs(turns[-1]-turns[0]-tau)>1e-6:
            raise ValueError('neck meridians out of order')
        return row+row[:1],turns
    (a,u),(b,v)=ordered(a),ordered(b)
    shell.seams.update(a+b)
    i=j=0
    while i<len(a)-1 or j<len(b)-1:
        face=[a[i],b[j]]
        if j==len(b)-1 or (i<len(a)-1 and u[i]+u[i+1]<v[j]+v[j+1]):
            i+=1
            face.append(a[i])
        else:
            j+=1
            face.append(b[j])
        shell.face(face)


def attach_head(shell,parts,port,lining):
    holes=ports(N,NZ)
    skull=cranium(shell,parts['head'],holes,lining)
    neck_join(shell,skull[0][0],port)
    for name,side,(low,_,col,_) in zip(('ear_L','ear_R'),(1,-1),holes,strict=True):
        attach_ear(shell,parts[name],skull[col][low],side,COLUMNS,ROWS)
