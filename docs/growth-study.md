# Checking growth and shoulder motion

Start with the [Node Wasm binding and FrankenThreeD studio](build.md) from the checkout that produced `assets/body.fpsolid`. Use empty output paths. All subjects come from the synthetic requests in [juvenile.cjs](../scripts/juvenile.cjs). Each age uses the same height and mass for the two sex controls.

## Twelve reference fits

```bash
python3 scripts/measure_growth.py --fetch out/measurements
node scripts/juvenile.cjs out/js/fp_wasm.js out/growth
python3 scripts/check_juvenile.py out/growth out/measurements
python3 scripts/test_juvenile.py out/growth out/measurements
```

Keep Python assertions enabled and save the JSON lines and exit status of every command. Reuse an existing table directory by omitting the first command. The [reader](../scripts/measure_growth.py) pins the digests of 14 sex-specific aggregate tables from [Snyder et al., UM-HSRI-77-17 (1977)](https://math.nist.gov/~SRessler/anthrokids/data1977/). Only the comparison reads these tables. Neither the fit nor the procedural surface uses them as input.

At 3, 5, 8, 11, 14 and 17 years, export standing, raised-arm and caliper poses for each fit. The caliper pose lowers both upper arms and points the forearms forward. The [independent reader](../scripts/check_juvenile.py) checks the request ID, file digest, solid, topology and pose, reconstructs the skinned positions, and checks stature and volume in the bind frame.

The comparison divides each measured distance by standing height. Each residual is the synthetic ratio minus the ratio of the corresponding survey means. A residual of 0.01 is one percentage point of stature. The table for the youngest pair covers ages 2.0–3.5. Other pairs use one-year bands centred on the requested age. The sample counts can differ between columns. These ratios describe groups and carry no individual prediction interval.

| Ratio | Surface proxy |
|---|---|
| Head | Crown to a marked point under the chin |
| Shoulders | Width across the upper-arm caps with the arms lowered |
| Trunk | Height difference between the upper sternum and outer right hip marks |
| Leg | Height of the outer right hip mark above the standing floor |
| Upper-arm circumference | Taut perimeter perpendicular to the right upper arm halfway from shoulder to elbow |
| Upper-arm depth | Front-to-back extent in the horizontal plane at that same station |

The marks are reproducible indices in the source chart. Their correspondence with survey landmarks is approximate. The two arm measures use the caliper pose and are also logged in standing. Compare them with [the sixteen bind tapes](measurements.md) only after accounting for station and pose.

## Intermediate ages and adult controls

```bash
node scripts/juvenile.cjs out/js/fp_wasm.js out/transitions --transitions
python3 scripts/check_juvenile.py out/transitions --transitions
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/check_motion_surface.py -- out/growth/*.glb out/transitions/*.glb
```

This adds 27 ages, 54 fits and 162 GLBs. The transition reports keep the reference and residual fields null. Read every failure, including a missing arm section. A shoulder-to-elbow line outside its sleeve can yield a plausible silhouette and no triangle crossings.

Both runs check adjacent face normals on the bind surface and in all three poses. A turn over 60° at the armpits or pelvis fails the check. The logs identify the worst edge and its midpoint in the millimetre authoring chart. The separate triangle-intersection pass uses Blender's bounding volume hierarchy for geometry only. The [short-limb sweeps](surface-study.md#short-thighs-and-shanks) test registered muscle containment under flexion.

## Inspect 96 views

```bash
python3 scripts/study_growth.py out/growth out/measurements out/views out/growth.html --render
python3 scripts/test_capture_growth.py out/growth out/views
node scripts/test_study_growth.mjs out/growth.html out/growth-viewer
```

Open the offline comparison and inspect both sexes at each age from the front, both sides and the back. Follow the underarm from the ribs to the upper arm as it rises. Look for a pinched shaft, a shelf under the shoulder, a straight crease across the upper thighs, or adult abdominal relief on an immature fit.

The studio uses a 610 × 704 frame, an 11° field of view, scale 1.18, window light and no floor. Inspect the runtime hash, camera, lights and executed features in each `capture.json`. To check a saved set again, omit `--render` and choose a new HTML filename. These untextured surface views support geometric review. They cannot establish photographic realism, contact accuracy or behaviour under load.
