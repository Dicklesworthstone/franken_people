# Changelog

This file records what FrankenPeople can do, when it landed and where to find the evidence. It is written for people and coding agents who need to get oriented without reading every diff.

Scope window: project inception on 2026-12-20 through commit [`c2cbf16`](https://github.com/Dicklesworthstone/franken_people/commit/c2cbf166f5bdec6839298100c53c72fdadf22fb5) on 2026-12-20. Changes since the first experiment are listed first.

**Read this first.** The first commit holds the whole initial implementation, so Git has no step-by-step history before it. The sections below were rebuilt from the source tree, the checked-in [issue tracker](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl) and its closing notes, and the [design plan](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md). Dates are US Eastern. Tracker timestamps are UTC, so some read 2026-12-21.

**This prototype has been superseded.** Later on 2026-12-20 the project owner ruled out existing models and textures. FrankenPeople now builds its own solids using [Sculta](https://github.com/wrong-nebula/sculta) as the modeling tool. Sections 1 to 5 describe the earlier prototype, which is built on imported Anny, MakeHuman and BodyParts3D data. Its renders, mesh counts and test results say nothing about the replacement. Evidence links in those sections are pinned to `2e0b686`, because the files have moved on.

## Version Timeline

There are no Git tags and no GitHub Releases yet. `0.1.0` is the version in [Cargo.toml](Cargo.toml) and the one `people version` prints.

| Version | Kind | Date | Summary |
|---------|------|------|---------|
| 0.1.0 | Untagged, unreleased | 2026-12-20 | First working prototype on imported body and anatomy data, since superseded: fitted bodies, rig, motion clips, anatomy atlas, mechanics experiments, CLI and Wasm bindings |

---

## Since the prototype

The native tool now reads the body/2 surface and anatomy solids. The old geometry, rig arrays, texture masks and study outfit have left the runtime and build inputs. Historical numbers below refer only to the revisions that produced them.

### Delivered capability

- `people measure` reports tape measurements and joint spans of the fitted body, and cuts plane sections through a posed body. The Wasm bindings expose the measurements.
- Native Sculta builds a closed inspection mesh and independently named structures. A 107-joint rest hierarchy and explicit skin fields replace the earlier rig. The [rebuild instructions](assets/README.md) cover both outputs.
- The plié uses a bilateral foot constraint with body-specific hip and ankle angles. Motion reports include displacement from the start as well as displacement from the bind pose.
- A local [FrankenThreeD WebGPU viewer](docs/build.md#viewer) records camera settings, active renderer features and input hashes. Photographic appearance is still under development.
- `people portrait` exports an unfinished head study with procedural skin and eyes. Its data file is missing from Git from `aba23b6` through `96a6401`, so none of those commits compile from a clean clone. [`c2cbf16`](https://github.com/Dicklesworthstone/franken_people/commit/c2cbf166f5bdec6839298100c53c72fdadf22fb5) adds it.
- `people joints --bind` reports the fitted skeleton before any pose, and `neck`, `left.eye` and `right.eye` work as joint names ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).
- Joint-limit errors state the requested angle, the allowed range and, for clips, the key or frame that failed ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).
- A plan and tracker rewritten around original construction, with nine new G-series tasks.

### Reopened workstreams

- [`fp-tvu`](https://github.com/Dicklesworthstone/franken_people/blob/d6269929f633d79e4a94fd55a51f1570cd4797c2/.beads/issues.jsonl) A04 and `fp-xuh` A05, the body surface and the fit. Both were closed on the prototype's evidence, which no longer counts. They were closed again with the Sculta body in [`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f).

### Fixed

- `fp-lup`: the plié no longer slides. Ankles and toe bases stay within 1 mm of their starting positions in all four example bodies ([`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f)).
- The adult example's neck measured 56 cm on the prototype. The new body and a higher cut give 36 cm ([`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f)).
- The collarbones and the top of the neck ended up to 15.6 mm away from the joints they lead to. All 71 shared points now meet in every preset pose ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).
- In custom clips, setting a whole finger in one key and one of its joints in the next no longer makes that joint swing. A finger held still used to move at about 112° per second ([`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4)).

### Representative commits

- [`604d389`](https://github.com/Dicklesworthstone/franken_people/commit/604d3895ea8cdc7e09dfbef30465d014af9f9380) New direction, plan and [consumer handoffs](docs/consumers.md).
- [`1d313f1`](https://github.com/Dicklesworthstone/franken_people/commit/1d313f1e530dfee335e7abc07897ccb151828ed7) Surface measurements and plane sections.
- [`f932ae0`](https://github.com/Dicklesworthstone/franken_people/commit/f932ae0558a431b5b8181f6e5e5811c4adf37203) and [`d626992`](https://github.com/Dicklesworthstone/franken_people/commit/d6269929f633d79e4a94fd55a51f1570cd4797c2) Sculta front end and rest skeleton. The skeleton's skin weights are wrong at this commit: where a table repeats a joint, they do not add up to 1.
- [`3a76903`](https://github.com/Dicklesworthstone/franken_people/commit/3a76903d1cad6dcf039c219678f6a14bfa8c0a0f) The Sculta body, 234 internal structures and the viewer replace the imported data. The body and anatomy files rebuild byte for byte from their recipes.
- [`aba23b6`](https://github.com/Dicklesworthstone/franken_people/commit/aba23b68eb6bd870c8c90741289c3261294f59c3) Head study. It also changes the head recipe without repacking the body, so the body no longer matches its recipe at this commit.
- [`96a6401`](https://github.com/Dicklesworthstone/franken_people/commit/96a64017a519f30ad2d06135b10d84405084d1d4) Connected joints, finger interpolation, clearer limit errors and independent checks of the rig and tape measurements in [`scripts/accept.py`](scripts/accept.py), which now makes 126 logged invocations.
- [`c2cbf16`](https://github.com/Dicklesworthstone/franken_people/commit/c2cbf166f5bdec6839298100c53c72fdadf22fb5) The rebuilt body and the missing head study file. All three packs reproduce byte for byte from their recipes again.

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

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`fp-core/src/description.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/fp-core/src/description.rs), [`fp-core/src/height.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/fp-core/src/height.rs) and [`tests/fit.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/franken-people/tests/fit.rs).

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
- **Known defect, since fixed:** in the `plie` clip both feet slid about 6 cm outward and back, tracked as `fp-lup` in the [current tracker](.beads/issues.jsonl). The other seven clips report no foot movement beyond rounding.
- Clips are kinematic. Balance, torque and contact with objects are not solved.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`franken-people/src/rig.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/franken-people/src/rig.rs) and [`scripts/check_squat.py`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/scripts/check_squat.py), an independent reader for exported squats.

---

## 3) Anatomy atlas and knee study

BodyParts3D 4.0 is packed into one offline file and approximately registered to each fitted body.

### Delivered capability

- 2,234 addressable meshes and 2,905 concept groups across 12 layers, searchable by name, group or ID.
- Export in the original atlas pose, or on a posed or animated rig, with the required credit embedded in the file.
- A check of how many vertices of each part fall outside the fitted skin.
- A two-sided [knee study](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/studies/README.md) built with Sculta from atlas bones and muscles plus hand-drawn soft tissue.

### Still open

- Registration is uncalibrated. The [reference notes](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/docs/references.md) report exposed vertices for three of the four example bodies and for one squat, and name the ribs, temples, heel and kneecap as needing work.
- Transfers to children have no pediatric validation.
- No C-series anatomy workstream was closed at this commit.

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`assets/README.md`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/assets/README.md) for sources and credits, then [`scripts/check_registration.mjs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/scripts/check_registration.mjs).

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
- [`fp-c8b`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/.beads/issues.jsonl#L26) Decision on where fitting, rig and physics are each authoritative, backed by the [reasoning report](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/MODES_OF_REASONING_REPORT_AND_ANALYSIS_OF_PROJECT.md)

### Representative commits

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation, in the [`franken-people`](https://github.com/Dicklesworthstone/franken_people/tree/2e0b686f361b851826b78417398f79798248dc2d/crates/franken-people) crate.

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

- [`2e0b686`](https://github.com/Dicklesworthstone/franken_people/commit/2e0b686f361b851826b78417398f79798248dc2d) Initial implementation. Start with [`fp-cli/src/args.rs`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/crates/fp-cli/src/args.rs) and [`scripts/accept.py`](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/scripts/accept.py), which drives the real binary through 93 logged invocations.

---

## Notes for Agents

- Tracker state at `2e0b686` was 9 closed, 4 in progress and 58 open. Read the current [`.beads/issues.jsonl`](.beads/issues.jsonl) for later changes.
- Codes such as A05 and D09 match headings in the [design plan](https://github.com/Dicklesworthstone/franken_people/blob/2e0b686f361b851826b78417398f79798248dc2d/COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md). Each heading gives the acceptance evidence required to close it. The [current plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md) keeps the codes but has rewritten some entries.
- A capability listed here existed in the code at the commit cited. Only the closed workstreams met their written acceptance evidence. Two of those were later reopened and closed again on new evidence.
- When a version is tagged, add it to the timeline and say whether it is a tag or a GitHub Release.
