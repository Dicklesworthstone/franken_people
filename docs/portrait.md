# Inspecting the head

Export the same synthetic subject twice to see what the jaw moves. Use new destinations for all exports.

```bash
people portrait --example adult --preset stand -o closed.glb
people portrait --example adult --preset stand --set jaw=15 -o open.glb
people portrait --example adult --preset stand --set jaw=8 --express corner_pull=0.8 --express lid_close=0.4 -o laugh.glb
python3 scripts/check_lids.py closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_lashes.py -- closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_brows.py -- closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/test_lashes.py -- closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/test_lashes.py -- --brows closed.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_portrait.py -- closed.glb open.glb laugh.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_mouth.py -- closed.glb
```

### Follow the teeth through a smile

The lower canine can come through the lining under the lip and still look covered from the front. The [six poses](../scripts/mouth-motion.json) blend a smile into a wide opening and a rounded vowel. Sample at 4 Hz to include the approach to the smile and the release.

```bash
people portrait --example woman --hair none --clip scripts/mouth-motion.json --fps 4 -o woman-mouth.glb
people portrait --example man --hair none --clip scripts/mouth-motion.json --fps 4 -o man-mouth.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_portrait.py -- \
  --mouth-motion woman-mouth.glb man-mouth.glb
```

This checks all sixteen crowns against the skin and one another at each of 21 samples per file. For an older, twelve-crown file, put `--crowns 12` before `--mouth-motion`. A missing, duplicate or unexpected crown fails either check.

The reader also follows the skin around the mouth. It joins copies of the same point at rest and rejects a seam that opens in motion. `skin_pairs` counts intersections of nonadjacent triangles in the lip and cheek region. `first_pairs` gives up to eight pairs of triangle numbers in the exported face. Either a skin crossing or a crown intersection fails the run. This checks sampled instants only. It does not measure pressure or prove clearance between samples.

The closest points on the enamel and the lining can lie inside two edges.
To measure that gap, run the [triangle distance check](../scripts/check_crown_gap.py)
with Python, NumPy and SciPy. SciPy's spatial index narrows the search to
triangle pairs that could beat a known vertex distance.

```bash
python3 -B scripts/check_crown_gap.py --midpoints woman-mouth.glb man-mouth.glb
python3 -B -m unittest discover -s scripts -p test_crown_gap.py
```

Each JSON line gives the file digest, the closest pair at each sample and
the smallest gap over the file. `crown_triangle` is local to the named
crown. `skin_triangle` indexes the face and its moving draws in export
order. Both points are in metres in the delivered Y-up glTF frame. A
detected zero gap or an unreadable file gives a nonzero exit. Keep the
Blender check too. An unsigned distance cannot distinguish a crown inside
the cheek from one inside the mouth. Use `--midpoints` on motion to inspect
the interpolation between keys. Omit it for independent poses. Use
`--crowns 12` only for an older twelve-crown export.

For a matching [FrankenThreeD capture](build.md), use the same camera,
renderer build and two light setups for both files. The stills include
the final key at five seconds. The film covers the first twenty samples,
up to 4.75 seconds.

```bash
for subject in woman man; do
  for lamp in portrait window; do
    node scripts/studio.mjs "$subject-mouth.glb" --light "$lamp" \
      --capture "out/$subject-$lamp-stills" --width 600 --height 412 \
      --photo 128 --bounce 32 \
      --shots mouth:0:0:3:1:12,mouth:35:0:3:1:12,mouth:-35:0:3:1:12,mouth:0:0:5:1:12,mouth:35:0:5:1:12,mouth:-35:0:5:1:12
    node scripts/studio.mjs "$subject-mouth.glb" --light "$lamp" \
      --capture "out/$subject-$lamp-film" --width 600 --height 412 \
      --photo 64 --bounce 32 --shots mouth:0:0:0:1:12 --film 4 --shutter 0
  done
done
```

Keep `capture.json` with the frames. Compare the enamel behind each
canine in the front view at three seconds and the return of the lining
in the ±35° views. The premolars shorten the dark gap in front. The deep
corners still look dark from the side.

### Stress the lip folds

Run the [stress study](../scripts/study_oral.py) on both adult examples
in a fresh directory. The second command reads the recorded results again.

```bash
python3 -B scripts/study_oral.py out/mouth-stress --people "$PEOPLE" --blender blender --jobs 2
python3 -B scripts/study_oral.py out/mouth-stress --verify
python3 -B scripts/test_oral.py
```

These 48 keys are independent poses one second apart. Use the speech
clip above for motion between poses. Sample 42 (counting from zero)
raises both sides of the upper lip and the chin together. Samples 43–45
repeat that action at mixed strengths. Sample 46 pulls the corners
with the chin raised. Sample 47 combines a lowered brow with closed lids.
The mouth check alone would miss the triangle that turned at the inner
lid on both heads. The face check examines the whole skin at every key.

An early version of the longer arch lost 6.03% of the tracked upper lip
volume on the man at sample 42 despite passing the triangle checks.
Read both the 5% volume limit and the separate intersection results in
`report.json`. The report also names the closest sampled crown vertex
and lining triangle for each tooth. A vertex distance by itself leaves
open the possibility that an edge crosses the lining.

The [lip motion](../crates/franken-people/src/expression/mouth.rs)
lets the upper roll thicken as the chin lifts the seal. Both sides of
the fold at each corner move together when the lips purse. For a seal
on an open jaw, adjacent points can have very different jaw weights.
The [fold check during fitting](../crates/franken-people/src/portrait/express.rs)
compares their movement after jaw rotation and carries only the extra
correction back to the morph target.

## Read the shape in several views

