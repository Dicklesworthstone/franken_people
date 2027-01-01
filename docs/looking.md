# Looking and blinking

For a still portrait, choose a point for both eyes in metres, in the same coordinates as the body. To look at the camera, use its position after framing the shot. With the sitter facing forward, positive X is their left, negative Y is ahead and positive Z is up.

```bash
people portrait --example adult --set gaze=8 --look-at 0,-1,1.68 --json -o turned.glb
```

Here `gaze` turns the head. The eyes turn from there and converge on the target. The head, the rest of the pose and the expression stay yours. The lids follow the eyes. There are no random blinks or glances. The JSON reports `look_at_m` and the solved `pose`. Omit `--look-at` to keep your usual pose.

Use either a target or the eye angles (`eyes`, `eyes_up`, `converge`). The target must be in front of the head, at least 0.1 m from the midpoint between the eyes and within their joint limits. To look farther to one side, turn the head towards it first. Rust's `Body::look_at` returns a pose. In WebAssembly pass the result of `model.look_at(poseJson, x, y, z)` to `model.portrait`.

## Moving eyes

Eyes jump from place to place and hold still in between. Every named motion does that and blinks, and `--look` picks another sequence. The violinist's eyes wander a third as far, so the head that holds the violin stays still. The expression study keys its own blinks:

```bash
people portrait --example woman --motion wait -o waiting-face.glb
people animate --example man --motion walk --look 3 -o walk.glb
```

The same number gives the same glances and blinks. With `--motion face --look 11`, the eyes look around and the two timed blinks of the expression study play without extra blinks. `--seed` sets it for `stand` and `wait`. Your own clip stares unless it says otherwise, so add `"look": {"seed": 3}`:

| Field of `look` | Meaning |
|---|---|
| `seed` | Any whole number |
| `at_m` | A place in the room that holds the attention, in metres. When absent, the eyes keep to where the keys turn them, two metres away |
| `wander` | Size of the glances around that place, from 0 to 2. 1 when absent, and 0 stares |
| `blinks_per_min` | From 0 to 40. 17 when absent |

Both eyes meet at the place they look at. The head turns along when `at_m` is more than 15 degrees to the side, up or down. A clip fails with `joint_limit` when that is not enough, for example for a place behind the back. In a pose, `converge` turns each eye towards the nose.

## Where the motion comes from

**Jumps.** The further the eyes jump, the faster they go. A jump of `d` degrees peaks at `d / (1/107 + d/616)` degrees a second, which [Guadron and others, 2023](https://doi.org/10.1167/iovs.64.3.1) measured in 7 adults with normal sight. The speed rises and falls like half a wave, which is our choice and sets how long a jump takes.

**Blinks.** 17 a minute is the rate of [150 people at rest](https://doi.org/10.1002/mds.870120629). They blinked 26 times a minute in conversation and 4.5 times while reading, so set `blinks_per_min` for those. Lids close faster than they open, with the same times as [the face motion](portrait.md). The pauses between blinks are random with a long tail, and at least 0.8 seconds pass between two starts. That is our choice. A blink close to a large jump moves onto it.

**Lids and head.** The upper lid rises as the eye looks up. On a downward glance both margins descend. `lid_follow` reaches 1 at 25° down. The opening narrows as the upper edge travels farther than the lower one. A blink closes the remaining gap, and `lid_close` still works for an independent wink. The head takes half of a large turn and starts 0.05 seconds after the eyes. These amounts are our choice, and so is where the eyes go: four in five rests stay within about 2 degrees of the place, and the others go 9 to 16 degrees to one side for about a second.

**Fingers.** Hands that hang are loosely curled, the little finger most. The middle joints of the fingers bend most, as [Lee and Jung, 2014](https://doi.org/10.1080/10803548.2014.11077038) found in resting hands. In a walk the fingers trail the arm by a few degrees. The angles are our choice.

We read the paper by Guadron and others, and only the abstracts of the other two.

## Check it

```bash
python3 scripts/check_looking.py target/release/people out/looking
```

For each adult the script aims three still portraits. It measures the angle to the target from each eye joint and from the front of each posed globe. Both have to agree within 0.2°. Repeating the measurement with the target shifted 350 mm sideways must fail.

The script also exports clips of a man and a woman and measures the eyes, head, lids and fingers in the files. On 22 December 2026 it found no fault:

| | Measured | Limit |
|---|---:|---:|
| Peak speed of 32 jumps of 1.5 to 17 degrees, compared with the people | within 3.2% | 10% |
| How far each eye points past the place where they meet, or past a place that the clip names | below 0.001° | 0.2° |
| Head halfway through a large turn, after the eyes | 0.27 to 0.29 s | later than the eyes |
| Blinks in 20 seconds, each with both lids shut | 6 | 10 to 20 a minute |
| Least time between two blinks | 1.1 s | 0.7 s |
| Least bend of a finger in a walk | 24° | 15° |
| Fingers after the arm in a walk | 0.12 to 0.13 s | 0 to 0.5 s |

The script has to refuse a clip that stares without blinking, and does.

## What is missing

The eyes know nothing about the scene: they do not follow a moving thing, a hand or another person, and `at_m` stays the same for the whole clip. Pupils keep their size. Real people differ a lot in how often they blink, and nothing here depends on age or sex.
