"""Produce original closed Sculta facial parts and bind them to the shared rig in millimetres."""
import argparse
from pathlib import Path
import json
import struct
import zlib

from sculpt.engine import Studio,Solid,digest
from sculpt.face import head,CLOSE,surface,lip_line
from sculpt import nasal,ocular,oral
from sculpt.dentition import crowns
from sculpt.ocular import globe,boundary,caruncle,aperture
from sculpt.auricle import ear
from sculpt.temple import ports,attach_ear
from sculpt.skeleton import EYE,influence
from sculpt.join import Shell,area2,pairs

COLUMNS=432
EAR_COLS=128
EAR_ROWS=116


def join_temples(parts):
    """Keep the named draw ranges, with one vertex pool across both joins."""
    shell=Shell()
    groups=[]
    def record(name,base,start):
        new_faces=shell.faces[start:]
        n=len({k for f in new_faces for k in f if k>=base})
        groups.append([name,n,sum(len(f)-2 for f in new_faces)])

    holes=ports(COLUMNS,CLOSE)
    rings=shell.patch(parts['face'],COLUMNS,'skull',top=True,
                      holes=[(a,b,c,d-c) for a,b,c,d in holes])
    # Triangulate the planar Sculta cut around the midpoint of its anterior
    # and posterior vertices. A fan starting on the rim has grazing triangles
    # that fold across the posterior wall after the shoulder warp.
    cut=rings[0]
    centre=len(shell.points)
    p,q=(shell.points[cut[i]] for i in (0,COLUMNS//2))
    shell.points.append(tuple((u+v)*.5 for u,v in zip(p,q,strict=True)))
    shell.tags.append('body')
    for a,b in pairs(cut):
        shell.face([centre,b,a])
    record('face',0,0)
    for name,sign,(low,_,col,_) in zip(('pinna_L','pinna_R'),(1,-1),holes,strict=True):
        base,start=len(shell.points),len(shell.faces)
        attach_ear(shell,parts.pop(name),rings[low][col],sign,EAR_COLS,EAR_ROWS)
        record(name,base,start)
    used=shell.finish(iterations=13,vertex_limit=400_000)
    parts['face']=Solid(shell.points,shell.tris)
    return groups,used


def corner_wall(points,quad):
    """Give opposite walls the same diagonal in the plane of the fold.

    The two walls share (x,z) stations and differ in depth. A fan from
    the first index can cut one wall across the other, even when the
    depth stays positive at every station. Use the shorter projected
    diagonal, with a geometric tie break independent of winding.
    """
    if len(quad)!=4:
        raise ValueError('expected a caruncle wall quad')
    xz=[(round(points[k][0]*1000),round(points[k][2]*1000)) for k in quad]
    if len(set(xz))!=4 or xz[0][1]==xz[2][1] or xz[1][1]==xz[3][1]:
        raise ValueError('collapsed or twisted caruncle wall')

    def diagonal(i):
        a,b=sorted((xz[i],xz[i+2]))
        return (a[0]-b[0])**2+(a[1]-b[1])**2,a,b

    i=min(range(2),key=diagonal)
    a,b,c,d=quad[i:]+quad[:i]
    return [(a,b,c),(a,c,d)]


def corner_cap(points,ring):
    """Span the caruncle across its thickness, preserving the Sculta rim."""
    # The thin ring bends around the eye. A fan from its first vertex
    # cuts back through the wall. At each x the two sides have a shared
    # station, so join them with a chord and split each strip in two.
    if len(ring)<4 or len(ring)%2:
        raise ValueError('unpaired caruncle rim')
    xyz={i:tuple(round(v*1000) for v in points[i]) for i in ring}
    if len(xyz)!=len(ring) or len({p[2] for p in xyz.values()})!=1:
        raise ValueError('invalid caruncle cap')
    first=min(range(len(ring)),key=lambda i:xyz[ring[i]][0])
    rim=ring[first:]+ring[:first]
    winding=0
    triangles=[]
    for i in range(len(rim)//2):
        a,b,c,d=rim[i],rim[i+1],rim[-i-1],rim[-i]
        if not xyz[a][0]==xyz[d][0]<xyz[b][0]==xyz[c][0]:
            raise ValueError('misaligned caruncle stations')
        for p,q,r in ((a,b,c),(a,c,d)):
            if q==r or p==r:
                continue  # the first and last chords end in a single point
            x,y,_=xyz[p]
            cross=(xyz[q][0]-x)*(xyz[r][1]-y)-(xyz[q][1]-y)*(xyz[r][0]-x)
            if not cross or winding*cross<0:
                raise ValueError('collapsed or crossed caruncle cap')
            winding=cross
            triangles.append((p,q,r))
    return triangles


def construct(studio):
    parts={'face':head(COLUMNS,CLOSE)}
    for sign,key in [(1,'L'),(-1,'R')]:
        parts['pinna_'+key]=ear(sign,EAR_COLS,EAR_ROWS,surface)
        parts['globe_'+key]=globe(sign)
        parts['corner_'+key]=caruncle(sign)
        parts['tear_'+key]=boundary(sign)
        parts['film_'+key]=boundary(sign,True)
    parts=studio.run('portrait_parts',parts)
    for key in ('corner_L','corner_R'):
        part=parts[key]
        part.faces=[triangle for f in part.faces
                    for triangle in (corner_cap(part.points,f) if len(f)>4 else corner_wall(part.points,f))]
    ocular.attach(studio,parts['face'],COLUMNS,CLOSE,surface)
    recess=nasal.attach(studio,parts['face'],COLUMNS,CLOSE)
    lining={}
    recess.update(oral.attach(studio,parts['face'],COLUMNS,CLOSE,lining=lining,close_up=True))
    parts.update(studio.run('anterior_arches',crowns()))
    regions,used=join_temples(parts)
    def remap(table):
        return {i:table[k] for i,k in enumerate(used) if k in table}
    return parts,regions,remap(recess),remap(lining)


def write_obj(path,parts):
    with path.open('x') as out:
        base=1
        for name,part in sorted(parts.items()):
            out.write('o '+name+'\n')
            for x,y,z in part.points:
                out.write(f'v {x:.6f} {y:.6f} {z:.6f}\n')
            for f in part.faces:
                out.write('f '+' '.join(str(base+j) for j in f)+'\n')
            base+=len(part.points)


def skin(name,p,attachment=None):
    if name.startswith('globe_'):
        return {105 if name.endswith('L') else 106:1.}
    if name.startswith('upper_'):return {103:1.}
    if name.startswith('lower_'):return {104:1.}
    return influence('skull' if p[2]>1532 else 'body',p,attachment)


def material_chart(name,p):
    """Signed millimetres above lip seam or upper lid on the rest surface.

    Outside the feature band a constant endpoint suffices for pigmentation.
    The chart carries no measurements of movement or contact.
    """
    x,_,z=p
    if name=='face':
        d=z-lip_line(x)
    elif name.startswith('globe_'):
        top,_=aperture(abs(x)-EYE[0],1 if name.endswith('_L') else -1)
        d=z-EYE[2]-top
    else:
        return 0
    return round(min(20.,max(-20.,d))*1000)


def encode(parts,regions,recess,lining):
    header=[]
    data=bytearray()
    for name,part in sorted(parts.items()):
        # Triangulate boundary loops for glTF. The pinnae share vertices
        # and normals with the face across both temporal ports.
        triangles=sum(len(face)-2 for face in part.faces)
        groups=regions if name=='face' else [[name,len(part.points),triangles]]
        if sum(n for _,n,m in groups)!=len(part.points) or sum(m for _,n,m in groups)!=triangles:
            raise ValueError(f'{name}: draw ranges do not partition the solid')
        header.append(groups)
        rounded=[tuple(round(v*1000) for v in p) for p in part.points]
        if len(set(rounded))!=len(rounded):
            raise ValueError(f'{name}: coincident vertices after packing')
        for index,(p,xyz) in enumerate(zip(part.points,rounded,strict=True)):
            weights=skin(name,p,lining.get(index) if name=='face' else None)
            links=sorted(((k,v) for k,v in weights.items() if v>0),key=lambda a:-a[1])
            if len(links)>4 or abs(sum(v for _,v in links)-1)>1e-5:
                raise ValueError('invalid joint binding')
            j,w=zip(*links,*([(0,0.)]*(4-len(links))))
            value=[round(v*65535) for v in w]
            value[0]+=65535-sum(value)
            j=[joint if weight else 0 for joint,weight in zip(j,value,strict=True)]
            cavity=round(255*recess.get(index,0.)) if name=='face' else 0
            if cavity:
                # Match the SCLFACE2 reader on the quantized position.
                x,y,z=xyz
                nose=1_631_000<=z<1_665_000 and abs(x)<=23_000 and y<=-76_000
                mouth=1_603_000<=z<1_632_000 and abs(x)<=27_000 and y<=-55_000
                if not (nose or mouth):
                    raise ValueError(f'face vertex {index}: recess outside nasal or oral chart at {xyz} um')
            data.extend(struct.pack('<iii4B4HhB',*xyz,*j,*value,material_chart(name,p),cavity))
        oriented=set()
        for f in part.faces:
            for i in range(1,len(f)-1):
                tri=(f[0],f[i],f[i+1])
                if not area2(*(rounded[k] for k in tri)):
                    raise ValueError(f'{name}: collapsed triangle after packing')
                for edge in pairs(tri):
                    if edge in oriented:
                        raise ValueError(f'{name}: repeated oriented edge')
                    oriented.add(edge)
                data.extend(struct.pack('<3I',*tri))
        if triangles!=2*len(rounded)-4 or any((b,a) not in oriented for a,b in oriented):
            raise ValueError(f'{name}: open or unexpected topology')
    meta=json.dumps(header,separators=(',',':')).encode('ascii')
    return b'SCLFACE2'+struct.pack('<II',len(meta),len(data))+meta+zlib.compress(data,6),header


def build(folder,exe=None):
    studio=Studio(folder,exe)
    parts,regions,recess,lining=construct(studio)
    write_obj(studio.path/'portrait.obj',parts)
    packed,index=encode(parts,regions,recess,lining)
    record=studio.receipt()
    record.update(columns=COLUMNS,rows=len(CLOSE),triangulated=index,sha256=digest(packed),
                  length_unit='micrometre')
    with (studio.path/'portrait.fpsolid').open('xb') as out:
        out.write(packed)
    with (studio.path/'portrait.json').open('x') as out:
        json.dump(record,out,indent=2,sort_keys=True)
        out.write('\n')
    return record['sha256']


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory',type=Path)
    parser.add_argument('--sculta',type=Path)
    args=parser.parse_args()
    print(build(args.directory,args.sculta))
