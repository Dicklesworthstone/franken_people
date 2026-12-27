# Changelog

This file records what FrankenPeople can do, when it landed and where to find the evidence. It is written for people and coding agents who need to get oriented without reading every diff.

Scope window: project inception on 2026-12-20 through commit [`bf3f348`](https://github.com/Dicklesworthstone/franken_people/commit/bf3f348c7c926a036e468071f8be42161a47fe13) on 2026-12-21. Changes since the first experiment are listed first.

**Read this first.** The first commit holds the whole initial implementation, so Git has no step-by-step history before it. The sections below were rebuilt from the source tree, the checked-in [issue tracker](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl) and its closing notes, and the [design plan](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md). Dates are US Eastern. Tracker timestamps are UTC, so some read 2026-12-21.

**This prototype has been superseded.** Later on 2026-12-20 the project owner ruled out existing models and textures. FrankenPeople now builds its own solids using [Sculta](https://github.com/wrong-nebula/sculta) as the modeling tool. Sections 1 to 5 describe the earlier prototype, which is built on imported Anny, MakeHuman and BodyParts3D data. Its renders, mesh counts and test results say nothing about the replacement. Evidence links in those sections are pinned to `2e0b686`, because the files have moved on.

## Version Timeline

There are no Git tags and no GitHub Releases yet. `0.1.0` is the version in [Cargo.toml](Cargo.toml) and the one `people version` prints.

| Version | Kind | Date | Summary |
|---------|------|------|---------|
| 0.1.0 | Untagged, unreleased | 2026-12-20 | First working prototype on imported body and anatomy data, since superseded: fitted bodies, rig, motion clips, anatomy atlas, mechanics experiments, CLI and Wasm bindings |

---

## Since the prototype

The native tool moved to the `body/3` surface and anatomy solids during the changeover. The [current inventory](README.md#what-the-body-has-and-lacks) covers later revisions. The old geometry, rig arrays, texture masks and study outfit have left the runtime and build inputs. Historical numbers below refer only to the revisions that produced them.

### Delivered capability

- Brows and lashes look like hair in the live view. Each hair showed as a row of black dots, like pepper on the lids, and the dots crawled when the head moved. The view now draws [these hairs about a pixel wide and lets the skin behind them show through](web/fine_hair.mjs). They hide as much skin as the true hairs, within 0.5 percent at 0.5, 2 and 8 m, and flicker less than half as much ([`check_fine_hair.mjs`](scripts/check_fine_hair.mjs)). Brows and lashes keep this in a blink or a frown. The edges of the hair on the scalp still show dots.
- The studio can show whole people whose motion needs more than about 14 shape corrections of the body. The renderer refuses that many in one mesh, so the studio [draws such a body in several parts](web/scene.mjs). [`check_surface.mjs`](scripts/check_surface.mjs) compares every point with the undivided body.
- Softbox photographs no longer show a white patch on the far cheek and jaw. It was the reflection of a lamp behind the person at the height of the head. That lamp now [hangs high and lights the hair](web/scene.mjs).
- The hair of a head no longer has a black rim in the live view. The renderer lit strands seen from their back as if they faced away from the light. `check_fine_hair.mjs` compares both sides of a hair.
- Photographs and films can be finished as a camera does it. `--camera auto` adds the [scattered light, blur, darker corners and noise](web/camera.mjs) of a full-frame camera, at the sensitivity that suits the light. The effect is subtle at the usual picture sizes: flat backgrounds are no longer perfectly smooth. [`check_camera.mjs`](scripts/check_camera.mjs) compares it with formulas. It is off unless asked for.
- Hair keeps its shadows in motion. In photographs and films of a moving head all shadows between the strands vanished, because the shadow map was sized for the feet of a person whose head alone was drawn. It now [covers what is drawn](web/scene.mjs). With the new light on hair, locks that swing were flat and got about 1.6 times the light that they get in a still picture of the same pose. The build notes had said a third at most. The renderer moved the point that it looks up in the shadow map by dozens of pixels there. The studio now [measures the light on a strand](web/fibre.mjs) with a material that is white from every side, and [`check_exposure.mjs`](scripts/check_exposure.mjs) holds a swinging lock under a bar.
- Hair in photographs shines like hair. It was a dull grey-brown plastic with one highlight. Each strand now [sends light three ways](web/fibre.mjs): a white streak off its surface, light in its own colour that passes through when the lamp is behind, and a second, coloured streak from inside. Clear hair gives back 99.9 % of its light at every slant, and the white streak lies 6° towards the root, as measured on real hair. Brows and lashes get the same light. A photograph with hair takes about a quarter longer. All strands of a person share one mean colour in these streaks, so white hairs among dark ones shine a little too dark. The live view still shows the old material.
- The chest has lungs, an airway and a diaphragm. The ribs used to enclose nothing. Now [both lungs](tools/sculpt/viscera.py) fill the cavity to 3 mm inside the ribs, cartilages, breastbone, collarbones and spine. Their tops rise to the neck of the first rib. The left lung gives way to the heart, which leaves the notch at its front edge, and both lungs give way to the great vessels and the gullet. Their lower edges follow the sixth rib in front, the eighth at the side and the tenth at the back, as in the textbook surface markings. Both bases rest on a diaphragm 4 mm thick with two domes, the right one higher, reaching the front end of the fifth rib. Its rim runs down the inside of the wall and passes in front of the lowest thoracic vertebra. The windpipe divides into both main bronchi. The left lung holds 2.0 litres and the right 2.2. No new solid enters a bone or another solid: [Blender](scripts/list_atlas_pairs.py) and the [atlas check](scripts/check_atlas_pairs.py) find the same 357 crossing pairs as before, none of them involving the new parts. A test fits all four to a woman, a heavy man and a child, stands them up and finds none of them in the cage. Still open: the lungs and diaphragm do not yet move with a breath, they turn with the breastbone instead of the ribs when the trunk bends, the heart and great vessels are only spaces in the lungs, and the openings for the aorta, gullet and vena cava and the pillars of the diaphragm down the lumbar spine are missing.
- Skin in shade no longer looks khaki. The skies of the studio held 4 to 8% more green than daylight of the same blue, and its sun 6% less, so shade turned greenish and sunlit edges pink. Both now have [colours of daylight](web/scene.mjs). The live view takes its light in shade from the same sky and from the floor, not from the lamps of another studio, which drew a blue band under the chin and pale streaks on the back.
- Photographs no longer draw red rims and streaks on heads and shoulders with a lamp behind them. Skin got the light from behind at full strength even on the side that the lamp shines on. It now counts [by how far the skin turns its back on the lamp](web/skin.mjs), so only thin parts such as ears let it through. A photograph with the sun behind the person takes about half as long again.
- The time slider of the live view stops the motion as soon as you [press it](web/studio.mjs). Whoever took hold of the moving handle saw it run on.
- The live view shows depth. A lamp from behind cast no shadow, so it shone through the body and drew white streaks on collarbones, shoulders and nose. It is gone, and [the light from everywhere is halved](web/scene.mjs). Seen from behind, one man's trunk was 39 % brighter than in the photograph and is now 9 % brighter. The mesh of dots in the shadow of the head is gone too.
- Whole-body photographs scatter light inside skin. The near wall of the studio, which the camera looks through, [covered the person](web/skin.mjs) in the picture that says where skin is, so only close views had soft shadows.
- Reflected light near people has the right strength. Every photograph is a sum of frames with one lamp each, and [near anything that hangs on bones](web/exposure.mjs) many lamps had the cone of the first, so the ground beside a lit wall got twice the light. Faces under a strong lamp hardly change. The same slip drew see-through copies of bones all over the studio when a photograph showed a skeleton inside its skin. The see-through skin also threw a full shadow on the bones, and no longer does. [`check_exposure.mjs`](scripts/check_exposure.mjs) fails without this.
- Reflected light no longer paints orange patches at the corner of the jaw and between the legs. The studio [evens it out on skin](web/skin.mjs), so 256 lamps look better there than 2,048 did, in a quarter of the time. [`check_exposure.mjs`](scripts/check_exposure.mjs) fails without this.
- Portraits are taken from 1.5 m. The studio stood 55 cm from the middle of the head, 46 cm from the nose, so every nose looked large and every ear small. A shot that names its own angle is unchanged.
- Photographs are bright enough. Light skin in full light came out as dark as skin in shade, because the tone curve is flat at the bright end. The camera now lets in twice as much light and the curve has a little more contrast. In six lights at most 0.05 percent of a picture is burnt out. The live view is as bright.
- People stand with relaxed arms. They used to hold them away from the body with spread fingers. Now the arms hang close, the palms face the thighs and the fingers curl a little more from index to little finger. In nine body types from a girl of 3 to a man of 130 kg no hand cuts into the body.
- A hanging arm keeps its thickness above the elbow. The skin followed the elbow only from a bend of 20 degrees on, and a relaxed arm bends by 17, so a woman's thin arm lost up to 6% of its section there. It now follows [from 8 degrees on](crates/franken-people/src/flexion/elbow.rs) and loses at most 3.1%.
- An arm that reaches for something too far away comes as close as it can. It could stop [2 mm short](crates/franken-people/src/reach.rs) for want of steps.
- The head has a skull. Until now the neck ended in nothing. Now there are a braincase, eye sockets, nose, cheek arches, a lower jaw with sockets to turn in, and 28 teeth with roots, sized from [two surveys](docs/references.md#skull-and-teeth). The jaw opens to 40 mm between the front teeth without touching the skull. [`check_skull.py`](scripts/check_skull.py) finds 20 named points of the face on the bone and compares the flesh over them with 300 scans. Still open: the 21 bones above the jaw are one piece without seams, the teeth have no sockets, and the atlas nods with the skull instead of under it.
- Ribs breathe. The skin of the chest rose in a breath while the bones under it stood still. Now the breastbone moves with the skin, the ribs [swing up and out](crates/franken-people/src/atlas/column.rs) between it and the spine, and the inner ends of the collarbones go along. In a quiet breath the front of the chest moves by 4.1 to 4.6 mm in two adults, where [people were measured](docs/references.md#spine-and-ribs) at 3 to 5. The cartilages of ribs 8 to 10 now lean on the one above, as they do in the body. In a twisted trunk they used to cut up to 1.7 mm into each other, and no longer do.
- The spine turns the way a living one does. The rig twists the lower back as far as the chest and nods the neck in four equal steps, so in a twist the joints of the loins gaped by 8.3 mm and cut 4.4 mm into each other. Every vertebra now turns [as far as scans of living people show](docs/references.md#spine-and-ribs), the chest most and the loins hardly, and more than half of a turned head comes from the joint between the top two. Discs used to be stiff and cut up to 2.8 mm into the bone above. They now bend and stretch between their two vertebrae ([`column.rs`](crates/franken-people/src/atlas/column.rs)), and in 40 poses of four people none cuts more than 0.3 mm into a bone. The skin still follows the rig.
- The trunk has a real skeleton. The vertebrae used to be spools with three pegs. Now each of the 24 has its own body, arch, canal, joint faces and processes, sized from [two surveys](docs/references.md#spine-and-ribs), and the ribs have a head, a neck, an angle and a twist and go over into their cartilage without a step. The spine follows the curves of the back and reaches the skull. In the first drawing the neck ended 40 mm too low, which showed only when the skull was drawn. When the trunk bends, every disc takes its share of the turn ([`column.rs`](crates/franken-people/src/atlas/column.rs)). Before, blocks of up to four vertebrae tipped as one piece. A rib turns about its head on the vertebra and stays joined to the breastbone by its cartilage. [`check_spine.py`](scripts/check_spine.py) measures the finished bones and posed people.
- Arms keep their shape. The collarbone held skin down to the middle of the upper arm, so a hanging arm lost up to a third of its thickness there and an arm stretched forward looked strangled. Now the section at mid-arm stays within 10 percent of the fitted one in every direction, and farther down within 4. Skin on the roof of the shoulder goes along with the bone under it, and a hanging upper arm rests on the flank instead of sinking up to 9 mm into it. In five adults and a boy skin no longer cuts through itself while an arm rises to 140° in front or to 135° at the side. Still open: a boy's skin crosses itself behind the shoulder at 150°, a small dip stays above the deltoid from about 90° in front, the armpit ends in a point at the back, skin slides over the collarbone towards the neck, and the hands of thin people and children press into the hips when the arms hang exactly upright or swing back close to the body.
- Elbows bend without cutting through themselves. From about 100° on the crease collapsed onto the bones, and towards the full bend forearm and upper arm passed through each other. Now a [pose field](crates/franken-people/src/flexion/elbow.rs) turns the skin about the hinge, keeps both halves of the arm apart up to the full 145° and lets pressed flesh bulge to the sides. The arm around the elbow keeps its volume within 4 percent at every bend. A man of 78 kg gains 0.04 litres at most, where he used to lose up to 0.38. Up to a right angle the section 60 mm from the elbow stays within 3 percent of a straight arm's, and within 7 in a man of 130 kg, where both used to lose about a quarter. Still open: at the full bend the arm gets about 1.4 times as broad above the elbow, because all of the pressed flesh goes sideways.
- Reflected light paints far weaker orange patches on thighs, palms and the chin. Few of its lamps landed on the person, and each showed as a warm spot. Now the [studio](web/bounce.mjs) looks at twelve times as many places and gives most lamps to those that light what the picture shows. Against a picture with 4,096 such lamps the error in the colour of the skin fell from 5.2 to 2.3 levels of 255 in the same time. Films gain less, from 4.6 to 3.7, and still flare a little where legs pass each other.
- Photographs hold light that skin, floor and wall reflect onto each other. Armpits, inner arms, the neck and the space between the legs are no longer black. [`check_exposure.mjs`](scripts/check_exposure.mjs) finds this light within 1 percent of geometry at a wall and inside a ball ([details](docs/build.md#photographs)).
- Whole-body photographs no longer show faint, separate outlines of the person on the wall. A dim lamp now gets more of the frames, so 512 frames give as even a wall as 1,024 did.
- The line between the lips ends where the red of the lips ends. It used to run up to 7 mm on into the cheek like a cut. The red of the upper lip is taller than before, though in men still below the published average. [`check_lips.py`](scripts/check_lips.py) measures the mouths of eight adults against published widths and heights ([details](docs/portrait.md)).
- Brows sit as high above the eyes as published photographs show, and rise slowly with age. They used to lie about 4 mm too low, which made every face look angry. [`check_lips.py`](scripts/check_lips.py) now measures them too ([source](docs/references.md#brows)).
- Hair turns grey strand by strand: a drawn strand stands for several real hairs and now mixes their colours, where it used to turn white as a whole. Lashes are darker than the hair of the head. How much darker is an estimate. A GLB now states how many brow strands it has, and [`check_brows.py`](scripts/check_brows.py) works on heads with short hair again.
- Short hair is tapered at the sides and the nape, grown men have sideburns, and the bare patch above the ear is gone.
- Collarbones, the notch of the throat, neck muscles, shoulder blades and the edge of the ribs show through the skin of adults. They stand out on lean people and sink in on heavy ones. The straight line under a man's chest is now the curved border of the muscle.
- The chest tape goes around the chest again. On developed adults it ran around both upper arms as well, and [`accept.py`](scripts/accept.py) failed. The armpit now arches up between arm and trunk. Where no tape can pass, `measure` gives the reason `chest_includes_arm` and no number.
- Skin has veins, creases, moles, freckles, pores, stubble and age lines that never repeat, painted on one sheet for the head and one for the body. Skin tones follow published colour measurements, and deep skin no longer has red patches. [`check_sheet.py`](scripts/check_sheet.py) checks the scale and the cuts from exported files ([details](docs/portrait.md#where-to-change-the-geometry)).
- The new stand and wait motions combine weight shifts, breathing and eye movement. Use `--look` with a seed to add gaze to an existing motion.
- `people version` and every GLB and OBJ name the commit that made them, and say whether its sources had been changed. Every build used to call itself 0.1.0 ([details](docs/build.md#which-commit-made-this-file)).
- `people strength` gives the greatest torque of 17 joint actions by angle, speed, age, sex and size, from [six published studies](docs/strength.md). Untested ages are refused. All 120 knee torques of another study agree within the spread of both, and hip extension at rest comes out up to a third too high.
- `people muscles` reports where 26 muscles of each leg pull, how long their fibres are and how hard they can hold still, scaled from [published measurements](docs/muscles.md). The moment arms match the slope of each muscle's length. Of 338 comparisons with three or more published records, 299 fall inside their range. Joint strength does so in 38 of 75, and the page lists where it does not.
- [`check_commit.py`](scripts/check_commit.py) tests a commit in a clean checkout of its own, so a file that nobody committed can no longer hide a broken one. It names each failure in a line or two, and can run before every push ([usage](docs/build.md#check-a-commit)).
- Named actions move the lids, brows, cheeks and mouth on the detailed head. Try the eight-second face motion for a blink, a smile and a frown.
- The lips keep their volume when both sides of an action act. The two sides of `corner_pull`, `lip_stretch` and four other actions of the lips are separate shapes. Each kept the volume of a lip by itself, but where both reached, their stretches multiplied, and both sides of a full `corner_pull` took 1.5 percent off the upper lip. A third shape for each, such as `corner_pull.both`, [puts that depth back](docs/portrait.md#move-the-face) as far as both sides are on.
- A full smile moves the corners of the lips as far as people's: 12 mm in the example woman and 15 mm in the man, within the four grades of smile measured in 3D scans (9.2 to 16 mm). Hers moved 8.1 mm, less than the slightest grade, and his 10 ([source](docs/references.md#size-of-a-smile)). Both sides of a full `corner_pull` change either lip by less than 1 percent of its volume. A wrinkled nose yields a quarter to a smile, which keeps the skin under the nostril of the example woman from folding.
- The resting face no longer lowers the upper lids. Their margin sat 2.7 to 2.9 mm above the corneal apex, as low as in people in their fifties, against 3.9 to 4.0 mm in adults of 20 to 49 ([source](docs/references.md#height-of-the-upper-lid)). It now sits 3.2 to 3.5 mm above.
- Wet eyes in photographs mirror a window or the sky as a whole. Before, each of the separate lamps that stand for it showed as a dot. [`check_exposure.mjs`](scripts/check_exposure.mjs) photographs a wet ball under an even sky and finds its reflection 5 percent uneven, against more than 30 percent without the fix.
- Skin in photographs scatters light. FrankenThreeD left this out of its forward pipeline, and the capture record wrongly said it ran. A 3 mm ear now passes about a tenth of the red light and hardly any green, as diffusion theory gives for living skin ([sources](docs/build.md#photographs)), and a head passes none.
- Shadows on skin have soft, red edges in photographs, because light now spreads inside the skin. [`check_exposure.mjs`](scripts/check_exposure.mjs) finds the light under a shadow's edge within 1.2 percent of the theory. A photograph takes about twice as long as before.
- People with light skin open in the studio again. A few hundred points of their skin reflected 0.7 percent more red light than fell on it, and FrankenThreeD refused the whole file.
- Pores are lit from the side that the light is on. The tangents of every exported skin had the wrong sign, which turned their relief inside out along one axis.
- Eyes run from grey-blue to dark brown, by skin tone and by face. They used to be pale blue-green in everyone.
- The thumb now reaches every fingertip. `--pinch right=index` closes it on the index, middle, ring or little finger, or on the side of the index finger as with a key. The angles are solved for each person's hand inside the joint limits, and `reach --site pinch` brings the held point to a target. The thumb's base used to bend about one axis and never met a finger. It now sweeps and lifts within [measured ranges](docs/references.md#thumb-and-palm), and its turn follows from the two. The palm folds behind the ring and little fingers, and a finger that bends alone points at the base of the thumb. Skin in the webs of the hand no longer turns over in a pinch. There are 79 controls instead of 71. The new ones are `thumb_across`, `thumb_lift` and single joints of the thumb.
- A person can now fall. `fp-mbd "28y man 178cm 78kg" --fall slump --clip slump.json` lets go of a standing man in FrankenSim, and `people animate --clip slump.json` turns the result into a model. `--fall drop` drops him and `--fall stand` holds him up. Four different people ended up lying down or folded over their legs, with the ground carrying their weight. Their energy never rose above what they started with ([results and limits](docs/build.md#let-gravity-act)).
- Poses can turn the whole body with `rotation_xyzw`, so a person can lie down. `loads` refuses such clips, because it counts only the ground under the feet. A clip can carry a `note`. `people animate` keeps that text in its [GLB output](docs/build.md#let-gravity-act).
- `scripts/studio.mjs PERSON.glb...` shows people live in the browser. Drag to turn, scroll to zoom, pause the motion and switch between files ([details](docs/build.md#viewer)). It used to show one still picture.
- `scripts/take.py` films the same ten seconds with any version of the program and puts them beside an earlier take ([details](docs/build.md#the-same-take-after-every-change)).
- [`check_standing.py`](scripts/check_standing.py) also films each waiting adult for 30 s beside its first frame held still and the difference of the two, so breath, sway and a shift of weight can be seen ([details](docs/standing.md#check-it)).
- `scripts/studio.mjs --film 24` saves a motion as frames and a video, with a camera that moves between shots. Together with `--photo` it has true motion blur ([details](docs/build.md#film)).
- `scripts/studio.mjs --photo 512` takes a still with lamps of real size, soft shadows, lens blur and clean hair. It adds up that many FrankenThreeD frames in linear light. [`check_exposure.mjs`](scripts/check_exposure.mjs) compares the result with geometry ([details](docs/build.md#photographs)).
- `people loads` now counts the twist that the ground gives a standing foot. Leaving it out put the peak hip moments of a walking man off by 11 to 23 percent and those of his ankles by 3 to 10. `--history` lists the push on each foot with its point and twist.
- FrankenSim's inverse dynamics finds the same joint moments as `people loads`, within 0.41 percent at 14 joints, for four people who squat, wave, walk and walk with a load. [Repeat the comparison](docs/build.md#frankensim-solver-bridge) with `fp-mbd`.
- An optional crate, [`fp-mbd`](crates/fp-mbd), hands a fitted person to FrankenSim's articulated solver as 15 links with a free pelvis. Mass, centre of mass and inertia survive to 1e-9 in a person with different weights on each side. The solver has no collarbones, so raised arms are up to 71 mm off ([details](docs/build.md#frankensim-solver-bridge)). Nothing in `people` uses it yet.
- Arms, legs, neck, hips, waist and seat now have the size that surveyed people of the same sex, height and weight have. In ten ordinary adults hip breadth is within 2 percent and waist breadth within 4 percent of the survey. Hips used to be 7 to 20 percent too broad in nine of eleven. The seat is rounder with a fold beneath it, and a woman's chest is no longer a slab. The [sources](docs/references.md#size-of-the-body-at-each-site) are listed.
- People can have their own face. `"face": 7` in a request, or `face 7` in a description, draws one of about four billion faces, and the same number always gives the same one. The proportions vary and go together as they do in a [survey of 3,987 people](docs/references.md#size-of-the-head-and-face). Without a number an adult has the average face for their sex, height and weight. Heads used to be 5 mm too narrow in men and 12 mm in women, and noses 4 to 5 mm too flat. The body model is now version 6, so files saved with an earlier version need a new fit.
- An adult's shoulders slope down from the neck. Shoulder tips and hanging wrists used to be 25 to 30 mm too high at a stature of 1.8 m and now lie as high as the survey has them. The collarbone, shoulder blade and arm moved with the skin.
- A detailed adult has twenty nails with their own colour and shine, pale palms and soles, and redder skin over knuckles, knees and elbows. Deep skin no longer glows pink where light passes through it.
- The studio stands whole people on a floor that takes their shadow. `--stage off` gives the plain background.
- [`scripts/check_person.py`](scripts/check_person.py) exports four people in full detail and proves from the files that head, body and nails are one skin, in place to a micrometre. It also breaks each export in up to five ways and requires every one to be refused.
- The skeleton keeps its breadth when weight changes. The hip joints of a man of 178 cm are 179 mm apart at 58, 78 and 130 kg. They used to be 151, 180 and 223 mm. Ribs widen with weight, but by less than half as much as the skin. In two example adults the front spines of the hip bones and the rib cage lie within one standard deviation of [published CT measurements](docs/references.md#breadth-of-the-skeleton). A fit now solves for the body twice, which takes about 60 to 100 ms more. The body model is `frankenpeople.body/5` ([`b869016`](https://github.com/Dicklesworthstone/franken_people/commit/b869016b05015734a3abf544742800d29a63a1b5)).
- The anatomy catalog has collarbones, shoulder blades and every bone of the arms and hands. Their [sizes](docs/references.md#bones-of-the-shoulder-arm-and-hand) come from published surveys, and they keep the same thickness at any weight. The radius rolls around the ulna when a hand turns, which no single joint of the rig can do, so both are separate animated nodes in a GLB.
- The anatomy catalog has hip bones with sockets, cartilage, socket rims and both pelvic joints. All eleven hip muscles on each side start at a named place on the bone. They used to start up to 16 mm away from where it now is. A woman's pelvis is wider below the sockets and under the pubic arch. Four widths of the pelvic canal lie within two standard deviations of [published CT means](https://pmc.ncbi.nlm.nih.gov/articles/PMC5768563/) in one example man and one example woman ([`d50fe1d`](https://github.com/Dicklesworthstone/franken_people/commit/d50fe1d718a6527f71877e1c8459e72807baa8b2)).
- `people portrait` grows hair, brows and lashes strand by strand. `--hair` picks a crop, bob, ponytail, coils or none. Greying and receding temples follow age, and the same person always gets the same strands ([`1f19eab`](https://github.com/Dicklesworthstone/franken_people/commit/1f19eabcfed82c03345be5d8cbcf23e2ae6359f5)).
- `people portrait --motion walk`, or `--clip` with your own keys, exports a moving head. A bob or ponytail lags, swings past and settles, and it hangs by its weight when the head tilts. It is plain joint animation, so any glTF viewer plays it ([`bf3f348`](https://github.com/Dicklesworthstone/franken_people/commit/bf3f348c7c926a036e468071f8be42161a47fe13)).
- The head study's ears join the head. It has eyelid rims, nostrils, a lip lining and twelve front teeth, and `--set jaw=15` opens the mouth. [`check_portrait.py`](scripts/check_portrait.py) and [`check_lids.py`](scripts/check_lids.py) inspect an exported file ([`b593b9f`](https://github.com/Dicklesworthstone/franken_people/commit/b593b9f05432d3a226aeaa3b29645b382e8d2b42)).
- `people reach` puts one or both hands on targets in metres. Joint limits always hold and planted feet stay put. If a target is out of range, the error names the closest point ([`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39)).
- `people mass`, `people balance` and `people loads` report segment masses and inertia, support under the feet, and the ground force and joint moments that a clip needs. Loads come from the motion alone. They are not measurements and not a strength check ([`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39)).
- `people animate --motion walk` builds a gait for the fitted legs at a chosen speed. Clips can hold a hand on a fixed point, and dense clips can use linear easing ([`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39)).
- `scripts/studio.mjs --forms` opens a local editor that shows two people side by side and refits them in the browser as you change their measurements ([`9e32842`](https://github.com/Dicklesworthstone/franken_people/commit/9e328423a86f3a47e0ba87d2e8db7edf553f78c1)).
- Whole-body shots in the viewer follow a person who walks ([`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39)).
- The body/3 basis has 63,878 vertices and separate adult section fields for men and women. Builds blend continuously between them, and the adult field stays off through age 18 ([`329496b`](https://github.com/Dicklesworthstone/franken_people/commit/329496b4381e003f6607534b075e7c4ed66fb088), [`28c8631`](https://github.com/Dicklesworthstone/franken_people/commit/28c8631b1c93b16a555194f4778b08777491c874)).
- Hips and knees have corrective shapes that limit volume loss when they bend. GLB files carry them as morph targets ([`51e51bc`](https://github.com/Dicklesworthstone/franken_people/commit/51e51bc2a35fe81be707d876ae11dadc971e6f50)).
- `people measure` reports tape measurements and joint spans of the fitted body, and cuts plane sections through a posed body. The Wasm bindings expose the measurements.
- Native Sculta builds a closed inspection mesh and independently named structures. A 107-joint rest hierarchy and explicit skin fields replace the earlier rig. The [rebuild instructions](assets/README.md) cover both outputs.
- The plié uses a bilateral foot constraint with body-specific hip and ankle angles. Motion reports include displacement from the start as well as displacement from the bind pose.
- A local [FrankenThreeD WebGPU viewer](docs/build.md#viewer) records camera settings, active renderer features and input hashes. Photographic appearance is still under development.
- `people portrait` exports an unfinished head study with procedural skin and eyes. Its data file is missing from Git from `aba23b6` through `96a6401`, so none of those commits compile from a clean clone. [`c2cbf16`](https://github.com/Dicklesworthstone/franken_people/commit/c2cbf166f5bdec6839298100c53c72fdadf22fb5) adds it.
- `people joints --bind` reports the fitted skeleton before any pose, and `neck`, `left.eye` and `right.eye` work as joint names ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).
- Joint-limit errors state the requested angle, the allowed range and, for clips, the key or frame that failed ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).
- A plan and tracker rewritten around original construction, with nine new G-series tasks.

### Reopened workstreams

- [`fp-tvu`](https://github.com/Dicklesworthstone/franken_people/blob/d6269929f633d79e4a94fd55a51f1570cd4797c2/.beads/issues.jsonl) A04 and `fp-xuh` A05, the body surface and the fit. Both were closed on the prototype's evidence, which no longer counts. They were closed again with the Sculta body in [`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f).

### Known faults

- Since the squat reaches forward ([`6873a78`](https://github.com/Dicklesworthstone/franken_people/commit/6873a781844aa6ecc11cb8acebd62dafdcf7a07b)), the collarbone and shoulder blade come through the skin at its bottom, by up to 7 mm in the twelve thin and heavy people of the skeleton test, which now fails. Tracked in [fp-kgib](.beads/issues.jsonl).
- Bones still come through the skin in extreme poses. With an arm 100° in front the shoulder blade stands out by 3 mm in a man of 78 kg and by 7 in one of 130. Points also show in tight fists, in elbows closed to 145° and in the violin pose. In a boy of 8 the upper arm cuts 0.5 mm into the blade, and 0.7 with raised arms. In standing adults up to 8 of 96,730 points touch or pass the skin, by 0.2 mm at the base of a man's thumb.
- In a very deep breath, about six quiet ones, ribs, cartilages, breastbone or collarbones come through the skin by up to 4.7 mm in very thin adults and in a boy of eight. The skin only enlarges its quiet breath.
- The new skeleton does not hold its joints everywhere. Four people stand and three sit with every joint of the spine in order. At the ends of the range only a bowed head does, in two of the four. Twisted by 50°, ribs cut up to 1.8 mm into their vertebrae and joint faces gape by 4.2 mm. A living trunk reaches about 29°. With the head thrown back, the two lowest vertebrae of the neck meet by 3 mm, and in a trunk leaning back two of the loins meet by 2.2. With the mouth wide open the bone of the chin stands 4.7 mm out of the skin, which follows the jaw by only two thirds there. A seated woman shows 64 points of rib cartilage. The skull of a girl of 4 touches her first vertebra and cuts 0.7 mm into it when she lowers her head.
- The wrist bends as one piece where a real one bends between two rows of bones. At the ends of its range the scaphoid and the trapezium cut up to 2 mm into the radius. The finger joints lie too far down the hand, so the metacarpals are [too long and the end bones too short](docs/references.md#bones-of-the-shoulder-arm-and-hand).
- The shoulders still widen with weight. The shoulder joints of the 130 kg man are 526 mm apart, against 389 mm at 78 kg.
- The built-in walk's joint moments are too high to use. For the adult example at the default speed, the hip peaks at about 3.0 N m per kg and the ankle at 2.5, where gait laboratories report roughly 1 to 1.5.
- Near the top speed, the walk gives back its balance correction to stay inside the joint ranges, and its centre of pressure leaves the feet again. `people loads` reports this in `unsupported_samples`.

### Fixed

- Skin in photographs and in the live view no longer comes out as the pale peach of a mannequin. The AgX tone curve took the ratio of red to green in lit skin from 1.9 down to 1.4. Photographs now steepen the tones about middle grey by a power of 1.2, keep their hue and end in the Khronos PBR Neutral shoulder. The live view uses the same shoulder. A new `--light headshot` sets a tall softbox to one side and above, a low fill and a rim strip before a dark backdrop.
- `people anatomy --search` also matches stable IDs. 29 terms from the catalog, such as `acetabular` and `labrum`, used to find nothing because the plain name says "socket" instead.
- The front of the hip bone came through the skin when the hips bent, by 5 to 14 mm in four example bodies. The skin now folds around the pelvis ([`6ad56cd`](https://github.com/Dicklesworthstone/franken_people/commit/6ad56cd2f4fe346f01f8b6c15c9166a2839e3fdf)). Every bone of twelve thin, lean and heavy people is inside the skin to within 1 mm when they stand, sit and squat ([`b869016`](https://github.com/Dicklesworthstone/franken_people/commit/b869016b05015734a3abf544742800d29a63a1b5)).
- Muscles stay in a bent thigh. The gracilis came out of a seated thigh by 4 to 14 mm and the adductor magnus out of a squat by up to 10 mm. The gracilis ignored almost all the skin near it, because that skin also moves a little with the other leg. In seven example bodies that stand, sit and squat, no muscle now comes out by more than 2.4 mm ([`b869016`](https://github.com/Dicklesworthstone/franken_people/commit/b869016b05015734a3abf544742800d29a63a1b5)).
- A bent knee's skin now covers its bones ([`b593b9f`](https://github.com/Dicklesworthstone/franken_people/commit/b593b9f05432d3a226aeaa3b29645b382e8d2b42)). At [`16b1de7`](https://github.com/Dicklesworthstone/franken_people/commit/16b1de7a9409d85135b7ea17167f0476a28de323) the head of the fibula came up to 19 mm out of the adult example's skin in a squat, and the biceps femoris came out with it. Measured again on the left side of the adult, woman and child examples, no bone comes out by more than 0.5 mm when they stand, squat or sit, and the biceps femoris stays inside in a squat.
- `people reach` crashed at startup in debug builds from [`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39) on. Release builds were not affected ([`b620149`](https://github.com/Dicklesworthstone/franken_people/commit/b6201490bb1a84d9302450f773f2fdb6effab9d7)).
- The walk moved the pelvis along a fixed path, so the ground could not have carried it. In the adult example at the default speed, the centre of pressure fell outside the feet in 43 of 61 samples, by up to 32 cm. The pelvis now shifts within each stride until the feet can carry the motion. The same walk now has 1 sample of 61 outside, by 6 mm. The child example has 1, by 1 cm, and the woman none. The top walking speeds of the adult, child and woman examples did not drop ([`afd6ad5`](https://github.com/Dicklesworthstone/franken_people/commit/afd6ad53df21ce5d366df19e1af3d5f86c9d821c)).
- `people balance` could report `balanced: true` for a body that was partly below the floor. In [`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39) through [`b723004`](https://github.com/Dicklesworthstone/franken_people/commit/b72300445d702f4537072c69b0b85b29801674de), bending the knees to 90° without moving the hips passed with the shins 12.7 cm under. `balanced` is now false when any skin is more than 6 mm below the floor. `pose` and `reach` report the depth as `ground_penetration_m`, and `loads` reports the depth of the soles ([`963c74e`](https://github.com/Dicklesworthstone/franken_people/commit/963c74e2121991a237abd364ba69284e3bf5bd10)).
- `people loads` marked leg moments as `determinate` while both feet touched the floor, if all the weight fell on one of them. The flag now needs exactly one foot in contact. Clips with more than 1,801 samples are refused. They used to be sampled more coarsely without a message ([`963c74e`](https://github.com/Dicklesworthstone/franken_people/commit/963c74e2121991a237abd364ba69284e3bf5bd10)).
- The viewer camera followed the pelvis in every clip, so planted feet seemed to slide during a squat. It now moves only along the ground that a clip covers ([`91266b8`](https://github.com/Dicklesworthstone/franken_people/commit/91266b8e8793c38d2748a9fe30febd271f223146)).
- Two holds on one hand can no longer share the same instant ([`963c74e`](https://github.com/Dicklesworthstone/franken_people/commit/963c74e2121991a237abd364ba69284e3bf5bd10)).
- The collarbone used to start moving abruptly at 32° of arm elevation. It now eases in between 20° and 44°, which changes any pose by less than 0.85° ([`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39)).
- Muscles no longer cut across a bent hip. In a seated adult the adductor magnus came up to 42 mm out of the thigh, and now it is at most 13 mm out. The biceps femoris still came out by up to 16 mm in a squat, because the bone it ends on did too. That was fixed later, with the knee ([`b513880`](https://github.com/Dicklesworthstone/franken_people/commit/b5138806dd63b92733bcdb913eb70d15af8df7e7)).
- The gracilis now ends on the tibia, not the femur. The biceps femoris came up to 17 mm out of a standing thigh, and now it is at most 4 mm out. Every bone of a standing person is inside the skin to within 1 mm ([`b513880`](https://github.com/Dicklesworthstone/franken_people/commit/b5138806dd63b92733bcdb913eb70d15af8df7e7)).
- `fp-lup`: the plié no longer slides. Ankles and toe bases stay within 1 mm of their starting positions in all four example bodies ([`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f)).
- The adult example's neck measured 56 cm on the prototype. The new body and a higher cut give 36 cm ([`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f)).
- The collarbones and the top of the neck ended up to 15.6 mm away from the joints they lead to. All 71 shared points now meet in every preset pose ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).
- In custom clips, setting a whole finger in one key and one of its joints in the next no longer makes that joint swing. A finger held still used to move at about 112° per second ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).
- The squat drew the hands up to the chest and bent the back, as if holding a kettlebell, so with nothing to hold the hands looked like claws. People now squat as they do without a weight: straight arms reach forward at shoulder height, palms down with loose fingers, and the trunk leans from the hip with a straight back. In every fourth frame of the man and the woman the skin crosses itself nowhere and the feet stay flat, and the balance margin grows by about 2 mm ([`6873a78`](https://github.com/Dicklesworthstone/franken_people/commit/6873a781844aa6ecc11cb8acebd62dafdcf7a07b)).

### Representative commits

- [`604d389`](https://github.com/Dicklesworthstone/franken_people/commit/604d3895ea8cdc7e09dfbef30465d014af9f9380) New direction, plan and [consumer handoffs](docs/consumers.md).
- [`1d313f1`](https://github.com/Dicklesworthstone/franken_people/commit/1d313f1e530dfee335e7abc07897ccb151828ed7) Surface measurements and plane sections.
- [`f932ae0`](https://github.com/Dicklesworthstone/franken_people/commit/f932ae0558a431b5b8181f6e5e5811c4adf37203) and [`d626992`](https://github.com/Dicklesworthstone/franken_people/commit/d6269929f633d79e4a94fd55a51f1570cd4797c2) Sculta front end and rest skeleton. The skeleton's skin weights are wrong at this commit: where a table repeats a joint, they do not add up to 1.
- [`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f) The Sculta body, 234 internal structures and the viewer replace the imported data. The body and anatomy files rebuild byte for byte from their recipes.
- [`aba23b6`](https://github.com/Dicklesworthstone/franken_people/commit/aba23b68eb6bd870c8c90741289c3261294f59c3) Head study. It also changes the head recipe without repacking the body, so the body no longer matches its recipe at this commit.
- [`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4) Connected joints, finger interpolation, clearer limit errors and independent checks of the rig and tape measurements in [`scripts/accept.py`](scripts/accept.py), which now makes 126 logged invocations.
- [`c2cbf16`](https://github.com/Dicklesworthstone/franken_people/commit/c2cbf166f5bdec6839298100c53c72fdadf22fb5) The rebuilt body and the missing head study file. All three packs reproduce byte for byte from their recipes again.
- [`9b0fabb`](https://github.com/Dicklesworthstone/franken_people/commit/9b0fabbdb1b25e1f715a0fd9e97fc933212e734c), [`3d168e2`](https://github.com/Dicklesworthstone/franken_people/commit/3d168e224ef33cecd0d2cd91736c6be2ecab8d09) and [`329496b`](https://github.com/Dicklesworthstone/franken_people/commit/329496b4381e003f6607534b075e7c4ed66fb088) The body form and its data. The first two pin a hash that the committed data file only matches from the third onward, so they refuse to load a body.
- [`28c8631`](https://github.com/Dicklesworthstone/franken_people/commit/28c8631b1c93b16a555194f4778b08777491c874) Adult proportions and joint folds, with tests over several builds.
- [`9e24cbc`](https://github.com/Dicklesworthstone/franken_people/commit/9e24cbc24c1881b27722bda1d78e0fb1b7d6ff9c) Checks for exported people and for the skinned surface in motion.
- [`e4d5097`](https://github.com/Dicklesworthstone/franken_people/commit/e4d509771ce49d8b31868d07b005c8e8a21e4b39) Reach, segment mass, balance, loads and the walk. Start with [`reach.rs`](crates/franken-people/src/reach.rs), [`mass.rs`](crates/franken-people/src/mass.rs), [`loads.rs`](crates/franken-people/src/loads.rs) and [`walk.rs`](crates/franken-people/src/walk.rs).
- [`9e32842`](https://github.com/Dicklesworthstone/franken_people/commit/9e328423a86f3a47e0ba87d2e8db7edf553f78c1) and [`2814eea`](https://github.com/Dicklesworthstone/franken_people/commit/2814eead0dd97acd4d20d704794616b548846a4b) The two-person forms editor, and a check of exported poses against forward kinematics.
- [`b513880`](https://github.com/Dicklesworthstone/franken_people/commit/b5138806dd63b92733bcdb913eb70d15af8df7e7) Muscle binding in [`atlas/transfer.rs`](crates/franken-people/src/atlas/transfer.rs) and the rebuilt anatomy pack.
- [`1f19eab`](https://github.com/Dicklesworthstone/franken_people/commit/1f19eabcfed82c03345be5d8cbcf23e2ae6359f5) and [`bf3f348`](https://github.com/Dicklesworthstone/franken_people/commit/bf3f348c7c926a036e468071f8be42161a47fe13) Hair in [`portrait/hair.rs`](crates/franken-people/src/portrait/hair.rs) and its motion in [`portrait/sway.rs`](crates/franken-people/src/portrait/sway.rs).

---

## 1) From a sentence to a fitted body

A description becomes SI values, a stable ID and then a body whose skin and skeleton come from the same fit. Heights and masses are solved for, and requests the body data cannot represent fail with a reason.

### Delivered capability

- A strict grammar for age, sex, height, mass, body fat and leg proportion in metric or imperial units, plus typed flags and JSON. All three routes give the same ID for the same person.
- Height lookup from WHO tables for ages 24 to 60 months. An explicit height always wins, and other ages must supply one.
- A checked-in CC0 body basis with 13,718 vertices, 27,420 triangles and 163 joints. Its full SHA-256 is checked before use, and corrupted or truncated copies are rejected.
- Fitting across age, sex, muscle, weight, leg length and nine local shape controls. Reports carry residuals and the assumptions used.
- Four synthetic examples: a man of 34, a woman of 26, a boy of 8 and a girl of 3½.

### Closed workstreams

- [`fp-tzk`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L63) A01: safe Rust workspace beside its two sibling libraries
- [`fp-dk3`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L33) A02: description parser with SI and imperial inputs
- [`fp-42w`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L11) A03: preschool reference height
- [`fp-tvu`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L62) A04: body basis with a full-file check
- [`fp-xuh`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L70) A05: body shape and rig fitted together, with residuals

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`fp-core/src/description.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/fp-core/src/description.rs), [`fp-core/src/height.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/fp-core/src/height.rs) and [`tests/fit.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/franken-people/tests/fit.rs).

---

## 2) Rig, poses, motion and export

The rig has 68 named controls with signs and limits. Values outside a limit are refused before any geometry is written.

### Delivered capability

- Ten preset poses, per-joint edits and eight authored motion clips, plus custom keyframe clips in JSON.
- Sampling that keeps every key and both endpoints, eases between keys and reports peak joint rates and foot drift.
- Skinned glTF 2.0 with four or nine weights per vertex, static OBJ, and JSON that reopens as an editable subject.
- Hair from CC0 MakeHuman assets, plus a practice suit and skin tones, as display layers. They do not affect the fit.

### Still open

- The code works, but the matching workstreams are not closed. [`fp-l2e`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L48) (B01, joint limits) was in progress at this commit.
- **Known defect, since fixed:** in the `plie` clip both feet slid about 6 cm outward and back, tracked as `fp-lup` in the [current tracker](.beads/issues.jsonl). The other seven clips report no foot movement beyond rounding.
- Clips were kinematic at this commit, with no balance, torque or contact with objects.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`franken-people/src/rig.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/franken-people/src/rig.rs) and [`scripts/check_squat.py`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/scripts/check_squat.py), an independent reader for exported squats.

---

## 3) Anatomy atlas and knee study

BodyParts3D 4.0 is packed into one offline file and approximately registered to each fitted body.

### Delivered capability

- 2,234 addressable meshes and 2,905 concept groups across 12 layers, searchable by name, group or ID.
- Export in the original atlas pose, or on a posed or animated rig, with the required credit embedded in the file.
- A check of how many vertices of each part fall outside the fitted skin.
- A two-sided [knee study](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/studies/README.md) built with Sculta from atlas bones and muscles plus hand-drawn soft tissue.

### Still open

- Registration is uncalibrated. The [reference notes](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/docs/references.md) report exposed vertices for three of the four example bodies and for one squat, and name the ribs, temples, heel and kneecap as needing work.
- Transfers to children have no pediatric validation.
- No C-series anatomy workstream was closed at this commit.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`assets/README.md`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/assets/README.md) for sources and credits, then [`scripts/check_registration.mjs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/scripts/check_registration.mjs).

---

## 4) Mechanics experiments

These are separate calculations with stated assumptions. None of them drives the motion clips, and none predicts injury.

### Delivered capability

- Layered fingertip contact through FrankenSim, with delayed strain, pressure and force. Indentation past the thickness of the pad is refused.
- A lung and lip airflow example that closes its air-volume budget to under 1e-9 L and reports when the reserve runs out.
- A one-dimensional cabin pulse on one belt, with impulse and energy residuals. Bruise and fracture always report `unknown`.

### Closed workstreams

- [`fp-ian`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L44) D06: layered pad contact
- [`fp-cw6`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L29) D07: lip and lung airflow with volume accounting
- [`fp-vn1`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L64) D09: bounded restraint pulse with load history
- [`fp-c8b`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L26) Decision on where fitting, rig and physics are each authoritative, backed by the [reasoning report](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md)

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation, in the [`franken-people`](https://github.com/Dicklesworthstone/franken_people/tree/2e0b686f361b851826b78417398f79798248dc2d/crates/franken-people) crate.

---

## 5) Command line, local records and WebAssembly

### Delivered capability

- The `people` command, with JSON output, recovery hints on errors, JSON Pointer selection, dry runs and documented exit codes.
- `capabilities`, `robot-docs`, `schema` and `doctor` so an agent can discover and check the tool without outside documentation.
- File publication that is staged, synced and never replaces an existing path.
- An optional local FrankenSQLite store for normalized requests. It is unencrypted.
- Wasm bindings for browsers and Node that use the same fitting code.

### Still open

- [`fp-5s3`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L14) (E06, stable agent interface) was in progress at this commit, so the JSON shape may still change.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`fp-cli/src/args.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/fp-cli/src/args.rs) and [`scripts/accept.py`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/scripts/accept.py), which drives the real binary through 93 logged invocations.

---

## Notes for Agents

- Tracker state at `2e0b686` was 9 closed, 4 in progress and 58 open. Read the current [`.beads/issues.jsonl`](.beads/issues.jsonl) for later changes.
- Codes such as A05 and D09 match headings in the [design plan](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md). Each heading gives the acceptance evidence required to close it. The [current plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md) keeps the codes but has rewritten some entries.
- A capability listed here existed in the code at the commit cited. Only the closed workstreams met their written acceptance evidence. Two of those were later reopened and closed again on new evidence.
- When a version is tagged, add it to the timeline and say whether it is a tag or a GitHub Release.
