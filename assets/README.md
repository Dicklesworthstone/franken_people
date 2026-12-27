# Rebuilding the original solids

The [body](body.json), [portrait](portrait.json) and [anatomy](anatomy.json) receipts record part names, mesh counts and SHA-256 digests of the submitted Sculta programs, returned OBJ scenes and packed bytes. The checked-in solids and recipes use the [project license](../LICENSE). The native [Sculta compiler](https://github.com/wrong-nebula/sculta) runs in a separate process. The receipts identify `sculta 0.4.8-dev`. The clean rebuild also records the executable digest, since a development version alone cannot identify a binary.

Use Python 3.11 or later, Git, Rust and a Sculta checkout containing commit `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b`. Use new destination directories. No model, rig, material library, reference image or geometry cache is an input.

```bash
python3 scripts/rebuild.py out/replay --sculta-source ../sculta
python3 scripts/check_sections.py out/replay/first/body
```

The build reads the pinned commit with `git archive` and leaves the checkout alone. The default source is `../sculta`. Subsequent runs reuse the compiler under `out/sculta-builds` if the revision, source tree, host and binary digest agree. Use `--compiler-cache DIR` to share it between output directories. On a managed host this step uses RCH and requires a completed remote build.

A managed build keeps one verified Cargo registry per `Cargo.lock` digest in that compiler cache. Cargo unpacks the dependencies again if the registry path moves. Reuse the same cache when retrying a build. A retry checks the archives, index entries and Cargo configuration before it starts. Build attempts keep separate sources, targets and logs. The registry lock lets one attempt at a time use the same RCH working directory.

`out/replay/summary.json` records the compiler receipt and both passes, including failed jobs. Pass `--sculta PATH` or set `SCULTA` to use an existing program with its adjacent `sculta-build.json`. To compare another commit, use `--sculta-source ../sculta --sculta-revision HEAD --allow-unpinned` with a new destination. A comparison cannot qualify the pin.

To run a single builder by hand, use the executable from the summary.

```bash
export SCULTA="$(python3 -c 'import json; print(json.load(open("out/replay/summary.json"))["compiler"]["executable"])')"
python3 tools/build_basis.py out/skin
python3 tools/build_portrait.py out/portrait
python3 tools/build_atlas.py out/inside
cmp assets/body.fpsolid out/skin/body.fpsolid
cmp assets/portrait.fpsolid out/portrait/portrait.fpsolid
cmp assets/anatomy.fpsolid out/inside/anatomy.fpsolid
python3 scripts/check_sections.py out/skin
```

[Replay](../scripts/rebuild.py) copies only the listed recipes into two fresh directories. It verifies each submitted program and returned OBJ against its receipt, then checks every receipt and binary byte for byte against the repository. Retain both runs and `summary.json`, including failures.

If the builder fails or a generated file disagrees with its own receipt, that pass stops. When valid outputs differ from the repository, the other builders still run. Check `passes.first.jobs.anatomy.differences` in the summary, or the corresponding pass and builder. Each entry names the file and gives the expected and actual SHA-256. A missing job has a null digest on the missing side. A changed receipt can also list `part_counts` in vertex, face and component order. A builder can exit successfully while the pass fails comparison. Any difference fails the pass and prevents it from writing `verification.json`.

1. [Engine](../tools/sculpt/engine.py) submits section, sweep, transform and Boolean operations in millimetres with `eval --strict --no-fs --json --scene`. Reject missing or extra parts, external inputs, approximate Booleans, open boundaries, non-manifold edges or vertices, degenerate faces, inconsistent winding and nonpositive volume.
2. [Body](../tools/build_basis.py) assembles the limb, hand, foot, trunk and head sections by matching open loops. Only the stitching bands are relaxed. The [joint stations](../tools/sculpt/skeleton.py) define both the articulated hierarchy and the influence fields. Every face belongs to the closed surface, every vertex has an authoring region, and each weight row sums to 65,535 before conversion to floating point.
3. [Catalog](../tools/build_atlas.py) preserves named solids. Each part has a primary joint and can specify a second attachment with endpoint locations. It stores its own deflated block, so looking up a femur inflates only that solid. Organs that fill the space the skeleton encloses, the [lungs, airway and diaphragm](../tools/sculpt/viscera.py), are added after it and drawn against its stored points. The receipt describes the available layers. Anatomy remains incomplete.
4. [Portrait](../tools/build_portrait.py) uses a finer sampling of the common head, joins the ears to the skin, builds the mouth lining and nasal recesses, and assigns the anterior crowns to their respective jaws. The [portrait checks](../docs/portrait.md) distinguish closed components from a continuous skin surface.

## Diagnosing platform differences in the original solids

If the anatomy recipes agree but their meshes differ, check how the compiler evaluates rotations. Set `SCULTA` as above and run this in a directory with no `out/rotation-probe`. Read the scene bounds in full precision. Both builds wrote identical OBJ bytes for this probe.

```bash
(
    set -eC
    mkdir -p out
    mkdir out/rotation-probe
    "$SCULTA" eval --strict --no-fs --json --scene \
        --out out/rotation-probe/probe.obj - >out/rotation-probe/scene.json <<'SCENE'
units("mm")
A=box(1,1,1) | move(0.5,-0.5,0.5) | rot(0,0,22.032395)
B=box(1,1,1) | move(0.5,-0.5,0.5) | rot(0,0,122.638889)
C=box(1,1,1) | move(0.5,-0.5,0.5) | rot(0,0,29.32600520399708)
D=box(1,1,1) | move(0.5,-0.5,0.5) | rot(0,0,27)
E=cyl(1,1,segs=12,axis=z) | move(0.8660254037844388,0.5,0) | rot(0,0,60)
SCENE
    python3 - <<'PY'
import json
import struct

with open("out/rotation-probe/scene.json", "rb") as source:
    scene = json.load(source)
if not scene["ok"] or scene["boolean_approximate"]:
    raise SystemExit("Sculta failed the strict check")
parts = scene["parts"]
for name, bound, axis in [
    ("A", "bbox_max", 1), ("B", "bbox_min", 0), ("C", "bbox_max", 1),
    ("D", "bbox_max", 1), ("E", "bbox_min", 1),
]:
    value = parts[name][bound][axis]
    print(name, struct.pack(">d", value).hex())
PY
)
```

These are the binary64 bounds in millimetres from two builds of the pin.

| Probe | What the bound measures | macOS arm64 | Linux x86_64 |
|---|---|---|---|
| A | Sine at 22.032395° in T11 | `3fd802247565f13a` | `3fd802247565f139` |
| B | Cosine at 122.638889° in T11 | `bfe1424b22a200fa` | `bfe1424b22a200f9` |
| C | Sine at a bend of the C1 sweep | `3fdf5886b7cd30cc` | `3fdf5886b7cd30cb` |
| D | Sine of a hand rotation | `3fdd0e2e2b44de00` | `3fdd0e2e2b44de00` |
| E | Residual height of a cylinder vertex | `3ca0000000000001` | `3ca4000000000001` |

Each box has a corner at x = 1, y = 0 before rotation. D checks how you measure a rotation. On the Mac, a separate sine call gave `3fdd0e2e2b44de01`. The paired sine and cosine call agreed with the box. E checks the angle the cylinder computes as `2π × 7 / 12`. Converting 210 degrees to radians rounds differently. Moving that ring point close to the origin and turning it downwards exposes the small difference in the lower y bound.

In a diagnostic Linux build, substituting the macOS sine for A changed the Boolean path at the T11 union. The partial mesh went from 4,664 vertices to 9,049 and matched the macOS OBJ byte for byte. With matching rotations and primitives except for sweep bends, the C1 mesh had the same vertices and triangles but 14 face lines were in a different order.

The same experiment with the macOS paired results for rotations, spheres, cylinders, tori and sweep bends reproduced all 51 recorded OBJ files, all three receipts and all three packs on Linux. The unmodified Linux compiler still differed on nine meshes. Keep the original build, source, OBJ, receipt and pack comparisons in place. A diagnostic replay cannot qualify a build.
## Binary layout

Rust checks the full digest of each pack before decoding. Coordinates are signed micrometres. Multibyte values are little-endian.

| Magic | Contents |
|---|---|
| `SCLBODY4` | JSON header prefixed by a 32-bit size, then 39-byte records with three signed 32-bit coordinates, nine joint bytes and nine unsigned 16-bit weights. Triangles have three unsigned 32-bit indices. The trailing `SCLFORM1` section contains the [two editable adult forms](../docs/forms.md). |
| `SCLFACE2` | Two unsigned 32-bit lengths for the JSON draw index and uncompressed data, then the index and a zlib stream. Each solid has 27-byte vertex records, each with three coordinates, four joint bytes, four 16-bit weights, a signed 16-bit distance and a one-byte recess value. Triangles use 32-bit indices within the solid. |
| `SCLANAT2` | Length-prefixed zlib index and independently compressed anatomical solids. Wasm receives this pack separately. |

Read the model and basis digest from `people inspect --example adult --json` under `data.fit`. The [model version](../crates/franken-people/src/body.rs) changes when a saved fit would give a different surface. A file pinned to an earlier model or basis cannot be opened as the same fit. To make a new fit, extract the original request and inspect the new dimensions, support and pose. Recheck digest pins, counts, compatibility, exported poses, motion and [independent measurements](../docs/surface-study.md) on every change to geometry, hierarchy or weights.

The full body uses a single untextured material for inspection. It contains no garment. The [reference register](../docs/references.md) explains which observations inform comparisons and which conclusions remain unsupported.
