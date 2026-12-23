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

For each fit the reader cuts both upper arms at the midpoint of the shoulder-to-elbow line. It uses the inverse bind matrices for the bind frame and the skinned positions for the three poses. Each cut must yield one closed contour around the midpoint using only that arm’s triangles. `arm_axis_clearance_m` gives the shortest distance to the segments of this contour, in metres. It does not measure the space between the arm and the trunk. The survey comparison still uses the right arm only.

The tape below each image follows the right upper arm in the displayed pose. Raise both arms to see the change from standing in millimetres. The chart and survey table keep the elbows-bent reading. In the download, `upper_arm_tape_m` records both sides for `bind`, `stand`, `raised` and `calipers`. The plane moves with the two joint centres. It may cut different skin vertices as the pose changes. Use the spread to inspect deformation, without inferring a change in muscle mass.

**Mid-arm area** uses the same perpendicular cut. Follow the skin around the loop, including the indentations that a taut tape bridges. The download stores that area in square metres under `upper_arm_area_m2`. The page shows square centimetres and divides each reading by the same arm's area in the fitted bind pose. A value of 80% means the posed cut encloses one fifth less area. Values above 100% are possible. A missing cut leaves that side unavailable. A missing bind cut leaves the absolute area visible without a percentage.

The bind measurement uses the original vertex positions. Each posed measurement includes the named mesh displacements in `pose_weights` before the joint transforms. An empty map means the GLB uses only the joints for that pose. The study expects still poses and rejects conflicting weights on the mesh and its node. These readings describe the model's deformation. They have no survey target.

**Follow the original loop.** In Measurements and source files, compare Fresh cut with Same points. The first measures the current midpoint section. The second follows the skin points from the bind cut and projects their loop onto the current plane. Both use the original cut area as their denominator. A gap between them can arise when the plane samples different points. Max shift gives the greatest perpendicular distance of any tracked point from the plane. A tilted or folded loop can change its projected area even at constant length.

For each available side, `upper_arm_bind_ring.edges` holds ordered triples `[i, j, t]`. Use zero-based vertex indices in the body GLB. Skin the vertices first, then evaluate `(1-t) p[i] + t p[j]`. The order gives positive area in bind when viewed from the shoulder. Under `poses`, each record gives the closed 3D loop length in metres, the signed range of distances along the elbow-to-shoulder axis from the midpoint in `axial_range_m`, and `signed_projected_area_m2`. The projection counts overlapping regions with winding, so a reversal changes the sign. A missing bind loop leaves that side out of the tracking data. A failed posed cut can still have an intact tracked loop.

An enclosing midpoint ring can hide a crossing nearer the shoulder. The reader also tests the entire straight segment between the two animation pivots against the exported surface, including faces on both sides of the underarm seam. `arm_axis_faces` lists the zero-based triangle indices for each side and posture. Even a touch fails `pass_arm_axes` and the command. Two adjacent faces can share a single contact. The viewer flags the affected poses even when displaying a different view. This checks the placement of the rig. It cannot establish the position of a bone.

The reader rejects triangles with disjoint bounding boxes. For each remaining triangle it expresses the decoded coordinates in a common binary unit, then clips the line using integer projections and exact fractions. Reversing the shaft cannot change the result at an endpoint. This precision applies to the decoded points. It cannot recover detail lost during export or skinning.

The marks beneath an affected image run from shoulder to elbow. Read the pose and side above each line. For two point contacts the caption gives their separation along that line. This distance alone cannot tell us which part of the line lies outside the surface.

The download gives the segment length and one entry per face under `arm_axis_contacts`. The two distances in `from_shoulder_m` coincide for a point contact. For a coplanar overlap they bound the part of that face along the axis. A shared edge can give the same distance for two faces. A degenerate or inconsistent hit remains a failure with `kind: "unresolved"` and no distance.

These marks locate contacts. They do not establish which intervals lie outside the body. Use a signed surface probe to check an individual point.

### When an arm section is missing

The perpendicular tape and the horizontal depth cut can fail independently. An open or ambiguous section fails the check. The log keeps the other measurements, including those from the opposite arm, and groups the reasons under `arm_errors` by pose, side and field. A missing circumference also leaves that side out of the corresponding `upper_arm_tape_m` and `arm_axis_clearance_m` entries. Affected values in `measured_m`, `ratio` and the comparison residuals are `null`. For example, if the standing cut fails but the caliper cut succeeds, the table still shows the caliper reading. The viewer omits the change from standing.

When the views and their source files verify, `study_growth.py` saves the incomplete comparison for inspection and exits with an error. A banner identifies the affected fits. A dash leaves the survey tick visible without drawing a model bar. To test such a diagnostic page, add `--expect-incomplete` after the output directory in the browser check. The default browser check requires complete measurements.

Both runs check adjacent face normals on the bind surface and in all three poses. A turn over 60° at the armpits or pelvis fails the check. The logs identify the worst edge and its midpoint in the millimetre authoring chart. The separate triangle-intersection pass uses Blender's bounding volume hierarchy for geometry only. The [short-limb sweeps](surface-study.md#short-thighs-and-shanks) test registered muscle containment under flexion.

