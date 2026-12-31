# Fitting and comparing body shapes

## A reproducible starting point

```bash
people inspect --example muscular --json
people create --example muscular -o build.json
people pose -i build.json --preset a-pose -o build.glb
people measure -i build.json --json
```

The muscular preset is a synthetic 29-year-old man, 1.88 m tall and 107 kg. It sets body fat to 9% and muscularity to 1. The descriptive input `29y muscular man 188cm 107kg 9% body fat` selects the same controls. A high setting adds relief across the shoulder girdle, chest, torso, arms and legs. Its contribution depends on the size and composition inputs. It is an artistic control. It cannot measure tissue composition or strength.

The saved document retains the normalized request, appearance and pose. To fit the request in a different version, extract its `request` object into a new input and compare the measurements again. Keep the original file and model digest with the old results. A subject ID identifies the normalized inputs. Two versions of the model can give different measurements for that ID.

## Edit two fits in the browser

Follow the [build notes](build.md#viewer) for the local FrankenThreeD runtime and use the pinned Wasm toolchain.

```bash
cargo build --locked --release --target wasm32-unknown-unknown -p fp-wasm
wasm-bindgen --target web --out-dir out/web target/wasm32-unknown-unknown/release/fp_wasm.wasm
node scripts/studio.mjs --forms out/web --pair adult,muscular --light window
```

Open the printed loopback URL in a WebGPU browser. The left fit stays pinned. Choose a different preset on the right or edit one control at a time. Select a common cut height to compare the actual section loops. Check the torso from the front and side, then inspect the backs of the shoulders in reach and the knees in a squat. Use **Unpin** to return to one body. Save the request to reopen an edit. Export the GLB separately to replay the selected pose or clip.

### Look at the edited face

**Portrait** opens the active fit in a new tab. The initial setting uses the standing pose with both eyes aimed at the opening lens, even when the body is playing a clip or showing a cut. Turn the view with the arrow keys or drag. Choose **Eyes** or **Iris** to look closer. **Front** returns to the opening camera.

Expand **Face and portrait** to change the head. **Next face** selects another numbered variation for this build. Enter any whole number from 0 to 4294967295, or use **Average** to go back to zero. **Save JSON** keeps the number. Use the same model version to reproduce the shape.

Hair, skin tone and the portrait action apply to the new portrait only. They leave the pinned fit, measurements and body export alone. Choosing a starting form, resetting or opening a saved request restores the default portrait settings.

* **Look at camera** holds the initial gaze when you turn the view.
* **Wait and glance** follows twelve seconds of breathing, weight shifts and eye movements.
* **Expressions** plays the eight-second facial study. In either sequence, pause or drag the time control to study a frame. Playback starts paused if your browser prefers reduced motion.

Keep Body studio open while changing lights or taking pictures. Each tab keeps its own snapshot through later edits. **Save GLB** downloads the head with the entire selected motion. **Photograph** renders the displayed frame with a lens and bounced light. Choose **Save PNG** to keep it or **Back to live** to return to the same instant. The two tabs share the portrait in memory. The server receives no body request or file.

Use **Tapes** for the [16 reference measurements](measurements.md). Select **Torso**, **Left** or **Right**. Sides belong to the person. Switching sides keeps the same limb site selected. The solid contour follows the skin and the dashed tape spans hollows. The grid is 5 cm in the cut plane, even on a sloping arm. A dash in the table means the measurement is unavailable.

**Show tape in reference pose** stops motion and displays the taut loop on each available fit. The guide is projected over the body so the back of the loop remains visible. Changing pose clears the guide. Use **Slice** to examine a pose at a fraction of standing height. **Save inspection** records the camera, fit, raw metre values, paths and selected tape or slice.

The fitted surface, GLB and tape report must agree on the subject ID, model revision and shape digest. The editor checks all 16 sites, including the side, measurement method, cut plane, lengths of the closed paths, contour area and bounds. A missing tape with a reason leaves the other sites usable. A mismatched fit or malformed tape clears the readings and disables downloads until the next successful fit.

In **Slice**, moving the height slider clears both guides. **Save inspection** becomes available when each fit has returned a section for its own height and the selected pose. An error leaves **Save JSON** and **Export GLB** available for the fitted body. Move the slider or switch to **Tapes** to continue.

The inspection stores the slider position as `slice.fraction_of_standing_height`. For example, at 35% the plane is 0.56 m above the floor for a 1.60 m person and 0.65786 m for a 1.8796 m person. Each entry under `models` keeps its own `section` geometry and `section_source` with the subject ID, posture, model and basis digest. Empty cuts have no rings. Open paths are counted separately.

Run `node scripts/check_editor.mjs out/web out/editor-check` with a fresh output directory to save screenshots, inspections and GLBs. Run `python3 scripts/check_looking.py --editor out/editor-check` with NumPy to measure both eyes of the two default stills against the opening camera. The editor check also saves a numbered request, reopens it, compares body exports, reads the animation tracks of both portrait motions and checks a paused expression across a light change and a photograph. The last checks change copies of the worker replies, including a shifted tape with the original length, and verify recovery with an intact pair of fits. The saved exports remain unchanged.

The five preset names are `adult`, `woman`, `short`, `tall` and `muscular`. The request accepts nine regional values from −1 to 1. Zero selects the base proportion.

| Controls | Where to look |
|---|---|
| `shoulders`, `arms`, `chest` | Shoulder breadth, sleeve clearance, arm circumference and the chest section |
| `waist`, `hips`, `torso` | Abdominal section, pelvis breadth and the height of the hip relative to the trunk |
| `thigh`, `calf` | Thigh and lower-leg sections, including the gap between the legs |
| `neck` | Neck breadth and the transition into the shoulders |

Every edit refits the complete surface to the requested mass at the model's assumed density. A larger shoulder can redistribute volume elsewhere. Inspect the reported transverse correction, leg length, waist and fit warnings. The mass proxy uses the closed bind surface. Pose-dependent volume loss is a separate measurement.

## What the author controls

[Section controls](../tools/sculpt/sections.json) describe two families of adult sections. [The builder](../tools/sculpt/forms.py) evaluates periodic cubic curves and sends the resulting lofts to native Sculta. It samples 64 rays at each station of the returned meshes. Each packed ray stores a reference radius, a target radius and an outer band in 0.01 mm units. The arm uses interpolated intermediate diameters and has no outer band.

| Region | First and last station in mm | Step in mm | Stations per family |
|---|---:|---:|---:|
| Trunk | 880–1440 | 10 | 57 |
| Leg | 100–780 | 10 | 69 |
| Arm | 960–1300 | 20 | 18 |

[The runtime](../crates/franken-people/src/form.rs) interpolates a displacement in the common section chart. It fades the displacement toward the axis and at the ends of each region. The adult sections enter progressively between ages 18 and 21. The [shape map](../crates/franken-people/src/shape.rs) also moves the joint stations. Developmental proportions remain unvalidated.

After [rebuilding the solids](../assets/README.md), keep the original OBJ files with the pack. For a two-pass rebuild the checker reads the matching control tables from each pass and checks their digests. For a single build, point it at the output directory, for example `python3 scripts/check_sections.py out/skin`. Use `--spec` to select a different copy of `sections.json` alongside its `trunk.py` and `extremities.py`.

```bash
python3 scripts/check_sections.py out/replay/first/body
python3 scripts/check_sections.py out/replay/second/body
python3 scripts/test_sections.py out/replay/first/body
```

The checker reconstructs the reference centre from literal control points without running the authoring code. It cuts the trunk, left leg and left arm lofts in `torso.obj` and `hands.obj`, then intersects each ray with the chord between its two neighbouring vertices. It checks the target against the adult controls and the separate male and female solids. The adult pack has 18,432 rays. A pack with childhood sections adds 25,024, including 2,496 on a separate shoulder chart.

Each row reports errors in millimetres. `origin_components` counts the two centre coordinates per station. `reference`, `packed` and `band` compare each packed field with its source. `half_ray` reports the difference halfway between target rays. A small packing error at the knots can coexist with a larger interpolation error between them. Neither measures agreement with a real person.

See [surface checks](surface-study.md) for CLI, Wasm, rigid structures and moving skin. See [portrait checks](portrait.md) for the finer head.
