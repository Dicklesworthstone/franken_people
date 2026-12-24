"""Fixed FrankenThreeD views and independent readback for the appearance study.

Coordinates here follow glTF (+Y up). Head framing uses the distance between
the two eye transforms. The body pass is always the untextured inspection mesh.
"""
from functools import cache
from hashlib import sha256
from hmac import compare_digest
import json
import math
from pathlib import Path
import re
import struct
import subprocess

import numpy as np
from PIL import Image

from check_face import File, Mesh, matrix

ROOT = Path(__file__).resolve().parents[1]
SIZE = 512
FRAMES = 32
DISTANCE_M = 1e-6
SUBJECTS = {
    # Description, palette and immutable normalized request ID (without prefix).
    "w26": ("26y woman 165cm 60kg face 0", "warm", "78a03f6170ad5af367e851e0bcc966b4c031eeb822f99cbf371a7bb8c3ef3f33"),
    "m34": ("34y man 180cm 84kg face 14", "deep", "6c1be25f8cfc5603436d911cbf0855c923605727085bb081f365c5ec4d02f76d"),
    "w32": ("32y woman 171cm 68kg face 7", "light", "077275dce9645ca77e744d616a6e7eba89a11d177b5005aab223bc9e0983422d"),
    "m28": ("28y man 180cm 78kg face 37", "brown", "093b2fbbc927c22e235933dfe319337696e46fad1abbd4ebb66d5069b11410e6"),
    "w46": ("46y woman 160cm 65kg face 14", "brown", "b29c90bb7a81f7f341c7f4aaa937272ff4636724158dfa46268e40aebcb71c59"),
    "m49": ("49y man 175cm 76kg face 7", "warm", "e4953dd7443847effe1f4bd93a459088b1532eae1ecf40ec8682e74e2b69d66a"),
}
# View, azimuth, elevation, scale, vertical field of view, roll. Angles in degrees.
SHOTS = {
    "body": ("body", 0, 0, 1, 26, 0),
    "face": ("portrait", 20, 0, 1.34, 13, 0),
    "eye": ("iris", 5, 0, 1.18, 7, 0),
    "mouth": ("mouth", 10, 0, 1.18, 9, 0),
    "ear": ("ear", 85, 0, 1.18, 10, 0),
    "hand": ("hand.L", 85, 5, .92, 17, -52),
    "foot": ("foot", 44, 48, 1.05, 21, 0),
}
PARTS = {"grey": ("body",), "head": ("face", "eye", "mouth", "ear"), "limbs": ("hand", "foot")}
# Aim relative to the midpoint between the eyes, plus unscaled image height, in reference mm.
HEAD = {"face": (0, -2, -39, 254), "eye": (32, 0, 10, 43),
        "mouth": (0, -67, 29, 74), "ear": (74, -13, -87, 94)}
LIGHTS = {
    "softbox": dict(exposure=2.4, sky=dict(lux=.95, above=0xd6e5ff, below=0xd5b99e),
                    frames=[11, 8, 10, 8], lamps=[
                        dict(color=0xfff0e0, lux=4.4, at=[-.75, .5, .95], half=[.45, .6]),
                        dict(color=0xe6f1ff, lux=.95, at=[1.3, .15, .9], half=[.6, .75]),
                        dict(color=0xe9efff, lux=3.7, at=[.62, .62, -.95], half=[.18, .6])]),
    "daylight": dict(exposure=2.2, sky=dict(lux=1.5, above=0xc6daff, below=0xc9b195),
                     frames=[18, 14], lamps=[
                         dict(color=0xffe8c7, lux=4.4, round=True, half=[.056, .056],
                              at=[-5.847670532753243, 7.212126990395667, 7.601971692579216])]),
}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def digest(path):
    with path.open("rb") as data:
        return sha256(data.read()).hexdigest()


def receipt(path, data):
    with path.open("x", encoding="utf8") as dest:
        json.dump(data, dest, allow_nan=False, indent=2, sort_keys=True)
        dest.write("\n")


def inputs(revision):
    """Resolve an exact source revision independently of the binary being exercised."""
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT)

    commit = git("rev-parse", "--verify", "--end-of-options", revision + "^{commit}").decode().strip()
    result = {"commit": commit}
    for part in ("body", "portrait"):
        path = f"{commit}:assets/{part}"
        result[part] = json.loads(git("show", path + ".json"))["sha256"]
        require(result[part] == sha256(git("show", path + ".fpsolid")).hexdigest(),
                f"wrong pack at {path}")
    return result


