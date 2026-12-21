# Inspecting the head

Export the same synthetic subject twice to see what the jaw moves. Use new destinations for all exports.

```bash
people portrait --example adult --preset stand -o closed.glb
people portrait --example adult --preset stand --set jaw=15 -o open.glb
python3 scripts/check_lids.py closed.glb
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

## What the checks establish

The [lid check](../scripts/check_lids.py) casts anterior rays through the exported bind triangles. It requires one continuous exposed interval in each of 193 columns per eye. It checks the central aperture and the depth order just beyond both margins. This cannot verify blinks, gaze or appearance in profile.

The [portrait check](../scripts/check_portrait.py) reads the first posed frame, joins matching seam vertices and checks the 21 solids underlying the 23 closed-surface draws. The separate hair draw uses open ribbons. The reader checks which skin each draw uses and where the hair chains attach, but excludes the ribbons from volume and intersection tests. For the solids it checks directed edges, volume, self-intersection, rigid crown attachments and crossings between the mouth and teeth. It also casts rays in head coordinates. No enamel should be visible from the front at zero jaw angle. The upper row must become visible by seven degrees. The ocular pieces intentionally enter the surrounding skin, so their mutual intersections are outside this check.

The [neutral mouth check](../scripts/check_mouth.py) looks for a slit that the front view can miss. It casts a 225 by 385 grid of rays around the incisors at elevations of 0°, 12°, 15°, 18° and 20°, then repeats the grid from the on-axis `portrait` and `close` cameras at 26° field of view. Each ray must meet skin before enamel. In the central 193 rows, a point more than 5 mm behind **both** adjacent rolls also fails. The search extends 4 mm above and below that point. These dimensions scale with eye separation from the reference spacing of 64.2 mm. The report gives fitted distances in metres. This is a visibility test at the sampled viewpoints. It rejects an open jaw.

The [seven-fit study](surface-study.md#joint-studies) samples five jaw angles per subject. Keep failures even when the still looks plausible. A closed mesh and a moving jaw do not establish a lip seal under load, expression, speech, developmental fidelity or photographic quality.
