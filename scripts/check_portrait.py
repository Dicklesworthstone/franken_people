"""Independent topology and pose check of the actual skinned portrait GLB.

blender -b -noaudio --factory-startup --python-exit-code 4 -P scripts/check_portrait.py -- *.glb

The ocular assemblies intentionally enter the skin. Check the continuous
face, ears and all twelve anterior crowns for both internal and mutual
intersections. Check each eye part separately. Run check_lids.py on
neutral files for the separate test of visible eye openings.
"""
import hashlib
import json
from math import atan2, degrees
from pathlib import Path
import sys

import numpy as np
from mathutils.bvhtree import BVHTree

sys.path.insert(0,str(Path(__file__).resolve().parent))
from check_motion_surface import Export, intersections, volume


def aperture(model,skin,crowns):
    """Visibility of the enamel from directly in front of the posed head.

    Measure on the skinned GLB, independent of the loft parameter, paint,
    focal length and lighting. A zero count alone does not prove contact.
    """
    world=model.transforms(0,0.)
    jaw=world[103,:3,:3].T@world[104,:3,:3]
    angle=degrees(atan2(jaw[2,1],jaw[1,1]))
    rotation=world[103,:3,:3]
    eye_spacing=np.linalg.norm(world[105,:3,3]-world[106,:3,3])
    # Half a rest millimetre horizontally, one eighth vertically.
    step=eye_spacing/64.2
    direction=tuple(-rotation[:,2])
    visible={}
    for arch,parts in crowns.items():
        points=np.vstack([p for p,_ in parts])
        offset=0
        triangles=[]
        for p,f in parts:
            triangles.extend((f+offset).tolist())
            offset+=len(p)
        tree=BVHTree.FromPolygons(points.tolist(),triangles,all_triangles=True,epsilon=0)
        front=points@rotation
        lo,hi=front.min(axis=0),front.max(axis=0)
        rays=0
        hits=0
        tallest=0
        for x in np.arange(lo[0],hi[0],step/2):
            column=0
            for y in np.arange(lo[1],hi[1],step/8):
                origin=tuple(rotation@[x,y,hi[2]+.1])
                _,_,i,depth=tree.ray_cast(origin,direction)
                if i is not None:
                    rays+=1
                    if skin.ray_cast(origin,direction,depth)[2] is None:
                        column+=1
            tallest=max(tallest,column)
            hits+=column
        if not rays:raise ValueError('missed entire dental arch')
        visible[arch]=dict(on_crowns=rays,visible=hits,max_exposed_mm=tallest*step*125.)
    return angle,visible


def welded(model,posed):
    # Only the UV seam may duplicate the same rest position. A split in the
    # normals, weights or positions of the posed mesh is a real discontinuity.
    _,first,ids=np.unique(model.vertices,axis=0,return_index=True,return_inverse=True)
    ids=ids.ravel()
    same=first[ids]
    for field in [posed,model.normals,model.weights,model.indices]:
        if not np.array_equal(field,field[same]):
            raise ValueError('discontinuous seam')
    faces=ids[model.faces]
    edges=np.vstack((faces[:,[0,1]],faces[:,[1,2]],faces[:,[2,0]]))
    # A directed edge and its reverse must each occur exactly once.
    code=edges[:,0]*len(first)+edges[:,1]
    reverse=edges[:,1]*len(first)+edges[:,0]
    if (len(faces)!=2*len(first)-4 or len(np.unique(code))!=len(code)
            or not np.array_equal(np.sort(code),np.sort(reverse))):
        raise ValueError('open, reversed or nonmanifold assembly')
    return posed[first],faces


def check(path):
    parts=[('face','pinna_L','pinna_R')]
    parts.extend((f'{arch}_{i}_{side}',) for arch in ('upper','lower') for i in (1,2,3) for side in 'LR')
    parts.extend((k+'_'+side,) for k in ('globe','corner','tear','film') for side in 'LR')
    results=[]
    blob=path.read_bytes()
    trees={}
    overlap={}
    crowns={'upper':[],'lower':[]}
    for names in parts:
        model=Export(path,shared_meshes=names,blob=blob)
        posed,_=model.skin(0,0.)
        points,faces=welded(model,posed)
        v=volume(points,faces)
        hits=intersections(points,faces.tolist())
        name=names[0]
        if name=='face' or name.startswith(('upper_', 'lower_')):
            tree=BVHTree.FromPolygons(points.tolist(),faces.tolist(),all_triangles=True,epsilon=0)
            if name!='face':
                crowns[name.split('_')[0]].append((points,faces))
                joint=103 if name.startswith('upper_') else 104
                if not np.all(model.indices[model.weights>0]==joint):
                    raise ValueError(f'{name} attached to wrong jaw')
                for key,other in trees.items():
                    crossing=tree.overlap(other)
                    if crossing:overlap[name+' '+key]=len(crossing)
            trees[name]=tree
        results.append(dict(part=names[0],vertices=len(points),triangles=len(faces),
            volume_m3=v,pairs=len(hits),samples=[points[faces[i,0]].tolist() for i,_ in hits[:3]]))
    # Hair is open ribbons, so it has no volume or closed surface to check here.
    drawn={m['name'].split('_moving')[0] for m in model.doc['meshes']}
    if drawn-{'hair','brows'}!={name for group in parts for name in group}:
        raise ValueError('unrecognised portrait surface inventory')
    ok=not overlap and all(r['pairs']==0 and r['volume_m3']>0 for r in results)
    angle,seen=aperture(model,trees['face'],crowns)
    if abs(angle)<1.e-5:
        ok=ok and all(s['visible']==0 for s in seen.values())
    if angle>=6.99:
        ok=ok and seen['upper']['visible']>0
    print(json.dumps(dict(file=path.name,sha256=hashlib.sha256(model.blob).hexdigest(),
                          parts=results,intersections=overlap,jaw_deg=angle,
                          enamel=seen,passed=ok),allow_nan=False),flush=True)
    return ok


if __name__=='__main__':
    if not __debug__:raise RuntimeError('enable assertions for GLB checks')
    files=sys.argv[sys.argv.index('--')+1:]
    failures=[path for path in files if not check(Path(path))]
    if not files or failures:raise ValueError(f'no input or invalid portraits: {failures}')
