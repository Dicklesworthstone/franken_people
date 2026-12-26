# Standing

Nobody stands quite still. `--motion stand` lets a person sway and breathe, and `--motion wait` also moves the weight from one leg to the other. Both feet stay where they are. The eyes [look around and blink](looking.md).

```bash
people animate --example woman --motion wait --detail person -o waiting.glb
people animate --example man --motion stand --seconds 60 --seed 7 -o man.glb
```

A clip takes 30 seconds unless you set `--seconds`, and starts again without a jump. The same `--seed` gives the same motion, and another number gives another one. In your own clip, `"alive": {"seed": 7}` adds the motion to any keys with both feet planted:

| Field of `alive` | Meaning |
|---|---|
| `seed` | Any whole number |
| `shifts` | Move the weight from leg to leg. Needs at least 9 seconds |
| `sway` | Size beside that of an average person, from 0 to 5. 1 when absent |
| `breaths_per_min` | A usual rate for the size of the body when absent. 0 holds the breath |

A pose can hold a breath of its own: `breath_l` is the air above the resting level in litres.

## Where the motion comes from

**Sway.** A body that stands is a pendulum on its ankles. Muscles hold it up, but they answer about 0.15 seconds late, so it never comes to rest. We fitted this pendulum, with slow noise to disturb it, to [force plate records](https://physionet.org/content/hbedb/1.0.0/) by [Santos and Duarte, 2016](https://doi.org/10.7717/peerj.2648): 141 trials of 47 healthy young adults who looked ahead and stood as still as they could on firm ground. Every person gets the sway of these adults, whatever their age. In slow sway the body leans as one piece about the ankles. Above 1 Hz the hips turn the trunk against the legs, as [Creath and others, 2005](https://doi.org/10.1016/j.neulet.2004.11.071) found. Sideways the trunk stays upright, which is our simplification.

**Breath.** Rate and depth follow 83 seated adults of [Mendes and others, 2020](https://doi.org/10.1016/j.bjpt.2019.02.007): 15.7 breaths a minute and 0.84 l in men, 16.7 and 0.53 l in women, with 41% of each breath going in. We take 16 breaths a minute at 70 kg and 9 ml per kilogram, count nobody above a body mass index of 22, and let the rate fall with the fourth root of the mass. The ribs take 65% of the air. They took 59% in the seated men and 63% in the seated women, and [take more when standing](https://doi.org/10.1164/ajrccm.151.2.7842198). They rise and come forward, their sides open a little and the belly only comes forward, as [De Groote and others, 1997](https://doi.org/10.1152/jappl.1997.83.5.1531) measured with markers. The shoulders ride up on them by about 2 mm, which is our choice.

**Moving the weight.** People who may stand as they like [change their stand about twice a minute](https://doi.org/10.1080/00140130050174491), and mostly [come back](https://doi.org/10.1123/mcj.3.1.12). `wait` goes to one leg and back twice a minute. How far the weight goes, how fast, and that the free hip drops by up to 6° are our choices.

We read only the abstracts of these studies, except Santos and Duarte and Mendes and others.

The solver then turns both legs so that the feet stay put and the centre of mass goes where the sway wants it.

## Check it

```bash
python3 scripts/check_standing.py target/release/people out/standing
```

The script makes both motions for four adults from 48 to 110 kg and measures them like the records of the people. On 22 December 2026 it found no fault. The path of the pressure below the feet:

| | Four adults here | Middle half of the 141 trials |
|---|---:|---:|
| Forward and back, standard deviation | 3.0 mm | 2.5 to 4.3 mm |
| Sideways, standard deviation | 1.8 mm | 1.6 to 3.0 mm |
| Mean speed | 8.0 to 9.0 mm/s | 5.7 to 9.6 mm/s |
| Area of the 95% ellipse | 96 to 104 mm² | 77 to 201 mm² |

How fast the sway changes, measured by four frequencies, lies within the middle 95% of the trials. In the exported files, the trunk grows by 98.9 to 100.3% of the air of each breath, and the soles move by at most 0.0001 mm. Where the clip starts again, the skin changes speed by at most 1.3 times as much as between typical frames. `wait` puts between 0 and 12% of the weight on the freer foot at the furthest point, and the centre of pressure stays at least 38 mm inside the feet in `stand`. The script has to refuse a frozen stand, one with twice the sway and a clip that lost its last tenth, and does.

It also films `wait` for each adult in the studio, 30 s at 20 frames per second, and saves it as `NAME-beside-frozen.mp4` in three panels: the film, its first frame held still, and the difference of the two brightened four times. Breath and sway show as a thin outline in the third panel, and a shift of weight as a second body beside the first. The run fails when node, the studio or ffmpeg cannot make it.

The same script measures the records of the people again. `DATA` holds `BDSinfo.txt` and the `.hea` and `.dat` files of the 141 trials:

```bash
python3 scripts/check_standing.py --people DATA
```

## How much of the volume comes from the shoulders?

On the same standing skeleton, measure the volume twice. Read the complete
animation first. Then set only the `Ribs` and `Belly` weights to zero in
memory, keeping every joint transform. The difference gives the volume
added by trunk inflation. Comparing the second reading with the resting
pose shows how much volume the moving shoulders alone add to the surface.

```bash
python3 scripts/check_breath.py target/release/people out/breath
python3 -m unittest discover -s scripts -p test_breath.py
```

This test reads back six synthetic GLBs. Each has a two-second breath,
including seven nonzero samples. Both shoulders must rise. The trunk
gain must be within 5% of the requested litres, and the shoulder contribution
must stay below 10% in magnitude. These are checks on this animation.
An increase in enclosed mesh volume does not measure a person's lung function.

The two errors can cancel. In the original body/12 readback, the 34-year-old
man's half-litre breath added 59.5 mL through shoulder motion alone. The
120 kg example added 81.3 mL. `report.json` records both contributions,
the two shoulder displacements, the time of each sample, the model and
artifact hashes, and any failed checks.

In body/13 a quiet breath raises the shoulder by 2 mm at 1.8 m stature.
The angle depends on the span of the collarbone transform. For a deeper
breath the rise approaches twice the quiet rise. The requested litres
still drive trunk inflation directly. In the same half-litre trials,
shoulder motion added 36.6 mL and 41.8 mL respectively. Across all 42
nonzero samples it contributed at most 8.39% of the requested volume.
The largest error from trunk inflation alone was 1.36%.

## What is missing

The arms hang still. Clothes and hair do not feel the motion. Age, illness, tiredness and closed eyes change how people sway, and none of that is here.
