# FrankenPeople

<div align="center">

[![Status](https://img.shields.io/badge/status-under%20construction-c7892a)](#status)
[![Core](https://img.shields.io/badge/core-safe%20Rust%20%2F%20Wasm-b7410e)](#architecture)
[![Unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](Cargo.toml)
[![Network](https://img.shields.io/badge/runtime%20network-none-0969da)](#privacy)
[![License](https://img.shields.io/badge/license-MIT%20%2B%20AI%20rider-yellow)](LICENSE)

</div>

**FrankenPeople builds an articulated person from a description.** The goal is to give a garment maker, a physics engine and a renderer the same person, down to the fingertip that presses a piano key.

```bash
people parse "34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs" --json
people parse "3.5 year old girl weighing 37.5 pounds and normal height" --json
```

## TL;DR

Each body part begins as an original [Sculta](https://github.com/wrong-nebula/sculta) construction. The fit places landmarks, joint axes and internal structures together. Their correspondence and the paths of muscle attachments still need verification. The body has **no outfit**. [FrankenTextiles](https://github.com/Dicklesworthstone/franken_textiles) owns optional clothing. The [garment exchange](docs/consumers.md) remains open.

Builds run without a model repository or texture library. Photographs, video and published measurements provide checks on what we build. There is no photo projection, imported rig or prebuilt character in the design.

## Status

**The current build is an anatomical workbench.** It fits an original, closed [Sculta surface](assets/README.md) to a described person, poses it on a 107-joint rig and exports animated GLBs. The [internal solids](tools/build_atlas.py) share its coordinates. The inspection surface has no clothing, textures or painted details. A [portrait study](docs/portrait.md) has joined ears, procedural skin, eyes, hair, brows, lashes and a mouth with movable lower teeth. `--detail person` joins that head to the posable body in one file. Facial controls can move the eyes, lids, brows and lips. The skin still looks synthetic, and the body has less detail than the head. The demonstration includes three mouth shapes. It cannot speak or match recorded dialogue.

**Photographic appearance and predictive mechanics are open work.** A camera can reveal an incorrect silhouette even when the mesh is closed and every joint obeys its limits. The [design plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md) and [tracker](.beads/issues.jsonl) cover the remaining work. The old prototype used a different body revision. Refit from measurements before reusing a saved subject.

### What the body has and lacks

| | Here now | In part | Missing | See for yourself |
|---|---|---|---|---|
| Appearance | A closed skin for ages 2 to 110. Skin color, eyes, teeth and hair with `--detail person` | The body has less detail than the head, and both still look synthetic. On adults, nipples, areolae and pubic hair are painted on the skin, but its surface has neither the nipple nor the hair standing out. 34 [facial actions](docs/portrait.md#move-the-face), not yet compared with video of a real face | Speech, and the external genitals of adults | `people create --example woman --detail person -o woman.glb --dry-run --json` |
| Anatomy | 178 of an adult's 206 bones: spine, ribs, pelvis, shoulders, all four limbs and the lower jaw, and 4 sesamoids of the thumbs. The other 21 bones of the skull are drawn as 1 piece without seams. 28 teeth, 23 discs and 35 cartilages. 3 respiratory solids: both lungs, and the trachea with its main bronchi | 53 muscles, 10 tendons and 10 ligaments: the diaphragm, and the rest only in the hips and legs. The lungs do not yet fill and empty | The other 7 bones, in the ears and the throat. The other muscles above the hips. The heart and the other organs, vessels and nerves | `people anatomy --layer bone --json` |
| Movement | 107 joints, 82 controls, 10 poses and 12 motions. Hands reach for a target and pinch. People who wait [sway, breathe and shift their weight](docs/standing.md) | As an arm rises, the collarbone lifts in place of the shoulder blade, and further than a real one | Keeping one part of the body out of another. A pose or clip can still make them cross | `people limits --json` |
| Mechanics | Weight and inertia of 15 segments, balance, and the ground force under a motion | Joint moments, which come out well above measured ones [in a walk](#limitations). FrankenSim drives the fingertip and the lip and lung examples. An optional program lets a person [fall, slump or stand](docs/build.md#let-gravity-act) | Muscle forces, flesh that gives way under load, and injury | `people loads --example adult --motion squat --json` |

Leave out `--dry-run` to write the file. A [test](crates/fp-cli/tests/readme.rs) runs these commands and compares the numbers.

### What will count as finished

| What matters | What will count as evidence |
|---|---|
| A person of a given build | Measurements on the finished surface, with errors, uncertainty and age-specific reference ranges |
| Anatomy | Original Sculta sources, identifiable structures, tested attachments, independent section and landmark checks |
| Photorealism | Unedited [FrankenThreeD](https://github.com/Dicklesworthstone/franken_threed) video, close portraits and moving, clothed whole-body comparisons under several lights, including held-out views |
| Motion | A replayable clip with measured support drift, contact timing and joint excursions |
| Loads and injury | Separately calibrated mechanics for each region and endpoint. Bruise and fracture estimates are currently **unknown** |

A finished image must come from the same rig an agent can pose. An untextured anatomical inspection is useful for construction. It does not meet the photographic standard. No clinical, child safety or crash-safety conclusions can be drawn from this project.

## Design principles

**One fit.** Changes to leg proportions must move the knee pivot, femur, insertions, skin and contact surface together. Identical normalized inputs should describe the same subject across Rust, the CLI and Wasm.

**Original construction.** Start with authored sections, curves and solid operations in Sculta. Generate material variation in subject coordinates. Keep live pupils, wet eye surfaces, hairs and facial motion testable under a moving light.

**Agent-readable failures.** Ambiguous units, unreachable poses and incompatible shape revisions must return useful errors and leave outputs untouched. A named growth reference can fill in standing height for ages two to five. It cannot tell us an individual's anatomy.

**Application boundaries.** FrankenPeople owns human form. The [consumer migration plan](docs/consumers.md) tracks instrument, kitchen, vehicle, rendering and garment handoffs. The [changelog](CHANGELOG.md) preserves the history of the first experiment.

## Installation

You need Git and [rustup](https://rustup.rs). The pinned nightly in [rust-toolchain.toml](rust-toolchain.toml) installs itself on first use. Two sibling projects are path dependencies and must sit beside this checkout.

### Small checkout (recommended)

Sparse clones fetch only the sibling crates this project uses, about 40 MB in place of more than 1 GB.

```bash
mkdir franken && cd franken
git clone https://github.com/Dicklesworthstone/franken_people
git clone --depth 1 --filter=blob:none --sparse https://github.com/Dicklesworthstone/franken_threed
git -C franken_threed sparse-checkout set crates/f3d-core crates/f3d-math
git clone --depth 1 --filter=blob:none --sparse https://github.com/Dicklesworthstone/frankensim
git -C frankensim sparse-checkout set crates/fs-biomech data/anatomy/human

cd franken_people
cargo build --locked --release -p fp-cli
export PATH="$PWD/target/release:$PATH"
people doctor --json
```

### Full sibling checkouts

Use these if you also work on the siblings, or if you want to run `cargo fmt --all`, which reads every crate in them.

```bash
mkdir franken && cd franken
git clone https://github.com/Dicklesworthstone/franken_people
git clone https://github.com/Dicklesworthstone/franken_threed
git clone https://github.com/Dicklesworthstone/frankensim
cd franken_people && cargo build --locked --release -p fp-cli
```

### If a sibling has moved on

Cargo does not pin path dependencies, so a later change in a sibling can break the build. These are the public revisions this version was tested with. For the small checkout, run this in the folder that holds all three repositories:

```bash
git -C franken_threed fetch --depth 1 origin 48a9e48c0d648da6a9b9cafa359ff938bfb678fb
git -C franken_threed checkout FETCH_HEAD
git -C frankensim fetch --depth 1 origin 6a5cb443dd503592e322c95e40697cf0634c5a4e
git -C frankensim checkout FETCH_HEAD
```

With full checkouts, skip the `fetch` lines, which would cut off their history, and check out the same two commits directly. The [build notes](docs/build.md) list the other inputs.

### Browser or Node

```bash
cargo build --locked --release --target wasm32-unknown-unknown -p fp-wasm
wasm-bindgen --target nodejs --out-dir out/js target/wasm32-unknown-unknown/release/fp_wasm.wasm
```

The `wasm-bindgen` CLI must be version 0.2.128. The [build notes](docs/build.md) have a Node example, details of the sibling revisions and the full list of checks.

`cargo install --git` cannot work while the siblings are path dependencies, and nothing is published on crates.io. Sculta is a separate authoring tool, and building the `people` command does not need it.

## Quick start

1. **Describe someone.** `people inspect "26y woman 165cm 60kg"` prints the fit without writing a file.
2. **Save the person.** `people create "26y woman 165cm 60kg" -o woman.json` keeps the request, pose and appearance.
3. **Pose them.** `people pose -i woman.json --preset seated --set right.elbow=70 -o seated.json`
4. **Export.** `people create -i seated.json -o seated.glb` opens in Blender or any glTF 2.0 viewer.
5. **Animate.** `people animate -i woman.json --motion walk --fps 30 -o walk.glb`. Add `--detail person` for skin, eyes, teeth and hair.
6. **Reach for something.** `people reach -i woman.json --left 0.2,-0.4,1.1 -o reach.glb` puts the left palm on that point, in metres.
7. **Ask what it takes.** `people loads -i woman.json --motion squat --carry both=10` reports the ground force and joint moments with 10 kg in each hand, 20 kg in all.

To compare builds, try `people create --example muscular -o muscular.glb` and `people portrait --example muscular -o muscular-head.glb`. The [form editor](docs/forms.md) shows two fitted bodies at the same scale and can save an editable request. The [surface study](docs/surface-study.md) lists the exports, cameras and geometry checks needed to review a change.

Every export needs a fresh path. Add `--dry-run` to compute the result and its SHA-256 without creating the file.

Keep `seated.json` to replay the pose and appearance. The local `save` command stores only the normalized request. In [Node](docs/build.md#replay-a-saved-pose), pass the saved pose to the model to keep the 70° elbow angle.

## Command reference

These flags work with every command:

| Flag | Effect |
|---|---|
| `--json` | One `frankenpeople.cli/1` object on stdout. Failures go to stderr with a recovery hint. |
| `--select POINTER` | Print one value by JSON Pointer, relative to `data`. For reads and dry runs. |
| `--dry-run` | Validate and compute without publishing a file or writing a database. |
| `--robot-triage` | Print capabilities and suggested first commands. |

### People and motion

| Command | What it does | Example |
|---|---|---|
| `parse` | Normalize a description to SI units | `people parse "42 months girl 37.5lb" --json` |
| `inspect` | Fit and report | `people inspect --example woman` |
| `create` | Fit and export `.glb`, `.obj` or `.json` | `people create --example boy -o boy.glb` |
| `measure` | Tape measurements, joint spans and plane sections, in metres | `people measure --example woman --section 0,0,1.0 --json` |
| `portrait` | Export the unfinished head study as a GLB | `people portrait --example adult --tone brown --hair coils -o head.glb` |
| `pose` | Apply a preset and joint edits | `people pose --example adult --preset a-pose --set elbow=20 -o wearer.obj` |
| `animate` | Sample a named or custom clip | `people animate --example woman --motion violin -o study.glb` |
| `portrait --express` | Move the face with named actions | `people portrait --example woman --express corner_pull=0.8 --express cheek_raise=0.5 -o smile.glb` |
| `reach` | Put one or both hands on targets, within the joint limits | `people reach --example adult --left 0.2,-0.4,1.2 -o touch.glb` |
| `joints` | World positions and rotations of joints. `--bind` gives the fitted skeleton before posing. | `people joints --example adult --preset squat --name left.ankle` |
| `pose --pinch` | Close a thumb on a finger | `people pose --example adult --pinch right=index -o pinch.glb` |
| `presets` | List poses, motions and examples | `people presets` |
| `limits` | List all 82 controls with signs and ranges | `people limits --json` |

Choose one subject source per command: a quoted sentence, `--example`, `--input FILE` (`-` for stdin), or typed flags:

```bash
people parse --sex male --age 34 --height "5'11" --weight 185lb --body-fat 12 --legs long --json
```

Poses are `stand`, `a-pose`, `t-pose`, `seated`, `squat`, `reach`, `drive`, `piano`, `violin` and `plie`. Motions are `squat`, `walk`, `reach`, `wave`, `plie`, `prep`, `piano`, `violin`, `drive`, `face`, `stand` and `wait`. `--set knee=60` bends both knees and `--set left.knee=60` bends one.

`--pinch right=index` closes the right thumb on the pad of the index finger. The angles are solved for that person's hand, inside the joint limits. The fingers are `index`, `middle`, `ring`, `little` and `key`, which is the thumb side of the bent index finger. Repeat the flag for the other hand. `pose` then reports where the pads touch. With `reach`, `--site pinch` brings that point to the target: `people reach --example woman --pinch right=middle --right=-0.15,-0.42,1.15 --site pinch -o held.glb`.

`--express corner_pull=0.8` pulls both corners of the mouth up and `--express left.lid_close=1` shuts one eye. Strengths run from 0 to 1, and `people limits` lists the actions with their muscles. Only the detailed head shows them, in `portrait` and with `--detail person`. In a clip they go under `"expression"` and blend between keys. `--motion face` plays a blink, a smile, a frown and three shapes of speech. [How it works and what is checked](docs/portrait.md#move-the-face).

`--motion walk` builds a gait for the fitted legs, with heel strike, a planted foot and toe-off. It shifts the pelvis within each stride so the feet can carry the motion. The squat leans at the ankles, hips and spine for the same reason. In your own clip, `"balance": true` does this for any motion with both feet planted. `--speed` sets it in metres per second. On any motion, `--left X,Y,Z` and `--right X,Y,Z` hold the hands still, for example on a rail during a squat.

A foot can slide between planted keys. To check both soles before writing a surface GLB, run `people animate --example adult --motion squat --seconds 2.5 --fps 24 --verify-sole-hold -o squat.glb --json`. At 8 fps this squat fails. The command identifies the interval and leaves the file unwritten. It never increases the rate for you.

The check follows the same vertices on each foot from the first frame through the packed animation. Each point must travel less than 2 mm from its starting position. The lowest point on each foot must stay within 1.5 mm of the floor. See `data.artifact.sole_motion.delivery` or `asset.extras.soleMotion.delivery` for numerical bounds, the playback convention and the time grid. Ordinary exports remain unverified. The result covers these two patches and this player model only. It says nothing about hand holds, changing support, forces or balance.

`--motion stand` adds sway and breathing. `--motion wait` also shifts the weight between the feet. Both motions aim to hold the feet still and loop smoothly. Use `--seed 7` for another sequence. The sway model draws on [measurements of 47 young adults](docs/standing.md) and currently applies that fit at every age. The eyes [jump, hold still and blink](docs/looking.md). Add `--look 3` to use that gaze in another motion.

GLB files carry the fitted skeleton. Reader support for multiple weight sets varies. The plié uses bilateral turnout with planted feet. Use `--set knee=48` to set its depth. Fitted leg lengths determine hip and ankle angles. Reports distinguish movement during a clip from displacement relative to the forward-facing bind stance.

`--tone` colors the skin and eyes of a head study or a detailed person. Brown and deep skin come with brown eyes. With lighter skin the eyes differ from face to face. A detailed adult has nails, pale palms and soles, redder skin over the joints, and veins, creases, moles and freckles that differ from person to person. Adults also have nipples, areolae and pubic hair. `--adult hidden` leaves plain skin there where a picture needs it. `--hair` grows hair, brows and lashes on either. Below the neck, people under 18 keep the matte inspection surface. `auto` gives men a crop and everyone else a bob. The other styles are `crop`, `bob`, `ponytail`, `coils` and `none`. Hair greys with age, and men's temples recede. Give `portrait` a `--motion` or `--clip` and the head moves. A bob or ponytail then lags behind, swings past and settles. In a fixed pose it hangs by its weight. Try `people portrait --example woman --hair ponytail --motion walk -o moving.glb`. Other exports record the choice in their metadata only.

### Forces and balance

| Command | What it does | Example |
|---|---|---|
| `mass` | Mass, centre and inertia of 15 body segments | `people mass --example adult --segment left.foot=0.9 --json` |
| `balance` | Centre of mass against the skin that touches the ground | `people balance --example adult --preset squat --json` |
| `muscles` | Lines of pull, moment arms, fibre lengths and greatest force of 26 muscles per leg | `people muscles --example adult --set knee=60 --json` |
| `strength` | Greatest joint torque by angle, speed, age, sex and size | `people strength --example adult --action knee_extension --speed 0,60,120 --json` |
| `loads` | Ground force, centre of pressure, friction and joint moments that a clip needs | `people loads --example adult --motion squat --carry left=8 --json` |

Coordinates are in metres: +X is the person's left, −Y is forward and +Z is up. The ground is z = 0. Write a negative first coordinate with an equals sign, as in `--right=-0.2,-0.4,1.1`.

`reach` moves the arms first and brings in the trunk when an arm is too short. A target out of range is an error that names the closest point. `--nearest` accepts that point. The solver does not stop a hand from passing through the body.

The ankles stay planted, so bent knees alone push the shins through the floor. `pose` and `balance` report that depth as `ground_penetration_m`. `balanced` is always false when it exceeds 6 mm.

`muscles` scales [published measurements](docs/muscles.md) to the body and marks what is missing. Its joint moments are averages at full effort. Bending the hip comes out too weak, because psoas and iliacus are not drawn.

`strength` comes from [tests of living people](docs/strength.md) instead. It refuses ages that nobody tested, and each torque names its source, its spread and what it assumes. Neither command says whether a load is safe.

`loads` works backwards from the motion, so it says what the motion would require. It cannot say whether someone is strong enough. When both feet are down, it splits the load by a simple lever rule. `--history` lists the push on each foot like a force plate would, with its point and its twist about the vertical. FrankenSim finds [the same joint moments](docs/build.md#frankensim-solver-bridge). `--against gait` puts a walk over the [walking of 42 adults](docs/gait.md) and says which curves agree. Look at `unsupported_samples` first: those moments need a contact such as a seat or a rail.

Each joint's `time_s` identifies one sample with the largest moment. A symmetric squat can have nearly equal peaks on the way down and up. Small numerical differences between native and Wasm calculations can change which time is reported.

### Anatomy and contact

| Command | What it does | Example |
|---|---|---|
| `anatomy` | Search original parts by layer, group, name or stable ID | `people anatomy --reference --id FEMUR_L -o femur.obj` |
| `probe` | Signed distance from a point to the skin | `people probe --example adult --point 0,-0.3,1.2 --json` |
| [`sites`](docs/sites.md) | Follow the same skin triangle and weights through a motion | `people sites --example adult --sites <saved.json> --motion walk --seconds 1 --fps 8 --json` |
| `finger` | Layered fingertip pressure and force | `people finger --depth-mm 1 --speed-m-s 0.02` |
| `breathe` | Lung volume over a pressure phrase | `people breathe --json` |
| `pulse` | One-dimensional cabin and belt loads | `people pulse --example adult --delta-v 10 --pulse-ms 120 --history --json` |

When the fingers close, the skin nearest a fixed point can change from one finger to another. [Capture a fingertip once](docs/sites.md#try-it-on-a-fingertip) to follow its position, normal and velocity. A refit invalidates the saved address. The detailed person reports missing coverage where the portrait replaces the original head.

### Local records and discovery

| Command | What it does | Example |
|---|---|---|
| `save` | Store a normalized request | `people save --example adult --db people.db` |
| `list` | List stored IDs | `people list --db people.db` |
| `load` | Read and verify one record | `people load --db people.db --id fp1_... --json` |
| `capabilities` | Commands, bounds, formats and exit codes | `people capabilities --json` |
| `robot-docs` | Workflows for agents | `people robot-docs` |
| `schema` | JSON Schema for `request`, `pose` or `clip` | `people schema clip` |
| `doctor` | Check the embedded body data and fit two examples | `people doctor --json` |
| `version` | Version, commit it was built from, digests of the assets | `people version` |

| Exit code | Meaning |
|---:|---|
| 0 | Success |
| 2 | Usage error or invalid input |
| 3 | Joint limit, or a request outside the model |
| 4 | File, asset or database failure |
| 5 | Missing record or existing output path |
| 6 | Cancelled |
| 70 | Internal failure |

An ID identifies the normalized request and the source of its height. The nine build controls treat `-0.0` and `0.0` alike and keep distinct nonzero values. For a missing height, the age must be within the reference range of 2 through 5 years **before** rounding. The height calculation then uses the age stored in the normalized request. Supplying the same height explicitly produces a different ID.

`load` verifies the original row without changing it. If an older spelling of zero has a verified key of its own, the JSON result includes that key in `stored_id` and the current ID in `id`. A later `save` uses the current ID. If an old height depended on age digits that were never stored, the key may be impossible to verify. In that case `load` reports `corrupt_record`. Keep the original database and recover the request from a trusted source before saving it to a new store.

## Input files

There is no configuration file and no environment variable to set. Everything lives in the request.

Pass the original UTF-8 JSON to `--input`, the WebAssembly binding or Rust’s `Document::from_json`. Inputs are limited to 1 MiB. Repeated field names are rejected at every level, including different escapes for the same name. `Document::decode` accepts a parsed value where duplicate keys may already have been lost. A raw SI request needs no model or basis fields. When reusing a saved result, every supplied request, ID, model and basis digest must agree.

```json
{
  "sex": "female",
  "age_years": 26,
  "height_m": 1.65,
  "mass_kg": 60,
  "legs": "average",
  "body_fat_percent": 24,
  "muscularity": 0.5,
  "build": {"shoulders": 0.2, "arms": -0.1},
  "face": 7
}
```

Only `sex`, `age_years` and `mass_kg` are always required. `height_m` becomes required above age 5. Accepted ranges are 2 to 110 years, 5 to 350 kg and 0.55 to 2.65 m, although some combinations inside them are still infeasible. `muscularity` runs from 0 to 1. The default is 0.5. If you supply body fat, the adult shape and muscle estimates fade in between 18 and 21. This is an artist control with no effect on a child’s shape. The nine `build` controls (`arms`, `shoulders`, `chest`, `waist`, `hips`, `thigh`, `calf`, `neck`, `torso`) run from -1 to 1. Unknown fields are rejected.

`face` is a whole-number seed. The same inputs and model give the same face. With `0` there is no random variation. For adults the fit uses [surveyed head dimensions](docs/references.md#size-of-the-head-and-face) and their correlations. Smaller features such as the folds of the ears also vary. Most of those spreads are estimates. The adult surveys do not establish children's proportions. Try `people portrait "28y man 178cm 78kg face 7" -o seven.glb`.

A custom clip is a list of timed poses. Save this as `bend.json`:

```json
{"keys":[
  {"time_s":0.0,"pose":{"angles_deg":{"left.elbow":10}}},
  {"time_s":0.6,"pose":{"angles_deg":{"left.elbow":85,"left.index":42}}},
  {"time_s":1.2,"pose":{"angles_deg":{"left.elbow":10}}}
]}
```

Then run `people animate --example adult --clip bend.json -o bend.glb`.

Add `"easing":"linear"` for dense keys that should not slow down at each one. Add `holds` to keep a hand on a point: `"holds":[{"goals":[{"side":"left","target_m":[0.2,-0.4,1.1]}],"from_s":0.4,"to_s":1.0,"blend_s":0.3}]`.

Each key is a complete pose and unspecified angles are zero. Times start at zero and increase by at least 1 ms. A clip needs 2 to 256 keys and can run for up to 120 seconds and 1,801 samples.

To lay a person on their back, turn the whole body with `{"support":"free","rotation_xyzw":[-0.7071,0,0,0.7071]}`. Then use `translation_m` to set the height.

A `note` beside `keys` can hold up to 2,000 UTF-8 bytes after JSON escape decoding. Saved motions keep the text with the clip. Native and Wasm animations, including moving portraits, carry it in `asset.extras.note`. A player can ignore these fields. Keep the clip and any solver report with the file.

Read `asset.extras.playback` to see which fit and clock produced the delivered frames. Its `source` describes the input motion. A bare clip leaves its origin unknown. Replaying keys on a different person sets `retargeted`, and changing the rate sets `rate_changed`. A replay carries no previous contact measurements, forces or bounds. [See how to inspect a saved motion](docs/build.md#motion-playback).

## Architecture

```text
 sentence / flags / JSON
          │
          ▼
 ┌──────────────────┐   units, grammar, WHO height table,
 │ fp-core          │   identity hash, error codes
 └────────┬─────────┘
          ▼
 ┌──────────────────────────────────────────────────────────┐
 │ franken-people                                           │
 │                                                          │
 │  basis  ─► Body::fit ──► rig ──► pose / clip ──► frames  │
 │  Sculta    height, mass  107      limits, foot           │
 │            and legs      joints   anchoring              │
 │                │                     │                   │
 │                ├─► anatomy atlas ◄───┤                   │
 │                ├─► collider  ◄───────┘                   │
 │                └─► restraint model (uses mass only)      │
 │                                                          │
 │  finger and breath models (separate, no person needed)   │
 └────────┬─────────────────────────────────────┬───────────┘
          ▼                                     ▼
 ┌──────────────────┐                  ┌──────────────────┐
 │ fp-cli: people   │                  │ fp-wasm          │
 │ files, FsQLite   │                  │ browser and Node │
 └────────┬─────────┘                  └────────┬─────────┘
          ▼                                     ▼
   GLB · OBJ · JSON                         GLB · OBJ
```

| Package | Owns |
|---|---|
| [fp-core](crates/fp-core) | Grammar, SI normalization, height provenance, identity and recoverable errors |
| [franken-people](crates/franken-people) | Fitting, rig, motion, contact, mechanics, anatomy and interchange |
| [fp-cli](crates/fp-cli) | The `people` command, file publication and local storage |
| [fp-wasm](crates/fp-wasm) | In-memory bindings for browsers and Node cover bodies, motion, joints, measurements, probes, [material sites](docs/sites.md), anatomy, reach, pinch, mass, balance and loads. Use the CLI for `finger`, `breathe`, `pulse` and local records. |
| [fp-mbd](crates/fp-mbd) | Optional. A fitted person as a 15-link model for FrankenSim's articulated solver, [built on its own](docs/build.md#frankensim-solver-bridge) |

[FrankenThreeD](https://github.com/Dicklesworthstone/franken_threed) supplies rotation math and the [local WebGPU viewer](docs/build.md#viewer). [FrankenSim](https://github.com/Dicklesworthstone/frankensim) supplies the finger, chest and mouth mechanics. The CLI uses [Asupersync](https://github.com/Dicklesworthstone/asupersync) for its request scope and [FrankenSQLite](https://github.com/Dicklesworthstone/frankensqlite) for records.

**Axes and units.** Body space is right-handed and in metres: +X is the person's left, -Y is forward and +Z is up. glTF exports map to `[X, Z, -Y]`. User-facing angles are in degrees.

### Rust

```rust
use franken_people::{Body, Clip, EXAMPLE_ADULT, Pose, Result, Weights, parse};

fn main() -> Result<()> {
    let body = Body::fit(&parse(EXAMPLE_ADULT)?)?;
    let frame = body.pose(&Pose::preset("seated")?)?;
    let knee = frame.landmark(&body, "left.knee")?;
    println!("left knee at {:.3?} m", knee.head_m);

    let (samples, report) = Clip::preset("squat", 2.5)?.sample(&body, 24)?;
    let glb = body.glb(&samples, Weights::Four)?;
    println!("{} frames, {} bytes", report.samples, glb.len());
    Ok(())
}
```

## Troubleshooting

| Message | Cause and fix |
|---|---|
| `failed to load manifest for dependency f3d-math` | A sibling checkout is missing. Put `franken_threed` and `frankensim` next to `franken_people`, as shown in [Installation](#installation). |
| `couldn't find file ... data/anatomy/human/...` | The small FrankenSim checkout lacks its data folder. Run `git -C frankensim sparse-checkout set crates/fs-biomech data/anatomy/human`. |
| `cannot update the lock file ... because --locked was passed` | A sibling's version or dependencies changed. Check out the [tested revisions](#if-a-sibling-has-moved-on). |
| `The output path already exists [already_exists]` | Files are never replaced. Choose a new `-o` path. |
| `... covers ages 24–60 months [height_required]` | Normal height is known only for ages 2 to 5. Add a height such as `168cm`. |
| `Requested volume ... is outside the monotone fit ... [infeasible]` | The body cannot reach that height and mass together. Check the units first, then try a less extreme shape. |
| `... must be within ... degrees [joint_limit]` | Run `people limits --json` for the range and sign of that control. |
| `Unexpected word at token N [invalid_description]` | Remove words outside the grammar, or use typed flags. |
| `A field selector cannot accompany publication` | Drop `--select`, or add `--dry-run`. |
| A viewer shows distorted skin after `--full-weights` | It probably reads one joint set. Export without the flag. |

## Limitations

- **Motion is kinematic.** The piano, violin and driving clips have no instrument or vehicle in them. The walk follows authored foot paths and is not simulated. Only [falls](docs/build.md#let-gravity-act) are. `loads` reports what a motion needs but never changes it. With default settings, the walks of the adult, child and woman examples need the centre of pressure outside the feet in at most 1 of 61 samples, by 1 cm or less. Near the top speed the joint ranges win, and `unsupported_samples` grows. The walk keeps its knees bent: 17° when the heel lands, where [measured people](docs/gait.md) have 1°. That is the likely reason why the joint moments are too high. At a comfortable speed, those of six adults peak at 2.6 to 3.4 N m per kg at the hip and 2.0 to 2.6 at the ankle, against 0.6 and 1.4 in the mean of 38 people. Do not rely on them. Step length and cadence do agree with the people.
- **Segment masses follow the skin.** Density is uniform unless you supply a segment's mass. Against published adult means, the model's thighs are too light and its trunk is too heavy. `people mass --example adult` prints both numbers.
- **Support is prescribed.** The plié solves for bilateral turnout with the feet planted. Drift is measured at the ankle and five toe bases relative to the first sample. These checks do not establish pressure distribution. Use `balance` and `loads` for support and friction demand.
- **Anatomy is under construction.** The [table above](#what-the-body-has-and-lacks) lists the missing parts. The skin folds around the bent hip and knee. The [regression test](crates/franken-people/tests/knees.rs) checks both sides of the registered femur, tibia, fibula and patella on selected poses. The [reference atlas check](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md#evidence-from-this-run) found crossings in 50 pairs of bones before fitting. Vertex containment alone leaves bone separation, tendon paths, attachment sites and contact unverified. Arbitrary joint settings can still make the surface cross itself.
- **Hands close on a point, not around an object.** `--pinch` brings two pads together until 0.05 to 0.15 mm of space is left, so that their triangles do not cross. In the hands of a man, a woman and a child of three the contact lay 4 to 65 degrees from the middle of a pad. If the other fingers are already curled, the little finger touches with its side. Flesh does not flatten where it presses. The thumb's base has two free angles, and its turn about its own length follows from them. Its knuckle does not twist and the little finger's metacarpal does not turn. A thumb curled flat onto the palm crumples the skin between them.
- **Hair moves in bundles.** A ponytail swings as one chain of six joints and a bob in up to 12 sections. The bundles rest against the head, neck and shoulders, but not against each other or clothing. In eight clips of heads that turned or nodded, about 3 in every 100,000 sampled hair points went more than 1 mm into the skin, the deepest by 4 mm. Stiffness and damping were chosen by eye, not measured on real hair. Crops and coils move rigidly with the head. Both `portrait` and `--detail person` can include hair.
- **Tape measurements depend on the chosen plane.** The horizontal neck cut is 38% of the way from the second neck joint to the third, above the shoulder flare. Inspect the exported section before using it to fit a collar. When a level chest tape would take in an arm, `measure` leaves `chest_m` empty and says `chest_includes_arm`.
- **Joint limits are authoring policy.** They are conservative choices, and no individual's range of motion follows from them.
- **The restraint model is one point mass on one belt.** It has no head, chest, seat or airbag.
- **Platforms.** The command line tool has been run on macOS (Apple silicon) and built and tested on x86-64 Linux. Windows is untested. There is no hosted CI yet.
- **The viewer is a developer tool.** It needs Chrome with WebGPU and a full, built FrankenThreeD checkout. See the [build notes](docs/build.md#viewer). Its [photographs](docs/build.md#photographs) and [films](docs/build.md#film) take seconds for each picture. The live view has harder shadows and rougher hair. Exported GLBs also open in Blender.

## Privacy

The tool makes no network requests and saves nothing unless you pass `-o` or `--db`. The record store is an ordinary, unencrypted file, created with owner-only permissions on macOS and Linux. Measurements, exported bodies and the stable `fp1_` ID can identify a person, so keep them out of public repositories. All examples here are synthetic.

## FAQ

**Is this a medical or crash-safety tool?** No. It has no injury model and no clinical validation.

**Can I match a specific real person?** Only roughly. Age, sex, height, mass, leg proportion and the shape controls are inputs. Fitting to tape measurements is planned work.

**Why does the mass match to a fraction of a gram?** The fit solves for it. That figure shows that the solver converged and says nothing about how accurate the assumed density is.

**Does the ID change when I change the pose or clothes?** No. It covers every field of the normalized request, including body fat and shape controls, plus where the height came from. The same person in pounds or kilograms gets the same ID. A height you type and the same height taken from the WHO table give different IDs.

**Why do I need two other repositories?** Rotation math and tissue mechanics are maintained there, so this project does not carry its own copies.

**How do I check a change?** Commit it and run `python3 scripts/check_commit.py`. It tests a clean checkout of the commit ([details](docs/build.md#check-a-commit)). `python3 scripts/accept.py target/release/people --output out` drives the real binary and logs each invocation.

## About Contributions

*About Contributions:* Please don't take this the wrong way, but I do not accept outside contributions for any of my projects. I simply don't have the mental bandwidth to review anything, and it's my name on the thing, so I'm responsible for any problems it causes; thus, the risk-reward is highly asymmetric from my perspective. I'd also have to worry about other "stakeholders," which seems unwise for tools I mostly make for myself for free. Feel free to submit issues, and even PRs if you want to illustrate a proposed fix, but know I won't merge them directly. Instead, I'll have Claude or Codex review submissions via `gh` and independently decide whether and how to address them. Bug reports in particular are welcome. Sorry if this offends, but I want to avoid wasted time and hurt feelings. I understand this isn't in sync with the prevailing open-source ethos that seeks community contributions, but it's the only way I can move at this velocity and keep my sanity.

## License

The code and original Sculta constructions use the [MIT License with an OpenAI/Anthropic rider](LICENSE). See [how the assets are built](assets/README.md). The external Sculta executable has [its own terms](https://github.com/wrong-nebula/sculta).
