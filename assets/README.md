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

## Diagnosing a difference in the T11 vertebra

Two builds of the pinned compiler produced different meshes from the same T11 recipe. To check the rotations alone, export `SCULTA` as above and run this in a directory with no `out/rotation-probe`. Each unit box puts an edge at x = 1, y = 0 before rotation. The maximum y of A and minimum x of B expose the sine and cosine respectively. The probe emitted identical OBJ files on both hosts. The scene bounds retain more precision.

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
SCENE
    python3 - <<'PY'
import json
import struct

with open("out/rotation-probe/scene.json", "rb") as source:
    scene = json.load(source)
if not scene["ok"] or scene["boolean_approximate"]:
    raise SystemExit("Sculta failed the strict check")
parts = scene["parts"]
for name, bound, axis in [("A", "bbox_max", 1), ("B", "bbox_min", 0)]:
    value = parts[name][bound][axis]
    print(name, struct.pack(">d", value).hex())
PY
)
```

| Pinned build | A, maximum y (binary64) | B, minimum x (binary64) |
|---|---|---|
| macOS arm64 | `3fd802247565f13a` | `bfe1424b22a200fa` |
| Linux x86_64 | `3fd802247565f139` | `bfe1424b22a200f9` |

Each pair differs by one unit in the last place. In a diagnostic Linux build, changing just the sine of the first angle to the observed macOS value changed which Boolean path ran at the T11 union. The partial mesh went from 4,664 vertices to 9,049 and matched the macOS OBJ byte for byte. The probe identifies a source of variation. Keep comparing every original output against its receipt and the checked-in bytes.

## Binary layout

Rust checks the full digest of each pack before decoding. Coordinates are signed micrometres. Multibyte values are little-endian.

| Magic | Contents |
|---|---|
| `SCLBODY4` | JSON header prefixed by a 32-bit size, then 39-byte records with three signed 32-bit coordinates, nine joint bytes and nine unsigned 16-bit weights. Triangles have three unsigned 32-bit indices. The trailing `SCLFORM1` section contains the [two editable adult forms](../docs/forms.md). |
| `SCLFACE2` | Two unsigned 32-bit lengths for the JSON draw index and uncompressed data, then the index and a zlib stream. Each solid has 27-byte vertex records, each with three coordinates, four joint bytes, four 16-bit weights, a signed 16-bit distance and a one-byte recess value. Triangles use 32-bit indices within the solid. |
| `SCLANAT2` | Length-prefixed zlib index and independently compressed anatomical solids. Wasm receives this pack separately. |

Read the model and basis digest from `people inspect --example adult --json` under `data.fit`. The [model version](../crates/franken-people/src/body.rs) changes when a saved fit would give a different surface. A file pinned to an earlier model or basis cannot be opened as the same fit. To make a new fit, extract the original request and inspect the new dimensions, support and pose. Recheck digest pins, counts, compatibility, exported poses, motion and [independent measurements](../docs/surface-study.md) on every change to geometry, hierarchy or weights.

The full body uses a single untextured material for inspection. It contains no garment. The [reference register](../docs/references.md) explains which observations inform comparisons and which conclusions remain unsupported.
