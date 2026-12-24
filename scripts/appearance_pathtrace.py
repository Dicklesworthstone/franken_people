"""Render the same static study assets and optics in Cycles, for diagnosis only.

Called by study_appearance.py in an empty factory Blender process. Never
reads the private reference folder. Does not participate in studio acceptance.
"""
from hashlib import sha256
import json
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector, Quaternion


def xyz(v):
    """Stock glTF importer maps (x,y,z) to (x,-z,y)."""
    return Vector((v[0], -v[2], v[1]))


def linear(color):
    def channel(n):
        v = n / 255
        return v / 12.92 if v <= .04045 else ((v + .055) / 1.055)**2.4
    return tuple(channel((color >> s) & 255) for s in (16, 8, 0))


def light(scene, aim, lamp):
    delta = xyz(lamp["at"])
    source = bpy.data.lights.new("panel", "AREA")
    source.shape = "DISK" if lamp.get("round") else "RECTANGLE"
    source.size = 2 * lamp["half"][0]
    if source.shape == "RECTANGLE":
        source.size_y = 2 * lamp["half"][1]
    source.color = linear(lamp["color"])
    # Relative flux for a Lambertian panel giving the studio's on-axis
    # irradiance. Engine units and colour transforms remain different.
    source.energy = math.pi * lamp["lux"] * delta.length_squared
    obj = bpy.data.objects.new("panel", source)
    scene.collection.objects.link(obj)
    obj.location = aim + delta
    obj.rotation_euler = (-delta).to_track_quat("-Z", "Y").to_euler()
    return obj


def environment(scene, sky):
    world = bpy.data.worlds.new("two hemispheres")
    if not world.use_nodes:
        world.use_nodes = True
    tree = world.node_tree
    node, link = tree.nodes.new, tree.links.new
    geometry = node("ShaderNodeTexCoord")
    components = node("ShaderNodeSeparateXYZ")
    link(geometry.outputs["Generated"], components.inputs["Vector"])
    north = node("ShaderNodeMath")
    north.operation = "GREATER_THAN"
    link(components.outputs["Z"], north.inputs[0])
    north.inputs[1].default_value = 0.
    halves = node("ShaderNodeMixRGB")
    link(north.outputs[0], halves.inputs[0])
    halves.inputs[1].default_value = (*linear(sky["below"]), 1.)
    halves.inputs[2].default_value = (*linear(sky["above"]), 1.)
    # A plain background does not illuminate the subject.
    mix = node("ShaderNodeMixRGB")
    link(node("ShaderNodeLightPath").outputs["Is Camera Ray"], mix.inputs[0])
    link(halves.outputs[0], mix.inputs[1])
    mix.inputs[2].default_value = (*[v * math.pi / sky["lux"] for v in linear(0x303b42)], 1.)
    background = node("ShaderNodeBackground")
    background.inputs["Strength"].default_value = sky["lux"] / math.pi
    link(mix.outputs[0], background.inputs["Color"])
    output = node("ShaderNodeOutputWorld")
    output.is_active_output = True
    link(background.outputs[0], output.inputs["Surface"])
    scene.world = world


def main(source, out, part):
    from_path = source / (part + ".glb")
    digest = sha256(from_path.read_bytes()).hexdigest()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    status = bpy.ops.import_scene.gltf(filepath=str(from_path), import_pack_images=True)
    if status != {"FINISHED"} or not any(o.type == "MESH" for o in scene.objects):
        raise RuntimeError("GLB import failed")
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 96
    scene.cycles.seed = 23
    scene.cycles.use_adaptive_sampling = False
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = 1
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGB"
    scene.render.use_overwrite = False
    scene.view_settings.view_transform = "AgX"
    cam = bpy.data.cameras.new("fixed optics")
    cam.sensor_fit = "VERTICAL"
    cam.sensor_height = 24
    cam.clip_start = .008
    cam.dof.use_dof = True
    eye = bpy.data.objects.new("fixed optics", cam)
    scene.collection.objects.link(eye)
    scene.camera = eye
    if part == "grey":
        clay = bpy.data.materials.new("inspection")
        if not clay.use_nodes:
            clay.use_nodes = True
        shader = clay.node_tree.nodes.get("Principled BSDF")
        shader.inputs["Base Color"].default_value = (*linear(0xa6a6a6), 1.)
        shader.inputs["Roughness"].default_value = .78
        scene.view_layers[0].material_override = clay
    out.mkdir()
    allowed = {"grey": ["body"], "limbs": ["hand.L", "foot"],
               "head": ["portrait", "iris", "mouth", "ear"]}
    for key in ("softbox", "daylight"):
        name = part + "-" + key
        destination = out / name
        destination.mkdir()
        manifest = source / name / "capture.json"
        raw = manifest.read_bytes()
        capture = json.loads(raw)
        scene.render.resolution_x = capture["viewport"]["width"]
        scene.render.resolution_y = capture["viewport"]["height"]
        if capture["hashes"]["/person"] != digest:
            raise ValueError("different model")
        rows = []
        for entry, view in zip(capture["shots"], allowed[part], strict=True):
            r = entry["result"]
            if r["view"] != view or bool(r["clay"]) != (part == "grey"):
                raise ValueError("unmatched view")
            lens, photo = r["optical"], r["photograph"]
            eye.location = xyz(lens["position"])
            direction = xyz(lens["focus"]) - eye.location
            base = direction.to_track_quat("-Z", "Y")
            eye.rotation_mode = "QUATERNION"
            eye.rotation_quaternion = base @ Quaternion((0, 0, 1), math.radians(lens["roll"]))
            cam.lens = cam.sensor_height / (2 * math.tan(math.radians(lens["fov"]) / 2))
            cam.dof.aperture_fstop = cam.lens / (2000 * photo["lensRadiusM"])
            cam.dof.focus_distance = lens["sharp"]
            environment(scene, photo["sky"])
            lights = [light(scene, xyz(photo["aim"]), lamp) for lamp in r["lights"]]
            scene.view_settings.exposure = math.log2(photo["exposure"])
            path = destination / entry["file"]
            if path.parent != destination or path.exists():
                raise ValueError("unsafe frame path")
            scene.render.filepath = str(path)
            status = bpy.ops.render.render(write_still=True)
            if status != {"FINISHED"} or not path.is_file():
                raise RuntimeError("render failed")
            for panel in lights:
                panel.hide_render = True
            rows.append(dict(file=path.name, sha256=sha256(path.read_bytes()).hexdigest(),
                             view=view, source_frame=entry["sha256"], optical=lens, light=key,
                             power=[p.data.energy for p in lights], position_m=list(eye.location),
                             quaternion_wxyz=list(eye.rotation_quaternion), focal_mm=cam.lens,
                             f_stop=cam.dof.aperture_fstop, focus_m=cam.dof.focus_distance))
        with (destination / "diagnostic.json").open("x") as dest:
            json.dump(dict(model=digest, source=sha256(raw).hexdigest(), frames=rows,
                           script_sha256=sha256(Path(__file__).read_bytes()).hexdigest(),
                           blender=bpy.app.version_string, engine=scene.render.engine,
                           samples=scene.cycles.samples, seed=scene.cycles.seed,
                           bounces=scene.cycles.max_bounces, tone=scene.view_settings.view_transform,
                           purpose="offline comparison only"), dest, indent=2, allow_nan=False)


if __name__ == "__main__":
    folder, target, subset = sys.argv[sys.argv.index("--") + 1:]
    main(Path(folder), Path(target), subset)
