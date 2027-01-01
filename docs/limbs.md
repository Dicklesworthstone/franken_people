# Comparing forearm and calf shape

A tape can stay the same while a forearm gets much narrower from the front. Compare
the sections between the [survey stations](measurements.md) and look at the standing
and walking silhouettes. Use the same synthetic assignments in both runs.

## Check the bones under the arm

In body 17.2 the fit places the arm bones before the last mass solve. Where
the first surface comes too close to a bony landmark, a smooth patch moves
out along the interpolated skin normal. Nearby patches share the lift. The
design allowance at a landmark is 2.8 mm. It leaves room for sampling and
the final volume adjustment. It is not a measured tissue depth.

The mid upper arm also gains breadth across the shaft and loses depth by
the reciprocal factor. For example, the 180 cm, 78 kg man goes from
79.4 × 117.4 to 89.0 × 104.8 mm at midshaft. The bony landmarks fix where
to check coverage. They do not predict the distribution of muscle or fat.

```sh
python3 -B scripts/check_arm_fit.py /path/to/people out/arm-fit --jobs 3
python3 -B scripts/test_arm_fit.py
```

The first command exports the two reference humeri and 30 synthetic adults.
Use an executable from this source tree with the matching anatomy and body
packs. In `arm-fit.json`, each side records the distances from the two bone
ends to the first skin hits, in mm. Both ends must be inside, with at least
4 mm of extra breadth in total. The maximum displacement of a distal bone
vertex from its independent placement must be less than 2 mm.

The reader checks the same topology in both files. It aligns each reference
shaft to the fitted joints, scales the distal end by the atlas rule and reads
the skin in the bind frame. This matters on the 175 cm, 50 kg woman. In 17.1
her 56.63 mm humerus was squeezed to 47.90 mm under 51.85 mm of skin.
Comparing skin width with the squeezed bone would give at least 4 mm
in five of the seven failing adults.

Left side, rounded to 0.1 mm. The last two columns give the total elbow
breadth along the line through the bony extremes.

| Synthetic adult | Humerus, mm | 17.1, mm | 17.2, mm |
|---|---:|---:|---:|
| Woman, 175 cm, 50 kg | 56.6 | 51.9 | 62.3 |
| Woman, 165 cm, 60 kg | 53.4 | 60.3 | 60.6 |
| Woman, 175 cm, 88 kg | 56.6 | 72.6 | 72.6 |
| Man, 178 cm, 58 kg | 60.6 | 61.4 | 66.3 |
| Man, 180 cm, 78 kg | 61.3 | 72.1 | 72.1 |
| Man, 176 cm, 118 kg | 60.0 | 96.7 | 96.7 |

