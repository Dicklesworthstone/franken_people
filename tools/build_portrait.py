"""Produce original closed Sculta facial parts and bind them to the shared rig in millimetres."""
import argparse
from pathlib import Path
import json
import struct
import zlib

from sculpt.engine import Studio,digest
from sculpt.face import head,CLOSE
from sculpt.ocular import globe,boundary,caruncle
from sculpt.auricle import ear
from sculpt.skeleton import influence
from sculpt.join import area2,pairs

COLUMNS=432


def construct(studio):
    parts={'face':head(COLUMNS,CLOSE)}
    for sign,key in [(1,'L'),(-1,'R')]:
        parts['pinna_'+key]=ear(sign)
        parts['globe_'+key]=globe(sign)
        parts['corner_'+key]=caruncle(sign)
        parts['tear_'+key]=boundary(sign)
        parts['film_'+key]=boundary(sign,True)
    return studio.run('portrait',parts)


def skin(name,p):
    if name.startswith('globe_'):
        return {105 if name.endswith('L') else 106:1.}
    return influence('skull' if p[2]>1532 else 'body',p)


def encode(parts):
    header=[]
    data=bytearray()
    for name,part in sorted(parts.items()):
        # Keep every Sculta vertex. Triangulate boundary loops for glTF.
        triangles=sum(len(face)-2 for face in part.faces)
        header.append([name,len(part.points),triangles])
        rounded=[tuple(round(v*1000) for v in p) for p in part.points]
        if len(set(rounded))!=len(rounded):
            raise ValueError(f'{name}: coincident vertices after packing')
        for p,xyz in zip(part.points,rounded,strict=True):
            links=sorted(((k,v) for k,v in skin(name,p).items() if v>0),key=lambda a:-a[1])
            if len(links)>4 or abs(sum(v for _,v in links)-1)>1e-5:
                raise ValueError('invalid joint binding')
            j,w=zip(*links,*([(0,0.)]*(4-len(links))))
            value=[round(v*65535) for v in w]
            value[0]+=65535-sum(value)
            j=[joint if weight else 0 for joint,weight in zip(j,value,strict=True)]
            data.extend(struct.pack('<iii4B4H',*xyz,*j,*value))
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
    return b'SCLFACE1'+struct.pack('<II',len(meta),len(data))+meta+zlib.compress(data,6),header


def build(folder,exe=None):
    studio=Studio(folder,exe)
    parts=construct(studio)
    packed,index=encode(parts)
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
