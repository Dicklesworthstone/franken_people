"""Measure the upper-lid shadow and the angular size of a key light on a fitted cornea.

Read linear exposures from studio.mjs. Use the ordinary coloured view for
the white of the eye. The separate --cornea-key diagnostic suppresses the
iris colour and other lights, leaving the specular image of the first lamp.
Measure both spans at half the central brightness in reflected directions
from the actual GLB normals. See study_margin.py for the two camera poses.
"""
import argparse
import json
from pathlib import Path

import numpy as np

import check_face as face
from check_face import need
from study_files import matches, read

LIMITS = dict(angular_relative_error=0.10, upper_to_middle=0.85)
LUMA = np.array([0.2126, 0.7152, 0.0722])


def unit(v):
    magnitude = np.linalg.norm(v, axis=-1)
    need(np.isfinite(magnitude).all() and (magnitude > 0).all(), "invalid direction")
    return v / magnitude[..., None]


def dot(a, b):
    return (a*b).sum(axis=-1)


def det(a, b):
    return a[..., 0]*b[..., 1] - a[..., 1]*b[..., 0]


def angle(a, b):
    return float(np.arctan2(np.linalg.norm(np.cross(a, b)), dot(a, b)))


def panel(frame):
    source, = frame["lights"]
    vector = np.array(source["at"])
    centre = frame["photograph"]["aim"] + vector
    forward = unit(vector)
    side = unit(np.cross([0., 1., 0.], forward))
    up = np.cross(forward, side)
    half = np.array(source["half"])
    need(not source.get("round") and np.isfinite(half).all() and np.all(half > 0)
         and source["lux"] > 0, "expected a rectangular key")
    return centre, forward, np.stack([side, up]), half


class Camera:
    def __init__(self, frame, shape):
        optics = frame["optical"]
        self.position = np.array(optics["position"])
        self.forward = unit(optics["focus"] - self.position)
        right = unit(np.cross(self.forward, [0., 1., 0.]))
        self.axes = np.stack([right, np.cross(self.forward, right)])
        height, width = shape
        self.centre = np.array([width, height])*.5 - .5
        need(optics["roll"] == 0 and 0 < optics["fov"] < 120, "unsupported camera")
        self.focal = height / (2*np.tan(np.radians(optics["fov"])*.5))

    def depth(self, p):
        z = (p-self.position) @ self.forward
        need((z > 0.).all(), "geometry behind camera")
        return z

    def project(self, p):
        return self.centre + ((p-self.position) @ self.axes.T)*self.focal/self.depth(p)[..., None]


def bilinear(image, xy):
    x, y = xy.T
    need(((xy >= 0.) & (xy < np.array(image.shape[::-1])-1)).all(), "profile outside frame")
    i, j = x.astype(int), y.astype(int)
    u, v = x-i, y-j
    return ((1-v)*((1-u)*image[j, i] + u*image[j, i+1])
            + v*((1-u)*image[j+1, i] + u*image[j+1, i+1]))


