"""The only geometry front end. Pipe solids into an isolated native Sculta process."""
from dataclasses import dataclass
from hashlib import sha256
from math import cos, sin, exp, pi, copysign, isfinite, sqrt, dist
from pathlib import Path
import json
import os
import re
import shutil
import subprocess


def digest(data):
    return sha256(data).hexdigest()


def between(x, a, b):
    t = min(1.0, max(0.0, (x - a) / (b - a)))
    return t*t*(3 - 2*t)


def bell(x, center, radius):
    return exp(-((x-center)/radius)**2)


def power(x, k):
    return copysign(abs(x)**k, x)


def mix(p, q, f):
    return tuple(x+(y-x)*f for x, y in zip(p, q, strict=True))


def profile(table, z):
    """Shape preserving cubic section interpolation. Column zero is station."""
    if z <= table[0][0]:
        return table[0][1:]
    if z >= table[-1][0]:
        return table[-1][1:]
    i = next(j for j in range(len(table)-1) if z < table[j+1][0])
    a, b = table[i:i+2]
    h = b[0]-a[0]
    t = (z-a[0])/h
    def slope(j, k):
        return (table[j+1][k]-table[j][k])/(table[j+1][0]-table[j][0])
    def derivative(j, k):
        if j == 0 or j == len(table)-1:
            return slope(i, k)
        l, r = slope(j-1, k), slope(j, k)
        if l*r <= 0:
            return 0
        return 2*l*r/(l+r)
    return [a[k]+(b[k]-a[k])*(3-2*t)*t*t + h*t*(1-t)*
            ((1-t)*derivative(i, k)-t*derivative(i+1, k))
            for k in range(1, len(a))]


def stations(*pairs):
    """Specify just the station breakpoints and desired interval size in mm."""
    out = []
    for (z, step), (end, _) in zip(pairs, pairs[1:]):
        steps = max(1, round((end-z)/step))
        out.extend(z+(end-z)*i/steps for i in range(steps))
    return out+[pairs[-1][0]]


def number(x):
    if not isfinite(x):
        raise ValueError('non-finite section')
    return f'{x:.6f}'.rstrip('0').rstrip('.') if abs(x) >= 0.0000005 else '0'


def loft(rings):
    n = len(rings[0][1])
    out = []
    for z, row in rings:
        if n < 3 or len(row) != n:
            raise ValueError('inconsistent loft')
        pts = ','.join('('+number(x)+','+number(y)+')' for x,y in row)
        out.append('('+number(z)+',['+pts+'])')
    return 'loft([' + ','.join(out) + '],exact=true,align=false)'


def ellipse(cx, cy, rx, ry, count, power_xy=1.0):
    return [(cx+rx*power(cos(i*2*pi/count), power_xy),
             cy+ry*power(sin(i*2*pi/count), power_xy)) for i in range(count)]


@dataclass
class Solid:
    points: list
    faces: list


def sheet(design,columns,wall):
    """Native sheet in row order. The compiler emits both plies per station."""
    def triple(p):
        return '('+','.join(map(number,p))+')'
    if columns<2 or len(design)%columns:raise ValueError('incomplete sheet')
    grid=['['+','.join(map(triple,design[i:i+columns]))+']'
          for i in range(0,len(design),columns)]
    return 'sheet(['+','.join(grid)+'],thickness='+number(wall)+')'


def insert_sheet(studio,name,part,solid,rows,cols,n,design,wall=.04):
    """Join the exterior ply of a native sheet to a rectangular loft port."""
    port=[i*n+j for i in rows for j in cols]
    if len(design)!=len(port):raise ValueError('unexpected chart dimensions')
    patch=studio.run(name,{part:sheet(design,len(cols),wall)})[part]
    if len(patch.points)!=2*len(port):raise ValueError('unexpected sheet inventory')
    for i,k in enumerate(port):
        front,back=patch.points[2*i:2*i+2]
        if abs(dist(front,back)-wall)>.000005 or dist(front,design[i])>wall/2+.000005:
            raise ValueError('sheet sample order or thickness changed')
        a,b=divmod(i,len(cols))
        if a in (0,len(rows)-1) or b in (0,len(cols)-1):
            if dist(solid.points[k],front)>wall/2+.000005:
                raise ValueError('patch misses its cranial port')
        else:
            solid.points[k]=front


