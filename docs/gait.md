# The walk against measured people

`people loads --against gait` puts the walk of the model over the walking of living adults and says how much of the gait cycle agrees, curve by curve. It judges the authored walk. It says nothing about the health of anyone's gait.

```sh
people loads --example man --motion walk --seconds 3 --fps 80 --against gait --json
python3 scripts/check_gait.py target/release/people out/gait
```

## What it compares with

Fukuchi, Fukuchi and Duarte measured adults as they [walked over ground and on a treadmill](https://doi.org/10.7717/peerj.4640) and [published the curves of each person](https://doi.org/10.6084/m9.figshare.5722711). The 42 people who walked over ground are used here: 24 young and 18 older adults, from 21 to 84. Version 6 of the data has nine more, who only used the treadmill. [`gait_reference.py`](../scripts/gait_reference.py) averages both legs of each person, then takes mean and standard deviation between people at 51 points of the cycle. Only these averages are stored here.

| Group | People | Speed | Froude number |
|---|---|---|---|
| slow | 41 | 0.89 ± 0.11 m/s | 0.095 |
| comfortable | 38 | 1.24 ± 0.16 m/s | 0.184 |
| fast | 37 | 1.57 ± 0.20 m/s | 0.299 |

A walk is compared at its own Froude number, speed squared over leg length times gravity, between the two nearest groups. Speeds that nobody walked are refused.

The study measures leg length from the front of the pelvis to the inner ankle, 0.51 of body height in both sexes. The model measures it from the centre of the hip to the centre of the ankle, 0.51 of height in the example man and 0.48 in the example woman. Froude numbers of the model are therefore up to 7% higher than the study would give.

**Only the walks over ground count.** On the treadmill the left ankle gives 1.18 N m/kg and the right 1.53, in the mean of 51 people. Over ground both give 1.41. The gap has the size of a pressure point that is 3 cm off between the two belts, so the moments of the treadmill are not used.

## The curves

Each begins as the heel of the same leg lands. Moments are those of the muscles.

| Curve | Unit | Positive |
|---|---|---|
| `pelvis_list`, `pelvis_turn` | ° | this side higher, this side forward |
| `thigh` | ° | knee in front of the hip, against the vertical |
| `hip_adduction` | ° | knee towards the middle |
| `knee`, `ankle` | ° | flexion, toes up |
| `foot` | ° | toes up, against the ground |
| `hip_moment`, `knee_moment` | N m/kg | extensors |
| `hip_side_moment` | N m/kg | abductors |
| `ankle_moment` | N m/kg | plantar flexors |
| `force_forward`, `force_up`, `force_inward` | N/kg | push of the ground forward, up, to the middle |

The hip is judged by the thigh against the vertical, because the zero of a hip angle depends on where markers sit on the pelvis.

## Step length and cadence

These come from the raw force plates, which sample 300 times a second. Where one foot lands on two plates, the time between the landings is a stride. Step length is half of that time multiplied by the measured speed. All 42 people have such a stride at each speed.

| Group | Step in body heights | Steps a minute |
|---|---|---|
| slow | 0.32 ± 0.03 | 101 ± 12 |
| comfortable | 0.38 ± 0.03 | 117 ± 10 |
| fast | 0.44 ± 0.04 | 130 ± 12 |

Each agrees when it lies within two standard deviations of the mean. A step is counted in body heights because tall people take longer ones.

## When a curve agrees

A curve agrees when at least 80% of the cycle lies within two standard deviations of the mean. Nine of ten measured people reach between 67% and 92% against the others of their group, depending on the curve. The measured mean moved by 10% of the cycle fails in 12 of 14 curves. People differ so much in the turn of the pelvis and in hip adduction that these two do not show such a shift.

## Where the walk stands

`check_gait.py` walks six adults at three speeds. Turn and list of the pelvis, hip adduction, step length and cadence agree everywhere. Of all 252 curves 54 agree.

| At a comfortable speed | Six adults of the model | Mean of 38 people |
|---|---|---|
| Knee when the heel lands | 17° | 1° |
| Peak hip moment, N m/kg | 2.6 to 3.4 | 0.6 |
| Peak knee moment, N m/kg | 1.1 to 1.5 | 0.4 |
| Peak ankle moment, N m/kg | 2.0 to 2.6 | 1.4 |

The model walks on bent knees, and its load jumps from one foot to the other. The mean of many people is smoother than any one of them, so its peaks lie under theirs.

Every report also gives the distance of the moments and forces with [published segment masses](https://doi.org/10.1016/0021-9290(95)00178-6) in place of the model's own. What that removes comes from the masses. What stays comes from the motion.

## Not measured here

The power of the joints, the swing of the arms, the turn of the trunk, and the path of the pelvis have no reference yet. Each report lists them. The people walked barefoot, and nobody under 21 or over 84 took part.
