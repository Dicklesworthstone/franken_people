# Inspecting the head

Export the same synthetic subject twice to see what the jaw moves. Use new destinations for all exports.

```bash
people portrait --example adult --preset stand -o closed.glb
people portrait --example adult --preset stand --set jaw=15 -o open.glb
python3 scripts/check_lids.py closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_lashes.py -- closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_brows.py -- closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/test_lashes.py -- closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/test_lashes.py -- --brows closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_portrait.py -- closed.glb open.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_mouth.py -- closed.glb
```

## Read the shape in several views

Set up the [local viewer](build.md#viewer). Use the same cameras for both files. Include the following views in the first pass.

```bash
node scripts/studio.mjs closed.glb --capture out/closed --width 592 --height 656 \
  --preset studio --light window --staging none \
  --shots portrait,close:28,profile:90,nose:24:-20,iris:19,portrait:-33:-7,ear:78,ear:102,mouth:15,orbit,orbit:39
node scripts/studio.mjs open.glb --capture out/open --width 592 --height 656 \
  --preset studio --light window --staging none --shots portrait,close:28,profile:90,mouth:15
```

The azimuth and elevation are in degrees. Record the input SHA-256 and keep the images with `capture.json`. Check the actual lights, renderer, enabled effects, exposure, errors and warnings for every shot. Compare the mouth corners and cheek in profile as well as from the front. Check the rims of the nostrils from below and both ear roots from behind. Repeat under a second light. To isolate shape, view the unpainted `portrait.obj` from the [clean build](../assets/README.md) separately. This is the authoring mesh before fitting.

## Where to change the geometry

- [Cranial sections](../tools/sculpt/cranial.py) and [facial planes](../tools/sculpt/planes.py) control the underlying silhouette. The [fit](../crates/franken-people/src/shape.rs) maps the skin, eye assemblies and jaw axis through the same regional chart.
- The [eyelid construction](../tools/sculpt/ocular.py) wraps the margins around the globe. The [nose](../tools/sculpt/nasal.py) and [lip sheet](../tools/sculpt/oral.py) turn inward. Changing the profile can change the aperture even if the section loops still close.
- The [ear](../tools/sculpt/auricle.py) meets an opening in the [temple](../tools/sculpt/temple.py). Both ears and the face form one continuous skin. The exporter gives them three draw names and shares normals and skin weights across their joins.
- The [twelve anterior crowns](../tools/sculpt/dentition.py) form two rigid rows. Six follow the head and six follow the jaw. They have no roots, dental age model or contact solve.
- The [pigment map](../crates/franken-people/src/portrait/pigment.rs) uses the original lip and lid coordinates, including recess depth. The [microrelief and iris](../crates/franken-people/src/portrait/micro.rs) are procedural. All of these inputs travel with the skin. Pigment alone adds no fibres.
- Skin is painted on two [sheets](../crates/franken-people/src/portrait/atlas.rs), one for the head and one for the body, with 4,096 texels on each side (1,024 in the browser). The colour and relief of every texel follow from its place on the resting body, so nothing repeats. [Below the neck](../crates/franken-people/src/portrait/detail.rs) there are veins, creases, moles, freckles and body hair. [On the head](../crates/franken-people/src/portrait/visage.rs) there are pores, stubble, and lines that deepen with age. A texel covers about 0.08 mm of the face and 0.33 mm of the body. Marks are placed from general anatomy, not from measurements of anyone.
- On a whole adult, the [limb colours](../crates/franken-people/src/portrait/limbs.rs) lighten the palms and soles and redden the knuckles, knees, elbows and fingertips. The nails reuse the outlines that the [hand and foot construction](../tools/sculpt/extremities.py) raises. The skin is cut along each outline, so a plate has its own colour and shine and shares every edge point with the skin around it. If you move a nail in one file, move it in the other. A test finds all twenty on the packed body.

## What the checks establish

The [lid check](../scripts/check_lids.py) casts anterior rays through the exported bind triangles. It requires one continuous exposed interval in each of 193 columns per eye. It checks the central aperture and the depth order just beyond both margins. This cannot verify blinks, gaze or appearance in profile.

The [lash check](../scripts/check_lashes.py) needs a portrait with hair. It follows the connected rings of the four tear sweeps in bind space. For each eye it finds 118 upper and 64 lower strands on the appropriate side of the margin. Roots must be in order, inside the skin by at most 1/64 of the margin width and within 1/16 of its width vertically. Each centreline must emerge in its first segment. The check traces the remaining segments along the centre and both edges, rejects reversals and verifies the taper, indices and rigid attachment to the head. It reports distances in fitted millimetres. These checks describe the neutral drawing. They do not test blinking, collisions between strands or the scalp.

The [brow check](../scripts/check_brows.py) recovers the five-station ribbons from the index stream. The number of strands varies with the area of the fitted arch. On each side, the roots must sit above the upper tear line by less than one eye width and extend at most half an eye width beyond either end. The same tests of embed depth, emergence, clearance, taper and attachment apply. Inspect the change in direction from the inner fan to the tail under side lighting. These checks use the neutral bind geometry and do not establish expression tracking.

The [damage test](../scripts/test_lashes.py) reads the original file once and alters copies in memory. It detaches a root, buries a tip, forces a crossing, misplaces a root, flips a ribbon, breaks a triangle and changes a joint. For lashes it also swaps two strands. All eight lash cases and all seven brow cases must fail. Inspect the upper fan and lower row at `iris:0`, `iris:19`, `iris:55` and `iris:82` in the viewer.

The [sheet check](../scripts/check_sheet.py) reads exported people. Inside one flat piece, texels per millimetre may vary by 25 percent of their mean. Where two pieces meet, at least 90 percent of points must agree within one of 256 colour levels. The rest can differ by much more, because hairs, moles and stubble are finer than a texel and each piece samples them in its own places.

The [portrait check](../scripts/check_portrait.py) reads the first posed frame, joins matching seam vertices and checks the 21 solids underlying the 23 closed-surface draws. The separate hair draw uses open ribbons. The reader checks which skin each draw uses and where the hair chains attach, but excludes the ribbons from volume and intersection tests. For the solids it checks directed edges, volume, self-intersection, rigid crown attachments and crossings between the mouth and teeth. It also casts rays in head coordinates. No enamel should be visible from the front at zero jaw angle. The upper row must become visible by seven degrees. The ocular pieces intentionally enter the surrounding skin, so their mutual intersections are outside this check.

The [neutral mouth check](../scripts/check_mouth.py) looks for a slit that the front view can miss. It casts a 225 by 385 grid of rays around the incisors at elevations of 0°, 12°, 15°, 18° and 20°, then repeats the grid from the on-axis `portrait` and `close` cameras at 26° field of view. Each ray must meet skin before enamel. In the central 193 rows, a point more than 5 mm behind **both** adjacent rolls also fails. The search extends 4 mm above and below that point. These dimensions scale with eye separation from the reference spacing of 64.2 mm. The report gives fitted distances in metres. This is a visibility test at the sampled viewpoints. It rejects an open jaw.

`python3 scripts/check_lips.py target/release/people out/lips` measures the resting lips and the height of the brows of eight adults from the front. The line between the lips and the red of the lips must end within 1 mm of each other, because a line that runs on past the red looks like a cut in the cheek. The width of the mouth and the height of the red must lie within two standard deviations of a [survey of 100 adults](references.md#lips), and so must the share of the upper lip in it, by an older study of 89. It also plants a mouth whose red is a tenth narrower, which must fail. How far the lips stand out is not checked, because no published range by sex was found. The lower edge of the brows, straight above the pupil, must clear the upper lid by the [published height](references.md#brows) for each sex on average, within half a standard deviation. The run of the brow towards nose and temple is drawn by eye.

The [seven-fit study](surface-study.md#joint-studies) samples five jaw angles per subject. Keep failures even when the still looks plausible. A closed mesh and a moving jaw do not establish a lip seal under load, expression, speech, developmental fidelity or photographic quality.

## Compare the profile through a jaw sweep

Use the portrait files from the joint study. The [profile check](../scripts/check_profile.py) requires the five distinct angles for each subject and a common model, body basis and portrait digest.

```bash
python3 scripts/check_profile.py out/joints/portrait-*.glb
python3 scripts/test_profile.py out/joints/portrait-adult-*.glb
```

The origin is the midpoint of the eye pivots in the exported head frame. Y points up and Z points forward. The check cuts the skinned triangle edges at horizontal planes from below the upper incisors to the forehead. At −45°, 0°, 45° and 90° azimuth it reports projected width in metres and absolute turning angles in radians on each edge of the outline. The 2 mm vertical step scales with eye spacing relative to 64.2 mm. These orthographic measurements exclude hair, perspective and lighting.

On the neutral face, two vertical sections pass 5 scaled millimetres either side of the midline. The checker measures the strongest recess between the two lip rolls and checks that the nasal peak sits above them and below the eyes. The reported Y and Z coordinates are geometric estimates. Use the separate ray check for enamel visibility.

At each angle the upper central incisors should stay with the head. Every vertex of both lower central incisors must follow the measured jaw pivot to within 1 µm of rigid rotation. The report includes the displacement of each lower crown's centroid. The [negative cases](../scripts/test_profile.py) break the sampling sequence, subject association, pivot, four crown attachments, frontal outline, lip rolls and nasal ordering. This comparison checks the export against its own articulation. Independent photographs and landmarks would be needed to assess anatomical accuracy.
