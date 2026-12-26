# Leg muscles

`people muscles` reports, for each of 26 muscles per leg, the line it pulls along, its moment arms at the hip, knee and ankle, the length its fibres work at, and the greatest force it can hold still. It adds the forces up to the greatest moment at each joint.

```bash
people muscles --example adult --set knee=60 --json
people muscles "woman 165cm 60kg" --set hip=80 --sweep knee=0:120:5 --json
```

The numbers are published averages scaled to the body. They describe no particular person, and they are no strength check.

## Where the numbers come from

The report carries every number with its mean, spread, number of limbs and source. [The table](../crates/franken-people/src/muscle/table.rs) holds facts from the papers. No model file was copied.

| What | Source |
|---|---|
| Fibre length, sarcomere length, fibre angle and area of 24 muscles | Dissection of 21 limbs, age 83 ± 9 years, [Ward and others 2009](https://doi.org/10.1007/s11999-008-0594-8), Table 3 |
| Volume of 20 muscles | MRI of 8 limbs of women aged 30 ± 8, [Handsfield and others 2014](https://doi.org/10.1016/j.jbiomech.2013.12.002), as printed by [Montefiori and others 2020](https://doi.org/10.1371/journal.pone.0242973), Table 2 |
| Force of a square centimetre of muscle, 26.8 N | Review of 30 studies whose values run from 2 to 73 N, [Persad and others 2024](https://doi.org/10.1152/japplphysiol.00296.2024) |
| Force against sarcomere length | Human fibres, [Gollapudi and Lin 2009](https://doi.org/10.1016/j.jbiomech.2009.06.013). Short end from [Raiteri and others 2023](https://doi.org/10.7717/peerj.15693) and [Gordon and others 1966](https://doi.org/10.1113/jphysiol.1966.sp007909) |
| Tendon stretch of 3.3% at full force, posture of the dissected limbs | [Arnold and others 2010](https://doi.org/10.1007/s10439-009-9852-5) |

Montefiori's Table 2 also reprints dissection values. From soleus down that column has slipped by one row, so only the MRI column is used.

Of 130 values, 117 were found. Popliteus has none, and tensor fasciae latae lacks three. Both get a line and moment arms, and no force. Five muscles have no living volume, so their size comes from the old limbs. These muscles are not drawn at all: psoas, iliacus, gluteus minimus, adductor brevis, pectineus, the deep rotators of the hip, extensor hallucis longus, fibularis tertius and plantaris.

## Scaling to a body

- **Lengths** follow the length of the muscle's own line, compared with a body of the specimens' average height and mass. Handsfield found that muscles keep their proportion to the bones.
- **Volume** follows height times mass, which explained 92% of the difference in leg muscle volume between people in the same study. The paper with the women's volumes omits their height and mass. We derive 93.9 kg m from [18 measured men](https://doi.org/10.1007/s00421-019-04242-2), whose knee and hip extensors both have 1.54 times the volume.
- **Tendon length** is what the fibres leave of the line in the posture of the dissected limbs.

Over seven poses the sarcomeres of five bodies, from a boy of 8 to a man of 130 kg, stay within 0.31 µm of the specimen. Without scaling, some adult fibres leave no room for a tendon in the boy's leg.

## Lines of pull

A line runs between points fixed to the drawn bones. Its ends lie within 1.5 mm of a bone. Around the knee, some tendons slide over a round surface and lift off when the straight way is shorter. The kneecap of this rig does not glide, so the round surface stands in for it.

**The radii of these surfaces and some bending points were chosen with the measured moment arms in view. Their agreement is therefore no independent evidence.** Strength was not used to choose anything.

## Check it

```bash
python3 scripts/check_muscles.py target/release/people DATA out/muscles
python3 scripts/test_muscles.py out/muscles
```

`DATA` is a folder with `S3_Datasets.mat` from [Chen and Franklin 2025](https://doi.org/10.1007/s10439-025-03735-w), CC BY 4.0, [on figshare](https://doi.org/10.6084/m9.figshare.26018563). The check needs NumPy and SciPy. It sweeps the hip, knee and ankle of a man, a woman and a boy. The run fails if a moment arm is not the slope of the line's length, if muscle and tendon pull differently, if a joint moment is not the sum of its muscles, or if a number has no source. The second script damages a report in 11 ways and requires each to be noticed. The folder gets overlays, a coverage table and every residual.

Results for the man and the woman against published adults:

| Compared at | Inside the published range | Fewer than three records |
|---|---:|---:|
| Moment arms, every 10° | 299 of 338 | 202 |
| Joint strength, every 10° | 38 of 75 | 26 |

What falls outside, and why:

- **Bending the hip is too weak**, by up to 56 N m, because psoas and iliacus are not drawn. **Lifting the foot is too weak** by up to 5 N m. Extensor hallucis longus is missing there.
- **Other actions are too strong in part of their range.** At worst the woman straightens the hip with 77 N m, the knee with 48 N m and the ankle with 58 N m more than the strongest published group of women. For the man it is 53, 60 and 24 N m. Every muscle pulls at full effort here, and one force per square centimetre stands for all of them.
- **At the knee**, both heads of biceps femoris have up to 9 mm too much and gracilis up to 8 mm too little. Sartorius, semimembranosus and gastrocnemius leave the measured course in a deeply bent knee.
- **At the ankle**, tibialis anterior has up to 10 mm too little when the foot is lifted.
- **Single records disagree more.** Rectus femoris has 44 to 57 mm at the hip against 22 to 35 mm. Popliteus has 4 to 21 mm at the knee against almost nothing.
- No record covers the adductors, gracilis or sartorius at the hip.

## What is missing

The report holds each muscle still at full effort. It leaves out passive stretch, movement speed and activation. The start of the tendon curve is an assumption, because only the stretch at full force is measured.

FrankenSim has activation and a prescribed fibre stress. To move these muscles it would need, per muscle:

- fibre length at the best sarcomere length, area and fibre angle
- tendon length at rest and stretch at full force, with a tendon that gives
- force against speed, and the passive force of the fibres
- the line of pull with its round surfaces