Set up the [local viewer](build.md#viewer). Use the same cameras for both files. Include the following views in the first pass.

Add `--clay` to see the fitted surface without pigment, texture relief, scattering or hair. The same GLB supplies the moving skin, eyes and teeth. Leave the camera, time and light fixed and use a fresh capture directory for each pass. Compare the outline in grey before judging the skin. Each shot records the grey material and number of hidden hair draws in `result.clay`. It is `null` in a colour capture.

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
- The [sixteen crowns](../tools/sculpt/dentition.py) form two rigid rows. Eight follow the head and eight follow the jaw. Each row extends one premolar behind each canine. The lining widens inside the cheek to clear the turn. The incisor edges round into the side walls earlier on the side away from the midline. The side walls broaden above the edge, leaving a small triangular space between the blades. The canine tip leans towards the incisors. The lower premolar neck stops short of the returning mouth lining. The front and thin cutting edge have different colours. These closed crowns have no roots, dental age model or contact solve. The rooted teeth of the anatomy atlas have their own surfaces.
- The [pigment map](../crates/franken-people/src/portrait/pigment.rs) uses the original lip and lid coordinates, including recess depth. The [microrelief and iris](../crates/franken-people/src/portrait/micro.rs) are procedural. All of these inputs travel with the skin. Pigment alone adds no fibres.
- Skin is painted on two [sheets](../crates/franken-people/src/portrait/atlas.rs), one for the head and one for the body, with 4,096 texels on each side (1,024 in the browser). The colour and relief of every texel follow from its place on the resting body, so nothing repeats. [Below the neck](../crates/franken-people/src/portrait/detail.rs) there are veins, creases, moles, freckles and body hair. On adults the [nipples and areolae](../crates/franken-people/src/portrait/areola.rs) and pubic hair are painted as well, to [published sizes and positions](references.md#nipple-and-areola). The surface under them stays smooth. [On the head](../crates/franken-people/src/portrait/visage.rs) there are pores, stubble, and lines that deepen with age. A texel covers about 0.08 mm of the face and 0.33 mm of the body. Marks are placed from general anatomy, not from measurements of anyone. The depths of the furrows and the number and size of the pores follow [published measurements](references.md#relief-of-the-skin). The alpha channel of the relief holds how glossy each region is, after [Weyrich and others](references.md#sheen-of-the-skin).
- On a whole adult, the [limb colours](../crates/franken-people/src/portrait/limbs.rs) lighten the palms and soles and redden the knuckles, knees, elbows and fingertips. The nails reuse the outlines that the [hand and foot construction](../tools/sculpt/extremities.py) raises. The skin is cut along each outline, so a plate has its own colour and shine and shares every edge point with the skin around it. If you move a nail in one file, move it in the other. A test finds all twenty on the packed body.

## What the checks establish

Inspect a closed lid and a squint separately. During closure the lash shelf travels with the skin. The deeper lining has room to turn behind it. A clean-looking blink can still hide a crossing between triangles inside the corner. This pair of exports tests both conditions.

```bash
people portrait --example man --hair none --express lid_close=1 -o shut.glb
people portrait --example man --hair none --express lid_tighten=1 --express lid_close=0.3 -o squint.glb
blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/check_portrait.py -- shut.glb squint.glb
node scripts/studio.mjs squint.glb --capture squint --shots iris:0:0:0:1.11,iris:20:1:0:1.19 --light window --photo 64 --bounce 32 --width 660 --height 408
```

Repeat with `--example woman` in fresh output paths. Check the wet edge at the inner corner in both pictures and open `capture.json` to check the active passes. The test checks intersections at the sampled poses. It cannot establish a physically correct tear film.

The [lid check](../scripts/check_lids.py) casts anterior rays through the exported bind triangles. It requires one continuous exposed interval in each of 193 columns per eye. It checks the central aperture and the depth order just beyond both margins. This cannot verify blinks, gaze or appearance in profile.

Use `python3 -B scripts/check_lids.py --against before after/*.glb` when a change must preserve the neutral pupil position. Use the same filenames and requests in both directories. The checker finds the two vertices at the centre of each iris map and takes the anterior one. It reports the left and right points in body-space millimetres, both file digests and both 3D shifts. A shift over 0.01 mm fails even if the pupil looks stationary from the front. The tilt test uses depths on opposite sides of this region and allows 0.5°. Neither test uses the shading normals. These are checks of a synthetic surface.

The [lash check](../scripts/check_lashes.py) needs a portrait with hair. It follows the connected rings of the four tear sweeps in bind space. For each eye it finds 118 upper and 64 lower strands on the appropriate side of the margin. Roots must be in order, inside the skin by at most 1/64 of the margin width and within 1/16 of its width vertically. Each centreline must emerge in its first segment. The check traces the remaining segments along the centre and both edges, rejects reversals and verifies the taper, indices and rigid attachment to the head. It reports distances in fitted millimetres. These checks describe the neutral drawing. They do not test blinking, collisions between strands or the scalp.

The [brow check](../scripts/check_brows.py) recovers the five-station ribbons from the index stream. The number of strands varies with the area of the fitted arch. On each side, the roots must sit above the upper tear line by less than one eye width and extend at most half an eye width beyond either end. The same tests of embed depth, emergence, clearance, taper and attachment apply. Inspect the change in direction from the inner fan to the tail under side lighting. These checks use the neutral bind geometry and do not establish expression tracking.

The [damage test](../scripts/test_lashes.py) reads the original file once and alters copies in memory. It detaches a root, buries a tip, forces a crossing, misplaces a root, flips a ribbon, breaks a triangle and changes a joint. For lashes it also swaps two strands. All eight lash cases and all seven brow cases must fail. Inspect the upper fan and lower row at `iris:0`, `iris:19`, `iris:55` and `iris:82` in the viewer.

The [sheet check](../scripts/check_sheet.py) reads exported people. Inside one flat piece, texels per millimetre may vary by 25 percent of their mean. Where two pieces meet, at least 90 percent of points must agree within one of 256 colour levels. The rest can differ by much more, because hairs, moles and stubble are finer than a texel and each piece samples them in its own places.

The [portrait check](../scripts/check_portrait.py) reads the first posed frame, joins matching seam vertices and checks the 25 solids underlying the 27 closed-surface draws. The separate hair draw uses open ribbons. The reader checks which skin each draw uses and where the hair chains attach, but excludes the ribbons from volume and intersection tests. For the solids it checks directed edges, volume, self-intersection, rigid crown attachments and crossings between the mouth and teeth. It also casts rays in head coordinates. No enamel should be visible from the front at zero jaw angle. The upper row must become visible by seven degrees. The ocular pieces intentionally enter the surrounding skin, so their mutual intersections are outside this check.

The [neutral mouth check](../scripts/check_mouth.py) looks for a slit that the front view can miss. It casts a 225 by 385 grid of rays around the incisors at elevations of 0°, 12°, 15°, 18° and 20°, then repeats the grid from the on-axis `portrait` and `close` cameras at 26° field of view. Each ray must meet skin before enamel. In the central 193 rows, a point more than 5 mm behind **both** adjacent rolls also fails. The search extends 4 mm above and below that point. These dimensions scale with eye separation from the reference spacing of 64.2 mm. The report gives fitted distances in metres. This is a visibility test at the sampled viewpoints. It rejects an open jaw.

`python3 scripts/check_lips.py target/release/people out/lips` measures the resting lips and the height of the brows of eight adults from the front. The line between the lips and the red of the lips must end within 1 mm of each other, because a line that runs on past the red looks like a cut in the cheek. The width of the mouth and the height of the red must lie within two standard deviations of a [survey of 100 adults](references.md#lips), and so must the share of the upper lip in it, by an older study of 89. It also plants a mouth whose red is a tenth narrower, which must fail. How far the lips stand out is not checked, because no published range by sex was found. The lower edge of the brows, straight above the pupil, must clear the upper lid by the [published height](references.md#brows) for each sex on average, within half a standard deviation. The run of the brow towards nose and temple is drawn by eye.

The [seven-fit study](surface-study.md#joint-studies) samples five jaw angles per subject. Keep failures even when the still looks plausible. A closed mesh and a moving jaw do not establish a lip seal under load, expression, speech, developmental fidelity or photographic quality.

### Follow the hair through a head turn

When a facial action moves the brows and lashes, the separate scalp uses a glTF triangle strip. Each end of the gap between two hairs repeats once. Skip triangles with repeated indices when tracing a strand or estimating its direction for the light. Keep the parity of the strip when decoding the next triangle. The mixed mesh in a neutral study and the separate brow and lash mesh still use indexed triangles.

Read each index type from the accessor. A draw with up to 65,535 points can use unsigned shorts for its triangle indices and sparse shape rows. Add the draw offset only after widening the indices. The detailed head stores its original joint weights as normalized unsigned shorts. The rest of the body can carry floating-point weights in the same file.

The [turn](../scripts/hair-turn.json) looks 60° to one side, holds, and turns through 120° to the other. Use a fresh directory and the same clip for all four styles.

```sh
mkdir -p out
mkdir out/hair-turn
for style in crop bob ponytail coils
do
    people portrait --example woman --hair "$style" --clip scripts/hair-turn.json \
        --fps 30 -o "out/hair-turn/$style.glb"
done
python3 -B scripts/check_hair_turn.py --dense out/hair-turn/*.glb >out/hair-turn/turn.jsonl
python3 -B scripts/test_hair_turn.py
python3 -B scripts/test_hair_turn.py out/hair-turn/bob.glb out/hair-turn/ponytail.glb
```

The following three additional fits exercise tight curls on different heads and the bob where it brushes the neck. Save them alongside the four standard turns.

```sh
people portrait "68y woman 153cm 51kg face 31" --hair coils --tone warm \
    --clip scripts/hair-turn.json --fps 30 -o out/hair-turn/coil-31.glb --json
people portrait "82y man 166cm 74kg face 83" --hair coils --tone warm \
    --clip scripts/hair-turn.json --fps 30 -o out/hair-turn/coil-83.glb --json
people portrait "22y man 190cm 92kg face 41" --hair bob --tone warm \
    --clip scripts/hair-turn.json --fps 30 -o out/hair-turn/bob-41.glb --json
python3 -B scripts/check_hair_turn.py --dense out/hair-turn/coil-31.glb \
    out/hair-turn/coil-83.glb out/hair-turn/bob-41.glb >out/hair-turn/seeds.jsonl
```

The [reader](../scripts/check_hair_turn.py) needs NumPy and SciPy. It separates the scalp strips from the brows and lashes. It follows each joint of the second skin through the node hierarchy and subtracts the head's own motion. Joint numbers in a vertex refer to the skin's list, which can skip many nodes. At least one loose point must move more than 8 mm on the bob and 40 mm on the ponytail. The crop and coils have no loose joints.

The scalp primitive records `extras.groom = "frankenpeople.groom/2"` independently of the body revision. The [tail](../crates/franken-people/src/portrait/hair/tail.rs) has 57 rows of paired edge points per loose strand, carried by six links. The six links follow the suspended curve. Individual locks can wave across it.

A repeatable set of points divides the band into small regions. The nearest point assigns each of the 2,600 loose strands to a lock and selects the wave shared by that lock. Some points fall outside the band. To keep the centres of the locks inside, the builder averages the starting positions of the strands in each region. As the tail opens, each strand moves halfway towards that average in the cross section. The whole section unwinds by 1.2 radians per 225 rest mm, in addition to each lock’s own turn.

Each strand also leads or lags the finer bend of its lock. The change starts at 22% of the nominal length, peaks at 48% and ends at 63%. The largest change of phase is 0.8 radians. The band and free ends keep their original positions. A strand that crosses the axis of a lock follows the nearer face of its ribbon through the turn. This keeps the two edges from exchanging sides when the offset from the axis changes sign.

Each end of a link reserves room for the most distant ribbon edge along that link, limited by the available clearance at rest. This estimates the space occupied by the loose tail. Check the moving vertices as well.

Older files without this field have 20 rows. The reader checks the expected count and separates the closed band from the loose tips. In `rest`, look for the longest step between row centres on each kind of strip and the number of tips within 1 mm of the lowest end. A step over 32 mm fails. A short step can still cut through an ear.

The [crop](../crates/franken-people/src/portrait/hair.rs) keeps its first
step along the comb. The sweep remains strongest over the right brow.
It eases off from 3 to 48 rest mm to the anatomical left of the midline,
following the same local variation as the part. The left temple then
follows growth from the whorl, which breaks up the bright patch that
caught the window light. Above 1740 rest mm, strands longer than 14 rest mm
can turn away from their neighbours. Behind the ears the shorter hairs
also turn, starting at 3 rest mm of length and reaching the full turn at
8 rest mm. This part of the turn fades out from 1710 to 1770 rest mm
as the strands approach the crown. The turn grows towards the tip.
Each step keeps its length until the scalp or ear pushes it out. A
separate sequence supplies the angle so the colour draws stay in order.

The [bob](../crates/franken-people/src/portrait/hair/bob.rs) starts with guides for all the strands. The builder samples each segment seven times and records the outer depths in 2 mm cells along the three body axes and two horizontal diagonals. This finds exposed sections on both sides of a lock, including the underside beside the jaw. A sample within 0.8 mm of either surface contributes once, even if several directions expose it. These distances are in rest millimetres. Below the ear, the ends turn together by lock. Each strand ends at a slightly different height along the jaw. The builder adds up to three rows per segment, following the lock's bend and each strand's finer wave. The waves reach full amplitude at 12 rest mm from the root along the guide. The crown softens the shared wave by 14%. The finer curl fades by a further 36% there. Neighbouring strands share the slow bend. The finer curl winds against each ribbon’s own roll. Its pitch varies from 13.8 to 16.2 rest mm along the guide. This limits how far the tightest curls turn between rows. The fine edges of a lower layer can show a little before the guide emerges. More than 32 rest mm below the head centre, the builder adds a midpoint to a preceding step longer than 10 rest mm if at least three samples on the next segment or five on the one after it reach the surface. The first two segments retain their original sampling to keep the root direction. Farther along the strand a segment of 6 rest mm or less needs no extra rows.

Within 24 rest mm above or below the head centre, a segment over 10 rest mm long gets a midpoint if either neighbour originally had extra rows. This softens both ends of an exposed section without extending the rule down the whole strand. At the nape, turn the loose ends in a shallow ellipse over 48 rest mm, using each strand’s phase relative to its lock. The outward motion is 40% of the sideways motion. Fade this curl in from 64 to 80 rest mm below the head centre and from 16 to 32 rest mm along the strand. It fades out where the rows already follow the fine ripple, from full strength at a 6 rest mm gap to zero when both gaps are 2 rest mm or less. Check the resulting outlines separately. Taper, twist and swing use distance along the original guide. The motion links receive one pair of edge points per original station.

A broad ribbon represents several hairs. The main strands of the bob and the hair pulled into the tie start at half their nominal width. At distance fraction `s` along the guide, the fraction of the root-to-tip change is `0.2 s² + 0.8 s⁴`. This keeps the hairline fine and preserves more width farther down the lock. The loose tail still starts at its full width and uses `s²`. Both narrow continuously to 11% of nominal width. Neither pigment nor added rows change the taper. The comb normally reserves half the full nominal width on each side of the centreline. That space can overlap the ear at a fixed follicle, ruling out every route. In that case the comb uses the widest part of the emitted ribbon, at its root, for the whole path. Both checks add the same margin of 0.05 rest mm on either side.

A root can be just behind the temple even when it sits well above the hairline. For hair pulled into the tie, the builder estimates the distance across this sloping edge. It unrolls six degrees on either side of the root at its radius from the head axis. It uses the local variation in height at the root and the smoother hairline to each side for the slope. This leaves the root positions and the density calculation unchanged.

Along the forehead and temples the pulled strands nearest the edge use 68% of their usual nominal width. That share rises smoothly from 3 to 14 rest mm inside the edge. From 106 to 136 degrees around the head this adjustment and the change in slope fade out together. The nape keeps its wider transition. The first step is shorter near the edge, so the ribbon can bend as it leaves the scalp. Between 7 and 23 rest mm inside the hairline the bend and the change of spacing fade away. The guide keeps its row count and its intended endpoint at the band. The ear comb can still shorten a strand into a wisp. In `rest.pulled` the reader reports how many of these strips finish more than 12 mm from the exported hinge, the furthest strip and its distance. This count includes deliberate wisps. Only the separate loose tail and band must start at the tie.

At the front of the ponytail, most short hairs lie up and back with the longer locks. They follow the fitted scalp for four steps, with 8 to 18 rest mm of travel before lifting. More fall loose at the edge. At both the forehead and the nape the long strands can drift sideways by up to 1.4 rest mm during their first 32 rest mm of travel. This movement fades towards the ears. The roots and the endpoint at the band stay in place. Neither change advances the colour sequence.

Over the crown, the fine flyaways can dip back towards the comb. The dip uses only the height above 3 rest mm of clearance and takes at most 78% of the next 2.4 rest mm. The interval varies among strands from 27.2 to 36.8 rest mm. Measure along the curved guide before moving any points. The first and last 24 rest mm stay put. The dip fades in over the next 16 rest mm at either end, and from 28 to 68 rest mm above the head centre.

Fine temple hairs follow the skull beneath the long locks. Near a pinna the [comb](../crates/franken-people/src/portrait/hair/pinna.rs) checks the space swept by the ribbon's half-width. It can bend a strand, sweep it along the scalp or leave a short wisp at the same root. If the sharpest bend is next to the root, the comb tries a shorter first step and returns to the original path over four rows. It keeps that route only if the bend softens and the strip stays clear. If a pulled hair cannot reach the band, the comb first tries to let it fall down the temple. The lean, bend and reach vary by follicle. Each arc must clear the ear along its full length. If both directions of curvature snag at every tilt, the shorter routes are still available. When a densely sampled wisp lifts into the fold, the comb can give its first segment more travel along the scalp before it rises.

A bob strand follows its skin attachment through the last segment within 4 rest mm of the ear. Its guide begins to swing another 4 rest mm along the strand and reaches full strength at 45 rest mm. Farther below the hinge, a tip can swing back towards the ear. The builder estimates that reach as 30% of the drop to the lower end of each segment. Within reach of the rim a loose strand takes one fifth of the guide's motion. It returns to full strength over the same 4 to 45 mm interval beyond that zone. The neighbouring strands keep their shared hinge. Check the result on each fitted export.

At the back of the bob the neck can turn under short strands that barely swing. The innermost hairs bow out by up to 2 rest mm. The bend starts at zero at the root, reaches its full height from 20 to 24 rest mm along the guide and fades by 45 mm. The bend also fades with the gap above the skin, ending at 6 rest mm. A wave can put two neighbouring rows close together. The change in lift from one row to the next is at most 15% of their distance before lifting, even where the strand doubles back. The motion check still measures the actual exported clearance.

Both ends of each row follow the same moving joints. The builder chooses the links at the middle of the row, keeps the four largest shares and normalizes them together. In a bob the share still on the skin keeps the original mix of neck and head motion. A short strand that ends partway out of the tuck takes only the fraction of swing its tip has reached. This scales the motion along that strand while keeping the shared hinge in place. When a wave doubles back, the swing fraction can rise by at most 1.5 / 41 for each rest millimetre between row centres. This is the maximum slope of the smooth release from 4 to 45 mm. A short turn in the strand can otherwise let one row swing across the next.

A curl can start almost perpendicular to the scalp. A small turn of its centreline can then nearly reverse the direction across the ribbon. The builder checks each pair of rows after applying the twist. It compares the width directions, their projections across the segment and the normals of the two triangles. At a tight bend it carries the previous edge towards the new section. In a tight curl the previous edge can point almost along the new tangent. If a row perpendicular to that tangent would still fold, it tilts back towards the preceding row. The builder checks both triangles after the tilt and keeps the centre and width fixed.

In `rest.turns` the reader reports the scalp, loose tail and band separately. It counts pairs whose width directions turn through at least a right angle, pairs with a zero-area triangle and nondegenerate pairs whose face normals turn through at least a right angle. These counts can overlap. `first_bad_pair` locates the first pair that fails any of these checks by strip number and segment within the strip, both starting at zero. Any such pair fails the check. The dense pass repeats the test at every key and records each result in `rows[].turns`. In `rest.binding` a split row means the two ends have different total weights on a joint. One unit in the packed 16-bit shares is enough to fail. Inspect the moving edges and their highlights in the film as well.

The turn reader checks every row of the delivered scalp ribbons at bind, including the constant-width band. Each stored coordinate represents an interval bounded by the midpoints to the neighbouring float32 values. For each row the reader bounds the distance between the two resulting boxes. A strip fails if a later row must be wider than any earlier row, even when consecutive pairs overlap. In `rest.taper`, `overlapping_steps` counts adjacent widths the file cannot order. A pass means the file is consistent with taper. The Rust test also checks the geometry before packing.

At rest a root must be within 4 mm of a skin vertex and within 1 mm along its normal. Only the swinging tail and the band can start off the scalp. The reader identifies those strips by their weights and segment counts before checking their positions. Their starts must cluster within 12 mm of their mean and within 12 mm of the exported hinge. The [damage checks](../scripts/test_hair_turn.py) break a strip, remove its weights, split a row between joints, reverse its edges, move a hinge, widen a strand, detach a root, hide a scalp root in the tail, bury a vertex, pass a strip through an ear and freeze the swinging links in copies of the two delivered files.

The short check samples every sixth key and every fifth scalp vertex. `--dense` visits all 73 keys and every scalp vertex. At each instant the reader counts points at or below the neck station separately and searches 4 mm around the rest. For each point inside that search radius, projection more than 1.5 mm below the nearest skin vertex's tangent plane fails. This measures a local depth estimate. The counts outside the window remain explicit.

The [ear check](../scripts/check_hair_ears.py) tests both triangles between each pair of rows against both pinnae at bind. The dense pass repeats this on the posed triangles at every key. Inspect `pinnae` for counts by side and the first crossing in glTF millimetres in the head's bind frame. An edge straddling the other triangle's plane and meeting the face fails, in either direction. After excluding edges clearly on one side, the reader uses exact integer signs for the supplied binary coordinates. It rounds only the reported crossing point. This distinction applies to the posed coordinates after evaluating the transforms. The check leaves tangencies, coplanar overlap, other parts of the head and motion between keys open.

### Did a strand edit change the motion?

A small change to the resting curve can change which strands support a
bob hinge. A wider section of ponytail can change the clearance used by
the moving links. Both files can pass the dense check above even when
their motion controls differ.

Keep the two plain exports of the same cut, fit and 30 Hz turn. Run the
[comparison](../scripts/compare_hair_turn.py) before interpreting a pair
of photographs. For example, use the two warm ponytail GLBs from
successive haircut studies.

```bash
python3 -B scripts/compare_hair_turn.py \
  out/before/ponytail-26-warm.glb out/after/ponytail-26-warm.glb
python3 -B scripts/test_compare_hair_turn.py
```

The command prints JSON and exits with status 1 for a difference in the
controls or an invalid comparison. Check `error` first. The fit, skin,
body motion and playback must agree. `rest_positions` measures changes
to scalp ribbon vertices in millimetres. Positions, normals and colours
can change without failing the comparison. The check requires the same
row layout, joint order, hierarchy, bind transforms, packed weights and
rotation samples. A reused joint number alone cannot establish a match.

If only the rotation samples differ among those controls, `tip_shift`
uses the **second** file's vertices and weights with each set of rotations.
It measures the distance between the two edge midpoints at each moving
tip, at all 73 keys in glTF world space. The maximum includes its time
in seconds and zero-based strip index. A reversed quaternion sign counts
as a different stored sample even when the displacement is zero. A null
result means this calculation did not run. An identical rig can still
carry different geometry into the ear. Run both dense checks and review
the original turns.

### Compare the haircut at two ages

Use a new directory, the [studio setup](build.md), Pillow, ffmpeg and ffprobe.
The first command
runs the eight cases in pairs, with one capture at a time on the GPU.
The second reads the files again without launching the renderer.

If a check fails, the first command exits with status 1. In `report.json`,
`failures` names each failed export, case or control. Completed cases
remain in study order, even after a failed case. The reader refuses to
verify a failed report. Keep that directory and use a new one for a retry.

```sh
python3 -B scripts/study_hair.py out/hair-study --people "$PEOPLE" --jobs 2
python3 -B scripts/study_hair.py out/hair-study --verify --jobs 2
```

Open `out/hair-study/index.html` beside the saved photographs. Choose a
cut and age, then a still or frame of the turn. Select an outline in
the list to mark its endpoints on the original PNG. The caption links
to that view. **Watch film** opens the delivered MP4. The viewer reports
both the longest sampled span and the longest continuous span across
visible strips when one exists. The jump button takes you to the longest
visible span for this head. When the sampling and visibility checks pick
different lines, switch between them on the same image. Keep the page
and the report with their image folders. Verification also checks the
page against the measurements.

A marked visible span also shows **Depth along the line**. Read the top
and bottom outlines from left to right, and the side outlines from top
to bottom. The graph plots reciprocal depth with its limits labelled in
camera-axis millimetres. Tap the graph or use the arrows to inspect a
single projected triangle edge. The mint ring and the 4× inset follow
its midpoint on the original PNG. The caption links to that edge.

**Largest step** selects the edge after the biggest jump in depth.
**Between samples** visits edges of strips that reach the outline only
between pixel centres. One strip can appear several times, and a
straight-looking span may cross different locks at different depths.
The measurements come from projected geometry before lens blur and
shading. The inset lets you check what the photograph actually shows.

To check the controls and the alignment of the endpoints in Chrome,
use the studio’s Playwright installation. The [offline test](../scripts/test_study_hair.mjs)
reads the original report, checks the hashes of the page and media,
then opens every view at desktop and phone widths. Use a new folder
for its screenshots and counts.

```sh
node scripts/test_study_hair.mjs out/hair-study out/hair-review-check
```

The [study](../scripts/study_hair.py) exports the crop on the same man at
34 and 68, and the bob, ponytail and coils on the same woman at 26 and 68.
Age can change the hairline. To isolate pigment it also changes the tone
at **fixed age** on each fit. At least one scalp strip must change RGB.
The reader checks the native vertex formats and requires opaque hair in
both exports. Every strip must keep its points, normals, widths, indices,
weights and motion. Both exports must keep the turn in one clip. The
reader compares joint frames and attachments as well as the animated
keys. A different neck attachment can move the hair even when every
rotation matches. The head and ears have separate draws. At each join
and texture cut, all copies of a skin point must have identical RGB
within that export. Each ear must share points with the face.
Two further exports put coils on the man to identify his fine fringe.
The report includes all 18 publication receipts and the results of
[damaging the receipts, rig and ear colours](../scripts/test_hairline.py) in memory.

To compare the crop in the turn with the same man's still portrait,
run the [crop check](../scripts/test_hairline.py) on both GLBs.

```sh
"$PEOPLE" portrait --example man -o out/crop-still.glb
python3 -B scripts/test_hairline.py --crop out/hair-study/crop-34-warm.glb out/crop-still.glb
```

The still draws the moving parts of the face separately. The reader
joins the skin colours by their base positions and checks every copy
before comparing the two exports. It also checks the crop strips,
brows and lashes against the triangles in the turn, including the
repeated indices at each strip join. Points, normals, colour, opacity,
joints and weights must match before expression shapes and posing.
This check covers the base geometry and tint. It leaves expression
motion and photographic appearance for separate review.

The reader also compares each decoded movie frame with its source PNG.
It averages red, green and blue separately in 8 × 8 pixel squares and
reports the root mean square difference in 8-bit levels. The error must
stay below half the smallest change between adjacent source images
during a turn. A hold can repeat a pose, so it supplies no scale for
this test. The reader still compares every frame of the hold. See
`film.comparison` in each case. Small changes inside a square can
cancel out. Inspect the full images as well.

In each case, inspect `turn.json` for the dense motion check and
`geometry.json` for the [nape and width measurements](../scripts/check_hairline.py).
The rear strip extends 30 mm either side of the head joint in the bind pose,
behind glTF Z = −15 mm relative to that joint. In each 2 mm height band,
divide the number of roots by the skin area clipped to the same band. Omit
the loose tail and band. The five-station strips at the end of the coils
identify the fine fringe by root position, even on a short crop.

At the nape the main roots start 5 rest mm below the local hairline.
They reach full density 17 mm above it on the bob, ponytail and outer coils.
On the denser crop, the rise continues to 25 mm. Strand width, length
and the shadow on the scalp follow the wider fade. The extra 8 mm
tapers away towards the temples. Where the hairline slopes across the
temple, the crop measures the fade towards the nearest edge along
two short arcs of the scalp. The sideburn keeps half of the original
vertical rise and the area just behind the ear keeps a quarter.
The adjustment ends before the centre of the nape.

On the crop and ponytail, the tint beneath the temple hairs fades
over the first 11 rest mm measured across the sloping hairline. It
follows the full root density again farther in. This changes only
the colour of the skin visible between the hairs.

All four styles keep the same fine roots. Their density comes from the difference between a rise from
12 mm below the line to 7 mm above and the standard rise from 5 mm
below to 17 mm above.
Both rises use a smooth cubic. The difference is scaled by the lowest
main density, 0.17 strips per rest square millimetre. Where the
hairline dips, the fine roots also fade out over the last 6 rest mm
above the neck boundary at a rest height of 1585 mm. This avoids
cutting a strip of positive density off at the neck.

Viewed along their axes, the long spirals can leave patches of scalp
visible between locks. A separate seed plants shorter curls on the
sides and back. At the nape, the long strands and fine fringe together
reach 0.17 strips per rest square millimetre at 7 rest mm inside the
hairline. The short layer starts there and adds 0.072 strips per rest
square millimetre by 23 mm.
This layer fades towards the forehead between 96 and 65 degrees from the front.
Both layers use the same width distribution. A short curl has 35% of
the reach and 130% of the loop radius, with 11 rows for about 1.3
turns. The original outer curls keep their 24 rows. Check the two
layers together in the rear view and in motion.

Compare the main roots with the combined counts. A cubic fit estimates
the full rise from zero to the plateau. Check its span against 15 mm and
inspect the measured peak and residual. A narrow concentration of short
hairs can leave a sharp edge even when the main cut tapers. The reader leaves the span and the 15 mm comparison
empty if the fit fails to converge, reaches a solver bound, or cannot
distinguish the start, span and plateau. Check the measured counts and
peak in those cases. A converged fit records any active bounds and the
rank of the three-parameter fit.

Open the five head views in `stills` and the 24-frame film in `turn`.
Each `capture.json` records the camera, lights and active passes.
A few hair tips can move the centre of the light volume even with the
same portrait preset. Compare `lights`, `height_m` and `photograph` in
the two study reports before attributing pixel differences to a haircut.
In particular, `photograph.aim` is the target in glTF metres and
`reachM` is the radius of the scene bounds in metres. The studio uses
`height_m` for the camera clipping planes. Each fit must keep those
settings throughout its five views and its turn. Sample counts and
focus distance (`camera.sharp`, in metres) stay on individual frames.
The reader decodes every PNG even when the renderer reports success.
It rejects blank, transparent or incorrectly sized images and a sequence
that repeats exactly the same pixels throughout. Two adjacent frames may
match. The reader also decodes the MP4 and checks that all 24 frames
have the expected dimensions and times and that the film changes.
Judge the haircut from the pictures.
The [outline check](../scripts/check_hair_outline.py) projects the ribbons,
face and ears through each recorded camera. For every film frame the
reader locates the exposure between the timestamps stored in the GLB.
It interpolates the head and the local rotations of the moving locks
before skinning both meshes. See `pose.left_key`, `pose.left_s` and
`pose.fraction` on the frame.

In `report.json`, the four sides of each outline have a `longest` span
and a `longest_multiple` span. The latter requires at least two different
strip IDs. A long single hair can otherwise hide a shorter line formed
by several hairs. A missing span is recorded as `null`. Follow the
endpoints in pixels and the strip IDs back to the image and the mesh.

Both searches mark spans over 10 mm whose intermediate row or column
samples stay within half a pixel of the chord. Length uses the closest
sampled depth along the span. In each case, `outline_review` lists the
still angles to inspect and `film_review_s` lists the film times in
seconds. The subset in `film_multiple_s` crosses strips.

For each reported span over 10 mm, `between_samples` checks the projected
hair triangles between those samples. It clips them against the two lines
half a pixel to either side of the chord, using exact fractions of the
projected coordinates. On a horizontal scan axis (`axis = 0`), the interval
coordinates are image columns. On a vertical one (`axis = 1`), they are rows.

* `no_support` marks intervals where even the outermost hair falls short of
  the band, or there is no hair.
* `protruding` marks intervals where hair projects beyond the outer side
  of the band. Both measures include the total width in pixels and the
  endpoints of the widest interval. A missing interval is `null`.

Either finding rules out that particular chord as an uninterrupted outer
hair edge within the band. The sampled flags stay in the report.

When `ruled_out` is `false`, follow `between_samples.profile.pieces` in
order along the scan axis. Each piece names the outermost strip over an
interval of positive width. A `null` strip means the face or an ear reaches
at least as far as the hair. The two `offset_px` values give the signed
difference from the chord at the ends of the piece, positive down or
right. Add them to the corresponding chord coordinates in the image.
The two `depth_m` values measure distance along the camera axis. Reciprocal
depth is linear along each projected edge.

`skin_px` sums the intervals owned by skin. `extra_strips` lists strips
that occur in the profile but were missing at the sampled centres.
`max_step_px` and `max_depth_step_mm` compare the limits on opposite sides
of each break. A line can look continuous while crossing between near and
distant strands. These changes measure the projected boundary and say
nothing about physical contact.

An interruption can hide a shorter straight section. On each side,
`visible_multiple` gives the longest sampled span over 10 mm that stays
within the band between samples, with at least two strips each owning
some width and no interval owned by skin. A strip that only touches
the outline at one point does not count. The search tries new endpoints
in decreasing order of projected length, using each pair's own chord
and closest sampled depth. It records `null` if no pair qualifies.
`multiple_candidates` counts eligible sampled spans and `multiple_checked`
counts how many the search examined through the first success or exhaustion.

Use `visible_multiple_over_10_mm` for the sides to inspect and
`film_visible_multiple_s` for the corresponding film times. The original
review lists still include interrupted spans. The search covers the outer
silhouette at sampled endpoints. Two strips may belong to different locks.
Inspect the pictures for interior edges and the shape of each clump.
Photographic acceptance remains a separate review.

### Check a line that begins between pixels

Use [check_hair_span.py](../scripts/check_hair_span.py) to follow particular
scalp strips in a complete hair study. For example, these strands meet
near the lower edge of the bob in the 135° still. Strip numbers refer
to this export and can change when a haircut changes.

```bash
python3 -B scripts/check_hair_span.py out/hair bob-26 stills 2 right 11928 12520 12523
python3 -B scripts/check_hair_span.py out/hair bob-26 turn 12 left 8875 9273 9274
```

The frame index starts at zero in each sequence. Choose `top` or `bottom`
to scan along columns, `left` or `right` to scan along rows. Give at least
two distinct strip IDs. The reader checks the recorded head, pose, camera
and photograph. It keeps the face, ears and every other strand in the
visibility test. Only the selected strips may supply the line. Establish
their membership in a lock separately.

The endpoints can slide along the projected edges. Each end must contribute
some width. At every break, both sides must stay within half a pixel of
the chord. The scan direction must be the longer axis of the chord or
tie for longest. The length uses the nearest depth over the entire line,
including both sides of each break. This can differ from a length that
uses only the pixel centres.

`span` gives one example over 10 mm, with the exact endpoint coordinates
along the scan axis in `exact_scan_px`. Another pair of endpoints can give
a longer example. A successful search with `span: null` rules out a match
only for that selection, side and view. If the reader reaches its limit of
4,096 search regions for one pair of edges, it tries the remaining pairs.
If any pair remains undecided and no example is found, it reports an
inconclusive search and exits with an error. The original study stays intact.

To look between those frames, use the same GLB and give the reader a
second studio directory. The studio follows the midpoint of the eyes
throughout the turn. Reusing the first camera position can place the line
on a different strand.

```sh
node scripts/studio.mjs out/hair/bob-26-warm.glb --capture out/bob-finer \
  --light portrait --width 640 --height 608 --photo 48 --bounce 16 \
  --shots head:116:0:0:1.28:17 --film 20 --shutter 0
python3 -B scripts/check_hair_span.py out/hair bob-26 turn 30 right 11928 12520 12523 \
  --capture out/bob-finer
```

At 20 frames per second, frame 30 repeats the original frame 15 at
1.50 s. Frame 31 shows 1.55 s. Use a single head angle for the full
turn and keep the shutter at zero. For an extra still, use `stills`,
64 samples and a scale of 1.12. Keep the portrait light, 16 bounce
samples and 17° field in both cases.

If a tip leaves the picture, keep the failed frame. Take a **separate**
view with a wider sensor. For example, these settings add 16 columns
on each side of the original 640 by 608 pixels. The vertical field,
height and pixel scale stay fixed.

```sh
node scripts/studio.mjs out/hair/ponytail-26-warm.glb --capture out/tail-wide \
  --light portrait --width 672 --height 608 --photo 48 --bounce 16 \
  --shots head:-116:0:0:1.28:17 --film 20 --shutter 0
```

The reader rejects a cropped scalp outline even when the chosen strips
fit. Only extra views accept symmetric horizontal padding. A wider frame
has its own PNG and coordinates. Matching camera rays do not guarantee
identical shading at the same location.

The reader checks the selected PNG and its recorded time against the
studio capture. It checks the lamp settings against the study and rebuilds
the camera aim and position from the posed eye joints to within one
micrometre. The JSON names the extra PNG and records its digest, the
capture and renderer digests and the angle. This checks one exposure.
The compressed film needs its own comparison with the original frames.

### Check the film against its PNGs

Use [check_hair_film.py](../scripts/check_hair_film.py) for all frames of
one turn. The first command repeats the study comparison. The second
checks the 20 fps take above against its own 48 photographs.

```sh
python3 -B scripts/check_hair_film.py out/hair bob-26
python3 -B scripts/check_hair_film.py out/hair bob-26 --capture out/bob-finer
```

A shorter time step can make the change between two poses smaller than
the compression error. Inspect `studio.minimum_step_rms_rgb8` and
`studio.over_or_at_half_step`. The latter lists the zero-based frames
that fail the 8 × 8 comparison, including any failures during holds.
The command exits with status 1 on a failed comparison. Keep the studio
film and its result.

To preserve the pixels, use FFmpeg with `libx264rgb` and a player that
decodes RGB H.264. Give the new file a separate, unused path.

```sh
python3 -B scripts/check_hair_film.py out/hair bob-26 --capture out/bob-finer \
  --archive out/bob-finer-rgb.mp4
python3 -B scripts/check_hair_film.py out/hair bob-26 --capture out/bob-finer \
  --verify-archive out/bob-finer-rgb.mp4
```

Both commands still check the studio film. The archive must also match
the SHA256 of every decoded RGB frame to its original PNG pixels.
`archive.different_rgb` catches changes that cancel out in a block.
`checked` names the comparison that determines the command's exit status.
A successful archive can coexist with `studio.exit_status` of 1.

Keep the full turn, one head angle, zero shutter and an integer frame
rate. Added width must leave whole 8 × 8 blocks. The reader expects the
same renderer as the study. For a deliberate change, use
`--renderer-sha256` with the independently recorded renderer digest of
the extra take. It covers the served resources apart from the GLB.
Both digests remain in the report. Check framing, flicker and appearance
separately. An exact copy preserves a cropped tip too.

### Compare two haircuts on one head

A stray tip can change the light target and how finely the shadows are
sampled. To isolate one edit, take a fresh set of head photographs, then
give the second take the first one's `capture.json`. Use the same subject,
pose and viewer for both GLBs. Keep the two output directories separate.

```sh
node scripts/studio.mjs first.glb --capture out/first --light portrait \
  --width 640 --height 608 --photo 64 --bounce 16 \
  --shots head:0:0:0:1.12:17,head:90:0:0:1.12:17,head:135:0:0:1.12:17,head:180:0:0:1.12:17,head:-90:0:0:1.12:17
node scripts/studio.mjs second.glb --capture out/second --match-head out/first/capture.json
node scripts/test_match_head.mjs
```

The [reader](../scripts/match_head.mjs) checks each original PNG beside
the receipt, then takes the view list, viewport, direct and bounce counts
from that receipt. It reuses the light target and radius, the sharp
distance and both clipping planes. The second model supplies its own eye
landmarks. A change in camera position, focus, exposure or lamps fails
the match. Check the two model identities and the recorded renderer
hashes separately. A matched camera alone cannot establish either.

Use ordinary `head` stills at time zero or a head film made with
`--shutter 0`. For a film, export both heads with the same clip. Use the
same light setup throughout and keep the original PNGs beside the receipt.

```sh
node scripts/studio.mjs first.glb --capture out/turn-first --light portrait \
  --width 640 --height 608 --photo 48 --bounce 16 \
  --shots head:116:0:0:1.28:17 --film 10 --shutter 0
node scripts/studio.mjs second.glb --capture out/turn-second \
  --match-head out/turn-first/capture.json
```

The studio takes the camera keys and frame rate from the first film.
It checks the time range and number of frames before rendering. It checks
the camera and focus separately at each frame as the head moves. A longer
shutter samples several instants per frame. The receipt only records the
camera at the frame time, so those films cannot be matched this way.

Keep the portrait lamps in their original positions. Leave clay and sensor
effects off. For stills, the second command also accepts `--linear`. Start from an
original take for every comparison. If its shots lack `result.headClipping`,
recapture the first GLB. The old record lacks the near and far distances
in metres. The second receipt stores the first receipt and model hashes
and original height under `matchedHead`. Each `result.height` still
measures the model in that file. Inspect the two sets of pictures.

### Watch the eye turn and close

Use the same four adults for all three clips. This writes 24 head exports, the exact commands, both output streams, digests, per-sample measurements and `report.json` under a new directory. Add `--capture` for one FrankenThreeD film and six window-lit stills per person. Inspect those separately, including the last open frame on either side of each blink.

```sh
python3 -B scripts/test_gaze.py -v
blender -b -noaudio --factory-startup --disable-autoexec --python-exit-code 4 -P scripts/test_portrait.py
python3 -B scripts/study_gaze.py out/eye-study \
  --people "$PEOPLE" --blender "$BLENDER" --jobs 2 --capture
```

The [blink study](../scripts/lid-motion.json) contains 33 samples including the four-second endpoint. The [range study](../scripts/gaze-limits.json) adds 25 samples including coupled turns, convergence and a closed eye in lateral gaze. The [downward glance](../scripts/lid-follow.json) adds 58 samples. Each uses eight samples per second. The film ends one frame before the repeated endpoint. Compare the inner corner and outer rim against the same person's eyes at rest. Review the framing, lamp, lens, active passes and source hashes in each `capture.json`.

* [Read back the motion](../scripts/check_gaze.py) from the GLB, including morphs, joint transforms and weights. Fit a proper rotation to the vertices of each globe. Check the commanded angle to 0.1°, the pivot to 0.01 mm and rigid motion to 0.01 mm. Measurements use head coordinates scaled to 64.2 mm between eye joints. See `scale_m_per_mm` for the fitted length of one reference millimetre.
* Cast anterior rays every 0.1 mm. Allow one cell around the resting aperture for the rotating triangulation and at most 1 mm² of exposure beyond that band. With the lids at rest, allow 2 mm² lost inside the opening and 0.25 mm² change in visible pink corner. At full closure no column may show more than 0.1 mm of globe.
* Use `check_gaze.py --follow` for the glance. It tracks both edges at the eye axis and checks every column for a split opening. At 25° down the authored upper lid descends 5.45 reference mm and the lower descends 2.95. The allowed exposure follows the lower rim down. The blink closes the remaining gap. Compare the central travel at rest and in free gaze and the gap throughout a blink. Allow one ray at each endpoint and one for the solid shelf in front of the wet line, 0.3 mm in all. These are regression checks for the authored motion. The last eighteen samples add left and right turns and tightening. Tightening changes the free opening, so the travel formula only applies without it. `check_margin.py --follow` tracks both wet lines against the underlying triangles in fitted mm throughout.
* Use `check_portrait.py --lid-motion` after Blender's `--` separator to reject a split seam or intersecting nonadjacent triangles in either lid pocket. An opaque lid can hide both failures. Use `check_lashes.py --motion` to check root embedment, emergence and clearance of all 364 ribbons against the moving face. The neutral check also tests the placement relative to the tear sweeps.
* Use `check_portrait.py --corner-motion` on the blink, range and follow clips. At each key and midpoint the inner fold must stay closed, clear its own opposite wall and lie outside the moving globe. The test checks both eyes, including the hidden parts. The three clips give 65, 49 and 115 samples per side.
* Use `check_portrait.py --wet-motion` to check each of the four closed tear lines at every key and every midpoint of all four clips. Each line has 60 rings of ten points. Require positive signed volume in m³ and zero intersections between nonadjacent triangles. A tight squint at 30% closure can tip the short end through its neighbour. The ring plane follows the local tangent as its centre moves.

The runner writes the fourth clip as `sweep.json`. Both lids close in 5% steps at eight keys per second, first alone, then with full and partial tightening, cheek raise, lid raise and finally tightening with brow lowering and nose wrinkling. Include the transitions between these six runs. The 126 keys and 125 midpoints give 251 samples per line in this stress test. The blink supplies a film. The range and follow clips supply six stills apiece.

The runner compares the hashes of every resource served to the studio
except the GLB. It rejects a renderer change even when the revision number
stays the same. Each head must keep one camera across the three captures. The
camera is 5° off axis, with a 7° vertical field of view covering 43 × 1.18
reference millimetres. The lamps must match across heads for each clip.
The studio focuses each still on the nearest surface along the central ray.
When the lid closes, that distance changes. See `focus_distances_m`.

In the body/13 four-head readback, the largest excess outside the opening
was 0.49 mm² across 464 sampled eye poses. At rest the moving globe lost at
most 0.79 mm² of cover inside the opening and left the visible corner area
unchanged. The largest closed gap was one sample cell. Traces and films
still show a conspicuous pink inner corner and a glassy reflection. These
engineering limits apply at the sampled poses. They cannot establish
continuous contact between samples, optical accuracy, tear-fluid dynamics
or photographic acceptance.

On body/14 the pink inner corners intersected themselves in all three
static poses on each of the four heads. A triangle fan cut through the
curved wall. On body/15 the [portrait builder](../tools/build_portrait.py)
joins the two sides of each end ring at matching X coordinates. The
[cap tests](../scripts/test_corner.py) check the boundary, orientation
and area after coordinates are rounded to micrometres. The `solids` step
of the gaze study checks the fitted surfaces in the delivered GLBs.

The two walls of the [inner fold](../tools/sculpt/ocular.py) turn together
round the globe. They use matching diagonals as seen from the front.
Otherwise one pair of triangles can slice through the other between
stations even when the thickness is positive at each station.

When the eye turns towards the nose, the [exposed edge](../crates/franken-people/src/portrait/lake.rs)
rides up over the cornea while the root stays under the skin. Each eye
drives its own `semilunar_fold` shape in head coordinates. A head turn
alone leaves the edge still. A rigid rotation carries the cornea on an
arc, while the shape weights interpolate along a straight line. The
exporter samples that arc and allows extra lift at the adjacent keys.
An eye that never needs the lift can omit the shape altogether.

The `corners` step checks the triangles after skinning. A fold buried
entirely inside the eye could escape an intersection test. The check
also casts rays from the centre of the globe through every fold vertex.
`min_radial_gap_mm` is the smallest distance along those rays. The true
distance between the two surfaces can be less. These samples cannot
establish continuous contact or a fluid seal.

### Follow the pupil through the cornea

Export a fresh detailed head. Move the camera, hold the lamp and gaze
still, then repeat with the exported colours fixed on the globe.

```bash
node scripts/test_cornea.mjs
people portrait --example adult --preset stand -o eye.glb
node scripts/studio.mjs eye.glb --capture eye-depth --light portrait \
  --shots iris:0,iris:30,iris:60,iris:0 --width 662 --height 484 \
  --photo 64 --bounce 16 --camera 125
node scripts/studio.mjs eye.glb --capture eye-flat --light portrait \
  --shots iris:0,iris:30,iris:60,iris:0 --width 662 --height 484 \
  --photo 64 --bounce 16 --camera 125 --flat-iris
```

Check the input and renderer hashes, lens and lights in both captures.
Read `shots[].result.cornea` for the active model and its dimensions.
At an oblique angle the apparent pupil should shift relative to the
reflection. At the repeated first view, look for any drift or blur.

Detailed GLBs declare the 32 mm iris chart in
`asset.extras.irisChart`. For `frankenpeople.iris/1` the
[studio](../web/cornea.mjs) transforms the camera into each eye joint,
traces rays through the authored cap and a curved posterior surface, and
samples the procedural iris in a plane 3.60 mm behind the front pole.
Distances here are in the unfitted eye. The posterior radius of 6.8 mm,
central thickness of 0.50 mm and refractive indices of 1.376 and 1.336
come from the [Gullstrand schematic eye](https://web.pa.msu.edu/courses/2011fall/PHY431/Handouts/PHY431FinalReview2011.pdf#page=35).
The plane depth is an authoring choice. The
[ray check](../scripts/test_cornea.mjs) independently solves a section
through the pupil with signed angles and bisection.

The chart already gives the apparent frontal diameter. Invert that
magnification before sampling. The correction fades at the edge of the
clear zone so that scleral vessels keep their positions. The studio uses
one central view per eye and pose. It does not trace a separate ray from
each point on the camera aperture. Glints and shadows still come from
the lit, skinned triangles. Other viewers can display the fixed GLB
texture. Earlier unmarked models, clay views and the isolated black
cornea diagnostic skip the correction. This study cannot assess vision
or establish photographic acceptance.

### Measure lid thickness and reflections

```bash
python3 -B scripts/test_margin.py
python3 -B scripts/test_catchlight.py
python3 -B scripts/study_margin.py out/lid-study --people "$PEOPLE" --jobs 2
python3 -B scripts/study_margin.py out/lid-study --verify
```

Use a fresh directory for the first run. The last command reopens a
successful study without launching the renderer. It reads the GLBs and
linear light buffers again and compares the measurements, capture settings,
output hashes and command exits with the saved report.

The [geometry check](../scripts/check_margin.py) recovers 60 cross sections
of each wet line by walking its triangles. For each centre it finds two
points on the resting lid. One is the nearest skin in three dimensions.
The other is on the outer bank, 0.9 reference mm towards the lash roots
as seen from the front. Both follow the original skin triangles and weights
through all 33 samples. Their straight-line distance must stay between 1.5
and 2.5 fitted mm. The wet line's distance from its seat and the change in
its offset from rest must each stay within 0.1 fitted mm. Four heads and
four lids give 31,680 width measurements. The log identifies the worst
stations on each lid at each time.

For each lamp, inspect the six ordinary 632 × 458 close-ups first. They
show the eye looking straight, aside, up, shut and reopening. The
[light check](../scripts/check_catchlight.py) reads the first frame before
tone mapping. In matched columns on each side of the iris it compares
the white 0.4–0.8 reference mm below the upper lid with the middle of the
opening. The median ratio must be at most 0.85 on each side.

The separate `*-key` view isolates the first panel's reflection. It keeps
the eye and occluding geometry, with the camera 12° below the eye and
17° or 32° off axis so the lid clears the panel. The reader traces rays
from the exported normals to the lamp plane. It measures both angular
spans at half the central brightness and compares them with the actual
panel edges. Either axis outside 10% fails. A clipped reflection can fail
even when the lamp dimensions are correct. Keep this diagnostic separate
from the ordinary portraits.

In the body/14 study, [the wet boundary](../crates/franken-people/src/portrait/wet.rs)
keeps one attachment per ring on the original lid triangles. The four
synthetic heads gave lid widths of 1.551–2.432 fitted mm. No ring centre
was farther than 0.060 fitted mm from its seat. The largest change in
offset was 0.00036 fitted mm.

The portrait and window lights gave upper-to-middle brightness ratios
of 0.352–0.640 in the 16 sampled regions. The largest error across the
16 horizontal and vertical reflection spans was 6.58%. The 7° views
used 128 samples with 32 bounce samples. The reflection tests used the
isolated panel and 384 samples. The pink inner corner still ends abruptly
against a dark crease. The lashes look wiry and the skin smooth. Passing
these checks leaves photographic realism unverified.

## Move the face

A pose can carry 36 facial actions. Each is named for what it does, and `people limits` lists it with the muscle behind it. Fifteen exist on both sides. Without a side, a name sets both.

```bash
people portrait --example woman --express corner_pull=0.8 --express cheek_raise=0.5 -o smile.glb
people portrait --example man --express left.lid_close=1 --express left.cheek_raise=0.7 -o wink.glb
people portrait --example woman --set eyes_up=-20 --express lid_follow=0.8 -o glance.glb
people pose --example man --detail person --express lip_seal=1 --set jaw=5 -o hum.glb
```

In a pose or clip file they stand under `"expression"`, as in `{"angles_deg":{"jaw":5},"expression":{"left.lid_close":1}}`. A clip blends them like joint angles. Strengths run from 0 to 1. Only the detailed head shows them, so use `portrait` or `--detail person`. At full strength `corner_pull` moves the corner of the lips 12 mm in the example woman and 15 mm in the example man, as far as in a [moderate to broad smile](references.md#size-of-a-smile).

An awake face holds a little tone. With every action at zero the eyes stared, white below the iris, and the corners of the mouth sulked. Every preset but `a-pose` and `t-pose` gives the face `corner_pull` 0.13, `cheek_raise` 0.12, `lid_tighten` 0.12 and `brow_raise_outer` 0.12 on both sides, and `lips_part` 0.1. So do the motions, which start from the presets. The lower lids then meet the lower edge of the iris, and the lips part a little. Blinks still close the lids fully. We chose these strengths by eye on photographs of a man and a woman in portrait light: raising the inner brow looked sad. We found no published value for them. The upper lid gets no `lid_close` at rest. With 0.07 its margin sat 2.7 to 2.9 mm over the middle of the cornea in the example man and woman, as low as in people in their fifties. Without it the margin sits 3.2 to 3.5 mm over it, at the low end of adults of 20 to 49 ([height of the upper lid](references.md#height-of-the-upper-lid)). Any `--express` replaces the tone, and the face motion starts without it.

`people portrait --example woman --motion face -o face.glb` plays a blink, a smile, a frown, a second blink and the lip shapes of "ah", "oo" and "ee". It takes 8 seconds and rests after that if you ask for more. The blinks and the start of the smile have [measured times](references.md#timing-of-the-face).

For a downward glance, `lid_follow` lowers both edges of the opening. The upper lid travels farther. Set it with `eyes_up` when keying the two by hand. [A target or a generated look](looking.md) supplies this movement automatically. `lid_close` takes over as the eye shuts. A wink on one side leaves the other side free to follow the gaze.

Skin slides over the face, brows and lashes ride along, and lids travel over the eye. Two actions that need the same skin share it. A shut eye takes the lid back from `lid_raise`, for example, and `pucker` leaves little of `lip_stretch`. `lip_seal` holds the lips together while the jaw opens by up to 6°. An open jaw also changes the shape of the lips by itself.

The GLB holds each action that it uses as a morph target. Lids, pucker, seal and jaw have a second target, `.half`, for the middle of the way. The six actions of the lips that have two sides, such as `corner_pull`, have one more, such as `corner_pull.both`. Each side keeps the volume of a lip by itself, but the two shapes add and their stretches multiply where both reach, so a full smile on both sides lost a few percent of the upper lip. `.both` puts that depth back, as far as both sides are on. The skin that moves is drawn as `face_moving_left` and `face_moving_right`, because a viewer keeps every target for every point of a mesh. FrankenThreeD takes 16.8 million numbers per mesh and drops its shadows beyond that. All 34 actions together stay below.

```bash
python3 scripts/check_face.py target/release/people out/face-man --example man
python3 scripts/test_face.py out/face-man
python3 scripts/check_pucker.py target/release/people out/pucker
```

The [face check](../scripts/check_face.py) exports 952 poses covering every action, every pair at half and full strength, groups of three and whole expressions. It also takes every frame of the `face` motion, whose parts have to come in their order. It applies the shapes and joints itself and looks at the skin that comes out.

When a triangle turns against its neighbours, `fold_patches` lists the
affected triangles by patch. The numbers index the joined skin in this
export, starting at zero. Two turned triangles belong to the same patch
if they share a vertex or a chain of turned triangles connects them.
`rest_mm` and `posed_mm` give the mean of the triangle centres in the
reference head frame before and after the action. Positive X is the
person’s left. Use these positions to find the fold. The overall
`fold_at` can land on the nose when both cheeks fold. The separate
`thin_fold_patches` list locates warnings on triangles at most 0.03
reference mm high at rest. Those warnings do not count as ordinary folds.

Run it again with `--example woman` in a fresh folder for the second fit. Set `--jobs 2` to limit memory use. The check recovers rest from the bind transforms, since the first frame may already be moving. It traces the gap between the lips out from the centre at five depths relative to the fitted upper incisors. This keeps the trace on the same slit when a line also cuts a pocket above a mouth corner. The lip volume measurement still requires both walls within 15 mm at every sample. Each lid is measured against the globe in that frame. For `lid_follow` on its own, `lid_drop_mm` records the lower and upper edges at the eye axis relative to rest, in that order. Both must move down on the commanded side, the upper one farther. An unmoving eye, a closing blink and movement on the wrong side each fail this check.

| It measures | Limit |
|---|---|
| Triangles turned against the skin around them, and gaps between points that are one at rest | None |
| One lip inside the other, one lid inside the other | 0.05 mm |
| A tooth inside a lip | 0.1 mm |
| Change in the volume of a lip | 5% |
| Free height of an eye that is told to shut, and how far sealed lips stand apart | 0.1 mm |
| Movement outside the region of an action, and the least that it must move inside | 0.1 mm, and 1.5 to 6 mm |
| Skin sinking where bone lies under it | 2 to 5 mm, by [place](references.md#skin-over-the-bones-of-the-face) |
| Increase in brow height or length of a brow hair segment | 30% |
| Bend between lower lip and chin, over 1.5 mm | 2 mm per mm |
| Both smile corners from 1.985 through 2.885 seconds | At least 4 mm up and 3 mm out |
| Speed of any point of the skin during the motion | 243 mm/s |

The face check follows the same two points through every file. They are the skin vertices nearest the ends of the mouth-width measure on the authored head. The targets in millimetres are (±23.4, −89.7, 1619) on body 17.2 and (±25.8, −91.1, 1619) on body 18. The check reads `asset.extras.model` to choose the chart. It cannot certify travel on an unknown chart. Fitting a head can move a lip by more than its height. Choosing a nearby point after fitting can end up measuring the chin.

Each face primitive that carries one of these points records it in `extras.mouthCorners.left` or `.right`. Left is anatomical left. The zero-based `vertex` indexes this primitive. The `source` index and `restMm` position refer to the original face in the portrait assembly. A seam can give the same point more than one copy. All copies must agree in the bind pose, even if the moving skin splits differently in another clip. The report gives the model, each source and its bind position in glTF metres under `mouth_corners`. Files without the markers cannot be used to verify corner travel.

An entire smile can disappear in one frame within the speed limit. Both corners must keep the smile throughout the hold. During the held “oo” from 6.92 to 7.07 s, each must stay at least 3 reference mm in from its resting position. A good onset can hide one side slipping back out. The check also follows the longest rest edge of each brow ribbon triangle, since a single hair can stretch without making the brow much taller.

The [pucker check](../scripts/check_pucker.py) follows the same points on each cheek in a full pucker and a rounded vowel. It subtracts a relaxed pose at the same jaw angle. Over each 4 mm section beyond the mouth corners, the ends may differ in forward motion by up to 0.8 mm. The middle must stay within 0.15 mm of their average. These limits catch a groove that runs sideways from the lips.

It writes every value to `report.json` and exits with 1 after a fault. The [damage test](../scripts/test_face.py) plants faults such as a torn corner, a lid that stays open or a swollen lip. It also moves the front teeth out of place and diverts the seam above a mouth corner. The check has to find each fault.

Run the damage test on each fit. A fixed depth cutoff can pull both lip walls forward together. The test follows the vertices of each wall and all their copies across seams. Moving both walls forward by 1.5 mm must preserve volume. Moving only the outer wall by the same distance adds 399 mm³ to the 38 × 7 mm sample. The measured change must match that volume and trigger the 5% check on each lip.

**What this does not show.** The check does not use the drawn skull. It judges sinking against published thicknesses, not against that bone. The regions, pulls and shares are authored by eye. No video of a real face has been compared yet. A living eyelid keeps spare skin folded under the brow, and this mesh does not. So a band about 4 mm high above the eye stretches two to four times when a brow rises or a lid shuts. With both at once, its shadows look slightly jagged in a close-up. The clear tear film may fold at the corners of a closing eye. Wrinkles do not change with age, and there is no tongue.

## Compare the cheeks and lower face at rest

```bash
people portrait --example woman --hair none -o woman.glb
people portrait --example man --hair none -o man.glb
python3 scripts/check_midface.py midface.json woman.glb man.glb
```

The [midface check](../scripts/check_midface.py) reads the skinned triangles. In each cheek it measures the rise over a 24 mm chord. It also follows any continuous ridge or groove from the tail of the brow towards the ear. A median rise below 0.5 mm or a continuous turn over 20° across 3 mm fails. Section spacing scales with the distance between the eye pivots. The file keeps both depth maps, the turns, each input digest and the limits.

Run `python3 scripts/study_midface.py target/release/people out/midface` with a fresh output directory to repeat the study on eight heads. Each gets five views in window light, first plain and then with skin detail. Compare the same pose and framing across each pair. At the lower outside corner of the extra depth map, a ray can pass beyond a narrow face. The file records these misses as `null` and counts them in `outside_samples`. An independent horizontal cut must confirm that the ray cleared the silhouette. A gap inside the face or a missing sample in either measurement fails the check.

A failed head keeps its other complete sections. Look in `missing_sections` for
the missed heights of a vertical cut, or for required points outside the
silhouette on either side. The coordinates are metres from the eye midpoint.
The frontal cuts hold X fixed and the jaw cuts hold Z fixed. Without the
profile there is no subnasal point, so the cheek maps omit
`malar_projection_m`. The head still fails even if the surviving sections
all pass.

In the exported head frame, Y points up and Z points forward. The central profile estimates the root, tip and base of the nose and the most prominent part of the chin. The cheek measurement uses the most forward point below the outer corner of the eye, relative to the base of the nose. On each side the check locates the projection at the ear entrance and cuts five vertical sections in front of it. The median height of the sharpest widening from neck to jaw gives the lower corner on the middle section. The angle at that corner runs from the ear to the chin.

Use the recorded locations and the [published measurements](references.md#facial-profile) to interpret a change in the drawing. The software finds turns in the skin. The studies used people to locate landmarks. A turn may fall in the wrong place, especially on a full cheek or neck. None of the profile angles or breadths is a pass condition.

## Compare the profile through a jaw sweep

Use the portrait files from the joint study. The [profile check](../scripts/check_profile.py) requires the five distinct angles for each subject and a common model, body basis and portrait digest.

```bash
python3 scripts/check_profile.py out/joints/portrait-*.glb
python3 scripts/test_profile.py out/joints/portrait-adult-*.glb
```

The origin is the midpoint of the eye pivots in the exported head frame. Y points up and Z points forward. The check cuts the skinned triangle edges at horizontal planes from below the upper incisors to the forehead. At −45°, 0°, 45° and 90° azimuth it reports projected width in metres and absolute turning angles in radians on each edge of the outline. The 2 mm vertical step scales with eye spacing relative to 64.2 mm. These orthographic measurements exclude hair, perspective and lighting.

On the neutral face, two vertical sections pass 5 scaled millimetres either side of the midline. The checker measures the strongest recess between the two lip rolls and checks that the nasal peak sits above them and below the eyes. The reported Y and Z coordinates are geometric estimates. Use the separate ray check for enamel visibility.

All eight upper crowns should stay with the head. Every vertex of each lower crown must follow the measured jaw pivot to within 1 µm of rigid rotation. The report includes the displacement of each lower crown's centroid. The [negative cases](../scripts/test_profile.py) break the sampling sequence, subject association, pivot, each of the sixteen crown attachments, frontal outline, lip rolls and nasal ordering.

At rest, `crown_gaps` measures the fourteen spaces between neighbours seen from the front. It divides the common height of each pair into equal strips at most 50 µm tall and cuts the triangles through the middle of each strip. It records the smallest horizontal gap and the longest uninterrupted span with at most 0.1 mm between outlines. The latter is a way to distinguish two corners that nearly touch from two sides that run close together. Negative gaps mean the outlines overlap in projection. Use the [three-dimensional check](../scripts/check_portrait.py) to look for actual intersections. Neither measurement establishes dental contact, bite mechanics or anatomical accuracy.
