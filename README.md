# FrankenPeople

<div align="center">

[![Status](https://img.shields.io/badge/status-working%20prototype-c7892a)](#honest-status)
[![Core](https://img.shields.io/badge/core-safe%20Rust%20%2F%20Wasm-b7410e)](#architecture)
[![Async](https://img.shields.io/badge/async-asupersync-0969da)](#architecture)
[![Storage](https://img.shields.io/badge/local-FrankenSQLite-285e57)](#local-records)
[![License](https://img.shields.io/badge/license-MIT%20%2B%20AI%20rider-yellow)](LICENSE)

</div>

**FrankenPeople turns a description of a person into a fitted body, an editable rig and a motion you can inspect.**

Describe someone once. Ask for the position of their left wrist, bend their knee, export a skinned animation or examine the femur under the same surface. Geometry, joint frames and measurements come from one Rust library. The same person can be a garment wearer, a cook, an instrumentalist or the subject of a mechanics experiment.

![Four fitted examples at the same scale and a side view of the adult squat](docs/images/four-subjects.png)

*Exported GLBs rendered in Blender. Left to right, the adult man, adult woman, boy, preschool girl and adult man at the bottom of a squat. The opaque studio suits and hair are visual layers. The poses use the exported rigs.*

---

## Honest status

| Question | Answer |
|---|---|
| Can it make both example people? | **Yes.** The man resolves to 1.8034 m and 83.91458845 kg. The girl resolves to 17.009713875 kg with a [WHO height prior](docs/references.md) of 0.990448 m at 42 months. Explicit height wins. |
| Are they rigged? | **Yes.** Each fitted base has 13,718 vertices, 27,420 triangles, 163 named rig transforms and up to nine skin influences. The GLB carries a skeleton, inverse bind matrices, materials and optional sampled motion. |
| Does the knee bend backwards? | Negative knee flexion fails before export. There are bilateral controls, combined limits and an editable keyframe format. The bounds are conservative authoring choices. |
| Does it have real anatomy? | The offline [BodyParts3D atlas](assets/README.md) has **2,234 individually addressable mesh elements**. Reference, approximate fit and authored study geometry are distinct. Atlas registration errors remain, including around a bent knee. Child transfers have no pediatric validation. |
| Does 12% body fat mean the tissue distribution is known? | It sets a composition budget and helps choose the shape prior. Surface volume times an assumed density supplies a mass proxy. Actual fat distribution, muscle mass and organ geometry remain uncertain. |
| What drives movement? | The eight named motion clips are kinematic. The contact, airway and restraint examples are separate mechanical calculations. A clip by itself provides no guarantee of balance, actuator feasibility or object interaction. |
| Can it tell whether someone would be hurt in a crash? | **No.** The one-dimensional restraint experiment reports forces, travel, impulse and energy. Bruise and fracture remain `unknown`. Do not use it for safety, diagnosis or clinical decisions. |

The [design and qualification plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md) covers the whole system and its open work. [Reference checks](docs/references.md) explain what the photographs, video, anatomy texts and independent geometry reader actually support.

## Build and run

Use three neighboring checkouts. The body model belongs here. No other human model, local scans, Python environment, database service or download of pretrained weights is required to run it.

```text
projects/
├── franken_people/
├── franken_threed/crates/f3d-math/
└── frankensim/crates/fs-biomech/
```

The workspace pins its Rust toolchain in [rust-toolchain.toml](rust-toolchain.toml). Cargo resolves the named sibling crates by path. See [the dependency notes](docs/build.md) for revision information, host boundaries and checks.

```bash
cargo build --locked --release -p fp-cli
export PATH="$PWD/target/release:$PATH"
people doctor --json
people --robot-triage
```

### Start with a sentence

```bash
people create "34 year old male, height 5'11, weight 185 pounds, 12% body fat, long legs" -o adult.json
people animate -i adult.json --motion squat --fps 24 --seconds 2.5 -o squat.glb
people create "3.5 year old girl weighing 37.5 pounds and normal height" -o child.glb
people create --example woman --tone brown --hair ponytail --suit graphite -o woman.glb
people create --example boy --tone deep --hair coils --suit cobalt -o boy.glb
```

These are synthetic examples. The English grammar understands years, months, metric or imperial height and weight, sex, body fat and leg proportion. Unknown tokens fail. For pipelines, use explicit flags or SI JSON. `--example adult` and `--example child` reproduce the two sentences. Use a fresh output path each time.

```bash
people parse --sex male --age 34 --height "5'11" --weight 185lb --body-fat 12 --legs long --json
people parse "42 months girl 37.5lb" --json | people inspect --input - --json
people inspect -i adult.json --select /fit/leg_length_m
people schema request
people schema pose
people schema clip
```

A minimal request looks like this. All fields in `build` are optional signed morph controls in [−1, 1]. The four base examples are points in the same continuous model.

```json
{
  "sex": "female",
  "age_years": 26,
  "height_m": 1.65,
  "mass_kg": 60,
  "build": {"shoulders": 0.2, "arms": -0.1}
}
```

### Pose and animate

```bash
people presets
people limits --json
people pose -i adult.json --preset seated --set left.knee=95 --set right.elbow=70 -o seated.json
people joints -i seated.json --name left.knee --json
people create -i seated.json -o seated.glb
people pose -i adult.json --preset a-pose -o wearer.obj
people animate --example woman --motion violin -o study.glb
people animate --example adult --motion wave --fps 30 -o wave.json
people animate --example woman --clip wave.json -o another-wave.glb
```

`squat`, `reach`, `wave`, `plie`, `prep`, `piano`, `violin` and `drive` are short movement studies. For a custom sequence, pass a JSON clip to `--clip`. Each key defines a pose. Unspecified angles default to zero. Times must increase from zero. The sampler retains exact keys and both endpoints. Read the drift report when you ask for simultaneous constraints.

```json
{"keys":[
  {"time_s":0.0,"pose":{"angles_deg":{"left.elbow":10}}},
  {"time_s":0.6,"pose":{"angles_deg":{"left.elbow":85,"left.index":42}}},
  {"time_s":1.2,"pose":{"angles_deg":{"left.elbow":10}}}
]}
```

JSON subject and motion files retain the reusable authoring inputs, appearance and model version. OBJ is a single static fitted surface. GLB is a complete rig with the four strongest normalized skin weights by default. Use `--full-weights` for consumers that support multiple sets of joint indices. A renderer that reads only the first set must use the default export.

### Anatomy and contact

```bash
people anatomy --search femur --json
people anatomy --reference --id FJ3259 -o femur.obj
people anatomy --example adult --layer bone,disc,tooth --overlay -o skeleton.glb
people anatomy --example adult --search femur --motion squat --detail --check-vertices 2000 -o femurs.glb
people probe --example adult --point 0,-0.3,1.2 --json
people finger --depth-mm 1 --speed-m-s 0.02 --json
people breathe --json
people pulse --example adult --delta-v 10 --pulse-ms 120 --history --json
```

`anatomy` searches names, concept groups and atomic identifiers. Pagination limits the report. Export includes the full selection. `--reference` preserves the atlas pose, while a subject puts selected parts in a fitted rig. A probe queries the posed triangle surface and reports the closest point, signed distance, face and barycentric coordinates. Use the [Sculta knee study](studies/README.md) to inspect individual structures and laterality in section.

**BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International**. [Data source](https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/README_e.html) · [license](https://creativecommons.org/licenses/by/4.0/) · [changes and complete data credits](assets/README.md).

### Agent interface

- Use `people capabilities --json` for limits and options, `people robot-docs` for workflows and `people VERB --help` for examples. No command prompts for input.
- Supply exactly one subject source. `--input -` reads one JSON value from stdin. `--json` emits one `frankenpeople.cli/1` envelope on stdout on success. Failures put the error object and a recovery hint on stderr.
- `--select` prints just the value at a JSON Pointer relative to `data`. Use it on reads or dry runs. `--dry-run` computes an artifact digest without creating the artifact. A real write refuses to overwrite an existing path.
- Exit 0 means success. Codes 2, 3, 4, 5, 6 and 70 mean input error, model limitation, I/O or data failure, missing object or conflict, cancellation and internal failure respectively.

### Local records

```bash
people save --example adult --db people.db --json
people list --db people.db --json
id=$(people parse --example adult --json | jq -r .data.id)
people load --id "$id" --db people.db --json | people pose -i - --preset seated -o driver.glb
```

The optional FrankenSQLite store holds normalized requests. A subject ID excludes the pose and clothes. Use `-o FILE.json` to preserve those display choices. Measurements, stable IDs and exported geometry may identify people. Keep them private. Local storage is explicit and unencrypted.

## Architecture

| Package | Owns |
|---|---|
| [fp-core](crates/fp-core) | SI normalization, grammar, height provenance, identity and recoverable errors |
| [franken-people](crates/franken-people) | Fitting, rig, motion, contact, mechanics, atlas, geometry and interchange |
| [fp-cli](crates/fp-cli) | The `people` command, Asupersync request context, file publication and local FrankenSQLite |
| [fp-wasm](crates/fp-wasm) | In-memory bindings for browsers and Node using the same fitting code |

Body coordinates are right-handed. +X is the person's left, −Y is forward, +Z is up. Units are metres, seconds, kilograms and newtons. Authoring controls use degrees. glTF positions are mapped to [X, Z, −Y]. FrankenThreeD supplies rotation math. FrankenSim supplies layered finger contact, chest, lung and oral mechanics.

```rust
use franken_people::{Body, Clip, EXAMPLE_ADULT, Pose, Result, Weights, parse};

fn example() -> Result<Vec<u8>> {
    let body = Body::fit(&parse(EXAMPLE_ADULT)?)?;
    let pose = Pose::preset("seated")?;
    let frame = body.pose(&pose)?;
    let knee = frame.landmark(&body, "left.knee")?;
    println!("{:?}", knee.head_m);
    let (samples, _) = Clip::preset("squat", 2.5)?.sample(&body, 24)?;
    body.glb(&samples, Weights::Four)
}
```

## License

The original code is distributed under the [same MIT license with OpenAI/Anthropic rider](LICENSE) as FrankenThreeD. Third-party model data retains [its separate terms and credits](assets/README.md).
