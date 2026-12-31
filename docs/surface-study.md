# Checking a fitted surface

Keep each run in a new directory. Record the source revision, the body and portrait digests, the normalized requests and the tools used. See the [build instructions](build.md) for the CLI, the two Wasm bindings and the FrankenThreeD viewer. The scripts below read only synthetic subjects. They write enough geometry to require several gigabytes.

## Fit the same seven subjects in the CLI and Wasm

```bash
python3 scripts/check_forms.py target/release/people out/fits \
  --poses stand a-pose t-pose seated squat reach drive piano violin plie
npm install --prefix out/qa --ignore-scripts gltf-validator@2.0.0-dev.3.10
node scripts/check_form_exports.cjs out/js/fp_wasm.js out/fits out/exports \
  out/qa/node_modules/gltf-validator
python3 scripts/check_pose_frames.py out/fits out/exports
python3 scripts/test_pose_frames.py out/fits out/exports
node scripts/check_editor.mjs out/web out/editor
python3 scripts/check_looking.py --editor out/editor
```

The [CLI check](../scripts/check_forms.py) saves a fit report and the invocation log for each run. The [Wasm check](../scripts/check_form_exports.cjs) refits each request, compares the identity, model, mass, height and two lengths with the CLI, and runs the Khronos validator on 77 static GLBs and 63 animations. The static set includes the fitted bind frame for each subject. The [browser check](../scripts/check_editor.mjs) exercises real downloads and compares two bodies in the same scene. Read the saved images and `check.json` together. The [gaze check](../scripts/check_looking.py) reads the actual lens position and both eye joints and globe surfaces from the two downloaded portraits. Moving the target 350 mm sideways must fail for every eye. Use the [editor guide](forms.md) to change the inputs.

## Check the fitted frames

Use Python with NumPy and assertions enabled. The [frame check](../scripts/check_pose_frames.py) reads the original CLI log, verifies the published OBJ digests and compares the Wasm reports with reconstructed GLB transforms. For each of the 21 standing, seated and reaching cases it logs the bind residual, joint displacements, link length drift, ground extrema and support drift. Coordinates are in metres, with +X left, −Y anterior and +Z up. GLB coordinates use X, Z, −Y. The inverse binds and vertex streams use float32. The two OBJ writers round each coordinate to eight decimal places.

The [damage tests](../scripts/test_pose_frames.py) change copies in memory. They also change both sets of joint reports together to check that an independent transform or length comparison still catches the error. The [endpoint tests](../crates/franken-people/tests/pose_frames.rs) exercise each control separately with free support. A valid rig can still intersect its own surface, miss an internal structure or fail to balance.

```bash
for subject in adult woman muscular short tall child boy; do
  for pose in stand seated reach; do
    node scripts/studio.mjs "out/exports/$subject-$pose.glb" \
      --capture "out/$subject-$pose-views" --width 610 --height 704 \
      --preset studio --light window --staging none --stage off \
      --shots body:0:0:0:1.18:11,body:90:0:0:1.18:11
  done
done
```

Inspect all 42 front and side views with their capture records. Compare the shoulder seam, the shape of the seated fold and the support of both feet. Repeat the seated view in a fresh directory without `--stage off` to distinguish a shadow cast by the hand from a crease in the knee. `fitted_bind` tests identity. `stand` includes the rotations of the standing pose.

## Check the four-weight export

```bash
python3 scripts/check_weights.py out/weights --export target/release/people
python3 scripts/check_weights.py out/weights
python3 scripts/test_weights.py out/weights
python3 scripts/check_person.py target/release/people out/person-check
```

The CLI writes a posed OBJ, a default GLB and a GLB with `--full-weights` for each fit in the squat and the deeper bend. The [decoder](../scripts/check_weights.py) checks the logged file digests and reconstructs both skins from the files. It also reports the error from retaining the first four source weights on the same poses. The [damage tests](../scripts/test_weights.py) include repeated joint IDs and a new rotation on a supposedly fixed link.

The native solver retains up to nine influences. When a point exceeds four, the [portable export](../crates/franken-people/src/gltf/weights.rs) first adds the shares of consecutive links with the same skinning transform. A fixed child cancels out of the world transform times the inverse bind. Two toes turning through the same angle around different pivots must stay separate. The largest four remaining shares are normalized. Articulating a previously fixed link requires revisiting this mapping.

