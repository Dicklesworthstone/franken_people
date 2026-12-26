# Where the feet go between keys

The squat is a **kinematic** motion. Both feet can be in their intended places at every key and still move in a player. Root translation follows a straight segment while a chain of rotating leg bones follows arcs. Solving the pose again at an intermediate time would apply the foot constraint again and conceal that difference.

## Read the result

`people animate --json` reports the sampled motion. Its foot drift uses joint locations relative to the fitted stance. Foot travel uses the first key. Its slip speed uses a subset of sole points that stay near the floor for at least 50 ms. A speed in m/s answers a different question from a displacement in m.

An animated, single-surface body GLB also carries `asset.extras.soleMotion`. For each side (`L` and `R`), it identifies every vertex below 4 mm in the fitted bind stance and follows those same material points. A missing side gives a null record. Each of `keys` and `midpoints` gives the following values.

| Value | Interpretation |
| --- | --- |
| `samples` | Number of observed times in this set |
| `min_floor_m`, `max_floor_m` | Extrema of the lowest sole point at each time. Negative is below the floor. A positive minimum at a sample means the entire observed sole band is above ground. |
| `peak_displacement_m` | Largest 3D distance from a point's position at the first key |
| `peak_horizontal_m`, `peak_vertical_m` | Largest horizontal distance and largest absolute vertical change. The two maxima may occur at different points or times. |

For an animated surface GLB, the CLI prints left and right estimates in millimetres and returns the full object in `data.artifact.sole_motion`. It also works before writing the file. A document, static pose or detailed portrait has no such surface playback receipt.

```bash
people animate --example adult --motion squat --seconds 2.5 --fps 8 \
  -o out/check.glb --dry-run --select /artifact/sole_motion/L/midpoints
```