For scale, [Duangto and Mahakkanukrauh](https://pmc.ncbi.nlm.nih.gov/articles/PMC7118256/)
report left humeral epicondylar breadth in a Thai skeletal collection.
The means and standard deviations were 52.72 ± 2.37 mm in women and
60.17 ± 3.15 mm in men. Compare these with the bone column only. The
model uses a geometric estimate from its own mesh and the study describes
a particular sample.

For a matched inspection of the first arm, use the same file twice. Add
`--clay` and choose another capture directory for the opaque surface.
The plain background and shadow-free light keep both outlines readable
through the transparent envelope.

```sh
people anatomy '28y woman 175cm 50kg' --layer bone --search SHOULDER \
  --search UPPER_ARM --search FOREARM --search WRIST --overlay --preset stand \
  --set left.abduct=22 --set right.abduct=22 --set left.elbow=0 --set right.elbow=0 \
  -o out/arm.glb
node scripts/studio.mjs out/arm.glb --capture out/arm-bones --light window \
  --width 396 --height 644 --stage off --staging none --live-sampling \
  --shots elbow.L:0:2:0:2.87,elbow.L:90:2:0:2.87
```

For shadows on the bones, omit `--staging none`. In the studio the
transparent layer has its own pass. At each change of pose the viewer
applies its original shape targets, joint weights and normal transforms
to the envelope on the CPU. Opaque meshes still deform on the GPU.
Turning the camera on a held pose reuses the same vertices. The layer
receives shadows and casts none. The frame's `envelope` record lists the
triangle, vertex and shape counts and opacity separately from
`executed.deformedMeshes`. The latter counts GPU deformation only.
The parity preset keeps the original meshes.

Check a standing assembly and a walking arm with the same renderer,
including intermediate times, the last frame, a backward seek and a
return to the start.

```sh
people anatomy --example adult --layer all --overlay --preset stand -o out/standing.glb
people anatomy --example adult --layer bone --search SHOULDER --search UPPER_ARM \
  --search FOREARM --search WRIST --overlay --motion walk --seconds 2 --fps 24 -o out/arm-walk.glb
node scripts/check_envelope.mjs out/standing.glb out/arm-walk.glb
```

The check compares every vertex and unit normal to Three's own skin
transform. It verifies the original triangles and material, checks the
shadow allocations and repeats with the floor present and shadows off.

These rendering checks do not establish clearance during motion. For the
delivered bends and twists see `scripts/check_elbows.py`. For bone pairs
and coverage in posed files see `scripts/check_arms.py --help`.

## How far can an elbow bend?

Read `fit.elbow_limits` in `people inspect --json`, or use
`Body::elbow_limit(side)`. Each arm has its own `max_deg`. A pose beyond
that angle returns `joint_limit` with the side and the reason. Clips use
the same check. A reach that runs out of room to fold the arm can report
`left.forearm_contact` or `right.forearm_contact` in `active_limits`.

The [fit](../crates/franken-people/src/flexion/elbow/contact.rs) straightens
the two shafts and cuts the front of each arm in the hinge plane. On a
circle about the hinge it measures the angle between each shaft and its
skin. Subtracting both angles from 180° gives the bend that would bring
those two points together.

- `uncompressed` samples the circle where the correction that restores
  the section starts to fade. The walls inside the crease can meet earlier.
- `compression_end` samples the larger circle where the correction that
  separates the two banks starts to fade. Both radii scale with upper arm
  length. At a length of 319.6 mm the circles have radii of 145 and 155 mm.
- `max_deg` is the second angle rounded down to a tenth of a degree, capped
  at 145°. The last shape in the interpolation can still help form a bend
  below 145°. The pose limit stays in force even for a rotated palm.

This estimate uses one plane with the palm neutral. It gives a limit of
the surface model. It cannot predict joint mobility, force or injury.

The regular [CLI acceptance run](../scripts/accept.py) samples the adult
sweep and checks both refusals on every fit. It saves the clips alongside
the event log. To check the delivered geometry as well, run both commands
below with fresh output directories. The first
half needs the release CLI. The second needs the complete first directory,
NumPy and Blender.

```sh
python3 -B scripts/check_elbows.py export out/arms --people /path/to/people --adults --jobs 2
python3 -B scripts/check_elbows.py read out/arms out/arm-geometry --adults --jobs 2
```

The sweep includes both arms of 20 adults from 47 to 135 kg, three palm
orientations, every five degrees from straight and the exact limit. It
also requests one degree beyond each stop. The reader checks the actual
joint turns, skin crossings, section areas and volume.
Proximity adds the area of upper arm triangles whose centres come within
5 mm of the forearm. A zero can mean that only the edges or corners
reach that band. The correction leaves clearance on each side of the
crease. The control repeats selected poses with corrections removed and must
detect a failure. Omit `--adults` on both commands for a shorter run.

## Follow one knee through the bend

In the live studio select **Left knee** or **Right knee**. A capture such as
`--shots knee.L:90:0:3.375,knee.R:-90:0:3.375` follows the corresponding
lower-leg transform. The shorter `knee` still selects the left side. A
side-specific view needs that joint in the file.

For the same 20 adults, export a separate knee sequence and measure it in
Blender. Use fresh output directories. Copy all of `out/knees` between
machines if necessary. The first command needs the CLI and NumPy. The
second uses Blender's bundled Python and NumPy.

```sh
python3 -B scripts/check_knees.py export out/knees --people /path/to/people --jobs 2
blender -b --factory-startup --disable-autoexec --python-exit-code 1 -P scripts/check_knees.py -- read out/knees out/knee-geometry
python3 -B scripts/test_knees.py
```

The file has 48 keys at 8 Hz. Both sides bend together from 0 to 130°
in 5° steps plus 116°. Next, one knee holds 60° while the other takes
ten bends including both sides of the 116° transition. Each side must
refuse 131°. The reader checks the exported hinge rotation against the
request and measures the angle between the two posed links separately.
The latter includes their alignment at rest.

Each leg keeps the same triangles within 0.56 thigh lengths of the
knee at bind, with majority influence from that leg. Self-intersection
and triangle orientation use the actual surface. For signed volume
and cross sections, close each open end to the instantaneous centre
of its rim. The two sets of four sections start from the knee along
the thigh and calf at 12%, 18%, 24% and 30% of bind thigh length. At
a deep bend each section keeps the part on its own side of the crease.
Ratios use the same leg in extension.

The control suppresses only `Knee`, `Fold` and `Deep` on both sides.
It must expose at least one intersection across the batch. These
surface measurements describe the sampled poses. They establish
neither clearance between samples nor any pressure or injury limit.

## Run a pair

Use a fresh output directory for each executable, a Python environment with NumPy,
and Blender for triangle queries. For the grey views add `--capture` to **both**
commands, with the FrankenThreeD environment set up as in [the studio](looking.md).
Only the four adult surfaces go to the camera.

```sh
python3 -B scripts/study_taper.py out/earlier --people /path/to/earlier/people \
  --blender /path/to/blender --jobs 2 --capture
python3 -B scripts/study_taper.py out/later --people /path/to/later/people \
  --blender /path/to/blender --jobs 2 --capture --against out/earlier
python3 -B scripts/check_taper.py out/later/woman/stand.glb out/later/woman/measure.log
```

The two women are 26 years old and 1.65 m tall at 60 and 80 kg. The two men are
34 years old and 1.8034 m tall at 185 lb and 70 kg with long legs and the 12%
body fat control. Each `report.json` ties the inputs, program and script digests
to the subject IDs, fitted model, basis and exit status. Keep failures and the
command logs in the same directory. A comparison reopens the earlier GLBs and
measurements and requires the same contour analysis, basis and topology.
The controls at 7, 9, 15 and 16 years must retain exactly the same bind vertices,
inverse binds, influence indices and weights.

## Read the sections

`sections.json` uses the delivered bind positions in body metres, with +X to
anatomical left, −Y anterior and +Z up. The section normal points up each
animation joint span. Fractions increase towards the wrist or foot. The script
cuts at every 5% from 5% through 95%, including extra cuts at the survey stations.

| Span | First tape | Second tape |
| --- | --- | --- |
| lowerarm01 to wrist | forearm at 30% | wrist at 94% |
| lowerleg01 to foot | calf at 32% | ankle at 90% |

Each side gives 20 sections per span. The loop must enclose the axis. Its
medial and lateral extents follow the projection of body X into the section.
The other axis points posteriorly. Compare width, depth and the four extents
alongside area, contour length and the convex hull tape. The eight named
sections per adult use the same rounding limits as `check_tapes.py`. Each
length must agree with the measurement within 10 µm, and the area error
must be below 10 µm times the contour length. These limits check file
readback. Survey agreement is a separate test.

For the abdominal profile, compare the front surface at X = 0 to the mean
of two paths 15 mm on either side. Positive recess means the centre is farther
back. There are 51 heights from 1.03 to 1.28 m at 5 mm spacing, with all these
distances scaled by stature divided by 1.8 m. The navel remains in the data.
Read the median and the peak separately. `delta.json` subtracts earlier from
later. The report also gives displacement of each pivot and changes relative to
it for vertices carried entirely by the original head, wrist or foot subtree.
Small displacements can result from fitting the same mass again.

## Inspect motion

The surface check samples one stand and a one-second walk at nine keys and
eight intermediate times per adult. It checks triangle intersections and
joint lengths. The corresponding movie shows eight frames at 8 fps and
zero shutter. The last key is the end of the interval. Inspect the ground
and volume ranges separately. A clean skin check gives no assurance of
floor contact or of the structure below the skin.

The stills look from 0°, 35°, 90° and 180° azimuth. The movie uses 35°.
All use 3° elevation, 26° field of view, 720 × 1080 pixels, grey clay,
window light, 64 samples and 32 bounce samples. Read the active renderer
settings in each `capture.json` and inspect the images and movies before
judging the shape.

## Hands and thighs during a walk

Use the untextured walking mesh to tell a hand crossing the silhouette from a hand entering the leg. Start with an empty output path.

```bash
python3 -B scripts/study_walk.py --people target/release/people out/walks
python3 -B scripts/check_walk.py --between out/walks/*-{slow,level,fast}.glb
```

The study exports six adults at Froude numbers 0.095, 0.184 and 0.299. Each speed uses the leg length of that fit. The CLI logs, GLBs and controls stay with `clearance.jsonl`. Each of its 18 lines contains all 253 keys over 3.6 seconds at 70 Hz. The command also checks a 10 mm intrusion planted on both hands.

- `sites_m` gives signed distances in metres from a palm centre and five tips to the nearest trunk or leg triangle. The sign uses the outward normals of the closest faces. The site indices belong to this mesh and stay fixed through the clip.
- `distance_m` uses whole triangles, including their edges and interiors. Each hand patch includes the fingers and wrist. The two leg patches extend down to the ankles. The faces joining them across the midline form a continuous strip. Check `seam_contacts` for intersections of the strip with faces that share no vertex.
- The second command follows the skin between keys with the [swing check](../scripts/check_swing.py). It reports numerical bounds on the disjoint patches, using a 5 mm search radius for hands and 1 mm for legs. A missing upper bound means the search found no sample inside that radius. An unresolved interval gives a zero lower bound and fails. The bounds use floating point without directed rounding. The signed sites and joining strip are checked at keys only.

For a visual check, film `man-level.glb` and `woman-level.glb` at both 0° and 35°. A hand passing in front of a leg from one angle can be well clear of it in the other.

```bash
node scripts/studio.mjs out/walks/man-level.glb --capture out/walk-front \
  --shots body:0:3:0:1.01:24 --clay --light softbox --photo 96 --bounce 16 \
  --width 360 --height 432 --film 24 --shutter 180 --aperture-mm 7
```

## Inspect a grip

The forearm can move while a finger stays straight. Follow the joint rotations
and the skin separately. [This clip](../scripts/finger-motion.json) closes
and opens both hands in 2.4 seconds.

```sh
people animate "34y man 5ft 11in 185lb 12% body fat long legs" \
  --clip scripts/finger-motion.json --fps 8 --detail person --hair none -o grip.glb
blender -b --factory-startup --disable-autoexec --python-exit-code 4 \
  -P scripts/check_fingers.py -- grip.glb
node scripts/studio.mjs grip.glb --capture out/grip \
  --shots hand:-22:48:0,hand:-20:-55:0,hand:0:3:1.2,hand:-10:-60:1.2 \
  --light portrait --photo 96 --bounce 32 --camera 125 --width 758 --height 648
```

[The reader](../scripts/check_fingers.py) measures the fitted rest mesh in
millimetres. For each digit it cuts across the middle segment, then at 56%
and 90% of the distance from the last joint to the end. Each diameter pair
gives the transverse width first and the thickness second. It reports nail
width, length and area on the same mesh. The thumb's first segment begins
in the palm.

At every exported key and midpoint, the reader checks the hands and nails
for crossings of nonadjacent triangles. It checks the first web against
the rest normals carried by the skin weights. Compare the largest angle
between adjacent faces near each bend and the area ratios with the rest
measurements and the pictures. These values describe shape. They give no
bound between samples and say nothing about force or how firmly the thumb
presses a fingertip. The pinch tests measure that gap separately.

[The fist clip](../scripts/fist-motion.json) takes 2.5 seconds. The wrists
have different rotations. All four fingers curl together, the thumb passes
the side of the index and the hand opens again. Watch the first web and
the space under the thumb on the way in as well as on the way out.

```sh
people animate "28y man 180cm 78kg" --detail person --hair none \
  --clip scripts/fist-motion.json --fps 24 -o fist.glb
blender -b --factory-startup --disable-autoexec --python-exit-code 4 \
  -P scripts/check_fingers.py -- fist.glb
node scripts/studio.mjs fist.glb --capture out/right-fist --light portrait \
  --shots hand.R:18:-13:0:0.76,hand.R:32:-26:0.85:0.63,hand.R:56:-44:1.35:0.57,hand.R:31:-20:2.5:0.76 \
  --clay --stage off --photo 28 --bounce 12 --film 16 --shutter 80 --width 490 --height 454
```

At 24 Hz the fist export has 61 keys. The reader inspects 121 positions
including the halfway points. It expects nail plates with the same rig
and times as the skin. For a neutral anatomical inspection export, pass
`--matte` after Blender's `--` and before the files. The reader checks
the material and requires a single skin surface without separate nails.

[The arm check](../scripts/check_arms.py) measures the bones separately.
The two thumb-to-index readings are gaps in millimetres between the distal
thumb and the middle bone of the index finger. A reading of 6 mm is the
search limit. The skin can touch even when the bones are farther apart.

## Body versions 12 and 13

These are measurements on the exported standing meshes. At 60% of each
left span the figures below give the width × depth in mm. The last column
gives the median abdominal recess, including the navel, in mm.

| Adult | Forearm, 12 → 13 | Calf, 12 → 13 | Recess, 12 → 13 |
| --- | --- | --- | --- |
| Woman, 60 kg | 51.5 × 71.6 → 58.7 × 64.7 | 84.8 × 95.0 → 92.2 × 96.8 | 3.74 → 1.23 |
| Woman, 80 kg | 58.1 × 80.5 → 65.6 × 73.2 | 95.2 × 110.2 → 103.0 × 112.2 | 3.96 → 1.31 |
| Man, 185 lb | 65.1 × 87.3 → 74.0 × 78.9 | 93.2 × 103.1 → 101.2 × 105.1 | 5.03 → 3.17 |
| Man, 70 kg | 61.1 × 82.8 → 69.5 × 74.8 | 87.6 × 94.4 → 95.1 × 96.2 | 4.22 → 2.45 |

The basis already has a groove down the abdomen. Version 13 reduces
the second groove introduced during fitting. In the grey views the navel
remains distinct and the forearm tapers more gradually from the front.
The elbows still look narrow on the lightest man. A crease is visible
across the sides of the knees, especially on the heavier woman.

Solving again for mass moves points even outside the edited regions.
Across the four adults, maximum displacement relative to the local joint
was 0.009 mm at the head, 0.047 mm at the hands and 0.104 mm at the feet.
All four younger controls matched exactly in the bind comparison. The
sections describe surface shape only. They cannot establish bone clearance,
muscle placement or contact accuracy.
