# FrankenPeople

<div align="center">

[![Status](https://img.shields.io/badge/status-working%20prototype-c7892a)](#status)
[![Core](https://img.shields.io/badge/core-safe%20Rust%20%2F%20Wasm-b7410e)](#architecture)
[![Unsafe](https://img.shields.io/badge/unsafe-forbidden-success)](Cargo.toml)
[![Network](https://img.shields.io/badge/runtime%20network-none-0969da)](#privacy)
[![License](https://img.shields.io/badge/license-MIT%20%2B%20AI%20rider-yellow)](LICENSE)

</div>

**FrankenPeople turns a one-line description of a person into a fitted 3D body, an editable rig and a motion you can inspect.**

![Four fitted people at the same scale and a side view of the adult squat](docs/images/four-subjects.png)

*Exported GLBs rendered in Blender. Left to right: adult man, adult woman, boy, preschool girl, and the adult man at the bottom of a squat.*

```bash
people create "34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs" -o adult.glb
people animate --example child --motion squat -o squat.glb
```

There is no installer or prebuilt binary yet. [Build it from source](#installation) with three `git clone` commands and one `cargo build`.

---

## TL;DR

**The problem.** Garment, kitchen, vehicle and instrument simulations each need a person in them. When every project keeps its own body, the limb lengths, joint axes and units drift apart, and nobody can say which wrist is the right one. The usual human models also expect a Python or Blender session, and some are licensed for non-commercial research only.

**The solution.** One Rust library owns the person. You describe someone in a sentence, flags or JSON, and the surface, skeleton, landmarks, motion clips and anatomy all come from the same fit. The `people` command runs offline and prints JSON that an agent can act on.

| What you get | Example |
|---|---|
| A strict English and metric parser | `"3.5y girl 37.5lb normal height"` works. `"3y girl 16kg blue"` fails and gives the position of the bad token. |
| A fit you can check | Every report gives height error, mass error, leg length and the assumptions behind them. |
| A rig other tools can load | Skinned glTF 2.0 with 163 named joints, inverse binds, materials and optional animation. |
| Poses with limits | `--set left.knee=-10` exits with code 3 and writes nothing. |
| Addressable anatomy | 2,234 BodyParts3D meshes by name, FMA group or ID, as reference geometry or on the fitted rig. |
| Small mechanics experiments | Fingertip pressure, breath volume and a one-dimensional restraint pulse. |
| Reproducible files | The same request on the same build produced byte-identical GLBs. |

## Quick example

```console
$ people inspect "3.5 year old girl weighing 37.5 pounds and normal height"
fp1_73a469ac9fbbeb5a556e178a2a5f6b28eefe409aa2a53a8ff39d1c0815f8f772
Height 99.04 cm    Mass proxy 17.010 kg    Leg length 47.4 cm
13718 vertices    27420 triangles    163 rig joints
Assumptions    ["uniform_density_mass_proxy","artistic_shape_prior","estimated_hip_centers",
                "developmental_anatomy_unvalidated","transverse_correction_changes_breadth_and_reach"]

$ people inspect --example adult --select /fit/leg_length_m
0.9419998797167373

$ people pose --example adult --preset seated --set left.knee=95 -o seated.glb
$ people animate --example adult --motion squat --fps 24 --seconds 2.5 -o squat.glb
$ people anatomy --example adult --layer bone --overlay -o skeleton.glb
$ people parse "26y woman 165cm 60kg" --json | people create --input - -o woman.json

$ people pose --example adult --set left.knee=-10 --json
{"error":{"code":"joint_limit","hint":"Try --set left.knee=0 or inspect people limits --json.",
 "message":"left.knee must be within 0..=130 degrees"},"exit":3,"ok":false,"schema":"frankenpeople.cli/1"}
```

Output is wrapped here for width. The CLI prints each JSON envelope on one line.

## Status

Version 0.1.0 is a working prototype. The [changelog](CHANGELOG.md) records what has landed.

| Question | Answer |
|---|---|
| Can it make people of different ages and sizes? | Yes, for ages 2 to 110. The four built-in subjects are a man of 34, a woman of 26, a boy of 8 and a girl of 3½. |
| Are they rigged? | Yes. Each body has 13,718 vertices, 27,420 triangles, 163 joints and up to nine skin influences per vertex. |
| Does 12% body fat mean the tissue distribution is known? | No. It sets a composition budget and nudges the shape prior. Mass is surface volume times an assumed density of 980 kg/m³. |
| Is the anatomy accurate for this person? | No. One adult atlas is approximately registered to each body. Errors remain around the ribs, heel and kneecap, and child transfers have no pediatric validation. |
| Do the motions obey physics? | No. The eight clips are authored kinematics. Balance, torque and object contact are not solved. |
| Can it say whether someone would be hurt? | **No.** Bruise and fracture always report `unknown`. Do not use it for safety, diagnosis or clinical decisions. |

The [design and qualification plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md) lists the open work. The [reference notes](docs/references.md) say what each photo, video, table and anatomy text actually supports.

## Design principles

**One person, many representations.** A subject is fitted once. Skin, joints, landmarks and anatomy bindings all read that fit, so longer legs move the knee, the skin and the femur together. Poses are tagged with the body they came from, and using one on another body is an error.

**No silent guesses.** Quantities need units, unknown words are rejected, and a missing height is filled only from the WHO table for ages 2 to 5. The output names that source. A 13-year-old with "normal height" gets an error asking for a number.

**Refuse before writing.** Limits are checked before geometry is generated. New files are staged, synced and published without replacing anything already at that path.

**Unknown stays unknown.** Requested, inferred and simulated values are labeled separately. A fingertip pressed past the thickness of its pad returns `outside_model`, because the model has no finite pressure there.

**The same kernels everywhere.** The CLI, Rust library and Wasm module share one numerical core. It is synchronous and never reads a clock.

## How it compares

| | FrankenPeople | [Anny](https://github.com/naver/anny) | [MPFB](https://github.com/makehumancommunity/mpfb2) | [SMPL-X](https://github.com/vchoutas/smplx) |
|---|---|---|---|---|
| Form | Rust library, CLI, Wasm | PyTorch model | Blender add-on | PyTorch model |
| Typical input | Sentence, flags or JSON | Phenotype and pose tensors | Controls in Blender | Shape, pose and expression tensors |
| Differentiable | No | Yes | No | Yes |
| Rig | 163 joints | 104 bones by default, 163 in the older default | Blender armatures | 54 joints |
| Terms | [MIT with a rider](LICENSE), data under its own terms | Apache 2.0 code, CC0 MakeHuman data | GPLv3 code, CC0 core assets | Non-commercial research, commercial by request |

FrankenPeople's surface comes from Anny 0.6.1's default data, so the two are related. Choose Anny or SMPL-X to train a network or fit images by gradient descent. Choose MPFB to sculpt a character by hand. Choose FrankenPeople when a program or agent needs a repeatable person with units, limits, provenance and exportable files.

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
git -C frankensim sparse-checkout set crates/fs-biomech

cd franken_people
cargo build --locked --release -p fp-cli
export PATH="$PWD/target/release:$PATH"
people doctor --json
```

### Full sibling checkouts

Use these if you also work on the siblings, or if you want to run `cargo fmt --all`, which reads every crate in them.

```bash
git clone https://github.com/Dicklesworthstone/franken_people
git clone https://github.com/Dicklesworthstone/franken_threed
git clone https://github.com/Dicklesworthstone/frankensim
cd franken_people && cargo build --locked --release -p fp-cli
```

### Browser or Node

```bash
cargo build --locked --release --target wasm32-unknown-unknown -p fp-wasm
wasm-bindgen --target nodejs --out-dir out/js target/wasm32-unknown-unknown/release/fp_wasm.wasm
```

The `wasm-bindgen` CLI must be version 0.2.128. The [build notes](docs/build.md) have a Node example, the sibling revisions used during development and the full list of checks.

`cargo install --git` cannot work while the siblings are path dependencies, and nothing is published on crates.io. The body, hair and anatomy data are checked in, so a build downloads no models.

## Quick start

1. **Describe someone.** `people inspect "26y woman 165cm 60kg"` prints the fit without writing a file.
2. **Save the person.** `people create "26y woman 165cm 60kg" -o woman.json` keeps the request, pose and appearance.
3. **Pose them.** `people pose -i woman.json --preset seated --set right.elbow=70 -o seated.json`
4. **Export.** `people create -i seated.json -o seated.glb` opens in Blender or any glTF 2.0 viewer.
5. **Animate.** `people animate -i woman.json --motion wave --fps 30 -o wave.glb`

Every write needs a fresh path. Add `--dry-run` to compute the result and its SHA-256 without creating the file.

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
| `create` | Fit and export `.glb`, `.obj` or `.json` | `people create --example boy --tone deep --hair coils --suit cobalt -o boy.glb` |
| `pose` | Apply a preset and joint edits | `people pose --example adult --preset a-pose --set elbow=20 -o wearer.obj` |
| `animate` | Sample a named or custom clip | `people animate --example woman --motion violin -o study.glb` |
| `joints` | World positions and rotations of joints | `people joints --example adult --preset squat --name left.ankle` |
| `presets` | List poses, motions and examples | `people presets` |
| `limits` | List all 68 controls with signs and ranges | `people limits --json` |

Choose one subject source per command: a quoted sentence, `--example`, `--input FILE` (`-` for stdin), or typed flags:

```bash
people parse --sex male --age 34 --height "5'11" --weight 185lb --body-fat 12 --legs long --json
```

Poses are `stand`, `a-pose`, `t-pose`, `seated`, `squat`, `reach`, `drive`, `piano`, `violin` and `plie`. Motions are `squat`, `reach`, `wave`, `plie`, `prep`, `piano`, `violin` and `drive`. `--set knee=60` bends both knees and `--set left.knee=60` bends one.

GLB files carry the four strongest skin weights per vertex by default. `--full-weights` writes all nine for viewers that support several joint sets.

### Anatomy and contact

| Command | What it does | Example |
|---|---|---|
| `anatomy` | Search or export atlas meshes | `people anatomy --reference --id FJ3259 -o femur.obj` |
| `probe` | Signed distance from a point to the skin | `people probe --example adult --point 0,-0.3,1.2 --json` |
| `finger` | Layered fingertip pressure and force | `people finger --depth-mm 1 --speed-m-s 0.02` |
| `breathe` | Lung volume over a pressure phrase | `people breathe --json` |
| `pulse` | One-dimensional cabin and belt loads | `people pulse --example adult --delta-v 10 --pulse-ms 120 --history --json` |

The atlas layers are `artery`, `bone`, `cartilage`, `disc`, `ligament`, `muscle`, `nerve`, `skin`, `tendon`, `tooth`, `vein` and `other`. Reports are paged with `--limit` and `--offset`, while exports always contain the whole selection. `--detail --check-vertices 2000` tests how much of each part lies inside the fitted skin.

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
| `version` | Version and wire format | `people version` |

| Exit code | Meaning |
|---:|---|
| 0 | Success |
| 2 | Usage error or invalid input |
| 3 | Joint limit, or a request outside the model |
| 4 | File, asset or database failure |
| 5 | Missing record or existing output path |
| 6 | Cancelled |
| 70 | Internal failure |

## Input files

There is no configuration file and no environment variable to set. Everything lives in the request.

```json
{
  "sex": "female",
  "age_years": 26,
  "height_m": 1.65,
  "mass_kg": 60,
  "legs": "average",
  "body_fat_percent": 24,
  "muscularity": 0.5,
  "build": {"shoulders": 0.2, "arms": -0.1}
}
```

Only `sex`, `age_years` and `mass_kg` are always required. `height_m` becomes required above age 5. `muscularity` runs from 0 to 1 and overrides the heuristic based on body fat. The nine `build` controls (`arms`, `shoulders`, `chest`, `waist`, `hips`, `thigh`, `calf`, `neck`, `torso`) run from -1 to 1. Unknown fields are rejected.

A custom clip is a list of timed poses for `people animate --example adult --clip bend.json -o bend.glb`:

```json
{"keys":[
  {"time_s":0.0,"pose":{"angles_deg":{"left.elbow":10}}},
  {"time_s":0.6,"pose":{"angles_deg":{"left.elbow":85,"left.index":42}}},
  {"time_s":1.2,"pose":{"angles_deg":{"left.elbow":10}}}
]}
```

Each key is a complete pose and unspecified angles are zero. Times start at zero and increase by at least 1 ms. A clip can have 256 keys, 120 seconds and 1,801 samples.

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
 │  basis ──► Body::fit ──► rig ──► pose / clip ──► frames  │
 │  (CC0)     height, mass  163      limits, foot           │
 │            and legs      joints   anchoring              │
 │                │                     │                   │
 │                ├─► atlas transfer ◄──┤                   │
 │                ├─► collider  ◄───────┘                   │
 │                └─► finger, breath and restraint models   │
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
| [franken-people](crates/franken-people) | Fitting, rig, motion, contact, mechanics, atlas and interchange |
| [fp-cli](crates/fp-cli) | The `people` command, file publication and local storage |
| [fp-wasm](crates/fp-wasm) | In-memory bindings for browsers and Node |

[FrankenThreeD](https://github.com/Dicklesworthstone/franken_threed) supplies rotation math. [FrankenSim](https://github.com/Dicklesworthstone/frankensim) supplies the finger, chest and mouth mechanics. The CLI uses [Asupersync](https://github.com/Dicklesworthstone/asupersync) for its request scope and [FrankenSQLite](https://github.com/Dicklesworthstone/frankensqlite) for records.

**How a fit works.** The body basis holds 72 anchor shapes: two sexes, four ages, three muscle levels and three weights. The fit blends across age and muscle, adds the local shape controls, scales to the requested height, then searches the weight axis for the requested mass. A final change in width closes any remaining gap. If that would need a factor outside 0.75 to 1.32, the request fails as `infeasible`.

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

## The knee study

![Four views of a sectioned left knee with bones, muscles, menisci and supporting bands](docs/images/knee.png)

The [knee study](studies/README.md) combines atlas bones and muscles with hand-drawn menisci, ligaments and tendons in [Sculta](https://github.com/wrong-nebula/sculta). It checks the parts for closed, consistently wound geometry and correct left and right placement. The soft-tissue paths are illustrations.

**BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International**. [Source](https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/README_e.html) · [license](https://creativecommons.org/licenses/by/4.0/) · [changes made](assets/README.md)

## Troubleshooting

| Message | Cause and fix |
|---|---|
| `failed to load manifest for dependency f3d-math` | A sibling checkout is missing. Put `franken_threed` and `frankensim` next to `franken_people`, as shown in [Installation](#installation). |
| `The output path already exists [already_exists]` | Files are never replaced. Choose a new `-o` path. |
| `... covers ages 24–60 months [height_required]` | Normal height is known only for ages 2 to 5. Add a height such as `168cm`. |
| `Required transverse scale ... [infeasible]` | The body data cannot reach that height and mass together. Check the units first, then try a less extreme shape. |
| `... must be within ... degrees [joint_limit]` | Run `people limits --json` for the range and sign of that control. |
| `Unexpected word at token N [invalid_description]` | Remove words outside the grammar, or use typed flags. |
| `A field selector cannot accompany publication` | Drop `--select`, or add `--dry-run`. |
| A viewer shows distorted skin after `--full-weights` | It probably reads one joint set. Export without the flag. |

## Limitations

- **Motion is kinematic.** The piano, violin and driving clips have no instrument or vehicle in them. There is no inverse kinematics for reaching a target.
- **The plié slides.** In the adult example both feet drift 6 cm outward by mid-clip and then return, because shifting the pelvis cannot correct two feet moving apart. The drift report says 13 cm because it measures from the neutral stance. The other seven clips report no foot movement beyond rounding.
- **Anatomy is a visual registration.** In a development check of 348,984 bone, tooth and disc vertices, 947 were exposed outside the man's skin and 2,141 outside the woman's. The alignment was adjusted against those same bodies, so this is not an independent validation.
- **Joint limits are authoring policy.** They are conservative choices, and no individual's range of motion follows from them.
- **The restraint model is one point mass on one belt.** It has no head, chest, seat or airbag.
- **Platforms.** It has been run on macOS (Apple silicon) and built and tested on x86-64 Linux. Windows is untested. There is no hosted CI yet.
- **There is no viewer.** Open GLB files in Blender or another glTF tool.

## Privacy

The tool makes no network requests and saves nothing unless you pass `-o` or `--db`. The record store is an ordinary, unencrypted file, created with owner-only permissions on macOS and Linux. Measurements, exported bodies and the stable `fp1_` ID can identify a person, so keep them out of public repositories. All examples here are synthetic.

## FAQ

**Is this a medical or crash-safety tool?** No. It has no injury model and no clinical validation.

**Can I match a specific real person?** Only roughly. Age, sex, height, mass, leg proportion and the shape controls are inputs. Fitting to a tape measure, photos or a scan is planned work.

**Why does the mass match to a fraction of a gram?** The fit solves for it. That figure shows that the solver converged and says nothing about how accurate the assumed density is.

**Does the ID change when I change the pose or clothes?** No. It covers the normalized measurements and the source of the height. The same person in pounds or kilograms gets the same ID.

**Can I use the anatomy commercially?** BodyParts3D is CC BY 4.0, which permits it with credit. Exports embed the credit, but converters can strip metadata. The code itself is covered by the [LICENSE](LICENSE), which includes a rider.

**Why do I need two other repositories?** Rotation math and tissue mechanics are maintained there, so this project does not carry its own copies.

**How do I check a change?** Run the commands in the [build notes](docs/build.md). `python3 scripts/accept.py target/release/people --output out` drives the real binary through 93 logged invocations.

## About Contributions

*About Contributions:* Please don't take this the wrong way, but I do not accept outside contributions for any of my projects. I simply don't have the mental bandwidth to review anything, and it's my name on the thing, so I'm responsible for any problems it causes; thus, the risk-reward is highly asymmetric from my perspective. I'd also have to worry about other "stakeholders," which seems unwise for tools I mostly make for myself for free. Feel free to submit issues, and even PRs if you want to illustrate a proposed fix, but know I won't merge them directly. Instead, I'll have Claude or Codex review submissions via `gh` and independently decide whether and how to address them. Bug reports in particular are welcome. Sorry if this offends, but I want to avoid wasted time and hurt feelings. I understand this isn't in sync with the prevailing open-source ethos that seeks community contributions, but it's the only way I can move at this velocity and keep my sanity.

## License

Original code is under the [MIT License with an OpenAI/Anthropic rider](LICENSE). Third-party model data keeps [its own terms and credits](assets/README.md): the body, hair and material masks derive from CC0 sources, and the anatomical atlas is CC BY 4.0.
