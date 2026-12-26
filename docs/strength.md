# Joint strength

`people strength` reports the greatest torque that people of an age, sex and size reached at a joint, by angle and by speed.

```bash
people strength --example man --json
people strength "70y woman 160cm 62kg" --action knee_extension --angle 30,60,90 --speed 0,60,120 --json
```

Angles have the signs of the pose controls: bending the knee, lifting the foot and bending the palm count up. Speed is positive while the muscles shorten and negative while they are stretched. Without `--angle` you get the strongest whole degree among those that were tested.

These are averages of small groups of healthy people at full effort. They are no measurement of this person and no assurance that a load is safe.

## Who was tested

| Actions | Ages | Angles | Speeds in °/s | People | Source |
|---|---|---|---|---:|---|
| Hip and knee extension and flexion, ankle plantarflexion and dorsiflexion | 18–25, 55–65 and over 65 | hip −29 to 74°, knee 0 to 103°, ankle −34 to 29° | −60 to 120, knee −75 to 150 | 34 | [Anderson and others 2007](https://doi.org/10.1016/j.jbiomech.2007.03.022), Table 3 |
| Elbow flexion and extension | 24 ± 5 and 23 ± 4, used from 18 to 35 | 15 to 110° | 0 to 300 | 54 | [Frey-Law and others 2012](https://doi.org/10.1123/jab.28.6.726), Tables 4 and 5 |
| Wrist flexion, extension, ulnar and radial deviation | 26 ± 2 and 26 ± 3, used from 18 to 35 | peak of the movement | −90 and 90 | 40 | [Peleg and others 2025](https://doi.org/10.3390/jfmk10040377), Table 1 |
| Trunk extension | 29 ± 11 and 24 ± 9, used from 18 to 44 | 0 to 72° | still | 136 | [Graves and others 1990](https://doi.org/10.1097/00007632-199004000-00008), abstract |
| Shoulder, mean of all directions | 19–86 | arm raised sideways by 90° | still | 39 | [Baillargeon and others 2024](https://doi.org/10.1016/j.jelekin.2024.102889), Tables 1 and 2 |
| Hip, knee, ankle dorsiflexion, shoulder and elbow of children | 4–17 | one posture each | still | 348 | [Hébert and others 2015](https://doi.org/10.1097/PEP.0000000000000179), Table 4 |

Neighbouring joints were held still: the ankle was tested sitting with the hip at 80° and the knee at 50°, the knee with the hip at about 70°, and the hip standing with the knee slightly bent.

[The table](../crates/franken-people/src/strength/table.rs) holds facts from the papers. An age that nobody tested is refused with `outside_model`, for example an elbow at 50 or any joint at 3. A report of all actions lists the refused ones under `not_tested`.

## Scaling to a person

- **Hip, knee and ankle of adults** follow weight times height, as the authors do it.
- **Elbow** follows mass times height, compared with the average of the people tested. This is our choice, by analogy with the leg.
- **Wrist, shoulder and all joints of children** follow mass, as the papers print them.
- **Trunk extension** does not follow size. The abstract gives no height or mass.

Every torque has `sd_nm`, the standard deviation between the people of one group, and `assumes`, which names what goes beyond the tests:

| `assumes` | Meaning |
|---|---|
| `between_age_groups` | Age 26 to 54 lies on a line between two groups. Nobody of that age was tested |
| `beyond_tested_angles`, `beyond_tested_speeds` | The paper's formula, or its last value, outside the tests. The leg formula also rests on unloaded swings that were faster |
| `between_tested_speeds` | The wrist was tested moving at 90 °/s both ways. Its value at rest lies between |
| `curve_of_young_adults` | A child was tested in one posture. Other angles and speeds follow young adults |
| `one_posture` | One tested posture stands for all |
| `peak_of_the_movement` | The paper gives the peak, not its angle |
| `both_sexes_together`, `not_scaled_to_size` | The paper does not say more |
| `few_move_this_fast` | Fewer than half of the people reached this speed here, so the torque is zero |

## Check it

```bash
python3 scripts/check_strength.py target/release/people DATA out/strength
```

`DATA` is the folder that the [muscle check](muscles.md#check-it) uses. The script compares the leg curves with two studies that they were not made from. On 22 December 2026 it found:

- **Knees of other people, moving:** [Frey-Law and others](https://doi.org/10.1123/jab.28.6.726) tested both sexes at 5 angles and 6 speeds. All 120 averages lie within both standard deviations together. The furthest is a woman's knee extension at 100° and 60°/s: 115 N·m here and 77 ± 24 there. With extension and flexion swapped, 71 of the 120 fail.
- **Hip, knee and ankle, still:** 36 of 52 torques lie inside the range of the published averages collected by [Chen and Franklin](https://doi.org/10.1007/s10439-025-03735-w), and 16 do not. At the hip, extension of a woman is 22 to 32% above the strongest average there, and that of a man up to 23%. A woman's knee is up to 15% above in extension and up to 10% in flexion. A man's straight knee extends with 30 N·m, where the weakest average is 49, and at 105° with 134, where it is 168. Another 16 angles have fewer than three records and are not compared.

So the leg curves are good for bent knees in motion, and too high for hip extension at rest, most of all in women.

## What is missing

Nothing usable was found for bending the trunk forward, sideways or round, for the neck, for turning the hip, for moving an adult's hip sideways, or for single directions of an adult's shoulder. Children under 4 have no data at all, and people over 75 only for the shoulder. Two joints that share a muscle affect each other, and no number here shows that.