@cache
def model_version(commit):
    """Two fitting algorithms can use the same pair of Sculta solids."""
    require(re.fullmatch(r"[0-9a-f]{40,64}", commit), "expected resolved commit")
    code = subprocess.check_output(["git", "show", f"{commit}:crates/franken-people/src/body.rs"],
                                   cwd=ROOT, text=True)
    version, = re.findall(r'^pub const MODEL_VERSION: &str = "([^"]+)";', code, re.MULTILINE)
    return version


def read_glb(path):
    with path.open("rb") as f:
        magic, version, size, length, kind = struct.unpack("<4s4I", f.read(20))
        require((magic, version, size, kind) == (b"glTF", 2, path.stat().st_size, 0x4e4f534a),
                f"invalid GLB {path}")
        doc = json.loads(f.read(length))
    require(not doc.get("animations"), f"expected a static pose in {path}")
    return doc


def transforms(doc):
    """Rebuild joint positions from the file without using the renderer."""
    out = {}

    def walk(i, parent):
        node = doc["nodes"][i]
        require("matrix" not in node and "scale" not in node, "expected rigid skeleton")
        world = parent @ matrix(node["rotation"], node["translation"])
        require(node["name"] not in out, "duplicate joint")
        out[node["name"]] = world
        for child in node.get("children", []):
            walk(child, world)

    walk(0, np.eye(4))
    return out


def shot_spec(region):
    view, az, el, scale, fov, roll = SHOTS[region]
    spec = dict(view=view, azimuth=az, elevation=el, time=0, scale=scale, fov=fov, roll=roll)
    if region == "body":
        spec.update(bodyMidline=True, bodyFocusZM=0)
    return spec


def shot_argument(region):
    view, az, el, scale, fov, roll = SHOTS[region]
    return f"{view}:{az}:{el}:0:{scale}:{fov}:{roll}"


def camera(region, height, points):
    """Recover intended target and position from the actual person's exported joints."""
    _, az, el, scale, fov, _ = SHOTS[region]
    left, right = points["eye.L"], points["eye.R"]
    unit = np.linalg.norm(left - right) / 64.2
    if region in HEAD:
        x, y, z, size = HEAD[region]
        focus = (left + right) / 2 + unit * np.array([x, y, z])
        span = size * unit
    elif region == "hand":
        focus, span = points["finger3-1.L"], .174 * height
    elif region == "foot":
        focus = .44 * points["foot.L"] + .56 * points["toe2-1.L"]
        span = .182 * height
    else:
        focus, span = np.array([0., height / 2, 0.]), 1.13 * height
    u, v = math.radians(az), math.radians(el)
    offset = np.array([math.sin(u) * math.cos(v), math.sin(v), math.cos(u) * math.cos(v)])
    distance = scale * span / (2 * math.tan(math.radians(fov) / 2))
    return dict(focus=focus.tolist(), position=(focus + offset * distance).tolist(), mm=float(unit))


def autofocus(points, faces, camera_m, target_m):
    """Ray through the sensor centre, using barycentric depth on posed triangles."""
    origin = np.array(camera_m)
    ray = target_m - origin
    distance = np.linalg.norm(ray)
    forward = ray / distance
    right = np.cross(forward, (0., 1., 0.))
    right /= np.linalg.norm(right)
    plane = np.stack([right, np.cross(right, forward), forward])
    x, y, z = np.einsum("nc,dc->dn", points - origin, plane)
    # Cull before computing interpolants. Include triangles exactly on axis.
    for values in (x, y):
        tri = values[faces]
        faces = faces[(tri.min(axis=1) <= 0) & (tri.max(axis=1) >= 0)]
    a, b, c = faces.T
    weights = np.stack([x[i]*y[j]-y[i]*x[j] for i, j in ((b, c), (c, a), (a, b))], axis=1)
    scale = weights.sum(axis=1)
    hit = (scale != 0) & ((weights >= 0).all(axis=1) | (weights <= 0).all(axis=1))
    depth = (weights[hit] * z[faces[hit]]).sum(axis=1) / scale[hit]
    return float(min(depth[depth > 0], default=distance))


