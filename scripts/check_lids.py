"""Inspect the neutral eyelid opening on each exported portrait GLB.

Cast parallel anterior rays through the actual bind triangles. Inside the
opening the globe must be foremost. Each column through the central arc
should cross a single interval, with the globe behind both rolls. This
check is independent of the equations used to author either surface.
"""
import argparse
import json
from math import atan, ceil, degrees, floor, hypot, inf, isfinite
from pathlib import Path
from struct import unpack_from, iter_unpack


def read(path):
    raw = path.read_bytes()
    magic, version, size, length, kind = unpack_from('<4s4I', raw)
    if (magic, version, size, kind) != (b'glTF', 2, len(raw), 0x4e4f534a):
        raise ValueError('expected GLB 2.0')
    doc = json.loads(raw[20:20+length])
    start = 28+length

    def accessor(index, component, kind, fmt):
        acc = doc['accessors'][index]
        view = doc['bufferViews'][acc['bufferView']]
        if (acc['type'], acc['componentType']) != (kind, component):
            raise ValueError('unexpected element type')
        if view.get('byteStride') or acc.get('sparse'):
            raise ValueError('expected continuous bind coordinates')
        offset = start+view.get('byteOffset', 0)+acc.get('byteOffset', 0)
        count = acc['count']*(12 if kind == 'VEC3' else 4)
        return iter_unpack(fmt, memoryview(raw)[offset:offset+count])

    for mesh in doc['meshes']:
        name = mesh['name']
        if name not in ('face', 'globe_L', 'globe_R'):
            continue
        prim, = mesh['primitives']
        coords = accessor(prim['attributes']['POSITION'], 5126, 'VEC3', '<fff')
        points = [(x*1000, -z*1000, y*1000) for x,y,z in coords]
        indices = (i for i, in accessor(prim['indices'], 5125, 'SCALAR', '<I'))
        yield name,(points,list(zip(indices, indices, indices, strict=True)))


# Spacing is relative to the subject's own eyeball. Eyes can lie wide apart or close together
# without being larger or smaller.
DEN = 8
COLUMNS = 15*DEN
ROWS = 11*DEN


def first_hit(mesh, cx, cz, scale):
    points, faces = mesh
    cols, rows = 2*COLUMNS+1, 2*ROWS+1
    hit = [[inf]*rows for _ in range(cols)]
    unit = DEN/scale
    local = [((x-cx)*unit+COLUMNS,y,(z-cz)*unit+ROWS) for x,y,z in points]
    for a,b,c in faces:
        x,y,z = local[a]
        p,q,r = local[b]
        u,v,w = local[c]
        i0, i1 = max(0,ceil(min(x,p,u))), min(cols-1,floor(max(x,p,u)))
        if i0>i1:continue
        j0, j1 = max(0,ceil(min(z,r,w))), min(rows-1,floor(max(z,r,w)))
        if j0>j1:continue
        p,q,r = p-x,q-y,r-z
        u,v,w = u-x,v-y,w-z
        det = p*w-u*r
        if abs(det)<1e-10:continue
        for i in range(i0,i1+1):
            for j in range(j0,j1+1):
                s = ((i-x)*w-(j-z)*u)/det
                t = ((j-z)*p-(i-x)*r)/det
                if s>=-1.e-8 and t>=-1.e-8 and s+t<=1.+1.e-8:
                    hit[i][j] = min(hit[i][j],y+s*q+t*v)
    return hit


def centre(mesh):
    xyz = zip(*mesh[0], strict=True)
    x,_,z = [(min(v)+max(v))/2 for v in xyz]
    return x,z


def corneal_tilt(lens, scale):
    """Angle from anterior, using surface depths alone at the centre of a neutral eye."""
    # Opposite rays one chart millimetre from the centre cancel the
    # even part of the corneal bulge. Both distances scale with the eye.
    x,z = COLUMNS,ROWS
    left,right = lens[x+DEN][z],lens[x-DEN][z]
    up,down = lens[x][z+DEN],lens[x][z-DEN]
    if not all(map(isfinite, (left,right,up,down))):
        raise ValueError('missing central cornea')
    return degrees(atan(hypot(left-right,up-down)/(2*scale)))


def opening(face, globe, scale):
    x,z = centre(globe)
    skin = first_hit(face,x,z,scale)
    lens = first_hit(globe,x,z,scale)
    intervals = []
    gaps = []
    fragmented = []
    for i,(s,g) in enumerate(zip(skin,lens,strict=True)):
        u = (i-COLUMNS)/DEN
        if abs(u)>12:continue
        if not all(map(isfinite,s)):
            raise ValueError('missing lid triangle')
        exposed = [j for j,(a,b) in enumerate(zip(s,g,strict=True)) if b<a]
        if not exposed:
            fragmented.append((u,0))
            continue
        lo, hi = exposed[0], exposed[-1]
        if len(exposed)!=hi-lo+1:
            fragmented.append((u,hi-lo+1-len(exposed)))
        intervals.append((u,(lo-ROWS)/DEN,(hi-ROWS)/DEN))
        for j in (lo-DEN,hi+DEN):
            if not 0<=j<len(g) or not isfinite(g[j]):
                raise ValueError('opening outside the lid chart')
            gaps.append(g[j]-s[j])
    aperture = [b-a for u,a,b in intervals if abs(u)<=4.]
    return dict(corneal_tilt_deg=corneal_tilt(lens, scale),
                continuous_columns=len(intervals)-sum(k>0 for _,k in fragmented),
                central_height=min(aperture,default=0.),
                min_roll_mm=min(gaps,default=0.),fragmented=fragmented[:5])


def check(path):
    meshes = dict(read(path))
    def breadth(side):
        x = [p[0] for p in meshes['globe_'+side][0]]
        return max(x)-min(x)
    scale = (breadth('L')+breadth('R'))/61.2
    if not .3<scale<2.:raise ValueError('implausible size of the eyes')
    eyes = [opening(meshes['face'],meshes['globe_'+side],scale) for side in 'LR']
    # The authored central normal points forward. Allow half a degree
    # for triangulation, packing and the slight asymmetry of the lens.
    ok = all(eye['corneal_tilt_deg']<=.5
             and not eye['fragmented'] and 5.<=eye['central_height']<=10.
             and eye['min_roll_mm']>0 for eye in eyes)
    print(json.dumps(dict(path=str(path), scale=scale, eyes=eyes, passed=ok)))
    return ok


if __name__=='__main__':
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('portrait',nargs='+',type=Path)
    reports = [check(p) for p in ap.parse_args().portrait]
    raise SystemExit(0 if all(reports) else 1)