For these 14 cases, require the full skin and all lossless rows of the portable skin to agree with the OBJ within 2 µm per coordinate. Check the Euclidean error on **every** portable point against 0.5 mm, including rows with discarded weight. This is a sampled file comparison. The [detailed person check](../scripts/check_person.py) separately verifies matching joint IDs and shares below the neck, including the nail plates.

## Changing the build at fixed mass

```bash
node scripts/check_physiques.cjs out/js/fp_wasm.js out/fits/muscular.json out/builds \
  out/qa/node_modules/gltf-validator
python3 scripts/test_tapes.py out/builds --solid assets/body.fpsolid
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/check_motion_surface.py -- --midpoints out/builds/*.glb
node scripts/studio.mjs out/builds/muscular-188-stand.glb --capture out/taper \
  --width 660 --height 840 --light window --preset studio --staging none \
  --shots body:0:0:0:1:11,body:55:0:0:1:11,body:90:0:0:1:11,body:140:0:0:1:11,body:180:0:0:1:11,torso:0,torso:65,torso:155,torso:180,knee:18:-7:0:1.65
```

The [build check](../scripts/check_physiques.cjs) uses the 1.88 m, 107 kg example at 9% body fat. It repeats the comparison at 1.65 and 2 m, scaling mass with height cubed. Within each pair only the explicit muscularity control changes, from 0.5 to 1. The fit recovers mass from the enclosed volume after changing the shape. Check the chest, waist and both upper arms, thighs and calves. The old control could enlarge the chest at the expense of both thighs.

The run writes seven paired OBJ and GLB poses per fit, plus squat, wave and walk GLBs for each of the three developed fits. Read the motion report for all 51 GLBs, including the maximum and 95th percentile OBJ discrepancies on the 42 static poses. Compare the two builds at the same camera distance. Check the deltoid transition, the lumbar and shoulder contours in rear view and the thigh from the side. These are synthetic controls. Their section changes do not estimate an individual's muscle mass.

Run the three checks independently and keep the exit status of each. The last comparison in the Node script divides each girth by stature and compares it against the 1.88 m fit, with a strict limit of `1e-6`. Each new request refits the face, the usual-weight skeleton and the skin to a new height and mass. Keep any failed comparison and its `scale_error_by_site` values.

The [tape replay](../scripts/test_tapes.py) checks uniform copies of each reference mesh, traces the chest cuts from triangles and detects a tape that encloses an arm. For each new fit it cuts the surface twice. First it scales the reference plane's origin with stature, keeping the direction fixed. Then it moves and turns the plane to match the new landmarks. In `change_per_stature`, `surface` gives the change from the reference at the first cut and `station` gives the additional change at the second. Both are signed fractions of stature. Their sum should recover the reported difference. The split depends on this order. The log also gives the origin displacement in metres and the angle between plane normals in radians. A successful replay can reproduce a failed similarity check. Look at `scale_limit_passed` for each refit.

### Follow the volume change

The optional `--solid` check uses the authoring chart for these six meshes. Its digest and the order of every triangle must match. It rescales each fitted surface to 1.88 m, checks its volume against 107 kg at 980 kg/m³, and follows each vertex from the reference to its matching point on the refit.

Read `swept` in cubic metres. The area vector of a moving triangle is quadratic along a straight displacement. Integrating its dot product with the mean vertex displacement gives the signed volume swept out. Summed over the mesh, this must recover the change in enclosed volume. A region can gain volume while another loses it. The split depends on the correspondence and the straight paths used for this calculation. It gives no tissue masses.

The output groups the same contributions in two ways. `regions_m3` uses the Sculta region tags. `direct_m3` covers vertices in the [face and neck displacement](../crates/franken-people/src/face.rs) area. `neighbours_m3` adds the other points that the [sixteen smoothing passes](../crates/franken-people/src/fair.rs) can reach. `outside_m3` accounts for the rest.

The final check uses the fitted width corrections from the short and tall requests to interpolate the reference mesh. These must bracket the reference correction. Read `outside_max_error_m` to see how well one width adjustment describes the change away from the head and neck. Even a small residual can accompany a change in chest girth. The original girth test still applies.

## Joint studies