In the [body studio](forms.md#edit-two-fits-in-the-browser), choose **Squat cycle**. The sampling menu in **Compare** changes the exported key grid as well as the preview. Try 8 Hz, then 24 Hz without moving the time slider. **Shift at keys** and **Between keys** show the largest shift on either side, measured from the start. The floor rows show the range of foot minima across both sets of samples. **Save inspection** retains both sides and the selected rate for each displayed fit. Switching to another motion restores its usual 24 Hz sampling.

The editor checks the returned action, rate and number of fits before enabling export. For the 2.5 s squat it checks every animation track against the selected times, rounded to the file's binary32 precision. At 24 Hz that means 61 keys and 60 midpoints on each measured sole. An inconsistent report or a stale animation disables export. When a foot has no measurement, that fit has no two-foot summary. The other fit keeps its readings. A dash never means zero displacement.

The [exporter](../crates/franken-people/src/gltf/support.rs) uses the requested four or nine influences, local quaternion interpolation and the linearly interpolated root. Corrections to the hips, knees and shoulders do not extend to the feet. Estimates precede binary32 rounding. The [independent reader](../scripts/check_squat.py) uses the delivered accessors, inverse binds, morphs and skin. It checks the two readers' positions at keys and the reported sole values to within 0.001 mm. Sample and vertex counts must agree exactly.

The preset check requires ankle and first toe travel below 2 mm, endpoint and limb length error below 0.001 mm, descent, retreat, forward knee travel and a return along the same path. With the surface check, each foot's lowest point must stay within 1.5 mm of the floor and every tracked point must stay within 2 mm of its initial position. These are discrete checks. They cannot bound the whole interval, establish pressure, or determine balance, friction, muscle force or physical feasibility.

## Check the gaps between samples

```bash
python3 scripts/check_squat.py --require-sole-report --intervals out/bend/*.glb
```

The extra `intervals` record covers the [independent reader's](../scripts/check_motion_surface.py) interpolation of the packed file. The embedded report and the viewer still use keys and midpoints. The extra check tracks the same vertices with the same floor and travel limits. It requires a linearly moving root, fixed child offsets and no corrective morph on a tracked point.

Read `observed_displacement_m` for the largest value actually sampled on a side. The three bounds enclose the possible peak displacement and the range of the lowest point's height. A loose bound can far exceed the observed motion. Each piece gets one result per side.

| Result | Meaning |
| --- | --- |
| `bounded` | Both limits hold throughout the piece under this interpolation model. |
| `violated` | At least one evaluated point in time fails a limit. |
| `unresolved` | The bound still crosses a limit after subdivision down to 1/256 of the key interval. |

Either of the last two outcomes fails the run. The first example of each includes the starting key index, fractions within that key interval, chord error bound and observed values. A piece count depends on how often the reader subdivided. It does not measure the duration of a violation.

The [calculation](../scripts/sole_bounds.py) uses the product rule along each joint chain to bound the second derivative of each material point with respect to the key fraction. If this bound is `M`, the greatest deviation from the straight chord over a fraction `h` is at most `M h²/8`. For lift, take the larger endpoint height of **each** point before taking the minimum across points. Reversing those operations could hide a lift as support shifts from heel to toe.

This is a floating-point calculation without directed rounding. Other player interpolation rules, the rest of the mesh, forces and physical contact require separate checks.

## Reproduce the comparison

Use the [build and viewer instructions](build.md), Python with NumPy and assertions enabled, and new output directories. These two example names, poses and camera settings define this particular replay. The general reader also accepts the seven squat exports in the [surface study](surface-study.md). Use `--soles` when comparing an older clip that predates the embedded report.

```bash
mkdir out/bend
for name in adult child
do
  target/release/people animate --example "$name" --motion squat --seconds 2.5 --fps 24 \
    -o "out/bend/$name-squat-motion.glb" --json > "out/bend/$name.json"
done
python3 scripts/check_squat.py --require-sole-report out/bend/*.glb > out/bend/measurements.jsonl
python3 scripts/test_squat.py out/bend/*.glb > out/bend/damage.jsonl
python3 scripts/study_squat.py out/bend out/keys out/between out/replay.html --render
python3 scripts/test_capture_squat.py out/keys/adult-0
node scripts/test_study_squat.mjs out/replay.html out/replay-check
```

The first study run captures 484 real FrankenThreeD frames. Each of two fits has front and left profile views at 61 keys and 60 half steps. The two cameras use 0° and 90° azimuth, level aim, zero roll, scale 1.22, 11° vertical field of view and 550 × 624 pixels. Use the studio preset with window light, no stage, environment on, shadow maps and skin scattering off. Screen-space shading can still darken the body behind an arm. The receipt check requires initialized Rust Wasm, a skinned and deformed draw, matching lights, camera poses, times, runtime and asset fingerprints, all requested features, no warnings and no missing frames.

To reuse the images, omit `--render` and choose a fresh HTML name. Open the file locally. All PNGs, measurements and the capture digests are embedded. Use the time slider, arrow keys or buttons. **Bottom** jumps to maximum descent. **Largest shift** picks the farthest measured sole point. Change the fit to compare the same instant. Bodies are framed separately, so their apparent on-screen heights do not give their relative sizes. The browser check uses Playwright Core from `out/vis` and accepts `CHROMIUM_PATH`.

## Observations on the December 22 surface

These values identify a specific run on the fitted surface from `2ee4e9a`, body SHA-256 `d78db9184d9ec15dae4fca4db4a852c549a1e39b9a1f5acbc338e4016e27dbdf`. Recompute after a change to the basis, request, posing or skinning. The adult is 1.8034 m and 83.91 kg. The preschool example is 0.990448 m and 17.01 kg.

| Measurement | Adult | Preschool |
| --- | ---: | ---: |
| Hip drop / retreat, mm | 364.5 / 222.4 | 170.8 / 106.1 |
| Knee forward, mm | 205.9 | 88.1 |
| Ankle spacing / knee spacing, mm | 206.7 / 195.4 | 117.1 / 112.5 |
| Wrist spacing from start to bottom, mm | 620.2 to 462.7 | 336.2 to 253.7 |
| Sole points, both sides | 4,978 | 9,284 |
| Peak displacement at keys, mm | 0.000083 | 0.000045 |
| Peak displacement at half steps, mm | 0.338 | 0.161 |
| Deepest half-step penetration, mm | 0.311 | 0.144 |

At 24 Hz the squat bottoms at 1.25 s and ends at 2.5 s. The largest sampled shift in each fit occurs around 0.646 s on the way down and repeats on the way up. Both feet stay level to the eye. The reader reveals motion too small to see at this camera distance.

### Comparison with the two reference views

The [reference notes](references.md#photo-and-video-comparison) identify the files, credits and manual labels. In front view, the barbell lifter separates her knees and supports a bar with a wide grip. The models keep their original knee spacing and reach forward with straight arms. They carry no external load. In profile, both models finish their descent higher than the parallel frame of the adult kettlebell lift. The following differences use the left-side projection. Path entries divide by the projected shank length at the start so neither a camera scale nor the subject's stature is needed.

| Quantity | Video parallel | Adult | Preschool |
| --- | ---: | ---: | ---: |
| Hip descent / shank | 0.963 | 0.808 | 0.836 |
| Hip retreat / shank | 0.424 | 0.493 | 0.520 |
| Knee advance / shank | 0.408 | 0.456 | 0.431 |
| Ankle travel / shank | 0.033 | <0.001 | <0.001 |
| Trunk lean | 7.3° | 39.4° | 31.0° |
| Shank lean | 25.8° | 30.7° | 29.9° |
| Knee flexion | 113.2° | 100.1° | 101.5° |
| Hip height above knee / shank at bottom | 0.030 | 0.364 | 0.327 |

The reader logs differences from both the parallel and deeper frames for both sides. The video shows an adult with bent elbows carrying weights on sand. Ankle travel is about two pixels. Perturbing each label by eight pixels per axis gives a parallel knee estimate ranging from 69.5° to 144.5°. The reference supplies a check on direction. It gives no calibrated ground residual and no independent observation of a child performing this task.

### A failure at 8 Hz

The measured maximum travel at half steps changes sharply with sampling rate. Re-run the export loop at each rate, keeping duration fixed and using a new directory. Pass all clips to `scripts/check_squat.py --require-sole-report` in one invocation. The three reference rows precede one JSON line per input. Read `passed` and `failures` alongside each measurement. A single clip can fail both the floor and displacement checks on each side. The checker keeps going after an unreadable file or failed measurement, then exits nonzero if any clip failed.

| Hz | Keys | Adult, mm | Preschool, mm |
| ---: | ---: | ---: | ---: |
| 8 | 21 | **2.929** | 1.395 |
| 12 | 31 | 1.352 | 0.643 |
| 24 | 61 | 0.338 | 0.161 |
| 48 | 121 | 0.085 | 0.040 |
| 96 | 241 | 0.021 | 0.010 |

The adult 8 Hz export also reaches 2.736 mm below ground. It fails both limits. The other nine clips passed these sampled checks. Increasing the rate reduced the discrepancy in this example. Duration, fit, easing and depth all affect the result. Check the delivered file at its actual rate.