## Checking the gap between arm and trunk

An arm can enclose its pivots and still cut into the ribs. [The surface check](../scripts/arm_clearance.py) uses the same triangles as the export. The `surface_windows` record keeps the following results separate from the rig checks.

- In all four frames, including bind, the reader checks the triangles on either side of each edge in the armpit and pelvis windows. It uses separating axes to detect contact between faces that share no vertex. This includes folds within a single patch of skin.
- In standing and calipers it also measures the gap from each arm to the trunk along X. For each pair of overlapping projections it compares points at the same height and depth, including where two edges cross in projection. `lateral.left` and `lateral.right` record the minimum in metres, the two zero-based face indices and the number of projected pairs. The sign follows the outward direction on each side. Zero means contact. A negative value means the arm passed inside the lateral extent of the trunk at that location. Its magnitude depends on the direction of measurement.
- `contact_pairs` counts distinct touching pairs per frame. Each window records its own total and up to four examples. A pair can occur in both the armpit and lateral windows. The reader counts that pair once in the combined total.

Any contact or nonpositive lateral gap fails `pass_surface_windows` and the command. An empty comparison or an unresolved pair of edge-on projections also fails the run. The gap applies to the two selected patches in those postures. Keep the full-mesh Blender check for other locations and motion.

The viewer shows both gaps in millimetres under each standing or caliper view. A surface warning names every affected pose, including poses outside the current view. Study generation keeps the warnings visible so a failed fit can still be inspected. Use the measurement command's exit status for qualification.

## How close does the hand come during a walk?

The [walk regression](../crates/franken-people/src/walk.rs) compares thumb and leg vertices in 4 mm cells at selected times. For a second measurement, follow the exported triangles over the entire clip. Use a fresh output directory and keep the CLI response with the GLB.

```bash
mkdir out/hand-pass
people animate --example child --motion walk --seconds 2 --fps 60 --json \
  -o out/hand-pass/child.glb > out/hand-pass/child.json
python3 scripts/check_swing.py out/hand-pass/child.glb > out/hand-pass/distances.jsonl
python3 scripts/test_swing.py --report out/hand-pass/distances.jsonl out/hand-pass/child.glb
```

Use `--solid PATH` on the first Python command for a saved build. The solid digest and triangle order must match the export. The [reader](../scripts/check_swing.py) follows the fingers, hand and lower forearm past the leg and lower trunk on each side. The [test](../scripts/test_swing.py) checks the reported points on the two moving triangles and samples the interpolation error at seven interior times per key interval.

Read `lower_m` and `upper_m` as bounds on the smallest Euclidean distance. The 5 mm search radius limits the reported distances. A null upper bound with a 5 mm lower bound means the patches stayed outside the search radius. The exact distance remains unknown. For a closer pass, `closest_sample` identifies a time, two zero-based faces, source regions and the points in body coordinates. Its distance bounds the minimum from above. A zero lower bound or an unresolved interval gives a nonzero exit.

For each key interval the checker bounds the deviation from linear travel using the joint rotations and morph rates. It separates pairs by their swept boxes and projected endpoint distances, then subdivides undecided intervals. The target interval width is 0.01 mm. These numerical bounds use floating point without directed rounding. They apply only to the selected patches, animation and interpolation. They give no contact forces or allowance for a garment.

### Watch the left hand pass the leg

Use the same two-second walk for a twelve-frame camera test. The camera follows the hand as the viewing angle changes. Review the film and individual PNGs alongside the closest times from the distance report. Two surfaces can overlap in the image while a gap remains in 3D.

```bash
node scripts/studio.mjs out/hand-pass/child.glb --capture out/hand-pass/camera \
  --width 672 --height 624 --light window --preset studio --staging none --stage off \
  --shots 'hand:-12:0:1:0.95:11:-5,hand:9:-3:1.4:0.95:11:6,hand:0:4:1.8:0.95:11:-3' --film 15
python3 scripts/test_hand_film.py out/hand-pass/child.glb out/hand-pass/camera
```

Each frame in `capture.json` records the camera at the frame time, including interpolated roll, along with the lights and executed features. The test reconstructs the hand target and camera from the GLB and shot times. It checks the source and frame hashes, then tries damaged records in memory.

### Watch the closest pass on each side

The comparison begins at 1 s. Both hands can make their closest pass earlier. To keep the comparison and add a film and an exact-time still for each side, use a fresh output directory.

```sh
python3 scripts/film_swing.py out/hand-pass/child.glb out/hand-pass/review --search-m 0.015
python3 scripts/test_swing_film.py out/hand-pass/child.glb out/hand-pass/review
```

Use `--solid PATH` for a saved build. The search above reaches 15 mm. Increasing the search radius costs time and leaves the 0.01 mm distance resolution unchanged. The default 5 mm can give a lower bound with no witness to film. A missing witness, incomplete window, unresolved distance or occluded view makes the command fail. Keep the failed run.

