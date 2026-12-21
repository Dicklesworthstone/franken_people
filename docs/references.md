# Evidence for a fitted person

A source can support one observable and say nothing about another. A photo is useful for pose. It contains no measurement of internal ligament loads. The [asset register](../assets/README.md) records the license, edition, conversions and hashes for all shipped geometry.

## Height and composition

The [WHO Child Growth Standards](https://www.who.int/tools/child-growth-standards/standards/length-height-for-age) give the monthly standing-height median in the M column. The [girls' table](https://cdn.who.int/media/docs/default-source/child-growth/child-growth-standards/indicators/length-height-for-age/hfa_girls_2_5_zscores.pdf) and [boys' table](https://cdn.who.int/media/docs/default-source/child-growth/child-growth-standards/indicators/length-height-for-age/hfa_boys_2_5_zscoresba2ba0820f064f4abf5915abac01e894.pdf) supply months 24 through 60 inclusive. [The implementation](../crates/fp-core/src/height.rs) uses centimetres divided by 100 and linear interpolation between neighboring months.

At 42 months the girl's height defaults to 0.990448 m. A specified height takes precedence. This describes a synthetic subject at a population median. The decimal places come from the table. They should never be read as confidence in a specific child's height. The input mass is a separate observation. No growth or health assessment follows from these two numbers.

The skin fit uses a uniform density proxy of 980 kg/m³ and artist controls. Height, mass and a fat percentage do not determine skeletal maturity, lean distribution, adipose compartments, material behavior or internal anatomy. [Anny](https://github.com/naver/anny) supplies a continuous basis for exterior shape. The shape controls have no individual diagnostic interpretation.

## Anatomy and motion policy

- The [CDC Joint Range of Motion Study](https://archive.cdc.gov/www_cdc_gov/ncbddd/jointrom/index.html) reports population observations. Static means cannot determine a particular person's stop, pain or injury. A straight knee is 0° in FrankenPeople. The conservative authoring interval 0–130° intentionally excludes hyperextension and some deep flexion. Use `people limits --json` to see all policies.
- [OpenStax on selected synovial joints](https://openstax.org/books/anatomy-and-physiology-2e/pages/9-6-anatomy-of-selected-synovial-joints), the [NCBI knee review](https://www.ncbi.nlm.nih.gov/sites/books/NBK500017/) and the [anterior cruciate ligament review](https://www.ncbi.nlm.nih.gov/sites/books/NBK559233/) inform the relative locations of the patella, articular elements, menisci, collaterals, crossing cruciates and extensor path. The [section study](../studies/README.md) records where we use reference geometry and where we draw the routing ourselves.
- A least-squares fit to selected reference femoral-head vertices puts the left head near (83.84, −79.28, 809.72) mm. Its use for other builds is an approximation. [Evidence on hip joint center estimation](https://pubmed.ncbi.nlm.nih.gov/26215642/) motivates checking error against independent landmarks. Neither the fitted crotch height nor a well-contained femur proves its center is correct.
- [NHTSA biomechanics research](https://www.nhtsa.gov/research/biomechanics) illustrates why test devices, measured responses and validation matter. The simple restraint experiment predicts travel and force **for its own assumptions**. No bruise, fracture, injury risk, child restraint selection, medical, vehicle design or safety judgment is supported.

## Photo and video comparison

[Squat woman](https://commons.wikimedia.org/wiki/File:Squat_woman.jpg), Em Bhoo, [CC BY 2.0](https://creativecommons.org/licenses/by/2.0/), shows a front-facing barbell squat. At the photographed phase the knees separate, the hips sit back and the hands support a bar outside the shoulders. We use it to examine bilateral stance and arm clearance. A barbell grip and the front-held arm position in the demo are different tasks.

[Kettlebell Racked Squats, side view](https://commons.wikimedia.org/wiki/File:Kettlebell_Racked_Squats_(side_view).webm) by Taco Fleur shows the hips descending and retreating, forward knee travel, bent elbows near the chest and a return to extension. In the initial prototype the hands hung too low. The revised clip uses raised shoulders and bent elbows. A side camera cannot establish actual foot contact in sand or 3D joint axes. The demonstrator is an adult. A child animation requires independent pediatric evidence.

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

The [check](../scripts/check_squat.py) marks cells 1, 5 and 6 of this sheet in reading order. It projects the exported left shoulder, hip, knee and ankle in the sagittal plane, independently composes the actual GLB node transforms, and reports errors, drift and timing. Compare the bottom of the demonstration clip to the **parallel** frame, then look separately at how much farther the video goes.

| Approximate projected quantity | Video parallel | Video deep | Example man, clip bottom |
|---|---:|---:|---:|
| Trunk forward from vertical | 7° | 15° | 18° |
| Shank forward from vertical | 26° | 24° | 30° |
| Knee flexion from line segments | 113° | 141° | 120° |
| Hip height above knee / projected shank length | 0.03 | −0.39 | 0.01 |

These are **screen measurements**. In particular the anatomical authoring angle and projected angle differ because of bind pose offsets. Eight pixels of landmark uncertainty per axis give corner perturbations from roughly 69° to 145° for the parallel knee measurement. That wide range prevents any precision claim. Camera calibration, repeated manual labels and held-out multi-view motion are still needed.

For the initial four GLBs at 24 fps and 2.5 s, the independent reader measured 61 frames per clip. The man's hip dropped 0.523 m and retreated 0.255 m, the preschool example dropped 0.282 m and retreated 0.142 m. Across all four examples the maximum ankle or first-toe joint drift was below 0.001 mm. This measures the transform constraint. Sole penetration, pressure, balance and friction are separate questions.

## Registration diagnostics

`node scripts/check_registration.mjs` with one or more skeleton-overlay GLBs independently reads the first frame, skins its meshes and tests rays against the fitted surface. See the [script](../scripts/check_registration.mjs) for assumptions. An outside vertex bracketed along the test axis can lie in a mouth cavity, be in a gap between surfaces or be misplaced. A vertex exposed on the outside is a strong reason to inspect the local mapping. Neither category is a certificate of correct containment.

In a 348,984-vertex bone, tooth and disc overlay, the first adult alignment had 20,920 exposed vertices. Revising hip centers, axial landmarks, toes and thumb frames reduced that to 947. The other checkpoints gave 501 for the preschool example, 2,141 for the adult woman and 1,412 for the adult squat. These are development observations with the same underlying surface used for fitting. Rib, temporal, heel and kneecap alignment need inspection. Preserve every failed case when changing the transfer.