```bash
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/joints
node scripts/check_registration.mjs --knees out/joints/knee-*.glb
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/thighs --thighs
node scripts/check_registration.mjs --thighs out/thighs/thigh-*.glb
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/bends --asymmetric
node scripts/check_registration.mjs --asymmetric out/bends/bend-*.glb
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/pelvis --pelvis
node scripts/check_registration.mjs --pelvis out/pelvis/pelvis-*.glb
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/muscles --muscles
node scripts/check_registration.mjs --muscles out/muscles/muscles-*.glb
node scripts/test_registration.mjs out/muscles/muscles-adult-stand.glb out/bad-draws
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/arms --arms
node scripts/check_registration.mjs --arms out/arms/arm-*.glb
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/calves --calves
node scripts/check_registration.mjs --muscles out/calves/calf-*.glb
node scripts/test_registration.mjs out/calves/calf-child-130-60.glb out/bad-left --calf
node scripts/test_registration.mjs out/calves/calf-child-60-130.glb out/bad-right --calf
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  --python scripts/check_motion_surface.py -- --overlay out/calves/calf-*.glb
python3 scripts/check_shading.py --overlay --outward out/calves/calf-*.glb
python3 scripts/check_lids.py out/joints/portrait-*-0.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/check_portrait.py -- out/joints/portrait-*.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/check_mouth.py -- out/joints/portrait-*-0.glb
```

The [exporter](../scripts/export_studies.cjs) uses seven distinct fits, including the two younger examples. The [portrait study](portrait.md) uses 0, 7, 15, 24 and 32 degrees of jaw opening. The knee study uses standing, sitting, two squats and nine bilateral flexion angles from 30 to 130 degrees. The isolated bends hold arm abduction at 15 degrees. They test skin coverage around the registered bones and do not attempt balance.

An earlier adult squat exposed the proximal fibula through the back of the knee. The [fold correction](../crates/franken-people/src/flexion/knee.rs) works in the plane halfway between the thigh and shank. At 60, 116 and 130 degrees it solves for a material displacement before skinning. Each side has a primary knee channel and two residuals named `Fold` and `Deep`. The adult hip and thigh volume correction has a separate age factor. The GLB contains only active channels. Position and normal changes use 16-bit sparse indices for draws with fewer than 65,536 vertices and 32-bit indices for larger draws. The checker also reads earlier exports with 32-bit indices throughout.

Blending the turns of thigh and shank also draws the front of the knee towards the hinge. Skin that both bones carry evenly ends at cos(θ/2) of its distance, 13% closer at 60° and 47% at 116°. The adult volume model pushes the whole front forward, which made up for that near 60° and not beyond. The shared skin of the example man sat at 0.96 to 1.04 of its distance at 60°, 0.81 to 0.94 at 90° and 0.63 to 0.80 at 116°, and the child's at 0.90 to 0.92, 0.77 to 0.83 and 0.60 to 0.70. Seen from the front, a seated or squatting knee came to a point below the kneecap. Seen from the side, its front was flat with a corner. At each of the three knots the [knee correction](../crates/franken-people/src/flexion/knee.rs) now solves for the stretch away from the hinge that brings skin in front of the knee back to its distance, after the push, the knee's own forward term and the fold have moved it. Between knots the channels change linearly with sin(θ/2), so the front stands 3 to 5% too far out at 30° to 45° and up to 12% at 75° to 100°.

The [registration check](../scripts/check_registration.mjs) applies serialized displacements and joint matrices, then compares three oblique winding counts at each registered vertex. Each named mode checks the atlas digest, structure IDs, layers and vertex and triangle counts against the local Sculta pack. A cropped mesh can hide the very points that stick out. A point in the gap between thigh and calf counts as outside even if the surrounding skin hides it. A malformed file, an ambiguous winding or an outside vertex fails the run. The checker continues through the other files. With no mode the script reports containment without requiring a specific inventory or failing on outside points.

| Mode | GLBs | Required structures |
|---|---:|---|
| `--knees` | 91 | Both femurs, tibias, fibulas and patellas, including the ends at the ankle |
| `--thighs` | 91 | Adductor magnus and both heads of biceps femoris on each side |
| `--asymmetric` | 224 | All seven structures per side, with the two knees moving in opposite directions |
| `--pelvis` | 120 | Two hip bones, both sets of acetabular cartilage, acetabular labrum and sacroiliac cartilage, and the shared pubic symphysis |
| `--muscles` | 50 | The diaphragm and all 26 pairs in the muscle layer |
| `--arms` | 100 | Both collarbones and shoulder blades, all 60 bones of the arms and hands, and four sesamoids |
| `--muscles` on the `--calves` export | 200 | All 53 muscles, including both sides of the thigh and calf |

