"""Inspect the neutral eyelid opening on each exported portrait GLB.

Cast parallel anterior rays through the actual bind triangles. Inside the
opening the globe must be foremost. Each column through the central arc
should cross a single interval, with the globe behind both rolls. This
check is independent of the equations used to author either surface.
With --against DIR, also compare the neutral pupil positions with the
same subjects in DIR, using the same filenames and the GLB person IDs.
Use --adult for the physical diameter check on the adult study fixtures.
"""
import argparse
from hashlib import sha256
import json
from math import atan, ceil, degrees, dist, floor, hypot, inf, isfinite
from pathlib import Path
from struct import calcsize, unpack_from, iter_unpack


POLE_LIMIT_MM = .01
ADULT_BAND_MM = (23., 25.)
SKIN = ('face', 'face_moving_left', 'face_moving_right')
GLOBES = ('globe_L', 'globe_R')


def join_skin(meshes):
    """Portraits have one skin. Whole people may split the mobile parts off it."""
    names = [name for name in SKIN if name in meshes]
    if len(names) not in (1, 3) or names[0] != 'face':
        raise ValueError('incomplete face or moving lid pair')
    points, faces = [], []
    for name in names:
        vertices, triangles = meshes[name]
        offset = len(points)
        points.extend(vertices)
        faces.extend((a+offset, b+offset, c+offset) for a,b,c in triangles)
    return points, faces


def pupil(points, uv):
    """The front and rear poles have the same projection on the iris map."""
    poles = [p for p, st in zip(points, uv, strict=True) if st == (.5, .5)]
    if len(poles) != 2 or not all(isfinite(v) for p in poles for v in p):
        raise ValueError("missing or ambiguous pupil")
    front, back = sorted(poles, key=lambda p: p[1])
    if front[1] >= back[1]:
        raise ValueError("coincident pupil poles")
    return front


def read(path, *, poles_only=False):
    raw = path.read_bytes()
    if len(raw) < 28:
        raise ValueError("short GLB header")
    magic, version, size, length, kind = unpack_from('<4s4I', raw)
    if (magic, version, size, kind) != (b'glTF', 2, len(raw), 0x4e4f534a) or length > size-28:
        raise ValueError('expected GLB 2.0')
    try:
        doc = json.loads(raw[20:20+length])
    except ValueError as exc:
        raise ValueError(f"invalid GLB header in {path.name}") from exc
    start = 28+length
    binary, tag = unpack_from('<I4s', raw, start-8)
    buffer, = doc["buffers"]
    used = buffer["byteLength"]
    if (tag != b'BIN\0' or start+binary != size or 'uri' in buffer
            or not 0 <= binary-used <= 3):
        raise ValueError('expected a single embedded bind buffer')

    def accessor(index, component, kind, fmt):
        if not 0 <= index < len(doc['accessors']):
            raise ValueError('invalid bind accessor')
        acc = doc['accessors'][index]
        if not 0 <= acc['bufferView'] < len(doc['bufferViews']):
            raise ValueError('invalid bind view')
        view = doc['bufferViews'][acc['bufferView']]
        if (acc['type'], acc['componentType']) != (kind, component):
            raise ValueError('unexpected element type')
        if view.get('byteStride') or acc.get('sparse'):
            raise ValueError('expected continuous bind coordinates')
        base, length = view.get('byteOffset', 0), view['byteLength']
        first = acc.get('byteOffset', 0)
        count = acc['count']*calcsize(fmt)
        if (view['buffer'] != 0 or base < 0 or base+length > used or first < 0
                or count <= 0 or first+count > length):
            raise ValueError('bind coordinates outside their buffer view')
        offset = start+base+first
        return iter_unpack(fmt, memoryview(raw)[offset:offset+count])

    meshes, poles = {}, {}
    for index, mesh in enumerate(doc['meshes']):
        name = mesh['name']
        if name not in GLOBES and (poles_only or name not in SKIN):
            continue
        if name in meshes:
            raise ValueError(f"duplicate mesh {name}")
        nodes = [node for node in doc['nodes'] if node.get('mesh') == index]
        if len(nodes) != 1 or any(k in nodes[0] for k in ('matrix', 'translation', 'rotation', 'scale')):
            raise ValueError(f"expected one untransformed bind mesh for {name}")
        prim, = mesh['primitives']
        if prim.get('mode', 4) != 4:
            raise ValueError(f"expected triangles for {name}")
        coords = accessor(prim['attributes']['POSITION'], 5126, 'VEC3', '<fff')
        points = [(x*1000, -z*1000, y*1000) for x,y,z in coords]
        if not points or not all(isfinite(v) for p in points for v in p):
            raise ValueError(f"missing or non-finite coordinates for {name}")
        if name in GLOBES:
            uv = accessor(prim['attributes']['TEXCOORD_0'], 5126, 'VEC2', '<ff')
            poles[name[-1]] = pupil(points, uv)
        component = doc['accessors'][prim['indices']]['componentType']
        if component not in (5123, 5125):
            raise ValueError('expected unsigned short or unsigned int face indices')
        fmt = '<H' if component == 5123 else '<I'
        indices = (i for i, in accessor(prim['indices'], component, 'SCALAR', fmt))
        faces = list(zip(indices, indices, indices, strict=True))
        if not faces or any(max(f) >= len(points) for f in faces):
            raise ValueError(f"missing or invalid triangles for {name}")
        meshes[name] = (points,faces)
    person = doc["asset"]["extras"]["id"]
    if not person or set(poles) != {"L", "R"}:
        raise ValueError("missing subject or globe")
    if not poles_only:
        meshes['face'] = join_skin(meshes)
    return meshes, dict(id=person, sha256=sha256(raw).hexdigest(), pupil_mm=poles)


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
                central_height_mm=scale*min(aperture,default=0.),
                min_roll_mm=min(gaps,default=0.),fragmented=fragmented[:5])