def obj(path):
    solids = {}
    count = 0
    for line in path.read_text('ascii').splitlines():
        words = line.split()
        if not words or words[0].startswith('#'):
            continue
        if words[0] == 'o':
            name = words[1]
            if name in solids:
                raise ValueError('duplicate Sculta part')
            solid = solids[name] = Solid([], [])
            base = count + 1
        elif words[0] == 'v':
            solid.points.append(tuple(map(float, words[1:4])))
            count += 1
        elif words[0] == 'f':
            f = tuple(int(s.split('/')[0])-base for s in words[1:])
            if len(f) < 3 or min(f) < 0 or max(f) >= len(solid.points):
                raise ValueError('unexpected Sculta OBJ indexing')
            solid.faces.append(f)
    return solids


class Studio:
    def __init__(self, folder, exe=None):
        self.path = Path(folder).resolve()
        self.path.mkdir(parents=True, exist_ok=False)
        self.exe = Path(exe or os.getenv('SCULTA') or shutil.which('sculta') or
                        '/dp/sculta/target/release/sculta').resolve(strict=True)
        self.version = subprocess.check_output([self.exe, '--version'], text=True,
                                               timeout=15).strip()
        if self.version != 'sculta 0.4.8-dev':
            raise RuntimeError('Requalify the Sculta version before changing the compiler.')
        self.log = {}

    def run(self, job, pieces, preamble=''):
        if not pieces or not all(re.fullmatch('[a-zA-Z][a-zA-Z0-9_]*', x)
                                 for x in [job, *pieces.keys()]):
            raise ValueError('invalid assembly name')
        code = 'units("mm")\n' + preamble + '\n' + ''.join(
            k+'='+v+'\n' for k,v in pieces.items())
        if re.search(r'\b(load|read|import|include)\b', code, re.I):
            raise ValueError('external geometry forbidden')
        script = self.path/(job+'.sculta')
        with script.open('x', encoding='ascii') as f:
            f.write(code)
        path = self.path/(job+'.obj')
        # Passing only text on stdin keeps the compiler independent of a model cache.
        proc = subprocess.run([self.exe, 'eval', '--strict', '--no-fs', '--json',
                               '--scene', '--out', path.name, '-'], cwd=self.path,
                              text=True, input=code, capture_output=True, timeout=180)
        if proc.returncode:
            raise RuntimeError(f'{job}: Sculta exited {proc.returncode} ' +
                               (proc.stderr or proc.stdout)[:720])
        report = json.loads(proc.stdout)
        if (not report['ok'] or report.get('boolean_approximate') is not False or
                set(report['parts']) != set(pieces)):
            raise ValueError('incomplete or approximated Sculta build')
        summaries = {}
        for name, facts in sorted(report['parts'].items()):
            if (not facts['watertight'] or not facts['consistent_winding'] or
                    facts['non_manifold_edges'] or facts['non_manifold_verts'] or
                    facts['degenerate_faces'] or not isfinite(facts['signed_volume']) or
                    facts['components'] != 1 or facts['signed_volume'] <= 0 or
                    facts['nan_verts'] or facts['boundary_edges']):
                raise ValueError(f'invalid solid {name} {facts}')
            summaries[name] = [facts['verts'], facts['faces'], facts['components']]
        solids = obj(path)
        if set(solids) != set(pieces):
            raise ValueError('OBJ inventory differs from source')
        for name, part in solids.items():
            if [len(part.points),len(part.faces)] != summaries[name][:2]:
                raise ValueError(f'{name} OBJ lost geometry')
        self.log[job] = dict(source=digest(code.encode('ascii')),
                             obj=digest(path.read_bytes()), parts=summaries)
        return solids

    def receipt(self):
        return {'sculta': self.version, 'jobs': self.log}
