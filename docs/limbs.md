# Comparing forearm and calf shape

A tape can stay the same while a forearm gets much narrower from the front. Compare
the sections between the [survey stations](measurements.md) and look at the standing
and walking silhouettes. Use the same synthetic assignments in both runs.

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