def optics(path, part):
    """Recover lamp aim and focus distance before accepting either exposure."""
    file = File(path)
    doc = file.doc
    skin, = doc["skins"]
    bind = file.table(skin["inverseBindMatrices"]).astype(float).reshape(-1, 4, 4).transpose(0, 2, 1)
    world = transforms(doc)
    points = {name: m[:3, 3] for name, m in world.items()}
    moves = np.stack([world[doc["nodes"][i]["name"]] for i in skin["joints"]]) @ bind
    chunks, faces, base = [], [], 0
    for node in doc["nodes"]:
        if "mesh" not in node:
            continue
        require(node["skin"] == 0 and not {"matrix", "translation", "rotation", "scale"} & node.keys(),
                "unexpected mesh transform")
        mesh = Mesh(file, node["mesh"])
        posed = mesh.at(node.get("weights", mesh.strengths), moves)
        chunks.append(posed)
        if mesh.name != "hair":
            faces.append(mesh.faces + base)
        base += len(posed)
    cloud, triangles = np.vstack(chunks), np.vstack(faces)
    low, high = cloud.min(axis=0), cloud.max(axis=0)
    aim = (low + high) / 2
    focus = {}
    for name in PARTS[part]:
        lens = camera(name, high[1] - low[1], points)
        focus[name] = autofocus(cloud, triangles, lens["position"], lens["focus"])
    return aim, focus


def check_shot(entry, region, light, height, points, optics_m):
    spec, rig = shot_spec(region), LIGHTS[light]
    r = entry["result"]
    require(entry["shot"] == spec and r["view"] == spec["view"] and r["time"] == 0, "wrong shot")
    require(r["setup"] == light and r["preset"] == "studio" and not r["errors"], "wrong setup or GPU error")
    require(r["rust"]["initialized"] and r["rust"]["enabled"], "missing FrankenThreeD runtime")
    recorded = r["photograph"]
    aim, focal = optics_m
    require(np.shape(recorded["aim"]) == (3,) and
            np.allclose(recorded["aim"], aim, atol=DISTANCE_M, rtol=0), "changed lamp aim")
    expected = dict(count=FRAMES, lensRadiusM=.0035, bounce=0, stage=False,
                    exposure=rig["exposure"], sky=rig["sky"])
    require(all(recorded[key] == value for key, value in expected.items()), "changed exposure, sky or lens")
    require(len(r["lights"]) == len(rig["lamps"]), "wrong lamp count")
    for got, lamp in zip(r["lights"], rig["lamps"], strict=True):
        require({k: v for k, v in got.items() if k != "at"} ==
                {k: v for k, v in lamp.items() if k != "at"} and
                np.allclose(got["at"], lamp["at"], rtol=0, atol=1e-10), "changed lamp")
    grey = region == "body"
    require(r["clay"] == (dict(color="a6a6a6", roughness=.78, hidden=0) if grey else None),
            "expected matte inspection body and coloured details")
    require(r["taken"]["frames"] == rig["frames"] and not r["taken"].get("reflected"),
            "missing exposure samples or unexpected bounce")
    require(bool(r["taken"]["spread"]) != grey, "unexpected skin pass")
    features = r["executed"]["features"]
    for name, enabled in (("shadows", True), ("scattering", not grey), ("environment", False)):
        require(features[name]["ran"] is enabled and features[name]["requested"] is enabled, name)
    lens = r["optical"]
    require(lens["fov"] == spec["fov"] and lens["roll"] == spec["roll"]
            and abs(lens["sharp"] - focal[region]) <= DISTANCE_M, "wrong optics")
    if region in HEAD:
        require(.1 < r["height"] < .6, "expected head and neck")
    else:
        require(abs(r["height"] - height) <= DISTANCE_M, "wrong standing height")
    for key, value in camera(region, height, points).items():
        require(np.shape(lens[key]) == np.shape(value) and
                np.allclose(lens[key], value, atol=DISTANCE_M, rtol=0), "changed camera " + key)


def standing_pose(part):
    """Freeze the original 5811a1b controls even if the CLI standing preset changes."""
    require(part in PARTS, "unknown capture part")
    angles = {side+"."+joint: value for side in ("left", "right") for joint, value in
              dict(abduct=10, elbow=12, index=10, little=20, middle=14, ring=18, thumb=10).items()}
    if part == "limbs":
        angles["left.shoulder"] = 44
    return dict(angles_deg=angles, support="both", translation_m=[0, 0, 0])


