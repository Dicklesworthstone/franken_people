"""Decode the exported skeleton and evaluate the actual skinned triangles in Blender.

blender -b -noaudio --factory-startup --python-exit-code 4 -P scripts/check_motion_surface.py -- *.glb
Use a Blender build with NumPy. Accept packed single-body GLBs from people.
With --overlay inspect just the fitted skin in a static atlas export.
"""
import argparse
import hashlib
import json
from pathlib import Path
import struct
import sys

import numpy as np


def motion_samples(times, part):
    """Yield key index, interpolation fraction and seconds, including every midpoint."""
    if len(times) < 2 or not np.isfinite(times).all() or np.any(np.diff(times) <= 0):
        raise ValueError(f"expected an animated {part} with increasing finite times")
    for i, t in enumerate(times):
        yield i, 0., float(t)
        if i+1 < len(times):
            yield i, 0.5, (float(t)+float(times[i+1]))/2


def rotation(q):
    x, y, z, w = np.asarray(q)/np.linalg.norm(q)
    return np.array([
        [1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
        [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
        [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)],
    ])


def interpolate(a, b, t, prop):
    if prop in ("translation","weights"):
        return a+t*(b-a)
    dot = np.dot(a,b)
    if dot < 0:
        b, dot = -b, -dot
    if dot > 0.9995:
        return a+t*(b-a)
    angle = np.arccos(dot)
    return (np.sin((1-t)*angle)*a + np.sin(t*angle)*b)/np.sin(angle)


def fitted_rig(doc, shared):
    """Read only the fitted rig. Loose strands can extend it with chains off the head."""
    nodes, skins = doc["nodes"], doc["skins"]
    assert len(skins)==1 or (shared and len(skins)==2)
    skin = skins[0]
    joints = skin["joints"]
    assert joints==list(range(len(joints))) and skin["skeleton"]==0
    # Each draw occurs once. Only the hair is allowed to use another skin.
    draws = sorted((n["mesh"],n["skin"]) for n in nodes if "mesh" in n)
    expected = [(i,int(m.get("name")=="hair" and len(skins)==2))
                for i,m in enumerate(doc["meshes"])]
    assert draws==expected
    loose = set()
    if len(skins)==2:
        extra = skins[1]
        assert any(s==1 for _,s in draws) and extra["skeleton"]==0
        assert extra["joints"][:len(joints)]==joints
        suffix = extra["joints"][len(joints):]
        loose = set(suffix)
        assert loose and len(loose)==len(suffix) and min(loose)>=len(joints)
        for i in loose:
            assert nodes[i]["name"].startswith("hair") and "mesh" not in nodes[i]
    parents = [None]*len(joints)
    attached = set()
    for i in joints+sorted(loose):
        for child in nodes[i].get("children",[]):
            assert i<child
            if child in loose:
                assert child not in attached and (i in loose or nodes[i]["name"]=="head")
                attached.add(child)
            else:
                assert i not in loose and child<len(joints) and parents[child] is None
                parents[child] = i
    assert attached==loose and None not in parents[1:]
    return skin, parents


class Export:
    def __init__(self, path, *, shared_meshes=None, blob=None):
        self.blob = path.read_bytes() if blob is None else blob
        kind, version, length, n, chunk = struct.unpack_from("<4sIII4s", self.blob)
        assert (kind,version,length,chunk) == (b"glTF",2,len(self.blob),b"JSON")
        try:
            doc = json.loads(self.blob[20:20+n])
        except ValueError as err:
            raise ValueError(f"invalid GLB JSON in {path.name}") from err
        size, dtype = struct.unpack_from("<I4s", self.blob, 20+n)
        self.start = 28+n
        assert dtype==b"BIN\0" and self.start+size==length
        self.doc = doc
        self.nodes = doc["nodes"]
        if shared_meshes is None:
            mesh, = doc["meshes"]
            extras = []
        else:
            # Separate named draw calls can make up a single skinned surface.
            meshes = {m["name"]:m for m in doc["meshes"]}
            assert len(meshes) == len(doc["meshes"])
            # Skin that expressions move is drawn apart from the rest, as name_moving_side.
            pieces = [n for name in shared_meshes
                      for n in [name,*(k for k in meshes if k.startswith(name+"_moving"))]]
            mesh, *extras = [meshes[name] for name in pieces]
        skin, self.parents = fitted_rig(doc, shared_meshes is not None)
        primitive, = mesh["primitives"]
        self.joints = skin["joints"]
        self.binds = self.read(skin["inverseBindMatrices"]).reshape(-1,4,4).transpose(0,2,1)
        attr = primitive["attributes"]
        draws = [primitive]
        for part in extras:
            draw, = part["primitives"]
            assert draw["attributes"].keys()==attr.keys()
            draws.append(draw)
        # Each draw has its own points. Number them one after another.
        def attribute(draw, key):
            index = draw["attributes"][key]
            values = self.read(index)
            accessor = doc["accessors"][index]
            if key.startswith("WEIGHTS_") and accessor.get("normalized"):
                # Hair and the portrait use glTF unsigned normalized skin weights. Retain
                # access to the raw integers via read() for topology checks.
                if accessor["componentType"] not in (5121, 5123):
                    raise ValueError(f"expected unsigned normalized weights in accessor {index}")
                values = values.astype(np.float64) / np.iinfo(values.dtype).max
            return values
        def gather(key):
            return np.concatenate([attribute(draw, key) for draw in draws])
        self.vertices = gather("POSITION")
        self.normals = gather("NORMAL")
        # Each draw has its own shapes and strengths too. A shape leaves the points of other draws.
        self.targets, self.strengths = [], []
        indices, offset = [], 0
        for part,draw in zip([mesh,*extras],draws):
            shapes = draw.get("targets",[])
            weights = part.get("weights",[])
            assert len(weights) == len(shapes)
            self.strengths.append((doc["meshes"].index(part),np.array(weights,dtype=float)))
            count = self.doc["accessors"][draw["attributes"]["POSITION"]]["count"]
            for entry in shapes:
                target = np.zeros_like(self.vertices)
                target[offset:offset+count] = self.read(entry["POSITION"])
                self.targets.append(target)
            # A compact local index can refer to a point beyond 65535 after concatenation.
            indices.append(self.read(draw["indices"]).astype(np.int64)+offset)
            offset += count
        self.default = np.concatenate([weights for _,weights in self.strengths])
        self.faces = np.concatenate(indices).reshape(-1,3)
        self.faces_list = self.faces.tolist()
        self.groups = sum(k.startswith("WEIGHTS_") for k in attr)
        assert self.groups in (1,3) and self.joints==list(range(len(self.binds)))
        def join(key):
            return np.hstack([gather(key+str(i)) for i in range(self.groups)])
        self.weights = join("WEIGHTS_")
        self.indices = join("JOINTS_")
        assert self.indices.max()<len(self.joints) and self.weights.min()>=0.
        assert np.abs(self.weights.sum(axis=1)-1).max()<1e-6
        assert not np.any(self.indices[self.weights==0])
        self.channels = {}
        self.times = None
        for animation in doc.get("animations",[]):
            for channel in animation["channels"]:
                sampler = animation["samplers"][channel["sampler"]]
                assert sampler.get("interpolation","LINEAR")=="LINEAR"
                times = self.read(sampler["input"]).flatten()
                assert np.all(np.diff(times)>0)
                if self.times is None:
                    self.times = times
                assert np.array_equal(self.times,times)
                key = (channel["target"]["node"],channel["target"]["path"])
                assert key not in self.channels and key[1] in ("rotation","translation","weights")
                values = self.read(sampler["output"])
                if key[1]=="weights":
                    of = self.nodes[key[0]]["mesh"]
                    own = [len(weights) for m,weights in self.strengths if m==of]
                    if not own:
                        assert shared_meshes is not None
                        continue
                    key = (of,"weights")
                    values = values.reshape(len(times),own[0])
                assert len(values)==len(times)
                self.channels[key] = values
        if self.times is None:
            self.times = np.array([0.])

    def read(self, index):
        a = self.doc["accessors"][index]
        item = {5121:"u1",5123:"<u2",5125:"<u4",5126:"<f4"}[a["componentType"]]
        width = {"SCALAR":1,"VEC3":3,"VEC4":4,"MAT4":16}[a["type"]]
        def read(view,dtype,count):
            v = self.doc["bufferViews"][view["bufferView"]]
            assert not v.get("byteStride") and v["buffer"]==0
            off = view.get("byteOffset",0)
            assert off+count*np.dtype(dtype).itemsize<=v["byteLength"]
            return np.frombuffer(self.blob,dtype,count,self.start+v.get("byteOffset",0)+off)
        if "sparse" in a:
            assert "bufferView" not in a and item=="<f4" and width==3
            s = a["sparse"]
            kind = s["indices"]["componentType"]
            if kind not in (5123,5125):
                raise ValueError(f"unexpected sparse index type {kind}")
            rows = read(s["indices"],"<u2" if kind==5123 else "<u4",s["count"])
            assert len(rows)>0 and np.all(rows[1:]>rows[:-1])
            assert rows[-1]<a["count"]
            raw = np.zeros((a["count"],width),dtype=item)
            raw[rows] = read(s["values"],item,s["count"]*width).reshape(-1,width)
        else:
            raw = read(a,item,a["count"]*width).reshape(-1,width)
        return raw.astype(np.float64) if item=="<f4" else raw

    def transforms(self, index, fraction):
        world = np.empty_like(self.binds)
        for i,parent in enumerate(self.parents):
            def value(name,default):
                values = self.channels.get((i,name))
                if values is None:
                    return self.nodes[i].get(name,default)
                if fraction==0:
                    return values[index]
                return interpolate(values[index],values[index+1],fraction,name)
            a = np.eye(4)
            a[:3,:3] = rotation(value("rotation",[0,0,0,1]))
            a[:3,3] = value("translation",[0,0,0])
            world[i] = world[parent]@a if parent is not None else a
        return world

    def skin(self, index, fraction):
        world = self.transforms(index,fraction)
        matrices = world@self.binds
        vertices = self.vertices
        if self.targets:
            control = []
            for mesh,weights in self.strengths:
                values = self.channels.get((mesh,"weights"))
                if values is not None:
                    weights = values[index] if fraction==0 else interpolate(
                        values[index],values[index+1],fraction,"weights")
                control.extend(weights)
            vertices = self.vertices.copy()
            for weight,target in zip(control,self.targets,strict=True):
                vertices += weight*target
        points = np.zeros_like(self.vertices)
        for col,weights in zip(self.indices.T,self.weights.T,strict=True):
            active = np.nonzero(weights)[0]
            m = matrices[col[active]]
            moved = np.einsum("ijk,ik->ij",m[:,:3,:3],vertices[active])
            points[active] += (moved+m[:,:3,3])*weights[active,None]
        assert np.isfinite(points).all()
        return points,world[:,:3,3]


def intersections(vertices, faces):
    from mathutils.bvhtree import BVHTree
    tree = BVHTree.FromPolygons(vertices.tolist(), faces, all_triangles=True, epsilon=0)
    hits = []
    for i,j in tree.overlap(tree):
        if i<j:
            a,b,c = faces[i]
            other = faces[j]
            if a not in other and b not in other and c not in other:
                hits.append((i,j))
    return hits


def volume(points, faces):
    a,b,c = points[faces].transpose(1,0,2)
    return float(np.einsum("ij,ij->",a,np.cross(b,c)))/6


def verify(path, args):
    model = Export(path, shared_meshes=["FP · Fitted envelope"] if args.overlay else None)
    if args.overlay:
        assert not model.channels, "expected a static atlas overlay"
    rest = volume(model.vertices,model.faces)
    assert rest>0.
    reference = path.with_suffix(".obj")
    expected = None
    if len(model.times)==1 and reference.is_file():
        with reference.open(encoding="utf-8") as lines:
            pts = np.array([line.split()[1:4] for line in lines if line.startswith("v ")],dtype=float)
        expected = pts[:,[0,2,1]]*[1.,1.,-1.]
        assert expected.shape==model.vertices.shape
    spans = []
    pairs = []
    failures = []
    ground = []
    deltas = []
    missing = 0
    current = None
    edges = [(i,j) for i,j in enumerate(model.parents) if j is not None]
    previous = None
    saved = {}
    for k in range(len(model.times)):
        for t in ([0.,.5] if args.midpoints and k<len(model.times)-1 else [0.]):
            if k%args.stride and k!=len(model.times)-1:
                missing += 1
                continue
            points,joints = model.skin(k, t)
            if expected is not None:
                current = np.linalg.norm(points-expected,axis=1)
            ground.append(float(points[:,1].min()))
            spans.append(np.linalg.norm(joints[[i for i,_ in edges]]-joints[[j for _,j in edges]],axis=1))
            deltas.append(volume(points, model.faces)/rest-1.)
            if previous is not None and np.array_equal(points,previous):
                hits = saved["hits"]
            else:
                hits = intersections(points,model.faces_list)
                saved["hits"] = hits
                previous = points
            pairs.append(len(hits))
            if hits:
                failures.append({"frame":k+t,"pairs":len(hits),"examples":hits[:4]})
    deviation = np.max(np.abs(np.asarray(spans)-spans[0]))
    result = dict(file=path.name,sha256=hashlib.sha256(model.blob).hexdigest(),
                  weight_groups=model.groups,frames=len(pairs),omitted=missing,
                  max_joint_length_drift_m=float(deviation),ground_m=[min(ground),max(ground)],
                  volume_delta_fraction=[min(deltas),max(deltas)],failed_frames=len(failures),
                  max_pairs=max(pairs),failures=failures)
    if current is not None:
        result.update(obj_max_m=float(np.max(current)),obj_p95_m=float(np.percentile(current,95)))
    print(json.dumps(result,allow_nan=False),flush=True)
    return not failures and deviation<1e-6


if __name__=="__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("glb", type=Path, nargs="+")
    parser.add_argument("--stride", type=int,default=1)
    parser.add_argument("--midpoints",action="store_true")
    parser.add_argument("--overlay",action="store_true",help="check the static fitted envelope")
    options = parser.parse_args(sys.argv[sys.argv.index("--")+1:])
    if options.stride<1:
        parser.error("Stride must be positive.")
    errors = [f.name for f in options.glb if not verify(f,options)]
    if errors:
        raise ValueError("Surface or joint discrepancy in " + ", ".join(errors))