class Eye:
    """The executed neutral frame in glTF metres, including the joint of the rotating globe."""
    def __init__(self, path, side="L"):
        need(side in ("L", "R"), "invalid eye side")
        self.side = side
        joint = 105 if side == "L" else 106
        self.head = head = face.Head(path)
        need(head.times[0] == 0., "missing first key")
        world = head.skeleton(0)
        self.joints = world @ head.bind
        self.pivot = world[joint, :3, 3]
        self.mm = float(np.linalg.norm(world[106, :3, 3]-world[105, :3, 3])/64.2)
        need(head.nodes[105]["name"] == "eye.L" and head.nodes[106]["name"] == "eye.R"
             and self.mm > 0., "missing eye")
        self.focus = self.pivot + 10*self.mm*world[head.parent[joint], :3, 2]
        self.chart = .5*(world[105, :3, 3]+world[106, :3, 3]) + self.mm*np.array([32., 0., 10.])
        file = face.File(path)
        mesh, = (m for m in file.doc["meshes"] if m.get("name") == "globe_"+side)
        prim, = mesh["primitives"]
        n = file.table(prim["attributes"]["NORMAL"]).astype(float)
        globe = head.meshes["globe_"+side]
        need(not globe.shapes and np.all(globe.weights[:, 0] == 1.)
             and np.all(globe.joints[:, 0] == joint), "expected a rigid globe")
        self.points = globe.at([], self.joints)
        self.normals = unit(n @ self.joints[joint, :3, :3].T)
        self.faces = globe.faces
        # The front pole is at the centre of the pupil in the neutral view.
        self.pole = self.points[np.argmax(self.points[:, 2])]
        self.radius = np.linalg.norm((self.points-self.pivot)[:, :2], axis=1)

    def shadow(self, frame, light):
        camera = Camera(frame, light.shape)

        def first(name):
            mesh = self.head.meshes[name]
            keys = self.head.strengths.get(name)
            p = mesh.at(keys[0] if keys is not None else mesh.strengths, self.joints)
            x, y = camera.project(p).T
            # In perspective it is reciprocal depth that is affine over a triangle.
            coords = np.column_stack([x, -1./camera.depth(p), y])
            return face.foremost(coords, mesh.faces, (0, 0), np.array(light.shape[::-1])-1, (1, 1)).T

        cover = [*self.head.skin, "corner_"+self.side, "tear_"+self.side, "film_"+self.side]
        visible = first("globe_"+self.side) < np.minimum.reduce([first(k) for k in cover])
        centre = camera.project(self.pole)[0]
        scale = self.mm * camera.focal / camera.depth(self.pole)
        return shade_bands(visible, light, centre, scale, self.side)

    def reflections(self, frame, light):
        """Intersect reflected viewing rays with the plane of the lamp."""
        camera = Camera(frame, light.shape)
        box = panel(frame)
        centre, forward, axes, half = box
        out = unit(camera.position-self.points)
        ray = 2*self.normals*dot(out, self.normals)[:, None]-out
        denom = ray @ forward
        distance = ((centre-self.points) @ forward)/np.where(denom > 0., denom, 1.)
        hit = self.points + ray*distance[:, None]
        uv = ((hit-centre) @ axes.T)/half
        # Keep the front of the real corneal cap. Beyond the limbus the
        # same lamp can appear again at a different curvature.
        front = (denom > 0.) & (dot(out, self.normals) > 0.) & (distance > 0.)
        tris = self.faces[front[self.faces].all(axis=1)]
        spans = {}
        for axis, name in enumerate(("horizontal", "vertical")):
            steps, xyz = section(self.points, uv, tris, self.radius, axis)
            xy = camera.project(xyz)
            # Reject a discontinuous branch, even if two separate reflections
            # together would look wide enough.
            need(np.linalg.norm(np.diff(xy, axis=0), axis=1).max() < 1.5, "split reflection")
            levels = bilinear(light, xy)
            spans[name] = extent(steps, levels, xyz[len(xyz)//2], centre, axes[axis]*half[axis])
        return spans


def shade_bands(visible, light, centre, scale, side="L"):
    """Compare like columns away from the iris and both corners.

    Sample 0.4 to 0.8 reference mm below the upper border, then 0.25 mm
    either side of mid-height. The medians suppress individual small vessels.
    """
    bands = {}
    need(side in ("L", "R"), "invalid eye side")
    outward = 1 if side == "L" else -1
    for label, sign in (("nasal", -outward), ("temporal", outward)):
        rows = []
        for i in range(light.shape[1]):
            if not 7.5 <= sign*(i-centre)/scale <= 10.:
                continue
            j = np.flatnonzero(visible[:, i])
            need(len(j) > 3.2*scale and np.all(np.diff(j) == 1), "obscured white")
            depth = (j-j[0])/scale
            upper = light[j[(depth >= .4) & (depth <= .8)], i]
            middle = light[j[np.abs(j-.5*(j[0]+j[-1])) <= .25*scale], i]
            need(len(upper) and len(middle) and np.median(middle) > 0., "missing scleral light")
            rows.append([np.median(upper), np.median(middle)])
        need(len(rows) >= 10, "insufficient scleral coverage")
        top, middle = np.array(rows).T
        ratio = float(np.median(top/middle))
        need(np.isfinite(ratio) and ratio > 0., "invalid shadow ratio")
        bands[label] = dict(columns=len(rows), upper=float(np.median(top)),
                            middle=float(np.median(middle)), upper_to_middle=ratio)
    return bands


def section(points, uv, triangles, radius, axis):
    """Read a complete cut through the centre of the reflected panel.

    Interpolate positions over the exported triangles in reflected lamp
    coordinates. Where two branches overlap, follow the one nearest the pole.
    """
    transverse = uv[triangles, 1-axis]
    tri = triangles[(transverse.min(axis=1) <= 0.) & (transverse.max(axis=1) >= 0.)]
    need(len(tri), "lamp misses cornea")
    a, b, c = uv[tri].transpose(1, 0, 2)
    steps = np.arange(-78, 79)/60.
    r = steps[:, None, None]*np.eye(2)[axis]
    area = det(b-a, c-a)
    area[area == 0.] = np.nan
    i, j = det(r-a, c-a)/area, det(b-a, r-a)/area
    weights = np.stack([1.-i-j, i, j], axis=2)
    valid = (weights >= -1e-10).all(axis=2)
    need(valid.any(axis=1).all(), "incomplete reflected profile")
    distance = (weights*radius[tri]).sum(axis=2)
    distance[~valid] = np.inf
    chosen = distance.argmin(axis=1)
    w = weights[np.arange(len(steps)), chosen]
    xyz = (w[..., None]*points[tri[chosen]]).sum(axis=1)
    return steps, xyz


def extent(steps, values, origin, centre, half):
    """Convert both measured half-height crossings and the physical edges into angles."""
    plateau = float(np.median(values[np.abs(steps) <= .25]))
    need(plateau > 0 and np.isfinite(values).all(), "missing catchlight")
    mid = len(values)//2
    edges = []
    for direction in (-1, 1):
        light, x = values[mid::direction], steps[mid::direction]
        falls = np.flatnonzero(light < plateau*.5)
        need(len(falls) and falls[0] > 0, "missing half-height crossing")
        i = falls[0]
        fraction = (plateau*.5-light[i-1])/(light[i]-light[i-1])
        edges.append(float(x[i-1] + fraction*(x[i]-x[i-1])))
    offset = centre-origin
    measured = angle(offset+edges[0]*half, offset+edges[1]*half)
    expected = angle(offset-half, offset+half)
    need(expected > 0., "zero lamp angle")
    return dict(expected_rad=expected, measured_rad=measured, fractions=edges,
                angular_relative_error=abs(measured/expected-1.), plateau=plateau)


def meter(folder, shot, size):
    """Use the original float buffer, before exposure and the display transform."""
    frame = shot["result"]
    raw = shot["linear"]
    path = folder / raw["file"]
    need(raw["file"] == Path(shot["file"]).stem+".rgba32f" and raw["format"] == "rgba32float-le"
         and matches(path, raw["sha256"]), "changed light buffer")
    rgba = np.fromfile(path, dtype="<f4").reshape(size["height"], size["width"], 4)
    need(np.isfinite(rgba).all() and (rgba[:, :, :3] >= 0.).all(), "non-finite or negative light")
    return frame, rgba[:, :, :3] @ LUMA


def faults(shadow, reflection):
    for name, result in shadow.items():
        if not 0. <= result["upper_to_middle"] <= LIMITS["upper_to_middle"]:
            yield f"{name} white too bright under lid"
    for axis, result in reflection.items():
        if not 0. <= result["angular_relative_error"] <= LIMITS["angular_relative_error"]:
            yield f"{axis} catchlight span differs by more than 10%"


def neutral(shots, side):
    """Select the same eye even if a pair of exposures lists the sides in different orders."""
    if side is None:
        i, shot = 0, shots[0]
    else:
        pairs = [(i, s) for i, s in enumerate(shots)
                 if s["shot"]["view"] == "iris."+side and s["shot"]["time"] == 0]
        need(len(pairs) == 1, "expected one neutral shot for iris."+side)
        i, shot = pairs[0]
    view = shot["shot"]["view"]
    need(view in ("iris", "iris.L", "iris.R") and shot["result"]["view"] == view
         and shot["file"] == f"{i:03}-{view}.png" and shot["shot"]["time"] == shot["result"]["time"] == 0,
         "expected neutral iris shot")
    return shot


def report(path, ordinary, isolated, side=None):
    images = []
    for folder in (ordinary, isolated):
        data = read(folder / "capture.json")
        need(matches(path, data["hashes"]["/person"]), "different eye model")
        images.append(meter(folder, neutral(data["shots"], side), data["viewport"]))
    (full, light), (key, specular) = images
    view = full["view"]
    need(view == key["view"] and light.shape == specular.shape, "unmatched eye or viewport")
    eye = Eye(path, "R" if view == "iris.R" else "L")
    # The key camera looks upwards to see the entire panel. Only its target is shared.
    target = eye.chart if view == "iris" else eye.focus
    for frame in (full, key):
        focus = np.asarray(frame["optical"]["focus"])
        need(focus.shape == (3,) and np.linalg.norm(focus-target) < 1e-7, "wrong eye focus")
    need(key["photograph"].get("diagnostic") == "cornea-key"
         and not full["photograph"].get("diagnostic") and key["photograph"]["bounce"] == 0
         and key["photograph"]["sky"]["lux"] == 0 and full["lights"][0] == key["lights"][0]
         and full["time"] == key["time"] == 0 and full["setup"] == key["setup"]
         and full["photograph"]["aim"] == key["photograph"]["aim"], "unmatched lamp diagnostic")
    shade = eye.shadow(full, light)
    reflection = eye.reflections(key, specular)
    need(set(shade) == {"nasal", "temporal"} and set(reflection) == {"horizontal", "vertical"},
         "incomplete sclera or panel measurement")
    failures = list(faults(shade, reflection))
    return dict(view=view, side=eye.side, setup=full["setup"], lights=full["lights"], shadow=shade, spans=reflection,
                limits=LIMITS, failures=failures, passed=not failures)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("model", type=Path)
    parser.add_argument("ordinary", type=Path)
    parser.add_argument("isolated", type=Path)
    parser.add_argument("--side", choices=("L", "R"), help="select a named iris in a paired capture")
    args = parser.parse_args()
    try:
        row = report(args.model, args.ordinary, args.isolated, args.side)
        line = json.dumps(row, allow_nan=False)
    except (OSError, face.Fault, ValueError, KeyError, IndexError, np.linalg.LinAlgError) as err:
        row = dict(passed=False, failures=[str(err)])
        line = json.dumps(row)
    print(line)
    return int(not row["passed"])


if __name__ == "__main__":
    raise SystemExit(main())
