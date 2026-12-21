"""Build editable adult sections on the common Sculta rig. See docs/forms.md.

The authoring controls describe a longitudinally registered, bilateral mean.
They have no subject origin or image samples. The native compiler constructs
each solid. The pack uses coordinates from the returned meshes only.
"""
import json
from math import cos, sin, hypot, tau, isfinite
from pathlib import Path
import struct

from .engine import digest, loft, profile
from .trunk import TRUNK, LEG, CHEST_N, LEG_N
from .extremities import ARM, AN

COLUMNS = 64
DOMAINS = {'torso': (880, 1440, 10), 'leg': (100, 780, 10), 'arm': (960, 1300, 20)}
SPEC = Path(__file__).with_name('sections.json')


def periodic(coeff, turns):
    """Cubic B-spline with periodic angular knots. A turn starts laterally."""
    n = len(coeff)
    u = turns % 1 * n
    i = int(u)
    f = u-i
    weights = [(1-f)**3, 4-6*f*f+3*f**3, 1+3*f+3*f*f-3*f**3, f**3]
    return sum(w*coeff[(i+k-1) % n] for k,w in enumerate(weights))/6


def sections(key, spec):
    start, stop, step = DOMAINS[key]
    if key == 'arm':
        if (len(spec)<2 or spec[0][0]!=start or spec[-1][0]!=stop
                or any(p[0]>=q[0] for p,q in zip(spec,spec[1:]))):
            raise ValueError('invalid arm stations')
        for z in range(start, stop+1, step):
            # Width and depth calipers in tenths of a mm, missing spans
            # filled by a shape-preserving cubic in the station parameter.
            w,d = profile(spec,z)
            if not (250 < w < 1600 and 250 < d < 1600):
                raise ValueError('invalid arm diameter')
            row = []
            for k in range(COLUMNS):
                c, s = cos(tau*k/COLUMNS), sin(tau*k/COLUMNS)
                r = 1 / (20*hypot(c/w,s/d))
                row.append((r*c,r*s))
            yield z, row, [0.]*COLUMNS
        return
    for expected, (z, offset, radius, band) in zip(range(start, stop+1, step), spec, strict=True):
        if (expected!=z or abs(offset)>350 or len(radius)!=(40 if key=='torso' else 32)
                or len(band)!=16 or not all(160<=r<=2600 for r in radius)
                or not all(-12<=t<=80 for t in band)):
            raise ValueError('invalid spline control')
        row, tissue = [], []
        for k in range(COLUMNS):
            u = k/COLUMNS
            r = periodic(radius,u)/10
            row.append((r*cos(tau*u), offset/10+r*sin(tau*u)))
            # The fit is not positivity-constrained. Preserve negative
            # coefficients in the source. Only positive support adds volume.
            tissue.append(max(0., periodic(band,u)))
        yield z, row, tissue


def origin(key,z):
    if key=='torso':
        _,front,back,_ = profile(TRUNK,z)
        return 0., (front+back)/2
    x,y,*_ = profile(LEG if key=='leg' else ARM,z)
    return x,y


def section_at(mesh, columns, z, centre):
    """Intersect the corresponding Sculta reference sides at a given height."""
    rows = [mesh.points[k:k+columns] for k in range(0,len(mesh.points),columns)]
    if rows[0][0][2]>rows[-1][0][2]:
        rows.reverse()
    for a,b in zip(rows,rows[1:]):
        low, high = a[0][2], b[0][2]
        if low <= z <= high:
            f = (z-low)/(high-low)
            return [(x+f*(u-x)-centre[0], y+f*(v-y)-centre[1])
                    for (x,y,_),(u,v,_) in zip(a,b,strict=True)]
    raise ValueError('station outside reference')


def radial(row, angle):
    u, v = cos(angle), sin(angle)
    # Sign changes across the oriented ray. Deduplicate a shared vertex.
    hits = []
    for (x,y),(a,b) in zip(row,row[1:]+row[:1]):
        c,d = u*y-v*x, u*b-v*a
        if (c>0)==(d>0):
            continue
        t = c/(c-d)
        r = u*(x+t*(a-x))+v*(y+t*(b-y))
        if r>0:
            hits.append(r)
    if len(hits)!=1 or not isfinite(hits[0]):
        raise ValueError('ambiguous reference radius')
    return hits[0]


def build(studio, torso, hands):
    raw = SPEC.read_bytes()
    doc = json.loads(raw)
    if (doc['format']!='periodic_sections/1' or doc['normalization_mm']!=1800
            or doc['angular_order']!='lateral posterior medial anterior'
            or doc['units']!=['height_mm','offset_tenth_mm','radius_tenth_mm','outer_band_mm']
            or set(doc['forms'])!={'male','female'}):
        raise ValueError('unexpected adult section specification')
    base = {'torso': (torso['trunk'],CHEST_N), 'leg': (torso['thigh_shank_L'],LEG_N),
            'arm': (hands['arm_L'],AN)}
    payload = bytearray(b'SCLFORM1')
    for sex in ('male','female'):
        fields = doc['forms'][sex]
        series = {name:list(sections(name,fields[name])) for name in DOMAINS}
        solids = studio.run(sex,{name:loft([(z,row) for z,row,_ in rows])
                                for name, rows in series.items()})
        for key,rows in series.items():
            points = solids[key].points
            if len(points)!=len(rows)*COLUMNS:
                raise ValueError('unexpected form subdivision')
            for j,(z, expected, band) in enumerate(rows):
                row = points[j*COLUMNS:(j+1)*COLUMNS]
                cx,cy = origin(key,z)
                profile_xy = section_at(*base[key],z,(cx,cy))
                # At 0 turns the radial vector is horizontal.
                offset = row[0][1]
                payload.extend(struct.pack('<Hiii',z,round(cx*1000),round(cy*1000),round(offset*1000)))
                for k,(x,y,h) in enumerate(row):
                    if abs(h-z)>1e-5 or hypot(x-expected[k][0],y-expected[k][1])>1e-5:
                        raise ValueError('Sculta changed the orientation of a section')
                    orig = radial(profile_xy,tau*k/COLUMNS)
                    target = hypot(x,y-offset)
                    payload.extend(struct.pack('<3H',round(orig*100),round(target*100),
                                               round(band[k]*100)))
    facts = dict(recipe_sha256=digest(raw), format='SCLFORM1', columns=COLUMNS,
                 domains_mm=DOMAINS, sha256=digest(payload))
    return payload, facts
