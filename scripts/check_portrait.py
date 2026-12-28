"""Independent topology and pose check of the actual skinned portrait GLB.

blender -b -noaudio --factory-startup --python-exit-code 4 -P scripts/check_portrait.py -- *.glb
Pass --mouth-motion after -- to check lip folds and all crowns against
the moving face and one another at every exported animation sample.
Put --crowns 12 before --mouth-motion to read a historical arch. The
declared count is checked even if an entire pair of teeth is absent.
Use --lid-motion for hidden crossings at keys and halfway between.
Use --wet-motion to check the four tear lines at keys and halfway between.
Use --corner-motion to check each fold against the turning globe.

The ocular assemblies intentionally enter the skin. Check the continuous
face, ears and all sixteen crowns for both internal and mutual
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
from check_motion_surface import Export, intersections, motion_samples, volume


def crown_names(meshes, count):
    if count not in (12, 16):
        raise ValueError("expected 12 or 16 crowns")
    expected = tuple(f'{arch}_{i}_{side}' for arch in ('upper', 'lower')
                     for i in range(1, count//4+1) for side in 'LR')
    actual = [m["name"] for m in meshes if m["name"].startswith(("upper_", "lower_"))]
    if sorted(actual) != sorted(expected):
        raise ValueError("missing, duplicate or unexpected crowns")
    return expected


def lid_pairs(points, faces, eyes):
    """Pairs of nonadjacent skin triangles in the two sockets, in glTF head space.

    Express lengths in reference mm for the BVH too. The thin pocket behind
    each margin can intersect another fold without changing any anterior ray.
    """
    scale = np.linalg.norm(eyes[0] - eyes[1]) / 64.2
    if not np.isfinite(scale) or scale <= 0:
        raise ValueError("coincident or non-finite eye centres")
    points = (points - eyes.mean(axis=0)) / scale
    left, right = (eyes - eyes.mean(axis=0)) / scale
    bounds = np.stack([points[faces[:, i]] for i in range(3)])
    lo, hi = bounds.min(axis=0), bounds.max(axis=0)
    near = np.zeros(len(faces), dtype=bool)
    for eye in (left, right):
        window = (lo <= eye + [20, 18, 30]) & (hi >= eye - [20, 18, 4])
        mask = window.all(axis=1)
        if not mask.any():
            raise ValueError("missing skin around eye")
        near |= mask
    return local_pairs(points, faces, near)


def local_pairs(points, faces, near):
    """Report triangle numbers in the original face draw, including hidden layers."""
    original = np.flatnonzero(near)
    used, ids = np.unique(faces[near], return_inverse=True)
    pairs = sorted(intersections(points[used], ids.reshape(-1, 3).tolist()))
    return len(original), original[np.asarray(pairs, dtype=int)].tolist()


def mouth_pairs(points, faces, eyes):
    """Test both lip rolls and the inner lining in the moving head frame.

    Work in reference millimetres, with +Y up and +Z forward in glTF.
    Cover the cheeks past both commissures and the return below the jaw.
    Keep whole triangles crossing the box even if all vertices lie outside.
    """
    scale = np.linalg.norm(eyes[0] - eyes[1]) / 64.2
    if not np.isfinite(scale) or scale <= 0:
        raise ValueError("coincident or non-finite eye centres")
    points = (points - eyes.mean(axis=0)) / scale
    near = np.ones(len(faces), dtype=bool)
    for axis, (lo, hi) in enumerate(((-46., 46.), (-128., -32.), (-38., 74.))):
        column = points[:, axis][faces]
        near &= (column.min(axis=1) <= hi) & (column.max(axis=1) >= lo)
    if not near.any():
        raise ValueError("missing skin around mouth")
    return local_pairs(points, faces, near)


def lid_samples(skin):
    """Interpolate morph weights and joints before skinning, welding only rest duplicates."""
    joints = {skin.nodes[i]["name"]: i for i in skin.joints}
    eyes = [joints["eye.L"], joints["eye.R"]]
    _, first, ids = np.unique(skin.vertices, axis=0, return_index=True, return_inverse=True)
    ids = ids.ravel()
    faces = ids[skin.faces]
    rows = []
    for i, fraction, time in motion_samples(skin.times, "portrait"):
        points, world = skin.skin(i, fraction)
        if not np.array_equal(points, points[first[ids]]):
            raise ValueError(f"skin seam opened at {time:g} seconds")
        basis = skin.transforms(i, fraction)[joints["head"], :3, :3]
        count, pairs = lid_pairs(points[first] @ basis, faces, world[eyes] @ basis)
        rows.append(dict(sample=i, fraction=fraction, time_s=time, triangles=count, pairs=len(pairs),
                         first_pairs=pairs[:8]))
    return rows


def lid_motion(path):
    blob = path.read_bytes()
    skin = Export(path, shared_meshes=("face",), blob=blob)
    rows = lid_samples(skin)
    ok = not any(row["pairs"] for row in rows)
    print(json.dumps(dict(file=path.name, sha256=hashlib.sha256(blob).hexdigest(),
                          keys=len(skin.times), samples=rows, passed=ok), allow_nan=False), flush=True)
    return ok


WET_LINES = ("tear_R", "tear_L", "film_R", "film_L")


def wet_samples(model):
    """A closed sweep can turn through its own end cap while both lids stay clear."""
    faces = model.faces.tolist()
    faults, volumes = [], []
    for i, fraction, t in motion_samples(model.times, "tear line"):
        q, _ = model.skin(i, fraction)
        # Centre the very small tube before summing its signed tetrahedra.
        v = volume(q-q.mean(axis=0), model.faces)
        pairs = intersections(q, faces)
        if not np.isfinite(v):
            raise ValueError("non-finite tear volume")
        if pairs or v <= 0:
            faults.append(dict(time_s=float(t), volume_m3=v, pairs=len(pairs), first_pairs=pairs[:8]))
        volumes.append(v)
    return dict(samples=len(volumes), volume_m3=[min(volumes), max(volumes)], failures=faults)


def wet_motion(path):
    blob = path.read_bytes()
    results, clock = {}, None
    for name in WET_LINES:
        model = Export(path, shared_meshes=[name], blob=blob)
        unique, _ = welded(model, model.vertices)
        if len(unique) != 600 or len(unique) != len(model.vertices):
            raise ValueError(f"expected 60 ten-point rings on {name}")
        if clock is not None and not np.array_equal(clock, model.times):
            raise ValueError(f"different tear sample times on {name}")
        clock = model.times
        results[name] = wet_samples(model)
    ok = not any(r["failures"] for r in results.values())
    print(json.dumps(dict(file=path.name, sha256=hashlib.sha256(blob).hexdigest(),
                          keys=len(clock), lines=results, passed=ok), allow_nan=False), flush=True)
    return ok


def corner_samples(fold, globe):
    """Keep the lacrimal fold outside the turning globe, including between keys.

    The two surfaces can cross behind the upper lid. Test actual triangles,
    then cast from inside the eyeball to detect complete containment.
    Radial vertex gaps are diagnostic and can exceed surface clearance.
    """
    if not np.array_equal(fold.times, globe.times):
        raise ValueError("different eye and corner clocks")
    times, failures, gaps = [], [], []
    for i, fraction, t in motion_samples(fold.times, "eye corner"):
        points, _ = fold.skin(i, fraction)
        eye, _ = globe.skin(i, fraction)
        origin = eye.mean(axis=0)
        points = (points-origin)*1000.
        eye = (eye-origin)*1000.
        if not (np.isfinite(points).all() and np.isfinite(eye).all()):
            raise ValueError("non-finite ocular surface")
        v = volume(points-points.mean(axis=0), fold.faces)
        shell = volume(eye, globe.faces)
        if not 0 < v < shell:
            raise ValueError("inverted or oversized eye corner or inverted globe")
        a, b, c = eye[globe.faces].transpose(1, 0, 2)
        if not np.all(np.einsum("ij,ij->i", a, np.cross(b-a, c-a)) > 0):
            raise ValueError("globe must be star-shaped about its centre")
        faces = fold.faces.tolist()
        pairs = intersections(points, faces)
        corner = BVHTree.FromPolygons(points.tolist(), faces, all_triangles=True, epsilon=0)
        sphere = BVHTree.FromPolygons(eye.tolist(), globe.faces.tolist(), all_triangles=True, epsilon=0)
        crossings = sorted(corner.overlap(sphere))
        distances = []
        for vertex, radius in zip(points.tolist(), np.linalg.norm(points, axis=1), strict=True):
            if not radius:
                distances.append(0.)
                continue
            hit, _, _, d = sphere.ray_cast((0., 0., 0.), vertex)
            if hit is None or not np.isfinite(d):
                raise ValueError("missing globe surface")
            distances.append(float(radius)-d)
        gap = min(distances)
        if pairs or crossings or gap <= 0.:
            failures.append(dict(time_s=t, radial_gap_mm=gap, self_pairs=len(pairs), first_pairs=pairs[:8],
                                 crossings=len(crossings), first_crossings=crossings[:8]))
        times.append(t)
        gaps.append(gap)
    return dict(times_s=times, min_radial_gap_mm=min(gaps), failures=failures)


def corner_motion(path):
    blob = path.read_bytes()
    results, clock = {}, None
    for side in "LR":
        fold, globe = (Export(path, shared_meshes=[name+"_"+side], blob=blob)
                       for name in ("corner", "globe"))
        for part in (fold, globe):
            unique, _ = welded(part, part.vertices)
            if len(unique) != len(part.vertices):
                raise ValueError("unexpected eye seam")
        if clock is not None and not np.array_equal(clock, fold.times):
            raise ValueError("different left and right eye clocks")
        clock = fold.times
        results[side] = corner_samples(fold, globe)
    ok = not any(r["failures"] for r in results.values())
    print(json.dumps(dict(file=path.name, sha256=hashlib.sha256(blob).hexdigest(),
                          keys=len(clock), corners=results, passed=ok), allow_nan=False), flush=True)
    return ok


def lining_distance(tree, face_ids, crown):
    """Closest sampled crown vertex to the lining, in the GLB's metres.

    This is an upper bound on the surface gap. Edges can cross between
    vertices, so the separate triangle intersection test still decides
    whether the two surfaces cross.
    """
    if not len(crown) or not np.isfinite(crown).all():
        raise ValueError("missing or non-finite crown vertices")
    hits = (tree.find_nearest(point) for point in crown)
    gap, vertex, face = min((distance, i, triangle)
                            for i, (_, _, triangle, distance) in enumerate(hits)
                            if triangle is not None)
    if not np.isfinite(gap):
        raise ValueError("non-finite lining distance")
    return dict(distance_m=gap, crown_vertex=vertex, skin_triangle=int(face_ids[face]))


def mouth_motion(path, count=16):
    """Detect a crossing even on the hidden return below a lower canine.

    A projection along the face normal can miss this contact. Use every
    triangle on both arches and every skin triangle whose bounds can meet
    them. Recompute the bounds after morphing and skinning each sample.
    """
    blob=path.read_bytes()
    skin=Export(path,shared_meshes=('face',),blob=blob)
    if len(skin.times)<2:
        raise ValueError('expected an animated portrait')
    joints = {skin.nodes[i]["name"]: i for i in skin.joints}
    eyes = [joints["eye.L"], joints["eye.R"]]
    # UV and normal splits can give the same point several indices. Weld
    # once at rest and require the copies to agree after every deformation.
    _, first, ids = np.unique(skin.vertices, axis=0, return_index=True, return_inverse=True)
    faces = ids.ravel()[skin.faces]
    names = crown_names(skin.doc["meshes"], count)
    teeth={name:Export(path,shared_meshes=(name,),blob=blob) for name in names}
    rows=[]
    for i,t in enumerate(skin.times):
        points,world=skin.skin(i,0.)
        if not np.array_equal(points, points[first[ids.ravel()]]):
            raise ValueError(f"skin seam opened at {t:g} seconds")
        basis = skin.transforms(i, 0.)[joints["head"], :3, :3]
        triangles, crossings = mouth_pairs(points[first] @ basis, faces, world[eyes] @ basis)
        crowns={name:m.skin(i,0.)[0] for name,m in teeth.items()}
        arch=np.vstack(list(crowns.values()))
        # A triangle outside this box is at least a band away from every
        # vertex on every crown. Fall back to the whole head for a wider gap.
        band = .01
        lo,hi=arch.min(axis=0)-band,arch.max(axis=0)+band
        near=np.ones(len(skin.faces),dtype=bool)
        for axis in range(3):
            col=points[:,axis][skin.faces]
            near&=(col.min(axis=1)<=hi[axis])&(col.max(axis=1)>=lo[axis])
        face_ids = np.flatnonzero(near)
        if not len(face_ids):
            raise ValueError("no skin near the dental arch")
        used,indices=np.unique(skin.faces[near],return_inverse=True)
        lining=BVHTree.FromPolygons(points[used].tolist(),
            indices.reshape(-1,3).tolist(),all_triangles=True)
        distances = {name: lining_distance(lining, face_ids, p) for name,p in crowns.items()}
        if any(d["distance_m"] >= band for d in distances.values()):
            lining = BVHTree.FromPolygons(points.tolist(),skin.faces_list,all_triangles=True)
            distances = {name: lining_distance(lining, range(len(skin.faces)), p)
                         for name,p in crowns.items()}
        trees={'face':lining}
        hits={}
        for name,p in crowns.items():
            tree=BVHTree.FromPolygons(p.tolist(),teeth[name].faces_list,all_triangles=True)
            for other,test in trees.items():
                pairs=tree.overlap(test)
                if pairs:
                    hits[name+' '+other]=len(pairs)
            trees[name]=tree
        rows.append(dict(sample=i,time_s=float(t),intersections=hits,lining=distances,
                         skin_triangles=triangles,skin_pairs=len(crossings),first_pairs=crossings[:8]))
    ok=not any(row['intersections'] or row['skin_pairs'] for row in rows)
    print(json.dumps(dict(file=path.name,sha256=hashlib.sha256(blob).hexdigest(),
                          crowns=len(teeth),samples=rows,passed=ok),allow_nan=False),flush=True)
    return ok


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


def check(path, count=16):
    parts=[('face','pinna_L','pinna_R')]
    blob=path.read_bytes()
    head = Export(path, shared_meshes=parts[0], blob=blob)
    parts.extend((name,) for name in crown_names(head.doc["meshes"], count))
    parts.extend((k+'_'+side,) for k in ('globe','corner','tear','film') for side in 'LR')
    results=[]
    trees={}
    overlap={}
    crowns={'upper':[],'lower':[]}
    for names in parts:
        model=head if names == parts[0] else Export(path,shared_meshes=names,blob=blob)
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
    crowns = 16
    declared = files[:1] == ['--crowns']
    if declared:
        crowns = int(files[1])
        files = files[2:]
    modes = {"--mouth-motion": mouth_motion, "--lid-motion": lid_motion,
             "--wet-motion": wet_motion, "--corner-motion": corner_motion}
    run = modes.get(files[0], check) if files else check
    if run is not check:
        files = files[1:]
    if declared and run not in (mouth_motion, check):
        raise ValueError('--crowns requires the full portrait or mouth check')
    kwargs = dict(count=crowns) if declared else {}
    failures=[path for path in files if not run(Path(path), **kwargs)]
    if not files or failures:raise ValueError(f'no input or invalid portraits: {failures}')