def compare(present, previous):
    if present["id"] != previous["id"]:
        raise ValueError("different person in neutral pupil comparison")
    delta = {s: dist(present["pupil_mm"][s], previous["pupil_mm"][s]) for s in "LR"}
    return dict(previous=previous, shift_mm=delta, limit_mm=POLE_LIMIT_MM,
                passed=all(v <= POLE_LIMIT_MM for v in delta.values()))


def diameter(mesh):
    """Transverse diameter in physical mm, independent of the sampling chart."""
    x = [p[0] for p in mesh[0]]
    if not x or not all(map(isfinite, x)):
        raise ValueError('missing or non-finite eye coordinates')
    width = max(x)-min(x)
    if not .3 < width/30.6 < 2.:
        raise ValueError('implausible size of the eye')
    return width


def adult_size(widths):
    lo, hi = ADULT_BAND_MM
    return set(widths) == {'L', 'R'} and all(lo <= x <= hi for x in widths.values())


def check(path, against=None, *, adult=False):
    meshes, summary = read(path)
    widths = {side: diameter(meshes['globe_'+side]) for side in 'LR'}
    scale = sum(widths.values())/61.2
    eyes = [opening(meshes['face'],meshes['globe_'+side],widths[side]/30.6) for side in 'LR']
    summary.update(diameter_mm=widths, adult_band_mm=ADULT_BAND_MM, require_adult=adult,
                   within_adult_band=adult_size(widths))
    # The authored central normal points forward. Allow half a degree
    # for triangulation, packing and the slight asymmetry of the lens.
    ok = (not adult or adult_size(widths)) and all(eye['corneal_tilt_deg']<=.5
             and not eye['fragmented'] and 5.<=eye['central_height']<=10.
             and eye['min_roll_mm']>0 for eye in eyes)
    if against:
        previous = against/path.name
        if previous.samefile(path):
            raise ValueError("expected a separate baseline file")
        _, origin = read(previous, poles_only=True)
        summary["comparison"] = compare(summary, origin)
        ok = ok and summary["comparison"]["passed"]
    print(json.dumps(dict(path=str(path), scale=scale, eyes=eyes, passed=ok, **summary), allow_nan=False))
    return ok


if __name__=='__main__':
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--adult', action='store_true', help='require 23–25 mm across each adult study globe')
    ap.add_argument('--against', type=Path, help='directory of earlier portraits for comparison')
    ap.add_argument('portrait',nargs='+',type=Path)
    args = ap.parse_args()
    reports = [check(p, args.against, adult=args.adult) for p in args.portrait]
    raise SystemExit(0 if all(reports) else 1)
