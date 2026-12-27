# Evidence for a fitted person

A source can support one observable and say nothing about another. A photo is useful for pose. It contains no measurement of internal ligament loads. The [asset register](../assets/README.md) records the license, edition, conversions and hashes for all shipped geometry.

## Height and composition

The [WHO Child Growth Standards](https://www.who.int/tools/child-growth-standards/standards/length-height-for-age) give the monthly standing-height median in the M column. The [girls' table](https://cdn.who.int/media/docs/default-source/child-growth/child-growth-standards/indicators/length-height-for-age/hfa_girls_2_5_zscores.pdf) and [boys' table](https://cdn.who.int/media/docs/default-source/child-growth/child-growth-standards/indicators/length-height-for-age/hfa_boys_2_5_zscoresba2ba0820f064f4abf5915abac01e894.pdf) supply months 24 through 60 inclusive. [The implementation](../crates/fp-core/src/height.rs) uses centimetres divided by 100 and linear interpolation between neighboring months.

At 42 months the girl's height defaults to 0.990448 m. A specified height takes precedence. This describes a synthetic subject at a population median. The decimal places come from the table. They should never be read as confidence in a specific child's height. The input mass is a separate observation. No growth or health assessment follows from these two numbers.

The skin fit uses a uniform density proxy of 980 kg/m³ and artist controls. Height, mass and a fat percentage do not determine skeletal maturity, lean distribution, adipose compartments, material behavior or internal anatomy. The [section warp](../crates/franken-people/src/shape.rs) changes the width, depth and spacing of original Sculta sections. The shape controls have no individual diagnostic interpretation.

## Anatomy and motion policy

- The [CDC Joint Range of Motion Study](https://archive.cdc.gov/www_cdc_gov/ncbddd/jointrom/index.html) reports population observations. Static means cannot determine a particular person's stop, pain or injury. A straight knee is 0° in FrankenPeople. The conservative authoring interval 0–130° intentionally excludes hyperextension and some deep flexion. Use `people limits --json` to see all policies.
- [OpenStax on selected synovial joints](https://openstax.org/books/anatomy-and-physiology-2e/pages/9-6-anatomy-of-selected-synovial-joints), the [NCBI knee review](https://www.ncbi.nlm.nih.gov/sites/books/NBK500017/) and the [anterior cruciate ligament review](https://www.ncbi.nlm.nih.gov/sites/books/NBK559233/) inform the relative locations of the patella, articular elements, menisci, collaterals, crossing cruciates and extensor path. The [section study](../studies/README.md) records where we use reference geometry and where we draw the routing ourselves.
- [Research on hip joint center estimation](https://pubmed.ncbi.nlm.nih.gov/26215642/) motivates measuring error against withheld landmarks. Each authored pivot is an estimate.
- [NHTSA biomechanics research](https://www.nhtsa.gov/research/biomechanics) illustrates why test devices, measured responses and validation matter. The simple restraint experiment predicts travel and force **for its own assumptions**. No bruise, fracture, injury risk, child restraint selection, medical, vehicle design or safety judgment is supported.

## Breadth of the skeleton

The skin gets wider with body weight and the skeleton hardly does. The bones are fitted to the same height, age, sex and frame at a usual weight. For ages 2 to 20 that is the median body mass index of the [CDC growth charts](https://www.cdc.gov/growthcharts/cdc-data-files.htm). For adults it is a value we chose so that the pelvis has its measured breadth.

| Distance in adults | Source |
|---|---|
| Upper and lower front spines of the hip bone, left to right | CT of 30 men and 20 women, [Arand and others](https://doi.org/10.1111/joa.12928) |
| Rib cage breadth at a given weight | CT of 1,719 adults, [Robinson and others](https://doi.org/10.3389/fbioe.2024.1432911) |
| Canal of the pelvis | CT of 211 women and 181 men, [Kolesova and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC5768563/) |
| Hip joints, left to right | Radiographs of 150 hips, [Bardakos and Freeman](https://doi.org/10.1302/2048-0105.12.360031) |

The hip joints have the weakest source. It is a letter about unpublished data with no stated correction for magnification, and we doubled its distance to the midline. It gives 181 mm for men and 176 mm for women. It also quotes a CT study of 200 Indian adults that found 158 and 162 mm. That heavy people's ribs follow 0.4 of the change in the skin is our estimate from the spread in the rib study. The study's own coefficients were not available to us.

## Size of the body at each site

One factor used to widen the whole body until its mass was right. That gave arms up to a third too thick and hips up to 20 percent too broad. Each site now has its own share, set against surveyed people of the same sex, height and weight. No survey record is stored here, only the factors.

| Measure | Source |
|---|---|
| Upper arm | [NHANES](https://wwwn.cdc.gov/nchs/nhanes/) 2011-12 and 2017-18, US residents |
| Forearm, wrist, neck, chest, thigh, knee, calf and ankle | [ANSUR II](https://www.openlab.psu.edu/ansur2/), 4,082 men and 1,986 women in the US Army |
| Hip breadth, buttock depth, waist breadth, and the heights of the shoulder tip and wrist | ANSUR II |

Tests hold fitted adults who were not used to set the factors against these surveys. Soldiers are leaner and stronger than most people. Very lean lifters and heavy people lie near the edge of what the survey covers. The slope for children comes from upper arms alone.

### Trunk circumference and proportions

Run `python3 -B scripts/study_trunk.py target/release/people out/trunk` on
the original build. Give the next build a new output directory and add
`--against out/trunk`. Use the same inspection basis for both. The second
run reopens the saved GLBs, checks the same three tapes against triangle
sections and compares the bind geometry, rig and weights of two adult men
and four younger controls. Add `--clay` for adult front, oblique, side and
back views. These are untextured surface diagnostics.

For the 165 cm, 60 kg case, Table 1 in
[Comparison of American Women Apparel Sizes for Mass Customization](https://jtatm.textiles.ncsu.edu/index.php/JTATM/article/view/9857/4934)
gives a comparison group of 1,537 women aged 18 to 25. Their mean height
and mass were 64.03 inches and 142.65 lb. Multiply the reported bust, waist
and hip means of 38.62, 32.04 and 41.09 inches by
`0.0254 × sqrt((60 / 1.65) / (142.65 × 0.45359237 / (64.03 × 0.0254)))`.
This gives estimates of 93.78, 77.80 and 99.78 cm. The scaling and the
3 cm comparison band are project choices. The example is 26 years old.

For variation in the ratios, use the [public ANSUR II female table](https://www.openlab.psu.edu/ansur2/)
(SHA-256 `ed7e800aa97a4d42f8286b988be2fe1883a2e789588169db959864b707d1757a`).
Within each row divide `chestcircumference` and `buttockcircumference`
by `waistcircumference`. Take each ratio's arithmetic mean and sample
standard deviation over the 1,986 rows, then again for each mass within
5 kg and stature within 5 cm of 165 cm, including the endpoints. Stature
is in millimetres and `weightkg` in tenths of a kilogram. The program
uses only these aggregates. At 45 and 100 kg there were just 8 and 9
matches. The study leaves those comparisons unknown and reports the
pooled comparison separately. At 60 and 80 kg there were 326 and 218.

The [measurement handbook](https://tools.openlab.psu.edu/publicData/ANSURII-TR11-017.pdf)
places the waist tape at the navel. The project's material waist loop can
lie higher. Each report keeps the project tapes and a second comparison
using horizontal sections at 60.2% and 51.2% of stature for the waist
and seat. Those mean levels do not locate a landmark on an individual.
One standard deviation here describes the spread among service members.
It cannot tell us whether a particular person's proportions are correct.

## Thumb and palm

| Part of the hand | Source |
|---|---|
| Range of the thumb's base: 53° across the palm, 42° off it, and 17° of turn | [Cooney and others, 1981](https://pubmed.ncbi.nlm.nih.gov/7287796/) |
| How that joint lies against the third metacarpal: 31.1° to the thumb side, 32.5° out of the palm, turned 75.6° | CT of 46 people, [Halilaj and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC3940759/) |
| Knuckle and end joint of the thumb | 100 healthy adults, [Barakat and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC3653006/). They bent 60° and 88°. Our end joint stops at 80°. |
| Fold of the palm in a fist: 10° behind the ring finger and 20° behind the little finger | Active values from anatomy texts. The joints themselves allow about 20° and 27° ([El-Shennawy and others](https://doi.org/10.1053/jhsu.2001.28761), read in abstract only). |

The turn of the thumb follows from its other two angles, as [Halilaj and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC3940759/) found in living hands. We spread Cooney's 17° over the whole range with one product of both angles. That form is our choice. How the 53° and 42° divide around the resting hand is ours too.

A finger that bends alone points at the scaphoid bone at the base of the thumb. Fingers that bend together stay more parallel. The angles at which pinches start are authored habits. We found no value for the turn of the little finger's metacarpal, so the model has none. The thumb's knuckle does not twist either, though it does in life.

## Relaxed joints

[`fp-mbd --fall`](build.md#let-gravity-act) needs the pull of tissue in a joint that no muscle moves. These are means of small groups of adults. They are not fitted to a person's age, size or strength.

| Joint | Pull back toward rest | Damping |
|---|---|---|
| Hip, knee, ankle | Curves of Riener and Edrich, 1999, for 10 adults, as [printed by Nakamura and others](https://www.jstage.jst.go.jp/article/mej/advpub/0/advpub_18-00006/_pdf). The original was not read. The other two joints of the leg are held at hip 30°, knee 45° and ankle 0° | Hip 2.2 N m s/rad, read off a chart in [Minetti and others, 2020](https://arxiv.org/pdf/2011.04230). Knee 0.18, [Casabona and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC3544505/). Ankle 0.34, [Lee and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC4696764/) |
| Trunk | McGill and others, 1994, for 37 adults, from the tables of a [review](https://pmc.ncbi.nlm.nih.gov/articles/PMC9293810/) | Chosen |
| Neck | Six adults lying down, mean of three zones, from a [study of 2024](https://pmc.ncbi.nlm.nih.gov/articles/PMC11247060/) | Chosen |
| Shoulder | Chosen, 1 N m/rad | 0.4 N m s/rad, from the same chart as the hip |
| Elbow | About 2.4 N m/rad. Lin, 2005, for 192 adults, cited by a [later study](https://pmc.ncbi.nlm.nih.gov/articles/PMC10099160/) | Chosen |
| Wrist and forearm | [Formica and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC3424077/), 10 adults | Chosen |
| Hip sideways and turnout | Chosen, 5 N m/rad | As the hip |

The stops at the ends of the ranges, the springs that hold a standing person and the friction of 0.5 between skin and floor are chosen as well. We found no measurement of a whole body sliding on a dry floor.

## Size of the head and face

The [NIOSH survey of 2003](https://data.cdc.gov/d/c2hx-eeis) measured 3,997 US workers who wear respirators. We use the 3,987 complete records in its table of measurements, not its head scans. No record is stored here, only averages, spreads and correlations.

| Measure | Use |
|---|---|
| Breadth and length of the head, breadth at the cheekbones and jaw angles, width of the nose and mouth, height of the nose and face, projection of the nose, distance between the pupils | An adult's head is fitted to the average for their sex, height and weight. A face number varies them together. |
| Narrowest forehead and root of the nose | Only the variation between people is used |
| Height, breadth and projection of the ear | Average height and all three spreads from ANSUR II |

Chin, brow ridge, slope of the forehead, bridge and tip of the nose, fullness of lips and cheeks and the small differences between left and right have no survey behind them. Their spread is our estimate. A child's face varies by the same shares, but around the authored proportions, since both surveys have only adults.

## Facial profile

The [NIOSH survey report, table 8](https://nap.nationalacademies.org/resource/11815/Anthrotech_report.pdf#page=21) gives mean breadths across the jaw angles and the cheekbones of 120.4 and 143.5 mm in men, 110.1 and 135.1 mm in women. The ratios of the means are 0.839 and 0.815. Mean nose protrusion was 21.1 and 19.8 mm, with a standard deviation of 2.7 mm in both groups. These are whole groups. The fitted head varies with stature and mass.

[Silva and others, table 1](https://pdfs.semanticscholar.org/4862/4ee58f6aa8ec748f9ad26179cbb578bb0224.pdf#page=3) measured 15 men and 11 women aged 18 to 30 with Class I occlusion. Their tragion–gonion–pogonion angles were 121.6 ± 5.5° and 122.0 ± 5.2°. The angle from the root of the nose through its base to the chin was 161.9 ± 3.8° and 166.0 ± 4.0°. The study found no significant sex difference for either angle.

[Arnett and others, table I](https://www.moroortodontia.com.br/leitura/arnett1999.pdf#page=5) put the cheek contour 25.2 ± 4.0 mm behind their vertical reference line in men and 20.6 ± 2.4 mm behind it in women. Their line usually runs through the base of the nose and can move forward with midface retrusion. The [surface check](portrait.md#compare-the-cheeks-and-lower-face-at-rest) always uses the nose base and the head axes. Its estimates depend on that orientation and on where the sections cross the cheek.

## Skin over the bones of the face

The [face check](portrait.md#move-the-face) lets skin over bone sink by the published mean thickness less one standard deviation. More could put it into the bone.

| Place | Thickness | Allowed | Source |
|---|---|---|---|
| Upper rim of the orbit | 7.0 ± 2.0 mm | 5.0 mm | [Hona and Stephan, 2023](https://pmc.ncbi.nlm.nih.gov/articles/PMC10861615/), pooled adults, table 3 |
| Lower end of the nasal bone | 3.0 ± 1.0 mm | 2.0 mm | the same |
| Cheekbone | 7.5 ± 3.0 mm | 4.5 mm | the same |
| Below the orbit | 6.5 ± 3.0 mm | 3.5 mm | the same |
| Forehead | 3.98 ± 1.43 mm in women to 4.84 ± 1.66 mm in men | 2.5 mm | [Sultanova and others, 2026](https://pmc.ncbi.nlm.nih.gov/articles/PMC13241017/), CT of 300 living adults, table 3 |

The rim is taken 15 mm above the middle of the eye. That follows from an orbit [about 33 mm high](https://pmc.ncbi.nlm.nih.gov/articles/PMC3035858), in which the eye lies [1 to 2 mm nearer the roof](https://ojp.gov/ncjrs/virtual-library/abstracts/placement-human-eyeball-and-canthi-craniofacial-identification). We read only extracts of these two.

## Timing of the face

`--motion face` takes three of its times from measurements. We set the others, and all strengths, by eye.

| What | Time | Source |
|---|---|---|
| Lids shut, stay shut and open to 97% | 76 ms, 58 ms, and 299 ms from the start | High-speed film of 25 adults who blinked on command, [Kwon and others, 2013](https://pmc.ncbi.nlm.nih.gov/articles/PMC4043155) |
| Lids open the rest of the way | 273 ms | the same |
| Corners of the mouth rise in an unasked smile | 0.60 s, and 0.17 s between the two sides | 57 adults, [Schmidt and others, 2009](https://pmc.ncbi.nlm.nih.gov/articles/PMC2843933), table 1 |

The smile study does not say which side was slower. We chose the left. In the same blink study a closing lid reached 243 mm/s on average. The [face check](portrait.md#move-the-face) lets no point of the skin move faster than that during the motion.

## Size of a smile

At full strength `corner_pull` moves the corner of the lips 11.8 to 12.0 mm in the example woman and 14.5 to 14.9 mm in the example man, out, up and back, at 46° to 53° over level. We take the corner as the outermost point where `lips_part` still opens the mouth, and measure on the exported shapes.

| What | People | Source |
|---|---|---|
| Travel of the mouth corner in four grades of smile | 9.2, 11.4, 13.5 and 16.0 mm | 3D scans of 100 people in the Binghamton facial expression database, [Fishman and others, 2022](https://doi.org/10.1016/j.bjps.2022.08.024), abstract |
| Its direction, over all grades | 44 ± 21° azimuth and 37 ± 15° over level | the same |
| Largest travel of the cheek in the same four grades | 4.5, 5.7, 6.8 and 7.9 mm | the same |

We read only the abstract, which does not say from which axis the azimuth counts. Before this change the corner went 8.1 mm in the woman and 9.8 to 10.0 mm in the man, so her broadest smile was smaller than the slightest grade. The corners now rise more steeply than the scans' mean, near the top of their spread. By eye the lips thin at the corners in a full smile, because the upper lip and the cheeks do not yet rise with them.

## Height of the upper lid

The upper lid of the resting face is measured as the height of its margin over the corneal apex, looking straight ahead. In the example woman and man it is 3.2 to 3.5 mm, read on the tear film along the margin of each eye.

| Age | Height of the upper lid margin over the corneal apex | Source |
|---|---|---|
| 20 to 29 | 4.01 ± 0.54 mm | 40 adults with the lid in its normal place, 10 in each decade, measured from the lid margin to the corneal apex with anterior segment OCT, [Ogasawara, 2020](https://doi.org/10.2147/OPTH.S246731) |
| 30 to 39 | 3.88 ± 0.60 mm | the same |
| 40 to 49 | 3.96 ± 0.77 mm | the same |
| 50 to 59 | 2.94 ± 0.79 mm | the same |

With `lid_close` 0.07 in the resting tone the margin sat 2.7 to 2.9 mm high, as in the oldest group. The lid as authored still sits lower than the mean of the younger groups, by about one standard deviation.

## Eyes

- [Rüfer, Schröder and Erb](https://pubmed.ncbi.nlm.nih.gov/15778595) (White-to-white corneal diameter: normal values in healthy humans obtained with the Orbscan II topography system, Cornea 24, 2005, 259–261) measured the visible iris of 390 healthy people of 10 to 80 years. They give a mean width of 11.71 mm. The [iris map](../crates/franken-people/src/portrait/micro.rs) puts the root of the iris 5.9 mm from the centre.
- [Bekerman, Gottlieb and Vaiman](https://pmc.ncbi.nlm.nih.gov/articles/PMC4238270) (Variations in eyeball diameters of the healthy adults, Journal of Ophthalmology, 2014, article 503645) measured both eyes of 250 adults on CT scans. They give about 24.2 mm across, 23.7 mm from top to bottom and 22.0 to 24.8 mm from front to back. Our globe is 30.5 mm across, which is too large (fp-wbfd).
- Murray (The physiological principle of minimum work: I. The vascular system and the cost of blood volume, PNAS 12, 1926, 207–214) found that the cubes of the radii of two branches add up to the cube of their parent's radius. The vessels on the white of the eye branch this way.
- No measurement of anyone went into the fibres, crypts, furrows, the ruff at the pupil, or the colours of the iris and the white of the eye. Each was drawn by eye and checked on our own photographs of the eye in the `headshot` softbox.

## Sheen of the skin

[Weyrich and others](https://merl.com/publications/TR2006-071) (Analysis of human faces using a measurement-based skin reflectance model, ACM Transactions on Graphics 25, 2006, 1013–1024) measured 149 faces in a light stage and fitted a Torrance–Sparrow lobe to each region. Their figure 15 plots the scale of that lobe. Read by eye from the plot, it is 0.303 on the nose, 0.284 on the lids, 0.287 on the lips, 0.27 on the forehead, 0.233 on the cheeks and 0.227 on the chin. The mean of their nine regions is 0.261. [The face](../crates/franken-people/src/portrait/visage.rs) gives each region its ratio to that mean: 1.16 for the nose, 1.09 for the lids, 1.10 for the lips, 1.035 for the forehead, 0.89 for the cheeks and 0.87 for the chin. Skin between the regions takes the mean. The text of the paper says the nose has the narrowest lobe and that the nose and forehead make the most sebum.

## Joint strength

The [strength page](strength.md) lists the tests behind `people strength`, their ages, angles and speeds, how each is scaled, and how far two other studies agree.

## Walking

The [walk page](gait.md) names the study behind `people loads --against gait`, who took part, how the averages were made, and which of its data are left out and why.

## Leg muscles

The [muscle page](muscles.md) lists the dissection, MRI and fibre studies behind `people muscles`, how each number is scaled, and where the result leaves the published range. The report repeats the source beside every number.

## Photo and video comparison

The [squat replay](squat.md) compares both synthetic fits with the two views below. It includes the front and side measurements, the limits of the comparison and an 8 Hz case where the exported sole moves too far between keys. The older table on this page describes the earlier prototype.

[Squat woman](https://commons.wikimedia.org/wiki/File:Squat_woman.jpg), Em Bhoo, [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/), shows a front-facing barbell squat. At the photographed phase the knees separate, the hips sit back and the hands support a bar outside the shoulders. We use it to examine bilateral stance and arm clearance. A barbell grip and the front-held arm position in the demo are different tasks.

[Kettlebell Racked Squats, side view](https://commons.wikimedia.org/wiki/File:Kettlebell_Racked_Squats_(side_view).webm) by Taco Fleur shows the hips descending and retreating, forward knee travel, bent elbows near the chest and a return to extension. In the initial prototype the hands hung too low. A later clip raised the shoulders and bent the elbows as the demonstrator does, but with nothing to hold the hands looked like claws at the chest. The clip now reaches the straight arms forward at shoulder height, as people do in a squat without a weight. A side camera cannot establish actual foot contact in sand or 3D joint axes. The demonstrator is an adult. A child animation requires independent pediatric evidence.

To repeat the observation on the same source bytes, obtain the original files from the two pages. The media is excluded from this repository. These SHA-256 hashes identify the files used.

```text
856418161e5907dcf10c857c3a7ded53b3b251ff79f238f4b40fe7ce368936ef  athlete.jpg
5e0ded0810d73db0acfb3bbdf71a181e512607db16c1fde8d2ed30bb18ca840d  squat.webm
```

```bash
ffmpeg -ss 10 -i squat.webm -frames:v 1 -vf 'fps=2,scale=640:-1,tile=3x3' -q:v 2 -n sequence.jpg
people animate --example adult --motion squat -o adult-squat.glb
people animate --example child --motion squat -o child-squat.glb
python3 scripts/check_squat.py adult-squat.glb child-squat.glb
```

The example column below describes the superseded experiment. The [check](../scripts/check_squat.py) marks cells 1, 5 and 6 of this sheet in reading order. It projects the exported left shoulder, hip, knee and ankle in the sagittal plane, independently composes the actual GLB node transforms, and reports errors, drift and timing. Compare the bottom of the demonstration clip to the **parallel** frame, then look separately at how much farther the video goes.

| Approximate projected quantity | Video parallel | Video deep | Example man, clip bottom |
|---|---:|---:|---:|
| Trunk forward from vertical | 7° | 15° | 18° |
| Shank forward from vertical | 26° | 24° | 29° |
| Knee flexion from line segments | 113° | 141° | 120° |
| Hip height above knee / projected shank length | 0.03 | −0.39 | −0.02 |

These are **screen measurements**. In particular the anatomical authoring angle and projected angle differ because of bind pose offsets. Eight pixels of landmark uncertainty per axis give corner perturbations from roughly 69° to 145° for the parallel knee measurement. That wide range prevents any precision claim. Camera calibration, repeated manual labels and held-out multi-view motion are still needed.

For four Sculta body/2 GLBs at 24 fps and 2.5 s, the independent reader measured 61 frames per clip. The man's hip dropped 0.531 m and retreated 0.247 m, the preschool example dropped 0.244 m and retreated 0.109 m. Across all four examples the maximum ankle or first-toe joint drift was below 0.001 mm. This measures the transform constraint. Sole penetration, pressure, balance and friction are separate questions.

## Anatomical landmarks and comparison

- The [musculoskeletal assessment illustrated review](https://www.ncbi.nlm.nih.gov/books/NBK593190/) and [knee cross sections](https://www.ncbi.nlm.nih.gov/sites/books/NBK561512/) inform the relative position of the menisci, cruciates, tibial plateau and extensor apparatus. The [bone landmarks](https://www.ncbi.nlm.nih.gov/books/NBK513259/) and [talus anatomy](https://www.ncbi.nlm.nih.gov/books/NBK541086/) guide the naming and sequence of structures.
- [Thoracic anatomy](https://www.ncbi.nlm.nih.gov/books/NBK538328/) distinguishes the sternal attachments of the first seven pairs from the indirect attachments and floating ribs. [Spinal anatomy](https://www.ncbi.nlm.nih.gov/books/NBK525969/) guides the order of the vertebral bodies and discs. Section radii, bows and offsets are authored estimates.
- The [frontal portrait](https://commons.wikimedia.org/wiki/File:Human_male_face.jpg) is useful for the relative scale of the eyes, ears, nose and lips. Check the [corneal surfaces](https://pmc.ncbi.nlm.nih.gov/articles/PMC12528774/), [nasal profile](https://pmc.ncbi.nlm.nih.gov/articles/PMC2526105/) and [external ear](https://www.ncbi.nlm.nih.gov/books/NBK470359/) from oblique and side views as well. No part of a reference image becomes surface data.

Run [check_registration.mjs](../scripts/check_registration.mjs) on a fitted GLB with `--overlay`. It reads the exported skin and joint matrices, then compares winding numbers from three oblique directions for every internal vertex in the first frame. Disagreement is ambiguous. A point that all three classify outside needs investigation. Agreement cannot prove the placement of a structure within the envelope. The check is discrete and can miss a triangle crossing the surface between vertices.

## Bones of the shoulder, arm and hand

These bones are original drawings. The surveys below set their sizes, and no scan became surface data. The drawn body is 1.80 m tall. "Here" was measured on its left side. A difference in brackets counts standard deviations of the survey.

| Size in mm | Here | Survey |
|---|---|---|
| Collarbone, greatest length | 153 (+0.4) | 149.7 ± 9.6 in men, 135.5 ± 10.3 in women ([CT](https://pmc.ncbi.nlm.nih.gov/articles/PMC7609512)) |
| Shoulder blade, upper to lower corner | 167 (+0.7) | 155 ± 16 in 15 pairs of both sexes ([von Schroeder and others 2001](https://pesquisa.bvsalud.org/bvsms/resource/pt/mdl-11210947), abstract) |
| Shoulder blade, inner border to the edge of the roof along its spine | 149 (+1.2) | 134 ± 12 in the same bones |
| Shoulder socket, height by breadth | 36 × 29 | 36 ± 4 × 29 ± 3 in the same bones |
| Ball of the shoulder, diameter | 47.5 | 44.8 ± 4.1 in 42 South Africans, 47.5 ± 4.0 in 58 Swiss ([Inyang and others 2020](https://pmc.ncbi.nlm.nih.gov/articles/PMC7478995)) |
| Elbow end of the humerus, over both knobs | 58.5 (−0.5) | 60.2 ± 3.2 in men, 52.7 ± 2.4 in women ([Duangto and Mahakkanukrauh 2020](https://pmc.ncbi.nlm.nih.gov/articles/PMC7118256), 228 Thai skeletons) |
| Head of the radius, diameter | 22.8 (−0.1) | 23.0 ± 1.7 ([CT of 25 pairs](https://pmc.ncbi.nlm.nih.gov/articles/PMC4992504)) |

The joints of the rig set the lengths. The humerus is 353 mm long, the ulna 288 and the radius 257. As shares of the humerus that is 0.82 and 0.73, where the Thai men have 0.85 and 0.79. Part of the gap is the radius: its point beside the wrist ends about 5 mm short. A longer one would cut into the wrist, because the rig bends a hand as one piece.

[Buryanov and Kotiuk](http://www.scielo.cl/pdf/ijmorphol/v28n3/art15.pdf) measured the bones of 66 adult hands. Proximal and middle phalanges here lie within 0.8 standard deviations of theirs. Metacarpals are 1.9 to 3.2 deviations too long and end bones 1.3 to 2.7 too short, because the finger joints of the rig lie too far down the hand.

Up to the age of 11 the shoulder blade is 15 percent smaller than the scale of the body would make it, and it grows to its full share by 18. [Cardoso, Spake and Humphrey 2017](https://www.sfu.ca/content/dam/sfu/cardoso-lab/Publications/RefereedArticles/2017/CardosoSpakeHumphrey2017.pdf) measured the blades of 40 children of 2 to 12 years without the edges that harden last. Their height was 52.7 mm and 5.05 mm more for each year, so 93 mm at 8. Scaled down with the body, the blade of a boy of 128 cm would be about 117 mm high. Here it is about 100, with its edges. The step from 11 to 18 is an estimate.

## Spine and ribs

The vertebrae, discs, ribs and sacrum are original drawings too. Two surveys set their sizes. [Tan, Teo and Chua 2004](https://pmc.ncbi.nlm.nih.gov/articles/PMC3476578) measured 220 vertebrae of 10 Singaporeans with a mean height of 1.66 m, from C3 to L5. Their table 2 states the difference from the three papers of Panjabi and others 1991 and 1992 for every size and level. Dividing table 1 by one plus that difference gives the means of the larger people, and those set our sizes. We did not have the original papers. The drawn man is 1.80 m tall and gets 5 percent more on every length.

Three sizes are different. Tan has no comparison for the front height of a body, so it keeps the wedge between his front and back heights. The spinous processes of the lumbar spine keep Tan's length, because Panjabi's are 25 to 35 percent longer. That is 15 to 19 mm on the drawn man, and only 6 to 10 mm of soft tissue cover these tips. The processes of T1, T2 and L1 are 3.5, 7 and 2.5 percent shorter than measured, because the skin of the back left them 1 to 4 mm. Now these three have at least 4.9 mm. The thinnest cover is 4.1 mm, over C7. The two topmost vertebrae, the slope of the spinous processes, the position of the joint faces and the shape of the ribs are drawn by eye. No survey here covers them.

How far each level turns follows people who were scanned in turned positions. We read the abstracts, not the papers.

| Turn to one side | Degrees | Measured in |
|---|---|---|
| Each lumbar level | 1.2 to 1.7, here 1.45 | 10 volunteers with the trunk turned by 45°, [Fujii and others 2007](https://doi.org/10.1007/s00586-007-0373-3) |
| L1 to T12, then up to T2 to T1 | 0.5, 1.3, 2.6, 2.7, 2.5, 2.3, 1.9, 1.8, 1.6, 1.4, 1.6, 1.2 | 13 volunteers turned as far as they could, [Fujimori and others 2012](https://doi.org/10.1097/BRS.0b013e318267254b) |
| T1 to C7, then up to C3 to C2 | 1.5, 1.6, 4.0, 4.6, 4.5, 2.2 | 10 volunteers with turned heads, [Ishii and others 2004](https://doi.org/10.1097/01.brs.0000147806.31675.6b) |
| Axis to atlas, atlas to skull | 36.2, 1.7 | 15 volunteers with turned heads, [Ishii and others 2004](https://doi.org/10.1097/01.brs.0000116998.55056.3c) |

[`column.rs`](../crates/franken-people/src/atlas/column.rs) divides `twist` and `gaze` in these proportions. `twist` goes up to 50°, while all these levels of the trunk together reach 29. Real people turn the rest in the hips. T1 turns as far as the breastbone, because the first ribs tie the two together.

A neck that turns to the left also leans to the left, by 1.2 to 5.4° at each joint below the axis, and the two joints above bring the head upright again (both papers by Ishii). The rig holds a turned head upright over the shoulders, which leaves room for 0.3 of that.

From chin up to chin down C2 to C7 move by 45.5° ([Nagamoto and others 2014](https://doi.org/10.3171/2014.5.SPINE13702), patients before an operation on the neck). C2 to C3 and C6 to C7 move least of these ([Zhong and others 2026](https://doi.org/10.1302/2046-3758.155.BJR-2025-0464.R1), healthy people). The skull moves on the atlas by 17.9° ([Como and others 2024](https://doi.org/10.1016/j.jbiomech.2024.112236), 20 young adults), mostly backward: in 16 specimens the largest step with the chin up lay there, and with the chin down it lay between axis and atlas ([Panjabi and others 2001](https://doi.org/10.1097/00007632-200112150-00012)). So a nod is divided one way going down and another way going up. The single shares are estimates within these limits.

A bend and a lean of the trunk keep the shares of the rig, because the skin leans with it. Measured shares for the lean put the spine up to 5 cm beside the middle of the skin.

In a breath the breastbone follows the skin in front of it. The front of the chest rises and comes forward by 3 to 5 mm at the third and fifth cartilage of seated adults ([De Groote and others 1997](https://doi.org/10.1152/jappl.1997.83.5.1531)); ours moves by 4.1 to 4.6 mm there. Each of the first seven ribs also swings out about the line from the spine to the breastbone, 1.25 times as far as that line turns, because in quiet breathing the ribs lift 20 percent less than they swing ([Luu and others 2021](https://doi.org/10.1152/japplphysiol.01046.2020)). In a full breath they lift four times as far as they swing, which we leave out. The cartilages of ribs 8 to 10 lean on the one above and go along with it, and ribs 11 and 12 stay. We read the abstracts.

[check_spine.py](../scripts/check_spine.py) measures the finished bones. Run `python3 scripts/check_spine.py assets/anatomy.fpsolid out/spine.json`. It compares seven sizes at 22 levels with the survey, measures the gap between the joint faces of all neighbours and looks for bones that cut into each other. Two levels swapped in memory have to fail.

The gap is the shortest distance between two patches of triangles. It can run from the middle of one edge to the middle of another. The [distance calculation](../scripts/triangle_gap.py) also catches edges piercing a face. A patch vertex inside the opposite bone gives the gap a minus sign. When the patches intersect, the gap is zero and `joints_with_inside_vertex` keeps that information. A separate check samples how deep vertices lie inside the other solid. It can miss a crossing between samples.

Add `--people target/release/people` to check four fits in ten poses each. The report keeps all 46 gaps and the limits for each fit in millimetres. It compares measurements before rounding. A missing canal ray leaves a `null` size and fails the comparison. In the 180 cm man with 40° of bend, 20° of lean and −30° of twist, the left T9–T8 gap is about 0.973 mm. Checking vertices alone and rounding to hundredths gave 1.00 mm, just inside the limit.

## Skull and teeth

The skull, the lower jaw and 28 teeth are original drawings. Two surveys judge them.

- [Kalkan and others 2025](https://dergipark.org.tr/tr/pub/adlitip/article/1700509) measured computed tomography of 100 men and 100 women in Turkey, aged 20 to 75. The men's skulls were 182.2 ± 7.4 mm long, 139.4 ± 5.3 mm high from the base and 132.8 ± 5.0 mm broad over the cheek arches.
- [Sultanova, Bayramov and Maharammova 2026](https://journals.plos.org/plosone/article?id=10.1371/journal.pone.0348124) measured the soft tissue over 20 points of the face in 157 men and 143 women in Azerbaijan. They lay on their backs, so cheeks and jowls hang differently from those of a person who stands. The drawn man is held against their people with a body mass index below 25, lips and chin against their men.

[check_skull.py](../scripts/check_skull.py) finds the named points on the finished bones. Run `python3 scripts/check_skull.py assets/anatomy.fpsolid assets/body.fpsolid out/skull.json`. Seven sizes and 20 depths have to lie within two standard deviations. A depth is the way to the nearest skin that shows from in front, not to the lining of the mouth. It also opens the jaw by 40 mm between the front teeth and looks for bones that meet, and a skull that is 5 percent larger has to fail.

The jaw turns about the joint that the rig gives it, 22 mm below its knuckles. So the knuckles slide forwards as the mouth opens, as they do in a living jaw, but the path is a plain arc and was not fitted to a measured one. The 21 bones above the jaw are one piece without seams. The roots stand in the bone without sockets around them. Wisdom teeth, the bones of the ear and the hyoid are missing.

## Lips

[Menéndez López-Mateos and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC6714104) measured the faces of 50 healthy men and 50 healthy women from Granada in three-dimensional photographs. Their table 2 gives the width between the mouth corners as 51.1 ± 4.8 mm for men and 47.3 ± 3.7 mm for women, and the height of the red of both lips as 13.1 ± 3.8 and 11.8 ± 2.5 mm. They were 20 to 30 years old and from one region, so this range says little about old age or other ancestries.

Farkas, Katic, Hreczko, Deutsch and Munro (Anthropometric proportions in the upper lip-lower lip-chin area of the lower face in young white adults, American Journal of Orthodontics 86, 1984, 52–60) give the height of the red of the upper lip as a share of the lower: 0.857 ± 0.201 for 50 men and 0.904 ± 0.148 for 39 women. These four numbers come from an indexed extract of their table. The full article was not read.

## Brows

[van den Bosch, Leenders and Mulder](https://pmc.ncbi.nlm.nih.gov/articles/PMC1722965) (Topographic anatomy of the eyelids, and the effects of sex and age, British Journal of Ophthalmology 83, 1999, 347–352) photographed 160 women and 160 men of 10 to 89 from the front. Straight above the middle of the pupil the lower margin of the brow stands 11.8 ± 3.9 mm above the margin of the upper lid in women and 9.4 ± 4.1 mm in men, and rises with age by the same trend in both. Read off their figure 6, the rise is about 0.03 mm a year. In the same figure the ten-year averages of women lie around 11.0 rather than 11.8, so we aim between the two. At 12 years both sexes have about 9 mm.

[Gao and others](https://qims.amegroups.org/article/view/132908/html) (Quantitative Imaging in Medicine and Surgery 15, 2025) give similar numbers for 147 young adults, but take them on three-dimensional photographs and do not say whether they are heights or straight lines through space. The brow lies well in front of the lid, so the two differ by 1 to 4 mm on our heads over the pupil and by more towards the nose. We do not use them.

## Light on hair

The [light on a strand](../web/fibre.mjs) follows published models. No measurement of our own went into it.

- [Marschner and others 2003](https://graphics.stanford.edu/papers/hair/) measured light on single human hairs. The scales of a hair lean by about 3° to the root. The white streak therefore lies 6° nearer to the root than on a smooth fibre, and the coloured one nearer to the tip. They give 1.55 for the refraction and 5 to 10° for the width of the white streak, half of that for the light that passes through and twice for the coloured streak. Ours is 7.5° wide.
- [d'Eon and others 2011](https://doi.org/10.1111/j.1467-8659.2011.01976.x) and [Chiang and others 2016](https://doi.org/10.1111/cgf.12830) shape the three so that no light is lost or made. The second paper also gives the formula from the colour of a head of hair to the pigment in one strand.
- [Walter and others 2007](https://www.graphics.cornell.edu/~bjw/microfacetbsdf.pdf) give the share of a rough surface that stays in view at a slant.

A drawn ribbon stands for a bundle of about three hairs. Light has to cross all of them, and hairs side by side shade each other. Three numbers were judged by eye on two people in three lights: hairs stray by 8° from their ribbon, those of brows and lashes by 22°, and 60 % of the colour of the hair comes back after many turns inside the bundle. `node scripts/check_exposure.mjs` adds up the light of one strand on the GPU and finds the streak on photographs of a mat of black hair that runs either way.

## Lens and sensor

[`--camera`](build.md#photographs) finishes a photograph with these numbers.

| What | Value | Source |
|---|---|---|
| Light that lens and body scatter over the picture | 1.5% | Lenses measured under 1% to over 10%, up to 1.5% counts as very good, [Veiling glare in photographic systems](https://ui.adsabs.harvard.edu/abs/1982OptEn..21..343K/abstract) (abstract) |
| Its form: steep near a bright spot, even far from it | 25% within 1% of the height, 35% within 5%, 40% everywhere | The form follows [Talvala and others](https://graphics.stanford.edu/papers/glare_removal/). The shares and widths are a choice |
| Light that fills the sensor | 78 / ISO lux seconds, with white paper half a stop below | ISO 12232. The standard is not free, so the half stop is quoted from [Imatest](https://imatest.com/docs/sensitivity_EI) and the 78 from a [forum post](https://www.dpreview.com/forums/post/65206898) |
| Light that the sensor counts | 58% | 51 to 64% in full-frame Sony cameras since 2015, [Astropix](https://astropix.com/html/cameras/sony_cameras_for_astrophotography.html) |
| Noise of the readout | 1.2 electrons for a pixel of 6 µm | 1.0 to 1.3 in the same cameras |
| Detail at half contrast | 50 line pairs per mm | A choice, for a good lens and sensor together |

## Tone and exposure

- Every [light setup](../web/scene.mjs) is exposed so that lit light skin comes out about a stop above middle grey. Ansel Adams put average light skin on zone VI of his zone system, one stop above the middle grey of zone V (The Negative, 1981, p. 60, tabled in [Zone System](https://en.wikipedia.org/wiki/Zone_System)). On our light skin the brightest quarter of the face now starts between L* 67 and 76, and nothing clips, in every setup but `rim`, which lights edges. In `headshot` it started at L* 86 before, and faces looked washed out.
- The [tone curve](../web/exposure.mjs) follows the [Nobody renderer](https://github.com/EddizEge/nobody) (MIT licence): contrast 1.35 about middle grey, half on each channel and half on brightness, saturation 1.1 and a toe of y/(y + 0.006). Its shoulder follows Nobody as well: above 0.45 it rolls highlights off, 35 percent on each channel and 65 percent on brightness. The [Khronos PBR Neutral](https://github.com/KhronosGroup/ToneMapping) shoulder, used before, first takes up to 0.04 from every channel. That turned shade orange and brown hair gold, and it darkened lit skin by about a sixth of a stop, so the exposures are now a tenth lower. Our light skin, CIELAB (64, 9, 15) near the Caucasian mean of [Xiao et al. (2017)](https://doi.org/10.1111/srt.12295) as set in [pigment.rs](../crates/franken-people/src/portrait/pigment.rs), lit to L* 75, comes out at C* 24.6 through this curve, as the face that Nobody shows does. Through Khronos it came out at 28.6. White balanced, our face in `headshot` photographs at C* 24.7, L* 22 to 79 from the darkest to the brightest twentieth.
- Like Nobody's camera, a photograph is then sharpened in brightness alone, so edges gain no coloured fringe. Each pixel moves 0.6 of the way further from the mean of its eight neighbours, weighted by a Gaussian of 0.9 pixels, in shown lightness. Cameras sharpen their pictures this way because the lens and the filter over the sensor blur. The sum of frames blurs too: every frame moves by part of a pixel. In a `headshot` face the variation between neighbouring pixels rises by half. Brows, lashes and the grain of the skin gain most.

## Relief of the skin

- [Gougeon and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC9838641) (Evaluation of a new connected portable camera for the analysis of skin microrelief and the assessment of the effect of skin moisturisers, Skin Research and Technology 29, 2023, e13190) give the primary lines of the skin, the ones seen with the naked eye, as 30 to 100 µm deep and the secondary lines as 5 to 40 µm. They cite Piérard, Franchimont and Lapierre 1980, Stamatas and others 2010, and Fischer, Wigger-Alberti and Elsner 1999, which were not read. The deepest crossing of the [furrows](../crates/franken-people/src/portrait/detail.rs) stays under 100 µm. A full level line of the middle net is 28 µm deep on the face and 38 µm on the body, and the faint boundaries are a few micrometres.
- [Trojahn and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC4341846) (Characterizing facial skin ageing in humans: disentangling extrinsic from intrinsic biological phenomena, BioMed Research International 2015, 318586) measured the upper cheeks of 24 women with a Visioscan camera, which infers height from shade. The mean peak-to-valley roughness Rz was 47.5 µm at 31 to 37 years and 54.6 µm at 74 to 79.
- [Flament and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC4337418) (Facial skin pores: a multiethnic study, Clinical, Cosmetic and Investigational Dermatology 8, 2015, 85–93) counted the cheek pores wider than 250 µm of 2,585 women: 10 to 80 to the square centimetre, each 0.03 to 0.22 mm². [Lee and others](https://pmc.ncbi.nlm.nih.gov/articles/PMC9292708) (Identifying patterns behind the changes in skin pores using 3-dimensional measurements and K-means clustering, Skin Research and Technology 28, 2022, 3–9) found 52 to the square centimetre on the cheeks of 101 women, 0.156 mm² on average, about 2.2 times as long as wide, longer with age. Our [pores](../crates/franken-people/src/portrait/visage.rs) number 28 to 69 to the square centimetre and are 0.16 to 0.54 mm across at half their depth (0.02 to 0.23 mm²), but they are round. Their depth of up to 75 µm was not taken from a measurement.
- The relief map holds the true slope of these heights over the size of a texel, so the renderer draws it at its full scale of 1.

## Nipple and areola

- [Sanuki, Fukuma and Uchida](https://doi.org/10.1007/s00266-008-9194-y) (Morphologic study of nipple-areola complex in 600 breasts, Aesthetic Plastic Surgery 33, 2009, 295–297) measured 300 adult women with calipers. The areola was 40 mm across. The nipple was 13 mm across and 9 mm high. The elevated plateau type was the most common, in 60.2 percent of breasts.
- [Beer and others](https://doi.org/10.1097/00006534-200112000-00015) (Configuration and localization of the nipple-areola complex in men, Plastic and Reconstructive Surgery 108, 2001, 1947–1952) examined 100 men aged 20 to 36. 91 had an oval areola, 27 mm wide and 20 mm high, and 7 a round one 23 mm across. The centre lay in the fourth intercostal space in 75 percent and in the fifth in 23 percent. The distance from the middle line to the nipple was 2.4 cm plus 0.09 of the girth of the chest (r = 0.68).
- [Yue and others](https://doi.org/10.1093/asj/sjx245) (Defining normal parameters for the male nipple-areola complex, Aesthetic Surgery Journal 38, 2018, 742–748) measured 158 men aged 18 to 90. The nipples lay 249.4 mm apart and 204.2 mm from the notch of the breastbone. The areola was 26.6 mm across and the nipple 6.9 mm.
- [Kandi and others](https://doi.org/10.1016/j.amjsurg.2022.11.005) (Can Montgomery tubercles impact aesthetic 3D nipple-areolar complex tattooing?, American Journal of Surgery 225, 2023, 99–102) counted the raised glands of the areola in 399 breasts. There were 5.0 on average, with a spread of 5.2 and a range of 0 to 25. The count did not follow age, BMI or the size of the areola.
- In the men of ANSUR II the notch of the breastbone lies at 0.8191 of stature. In men the fullest point of the chest lies 0.084 of stature below the notch, with a spread of 0.0096. In ANSUR II this point is no longer the nipple ([measurement handbook](https://tools.openlab.psu.edu/publicData/ANSURII-TR11-017.pdf), 6.4.27).
- A woman's nipple is drawn at the point of her breast. A man's is drawn with Beer's tape across the chest, at the height where it lies as far from the notch as Yue measured, scaled by stature.
- None of these sources gives the colour of the areola or how far a man's nipple stands out. Both are chosen by eye. So are the spread of sizes between people and the count of glands on men.
- Adult pubic hair spreads to the inner surface of the thighs, the fifth of the stages of puberty that [Marshall and Tanner](https://doi.org/10.1136/adc.44.235.291) described in girls (Variations in pattern of pubertal changes in girls, Archives of Disease in Childhood 44, 1969, 291–303) and [in boys](https://doi.org/10.1136/adc.45.239.13) (Archives of Disease in Childhood 45, 1970, 13–23). The outline of the triangle, the line towards the navel in many men, the density, curl and length of the hairs and the visible start of the cleft between the labia are drawn by eye.