The muscle sweep uses the same ten fits as the pelvis study. It compares standing, seated, squat, deep squat and reach, for 604,900 points in the current pack. Keep both squat depths. The deep bend can expose a muscle belly even when all the bones are inside. The [negative check](../scripts/test_registration.mjs) takes a passing standing export, saves ten malformed copies and moves one point outside in an eleventh. It requires the diaphragm exactly once and both sides of each pair. The run must reject all eleven copies and still measure the original. Use a new directory for each run.

The calf study holds one knee at 60° while the other bends through 116°, 116.01°, 118°, 120°, 123°, 125°, 127°, 129°, 129.99° and 130°. Repeat with the legs exchanged. Ten subjects give 2,419,600 vertex tests. Check the thigh at the same time as the calf. Shifting the fold can cover the inner head of the gastrocnemius while exposing the adductor magnus across the crease.

Above 116° the skin moves around the joint and a separate `Calf` target shifts transverse sections of the soleus and both gastrocnemius heads towards the front of the shank. Each side follows its own knee. The two ends of each muscle stay on their original bindings. This is a posing correction. It provides no material law, attachment measurements or contact forces. With `--calf`, the checker also rejects copies with truncated sparse row or displacement data. A separate control disables just those three targets in a copy of the indicated child pose. The resulting escapes must be confined to the altered structures. The Blender `--overlay` check separately looks for intersections of the surrounding skin.

For the pelvis, the exporter adds three adult builds to make ten. Each gets twelve poses including the fitted bind, a seated bend and both squats. The [hip correction](../crates/franken-people/src/flexion/hip.rs) measures the angle relative to the pelvis. It fills the front of the fold around the rim and preserves tissue under the seat. Check the femoral neck as well as the pelvis when adjusting the fold. Sliding the skin along the thigh alone can cover the pelvis and leave the femur outside.

In deep flexion a skin that covers the tibia can cut through adductor magnus. Moving the whole crease towards the calf can uncover the fibula. The correction keeps more of the posterior thigh with the femur and maintains depth across the proximal shin. Check the two regions together, including just below and above 60° and 116°. The [native test](../crates/franken-people/tests/knees.rs) also exercises an asymmetric bend.

### Shoulders and elbows

The weights decide which bone each piece of skin follows. The [recipe](../tools/build_basis.py) gives an arm all of its skin from three fifths of the upper arm on. Skin on the roof of the shoulder and on the muscles behind the blade follows the joint that carries the collarbone and the blade. In front of the blade it does not, or the armpit folds shut when the arm reaches forward. In between, the shares run out evenly. Three pose fields add what weights alone cannot do:

- The [shoulder correction](../crates/franken-people/src/flexion/shoulder.rs) is solved at 100, 126 and 150 degrees of elevation. It turns skin about the joint where blending would draw it in, spreads squeezed skin and lifts it off the top of the humerus. Its targets are `Reach`, `Lift` and `High`.
- The [flank correction](../crates/franken-people/src/flexion/flank.rs) keeps a hanging arm and the chest beside it apart. Its target is `Flank`.
- The [elbow correction](../crates/franken-people/src/flexion/elbow.rs) is solved at 70, 110 and 145 degrees between the upper arm and the forearm. It turns skin about the hinge, keeps each half of the arm on its side of the plane that halves the bend, and widens the arm across the hinge, most where the bend presses the most flesh out, until the arm has its volume back. Turning the palm does not drive it. Its targets are `Elbow`, `Crook` and `Clasp`.

These are posing corrections without a tissue law. At 145 degrees a man of 78 kg gains 0.01 litres near the elbow and one of 130 kg loses 0.17, because skin there widens to its limit. All of the pressed flesh goes sideways and none along the arm, so an arm at the full bend is about 1.4 times as broad above the elbow as a straight one. Skin still slides over the collarbone towards the neck, because skin that follows the bone there folds.

### Short thighs and shanks

Use the [growth study](growth-study.md) to inspect the underlying shoulder and pelvis shapes across ages. The following checks add the internal muscle surfaces and bend one joint at a time or both together.

```bash
node scripts/juvenile.cjs out/js/fp_wasm.js out/knees --check-bends
node scripts/juvenile.cjs out/js/fp_wasm.js out/hips --check-hips
node scripts/test_registration.mjs out/knees/female-2-bend-130-60.glb out/damage-left --calf --hamstrings
node scripts/test_registration.mjs out/knees/female-2-bend-60-130.glb out/damage-right --calf --hamstrings
```