`swing.json` measures the exact GLB. `review.json` links that file to the source keys, each measured triangle pair, the PNGs and the camera and lighting receipts. Each event uses a joint on the measured side and a line of sight between the patches. The camera aims at the moving thumb, middle fingertip or base of the middle finger nearest the measured hand point. In the studio, append `.L` or `.R` to `thumb`, `fingertip` or `hand` to follow a side. The plain names still follow the left hand.

The usual film starts six frames before the witness and runs for 15 frames at 60 Hz. Movie timestamps start at zero. Compare them with the requested times and the animation player's sample times separately. The source key interval contains the measured witness. The true minimum can occur at a different instant. The exact-time diagnostic is always separate from playback, including when playback skips a short interval. Read the distance from the measured surface points. A visible strip of background cannot measure it.

The second command repeats the distance search and reconstructs the moving camera from the joints. It projects the two sites through the recorded matrices and checks the line of sight against the entire skin. It decodes each movie, checks its presentation times and matches each luma image to the raw frames. Each picture must match its own frame best with less than four levels of mean absolute luma error on an 8-bit scale. An ambiguous match fails. Use the same `--solid` for both commands.

## Adult arm controls

Run the following commands separately and record all three exit codes. This sweep includes requests outside the fit range. An infeasible volume produces an error record and a nonzero exit. The exporter continues to the next subject. The reader reports each failure and still checks the remaining fits. Keep the original controls and the rejected requests in the count.

```bash
node scripts/juvenile.cjs out/js/fp_wasm.js out/arm-controls --arm-controls
python3 scripts/check_juvenile.py out/arm-controls --arm-controls
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/check_motion_surface.py -- out/arm-controls/*.glb
```

Seven requests per sex exercise a 1.71 m, 60 kg fit, a 1.8796 m, 55 kg fit with and without a body-fat control, a 1.60 m fit at 95 kg and at 100 kg with two settings, and a 1.88 m, 107 kg muscular fit. The height of the tall control is supplied in metres because converting from centimetres can change the final bit of the request ID’s input. The 100 kg female controls have exceeded the volume bracket. The intersection check covers only the GLBs that actually exist. A clean result on those files cannot qualify a missing fit.

## Inspect 96 views

```bash
python3 scripts/study_growth.py out/growth out/measurements out/views out/growth.html --render
python3 scripts/test_capture_growth.py out/growth out/views
node scripts/test_study_growth.mjs out/growth.html out/growth-viewer
```

Open the offline comparison and inspect both sexes at each age from the front, both sides and the back. Follow the underarm from the ribs to the upper arm as it rises. Look for a pinched shaft, a shelf under the shoulder, a straight crease across the upper thighs, or adult abdominal relief on an immature fit.

The studio uses a 610 × 704 frame, an 11° field of view, scale 1.18, window light and no floor. Inspect the runtime hash, camera, lights and executed features in each `capture.json`. To check a saved set again, omit `--render` and choose a new HTML filename. These untextured surface views support geometric review. They cannot establish photographic realism, contact accuracy or behaviour under load.

The growth and squat readers check that every capture uses the same studio files and lights. A viewer module can change while the Wasm stays the same. The **Studio files** line gives the SHA-256 of the receipt’s `hashes` object after excluding the separately checked GLB at `/person`. The reader sorts the resource paths and uses compact JSON with ASCII escapes. The growth download calls this value `renderer_sha256`. If it changes, compare the paths and digests in the original receipts before repeating a capture.

### Include the measurement pose

Add `--calipers` to inspect the very pose used for shoulder breadth and the two arm measurements. This produces 144 views. The additional 48 show the upper arms hanging down, elbows bent, with the forearms pointing forwards. Compare the displayed right arm tape in **Calipers** with the circumference in the table. Switch to **Standing** or **Arms raised** to see how the tape moves while the table stays fixed.

```bash
python3 scripts/study_growth.py out/growth out/measurements out/all-views out/all-poses.html --render --calipers
python3 scripts/test_capture_growth.py out/growth out/all-views
node scripts/test_study_growth.mjs out/all-poses.html out/all-poses-viewer
```

The hands can reach different distances to the left and right. Bending the elbows extends the bounding box forward. Automatic framing would move the camera in both cases. New growth captures use `--body-midline` to lock the target to glTF X = 0. The study independently checks its height and depth against the centre of the skinned standing GLB bounds. For the elbows-bent view it sends the standing depth to the studio with `--body-focus-z-m=Z`, in glTF metres.

The check compares each request with the executed camera and requires all four positions, targets and midline settings to agree across poses. Earlier captures without the lock must still match the standing box centre on all three axes. The download records `midline` for each view set. Reuse verified frames with `--calipers` and a new HTML path.

The shadow counter reports shadow maps. The studio can still shade the torso behind the hands in screen space. If a band resembles a crease, check the edge angles and another view. For a separate lighting diagnostic, repeat the shot with `--forward` or `--light overcast` and retain both receipts. The comparison itself requires the original lighting and active environment on every frame.
