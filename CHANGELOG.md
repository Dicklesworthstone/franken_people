# Changelog

This file records what FrankenPeople can do, when it landed and where to find the evidence. It is written for people and coding agents who need to get oriented without reading every diff.

Scope window: project inception on 2026-12-20 through commit [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) on 2026-12-20.

**Read this first.** The first commit holds the whole initial implementation, so Git has no step-by-step history before it. The sections below were rebuilt from the source tree, the checked-in [issue tracker](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl) and its closing notes, and the [design plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md). Dates are US Eastern. Tracker timestamps are UTC, so some read 2026-12-21.

**This prototype has been superseded.** Later on 2026-12-20 the project owner ruled out existing models and textures. FrankenPeople's geometry and materials will be made from scratch, with [Sculta](https://github.com/wrong-nebula/sculta) as the modeling tool. Everything below describes the earlier prototype, which is built on imported Anny, MakeHuman and BodyParts3D data. Its renders, mesh counts and test results say nothing about the replacement.

## Version Timeline

There are no Git tags and no GitHub Releases yet. `0.1.0` is the version in [Cargo.toml](Cargo.toml) and the one `people version` prints.

| Version | Kind | Date | Summary |
|---------|------|------|---------|
| 0.1.0 | Untagged, unreleased | 2026-12-20 | First working prototype on imported body and anatomy data, since superseded: fitted bodies, rig, motion clips, anatomy atlas, mechanics experiments, CLI and Wasm bindings |

---

## 1) From a sentence to a fitted body

A description becomes SI values, a stable ID and then a body whose skin and skeleton come from the same fit. Heights and masses are solved for, and requests the body data cannot represent fail with a reason.

### Delivered capability

- A strict grammar for age, sex, height, mass, body fat and leg proportion in metric or imperial units, plus typed flags and JSON. All three routes give the same ID for the same person.
- Height lookup from WHO tables for ages 24 to 60 months. An explicit height always wins, and other ages must supply one.
- A checked-in CC0 body basis with 13,718 vertices, 27,420 triangles and 163 joints. Its full SHA-256 is checked before use, and corrupted or truncated copies are rejected.
- Fitting across age, sex, muscle, weight, leg length and nine local shape controls. Reports carry residuals and the assumptions used.
- Four synthetic examples: a man of 34, a woman of 26, a boy of 8 and a girl of 3½.

### Closed workstreams

- [`fp-tzk`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L63) A01: safe Rust workspace beside its two sibling libraries
- [`fp-dk3`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L33) A02: description parser with SI and imperial inputs
- [`fp-42w`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L11) A03: preschool reference height
- [`fp-tvu`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L62) A04: body basis with a full-file check
- [`fp-xuh`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L70) A05: body shape and rig fitted together, with residuals

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`fp-core/src/description.rs`](crates/fp-core/src/description.rs), [`fp-core/src/height.rs`](crates/fp-core/src/height.rs) and [`tests/fit.rs`](crates/franken-people/tests/fit.rs).

---

## 2) Rig, poses, motion and export

The rig has 68 named controls with signs and limits. Values outside a limit are refused before any geometry is written.

### Delivered capability

- Ten preset poses, per-joint edits and eight authored motion clips, plus custom keyframe clips in JSON.
- Sampling that keeps every key and both endpoints, eases between keys and reports peak joint rates and foot drift.
- Skinned glTF 2.0 with four or nine weights per vertex, static OBJ, and JSON that reopens as an editable subject.
- Hair from CC0 MakeHuman assets, plus a practice suit and skin tones, as display layers. They do not affect the fit.

### Still open

- The code works, but the matching workstreams are not closed. [`fp-l2e`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L48) (B01, joint limits) was in progress at this commit.
- **Known defect:** in the `plie` clip both feet slide about 6 cm outward and back, tracked as `fp-lup` in the [current tracker](.beads/issues.jsonl). The other seven clips report no foot movement beyond rounding.
- Clips are kinematic. Balance, torque and contact with objects are not solved.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`franken-people/src/rig.rs`](crates/franken-people/src/rig.rs) and [`scripts/check_squat.py`](scripts/check_squat.py), an independent reader for exported squats.

---

## 3) Anatomy atlas and knee study

BodyParts3D 4.0 is packed into one offline file and approximately registered to each fitted body.

### Delivered capability

- 2,234 addressable meshes and 2,905 concept groups across 12 layers, searchable by name, group or ID.
- Export in the original atlas pose, or on a posed or animated rig, with the required credit embedded in the file.
- A check of how many vertices of each part fall outside the fitted skin.
- A two-sided [knee study](studies/README.md) built with Sculta from atlas bones and muscles plus hand-drawn soft tissue.

### Still open

- Registration is uncalibrated. The [reference notes](docs/references.md) report exposed vertices for three of the four example bodies and for one squat, and name the ribs, temples, heel and kneecap as needing work.
- Transfers to children have no pediatric validation.
- No C-series anatomy workstream was closed at this commit.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`assets/README.md`](assets/README.md) for sources and credits, then [`scripts/check_registration.mjs`](scripts/check_registration.mjs).

---

## 4) Mechanics experiments

These are separate calculations with stated assumptions. None of them drives the motion clips, and none predicts injury.

### Delivered capability

- Layered fingertip contact through FrankenSim, with delayed strain, pressure and force. Indentation past the thickness of the pad is refused.
- A lung and lip airflow example that closes its air-volume budget to under 1e-9 L and reports when the reserve runs out.
- A one-dimensional cabin pulse on one belt, with impulse and energy residuals. Bruise and fracture always report `unknown`.

### Closed workstreams

- [`fp-ian`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L44) D06: layered pad contact
- [`fp-cw6`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L29) D07: lip and lung airflow with volume accounting
- [`fp-vn1`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L64) D09: bounded restraint pulse with load history
- [`fp-c8b`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L26) Decision on where fitting, rig and physics are each authoritative, backed by the [reasoning report](MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md)

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation, in the [`franken-people`](crates/franken-people) crate.

---

## 5) Command line, local records and WebAssembly

### Delivered capability

- The `people` command, with JSON output, recovery hints on errors, JSON Pointer selection, dry runs and documented exit codes.
- `capabilities`, `robot-docs`, `schema` and `doctor` so an agent can discover and check the tool without outside documentation.
- File publication that is staged, synced and never replaces an existing path.
- An optional local FrankenSQLite store for normalized requests. It is unencrypted.
- Wasm bindings for browsers and Node that use the same fitting code.

### Still open

- [`fp-5s3`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L14) (E06, stable agent interface) was in progress at this commit, so the JSON shape may still change.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`fp-cli/src/args.rs`](crates/fp-cli/src/args.rs) and [`scripts/accept.py`](scripts/accept.py), which drives the real binary through 93 logged invocations.

---

## Notes for Agents

- Tracker state at `2e0b686` was 9 closed, 4 in progress and 58 open. Read the current [`.beads/issues.jsonl`](.beads/issues.jsonl) for later changes.
- Codes such as A05 and D09 match headings in the [design plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md). Each heading gives the acceptance evidence required to close it.
- A capability listed here exists in the code. Only the closed workstreams have met their written acceptance evidence.
- When a version is tagged, add it to the timeline and say whether it is a tag or a GitHub Release.