Both sweeps use nine synthetic ages from two through eight years and both sex controls. The first holds one knee at 60° and moves the other through ten angles on each side for 360 exports. The second checks 54 seated, squat and deep poses. The deep pose comes from the 1.25 s key in [the squat clip](../crates/franken-people/tests/deep-squat.json), with 111° at each hip and 116° at each knee. Watch the front of the thigh under the abdomen as well as the back of the knee.

Each GLB goes directly to `node scripts/check_registration.mjs --muscles -`. The checker reads the bytes from standard input, skins all 53 muscles and checks them against the exported envelope. The exporter saves a JSON report per file, retains every failure and keeps the deepest age-two controls for replay. A checker error or ambiguous winding fails the run. Use `--bends` to save all 360 knee GLBs for surface and shading checks.

Run the last two commands on passing controls with both `Calf` and `Hamstring` targets. They silence each group separately and require the checker to find the resulting crossings on the bent side. These are first-frame vertex checks. They do not establish clearance between triangles, through motion or under load.

The isolated bends can move the feet below the ground plane. Use them only to inspect the joint and its covering. These samples cannot exclude a crossing between vertices, establish separation between bones, or validate the tendons, pressure or forces.

## Moving skin

See the [squat replay](squat.md) for foot travel, signed floor height and the comparison with reference views. The player and the animation solver can agree at each key yet produce different sole positions between keys.

```bash
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/mesh_overlap.py -- out/fits/*.obj
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/check_motion_surface.py -- --midpoints out/exports/*.glb
node scripts/export_studies.cjs out/js/fp_wasm.js out/fits out/squats --squats
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 \
  -P scripts/check_motion_surface.py -- --midpoints out/squats/*.glb
python3 scripts/check_shading.py --midpoints --outward out/squats/*.glb
python3 scripts/test_shading.py out/squats/short-deep-motion.glb
```

Keep the squat preset and the [deep squat](../crates/franken-people/tests/deep-squat.json) as separate cases. At 1.25 s the deep clip flexes the hips 111°, knees 116° and shoulders 118°. Each fit has two static OBJ and GLB pairs and two 2.5 s clips sampled at 24 Hz. With midpoints that gives 1,708 frames in 28 GLBs. Inspect the shoulder as well as the seat. A clear pelvic mesh does not imply a clear raised arm.

The [motion reader](../scripts/check_motion_surface.py) uses Blender's NumPy and bounding volume tree. It reads the actual exported triangles, morphs and joint transforms. It checks each key and, with `--midpoints`, one sample halfway to the next key. It records joint length drift, signed volume change, ground height and nonadjacent intersections. For a static GLB with an OBJ of the same stem it reports the vertex discrepancy after the axis conversion. Inspect the values even when the command succeeds. Use `--stride` only for diagnosis and retain the omitted count. Passing sampled frames does not cover the interval between them. Arbitrary angle sets can produce crossings. In particular, a pose with all joint angles at zero is different from `stand` and can drive a hand into the thigh.

## Check the shading through a bend

Blending joint rotations alone misses the change in direction of the skin across a fold. The [exporter](../crates/franken-people/src/gltf/shading.rs) computes the area-weighted normals of a posed reference mesh and solves for their directions before skinning. At each later knee angle it stores only the difference still needed after the earlier channels have contributed. This keeps the position and normal changes on the same glTF weight channel.

The [shading check](../scripts/check_shading.py) independently applies the exported normal targets and joint palette. It measures angular error against the normals of the deformed triangles. `--outward` rejects a tangent or inward-pointing normal anywhere. `--knees` restricts that test to material points within 7.5% of bind height around the two knee pivots. Without either option the report retains all frames for diagnosis. Read the magnitude of the errors as well as the counts. Outward normals can still give an unnatural highlight. The damage test zeros the corrections on each side in turn while keeping the posed positions identical.

## Inspect the renders

```bash
node scripts/studio.mjs out/exports/muscular-stand.glb --capture out/build-review \
  --width 768 --height 960 --light window --preset studio --staging none \
  --shots body,body:45,body:90,body:180,torso:20,hand:30:15,foot:45:15
node scripts/studio.mjs out/exports/woman-squat-motion.glb --capture out/fold-review \
  --width 768 --height 960 --light window --preset studio --staging none \
  --shots body:35:4:0,body:35:4:1.25,knee:90:0:1.25,knee:150:0:1.25,body:35:4:2.5
```

Keep the neutral diagnostic separate from the material portrait and any clothing. Read the camera, light setup and active features from each `capture.json`. Follow the shoulder during reach, the posterior crease in deep flexion, the outer ankle and the fingers at rest. A low numerical error cannot establish the appearance of these transitions.
