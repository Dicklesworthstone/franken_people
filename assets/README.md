# Rebuilding the original solids

The [body](body.json) and [anatomy](anatomy.json) receipts record part names, mesh counts and SHA-256 digests of the submitted Sculta programs, returned OBJ scenes and packed bytes. The checked-in solids and recipes use the [project license](../LICENSE). The native [Sculta compiler](https://github.com/wrong-nebula/sculta) runs in a separate process. Its source revision for this build is `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b`, reporting `sculta 0.4.8-dev`.

Use Python 3.11 or later with its standard library and the native Sculta executable. Use new destination directories. No model, rig, material library, reference image or geometry cache is an input.

```bash
export SCULTA=/dp/sculta/target/release/sculta
python3 tools/build_basis.py out/skin
python3 tools/build_atlas.py out/inside
cmp assets/body.fpsolid out/skin/body.fpsolid
cmp assets/anatomy.fpsolid out/inside/anatomy.fpsolid
```

1. [Engine](../tools/sculpt/engine.py) submits section, sweep, transform and Boolean operations in millimetres with `eval --strict --no-fs --json --scene`. Reject missing or extra parts, external inputs, approximate Booleans, open boundaries, non-manifold edges or vertices, degenerate faces, inconsistent winding and nonpositive volume.
2. [Body](../tools/build_basis.py) assembles the limb, hand, foot, trunk and head sections by matching open loops. Only the stitching bands are relaxed. The [joint stations](../tools/sculpt/skeleton.py) define both the articulated hierarchy and the influence fields. Every face belongs to the closed surface, every vertex has an authoring region, and each weight row sums to 65,535 before conversion to floating point.
3. [Catalog](../tools/build_atlas.py) preserves named solids. Each part has a primary joint and can specify a second attachment with endpoint locations. It stores its own deflated block, so looking up a femur inflates only that solid. The receipt describes the available layers. Anatomy remains incomplete.
4. Both formats store signed micrometres. Rust verifies the full digest before decoding. The body starts with `SCLBODY2` and a length-prefixed JSON header. The atlas starts with `SCLANAT2` and a length-prefixed zlib index. Wasm receives the atlas separately. A change in geometry, hierarchy or weighting requires regeneration and an explicit review of digest pins, counts, compatibility, exported poses, motion and [independent checks](../docs/build.md).

The full body uses a single untextured material for inspection. It contains no garment. The [reference register](../docs/references.md) explains which observations inform comparisons and which conclusions remain unsupported.