def verify_asset(case, subject, part, assets):
    path = case / (part + ".glb")
    meta = json.loads((case / (part + ".json")).read_bytes())["data"]
    doc = read_glb(path)
    extra = doc["asset"]["extras"]
    description, tone, person = SUBJECTS[subject]
    require(meta["person"]["id"] == extra["id"] == "fp1_" + person, "changed request " + description)
    require(extra["appearance"] == meta["appearance"] == dict(hair="none", tone=tone), "changed palette")
    require(extra["model"] == model_version(assets["commit"]), "wrong fitting model")
    require(extra["shapeBasis"] == assets["body"], "wrong inspection basis")
    require(bool(doc.get("images")) == (part != "grey"), "wrong detail")
    if part != "grey":
        require(extra["portrait"] == assets["portrait"], "wrong portrait")
    require(meta["pose"] == standing_pose(part), "changed standing pose")
    sha = digest(path)
    require(compare_digest(meta["artifact"]["sha256"], sha) and meta["artifact"]["published"],
            "changed export")
    return dict(sha256=sha, model=extra["model"], id=extra["id"], pose=meta["pose"],
                height_m=meta["person"]["height_m"]), {n: t[:3, 3] for n, t in transforms(doc).items()}


def inspect(case, subject, part, light, assets, optics_m):
    """Check receipt, exact image set and bytes. Reuse this when scoring saved shots."""
    glb, points = verify_asset(case, subject, part, assets)
    folder = case / (part + "-" + light)
    source = folder / "capture.json"
    data = json.loads(source.read_bytes())
    require(data["viewport"] == dict(width=SIZE, height=SIZE), "wrong viewport")
    require(data["hashes"]["/person"] == glb["sha256"], "different model in studio")
    regions = PARTS[part]
    require(len(data["shots"]) == len(regions), "missing or extra view")
    frames = {}
    for i, (entry, region) in enumerate(zip(data["shots"], regions, strict=True)):
        check_shot(entry, region, light, glb["height_m"], points, optics_m)
        filename = f"{i:03d}-{SHOTS[region][0]}.png"
        frame = folder / filename
        require(entry["file"] == filename and compare_digest(digest(frame), entry["sha256"]),
                "changed frame " + filename)
        with Image.open(frame) as image:
            require(image.size == (SIZE, SIZE) and image.format == "PNG", "wrong image format")
            image.verify()
        frames[region] = dict(file=f"{folder.name}/{filename}", sha256=entry["sha256"])
    # The capture hashes include the JS, shaders and Wasm actually served to the browser.
    sources = {k: v for k, v in data["hashes"].items() if k != "/person"}
    require(all(k in sources for k in ("/studio.mjs", "/scene.mjs", "/exposure.mjs")), "missing renderer")
    return dict(subject=subject, light=light, part=part, glb=glb, frames=frames, modules=sources,
                renderer=sha256(json.dumps(sources, sort_keys=True).encode()).hexdigest(),
                receipt=f"{folder.name}/capture.json", receipt_sha256=digest(source))


def capture(program, run, case, subject, part, assets):
    """Build one synthetic input for both lights. The runner records stdout and stderr."""
    description, tone, _ = SUBJECTS[subject]
    model = case / (part + ".glb")
    commands = {"head": ["portrait"], "grey": ["pose", "--detail", "surface"],
                "limbs": ["pose", "--detail", "person"]}
    pose = case / (part + "-pose.json")
    receipt(pose, standing_pose(part))
    run(case / (part + ".json"), program, *commands[part], description,
        "--pose-file", pose, "--tone", tone, "--hair", "none", "--json", "-o", model)
    verify_asset(case, subject, part, assets)
    return model


def expose(run, case, subject, part, light, assets, optics_m):
    folder = case / (part + "-" + light)
    shots = ",".join(shot_argument(region) for region in PARTS[part])
    options = ["--clay", "--body-midline", "--body-focus-z-m=0"] if part == "grey" else []
    run(case / (folder.name + ".log"), "node", "scripts/studio.mjs", case / (part + ".glb"),
        "--capture", folder, "--light", light, "--stage", "off", "--shots", shots, "--photo",
        str(FRAMES), "--bounce", "0", "--width", str(SIZE), "--height", str(SIZE), *options)
    return inspect(case, subject, part, light, assets, optics_m)
