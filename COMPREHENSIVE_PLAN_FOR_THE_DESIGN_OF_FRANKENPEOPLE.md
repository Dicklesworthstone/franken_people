# FrankenPeople design and qualification plan

**A subject has one set of measurements and a family of explicitly related representations.** A chef's wrist pose should agree with the sleeve, the knife grip and the collision query, even when the wrist model used to compute force is more detailed than the one used for rendering.

The [README](README.md) describes the running implementation. This plan includes proposed and as yet unqualified work. The [durable issue graph](.beads/issues.jsonl) tracks implementation and verification. Search by code or run `br show ID --json` to see a task with its prerequisites and closure evidence. No task count is a measure of anatomical completeness.

## Ownership and direction

FrankenPeople owns identity, shape, growth priors, joint frames, anatomy, motion, mass distribution, contact sites, surface and evidence for a human. A garment, instrument or vehicle contributes the world geometry, material and controls it owns. A downstream solver can supply richer dynamics, but it must identify the person and return its loads, times and frames. Disallow parallel mutable copies of the body that independently change limb lengths or invert axes.

The previous experiment used external body assets. Its geometry, rig data, renderings and qualification results are retired. The authority for this design is original Sculta construction throughout, including individual internal structures, mechanical contact surfaces, face, hair and eyes. Retain the request parser, SI conventions, tested mathematical operations and interaction libraries where their meaning remains applicable. Verify every dependency on changed geometry again.

<!-- reality:begin -->
## Where the project really stands

**The workbench is real. The shared person is still missing.** A useful test is to follow one fingertip. The rig can reach a point and the surface can report a triangle. A separate pad model can produce a force from a depth. No recorded key yet moves because that fitted pad hit it, with the equal and opposite load returning to the same finger while a separately fitted sleeve follows that arm. A playable piano clip cannot answer that question. **Keep the existing consumers in place.**

Measured 2026-12-23 UTC at `dbc57def1198eba05fd4b8887361a8a623d43e6c`. The scope is the [README](README.md), all the design families below, the [consumer ledger](docs/consumers.md) and the evidence rules in [AGENTS.md](AGENTS.md). Replace this section on the next measurement. Keep failures and earlier measurements with their own source revisions. The previous assessment is in this file at `dbc57de`, with its local logs and images under `out/reality-2026-12-22/`.

**What changed since `5811a1b`.** The saddle thumb and pinch (`5a00307`), adult skin maps (`db52b74`), moving-arm weights (`e2a34f3`), optional falls (`bf6dbc1`), README inventory (`33cd6a2`), chest-tape change (`6a9d5c0`) and fast-check omission notice (`c48c5bd`) are in the tree. The studio now models one reflected bounce. The remaining work is to qualify the delivered paths and join them. Do not re-land old patches or carry an earlier failure forward without replaying it.

### Evidence from this run

**Source and execution.** The four default workspace crates use Rust 2024 with unsafe code forbidden. `fp-mbd` is a separate workspace with its own lock. No release tag was present and the crates disable publication. Neither the package version nor the model family identifies a build. The installed `people` reported `0.1.0` and `frankenpeople.body/6` with body `d21897f24ee2`. Its 71 controls fail the first check of today's `scripts/accept.py`, which requires 79. The checkout's body digest starts `d27ccf1e3696`. The installed binary was left alone.

**Build check.** `cargo fmt --all --check` passed. The managed workspace test, warnings-denied Clippy and combined release/CLI/Wasm requests were refused for worker capacity (exit 103, no command started). This leaves those current results **unverified**. A successful check on a different source tree would not settle L04. The optional solver also needs its own run. Use the [build recipe](docs/build.md) with the tracked locks, both documented public pins and a separate report for any development siblings. The public build request used FrankenThreeD `48a9e48c0d64` and FrankenSim `6a5cb443dd50` as inputs. The development pair was `b45cb6bb5873` and `dd065750a4a7`. Record worker admission separately from payload exit.

**Authored solids.** Two fresh `scripts/rebuild.py` passes submitted the 23 recipe inputs to native Sculta in strict mode with filesystem loads disabled. All three packs and their three receipts matched byte for byte on both passes. `scripts/check_authoring.py` passed six tests. `scripts/check_sections.py` independently recovered 18,432 packed rays across six adult groups per pass, maximum rounding difference 0.00501 mm or less. `scripts/test_sections.py` rejected ten damaged inputs. Neither run exercised a juvenile section family. These comparisons measure reproduction of the authored sections, with no population inference.

**A new counterexample inside the body.** The reference shell had zero nonadjacent triangle pairs in `scripts/mesh_overlap.py`. The packed anatomy had zero such pairs *within* each of its 243 solids. Across solids, **403 of 29,403 unordered pairs had a strict surface crossing**, including 50 of 6,328 bone pairs (26 in the foot and ankle region, 24 between ribs and vertebrae) and 74 of 1,326 muscle pairs. Two independent readers agreed on the pair set. One reader checked an exact interior crossing for every pair. It is possible for the shell and all individual solids to pass while distinct bones occupy the same space. Some soft-tissue crossings may represent intentional attachments. These are reference-space witnesses, without a conclusion about volume, a fitted pose, pressure or injury. M03.2–3 cover interface policy and moving checks.

**How to reproduce the inventory.** This audit adds a [standard-library reader](scripts/check_atlas_pairs.py) and [independent replay](scripts/test_atlas_pairs.py). They operate on the reference coordinates before any fit. If `out/replay` already exists, choose a fresh path throughout. Set `SCULTA` as in the [asset instructions](assets/README.md).

```sh
python3 scripts/rebuild.py out/replay
python3 scripts/check_atlas_pairs.py assets/anatomy.fpsolid
python3 scripts/test_atlas_pairs.py assets/anatomy.fpsolid \
  out/replay/first/anatomy/anatomy.fpsolid \
  out/replay/second/anatomy/anatomy.fpsolid
```

An inventory exit of zero means the search completed. Read `crossing_pairs`. For each ordered witness, `indices` gives the source triangle, its local edge and the opposite triangle, all zero-based. `points_um` contains the two endpoints followed by the three target vertices. The five signed determinants are decimal strings to preserve precision. For example, edge 0 of triangle 10 on `TIBIA_L` crosses triangle 187 of `TALUS_L` at fraction 178658371/188660455 along the edge. Contact confined to a boundary, coplanarity and full containment need separate tests.

For pack `75a5667900e5`, part boxes rejected 28,402 pairs. The search visited 128,239 triangle pairs before first hits or exhaustion. The three inventory reports had identical SHA-256 `dbc8adf92db0b90009c4702470b50fda90978664694684aba927eaf9d4fedd29`. A separate numerical check used Blender 5.3.0 Alpha's `BVHTree.FromPolygons` at zero epsilon on the same coordinates in millimetres. It matched all 403 pairs and their witness faces. No rendering was done in that check. The test pins the sorted pair list's digest `cb28fe1451c1f23995d929fa996b5de834f9cdb3d3b8e84807e737cd07c20746` to this source only and independently solves for each intersection using rational arithmetic. An additional seeded comparison against the rational test agreed on 96,000 synthetic segment cases and 480 mesh pairs (53,520 triangle pairs). The three-pack replay used 6.83 s of user CPU and 149 MB peak resident memory on the audit host. Keep the reference when a new pack changes the findings. Report both sets and review the differences.

**What the camera saw.** Fresh [knee sections](studies/README.md) yielded 22 solids per side. The left front and rear views show the articular pads and the extensor path. The right orbit shows why a rear view alone hides the centre of the joint. In the unpainted authoring shell there is a step below the deltoid and a transverse shelf at the top of each thigh. The profile and rear views of the unpainted head show an abrupt light transition around the ear. These are construction views, before a subject fit. The right knee stayed still during a three-second orbit. All 72 distinct frames decoded at 24 fps. The studio recorded 72 GPU samples with median 1.61 ms and nearest-rank p95 7.12 ms on Metal at 576 × 672. That measures this rigid draw only. `scripts/check_exposure.mjs` passed 24 light checks including reflected light. `scripts/skin_light.py` at 200,000 photons gave spread lengths of 0.511, 0.232 and 0.183 mm against the shader's 0.510, 0.230 and 0.180 mm. All meet the existing 5% test for this homogeneous model. A dressed moving person remains a separate test.

**Historical control, explicitly excluded from current passes.** A second local binary (`48109526cea3`) carried body `d78db9184d9e`, matching the pack at `5811a1b`. Replaying the two README sentences gave 1.8034 m and 83.91458845 kg for the man, 0.990448 m and 17.009713875 kg for the girl. Removing “long legs” reduced measured leg length by 51.06 mm at fixed requested height and mass. In the adult squat, left-sole travel at 8 fps was below 0.0001 mm at keys and **2.929 mm at midpoints**, exceeding the existing 2 mm limit. Travel was 0.338 mm at 24 fps. The child clips passed both rates. The independent interval check rejected one of four exports. `scripts/test_squat.py` rejected 23 planted faults per 24 fps file, checked 360 interior samples per clip and confirmed both original hashes. On five synthetic examples at 24 fps, unsupported samples were 0/305 for squat, 7/305 for walking and 303/305 for walking with a 20 kg left-hand point mass. These artificial loads test the reporter only. A zero exit can contain unsupported motion.

**Fitted counterexample on that historical body.** The anatomy digest matched the current pack. M03.3 gives the export commands. In the `adult` and `woman` examples both standing and squatting, `check_registration.mjs` reported 58,168 tested bone vertices, zero outside the skin and zero ambiguous per GLB. Each standing export retained the same 50 bone pairs as the reference. Each squat retained 48, lost both fibula–talus crossings and added five (both femur–tibia, both femur–hip and C1–C2). **53 distinct bone pairs crossed inside a passing envelope.** Compare all 6,328 pairs in each export. Use exact nanometres for the nine-decimal OBJ and a common power-of-two denominator for the GLB reader’s binary64 first-frame positions after mapping back to body space. The largest corresponding vertex discrepancy across the four OBJ/GLB pairs was below 0.12 µm. Both formats agreed on every strict pair. The independent spatial search on the OBJs matched every witness face pair. No conclusion about present-day posed geometry or motion between these samples follows.

**Even identical counts can conceal different geometry.** In the same historical fits, all 9,360 vertices from the 52 muscles passed the skin check in each pose. Both standing exports had the original 74 strict muscle pairs. Both squats had **92, with only 88 pairs in common**. For example, the adductor longus crossed the sartorius on both sides only in the `adult` squat. The adductor magnus crossed the gluteus maximus on both sides only in the `woman` squat. OBJ, GLB and an independent spatial search agreed. The registration test rejected all 18 damaged copies across the two `adult` poses, including one escaped point per pose. It measures a real property. Deciding which internal surfaces may meet still needs an interface rule.

On the same older body the moving-hand camera test verified all 12 frames and rejected six altered records. In projection the thumb appears to meet the leg near the end. The independent swept-patch check bounded minimum separation over the full walk at 2.850–2.861 mm left and 2.787–2.798 mm right. The 0.8 s film starts at 1 s and misses both reported closest samples. Two additional 15-frame films at 60 Hz included those samples at frame 7. Both frontal views show a narrow gap at the reported samples. A ray from each recorded camera to each closest point on the decoded mesh shows both endpoints in front view. They project 11.86 pixels apart on the left and 11.58 on the right. In the four oblique thumb views at the same instants, one endpoint is hidden in every case. In later frames the silhouettes overlap. A silhouette comparison alone can reverse the verdict. The right view required a local camera-target change, detailed below. Three softbox views of the older moving head showed a comb-like hairline and a fixed stare. Recheck both on the candidate. No blind human judgement, clothing result or live-action match follows from any of these observations.

### Vision checklist

Each row covers the stated outcome only. References name tasks below or in the durable graph. A path like `fp-core/subject.rs` means `crates/fp-core/src/subject.rs`. Bare source names default to `crates/franken-people/src/`. Script and document names can omit their top-level directories. Read the references in the measured revision. C means the gap can invalidate a handoff or the release decision. M means it limits a promised application. After the slash, S is one isolated change, M spans a boundary, L needs several components and XL needs a programme of work or independent data.

Four narrow checks were **WORKING** end to end. **PARTIAL** means code covers only part of the goal (28). **UNPROVEN** means the required exercise lacks current evidence (5). **NOT_STARTED** means no implementation of that particular outcome was found (12). **WRONG_APPROACH** marks a circular dependency for a predictive claim (1). There was no demonstrated **REGRESSED** case against the same qualified baseline and no **STUB** dispatch. Counts group very different obligations. They do not estimate completion or effort.

| # | Testable outcome | Source and existing work | Status | Gap | Evidence and next check |
|---:|---|---|---|---|---|
| 1 | Rebuild original solids | A04 G01 L06 | WORKING | — | `tools/sculpt/engine.py` → `scripts/rebuild.py`, two clean passes. Rebuilding the compiler itself remains L06. |
| 2 | Recover authored adult sections | A05 A06 · docs/forms | WORKING | — | `tools/sculpt/forms.py` and `check_sections.py`, six adult groups and ten rejected damaged controls. |
| 3 | Install and identify this exact build | A01 L01 L02 L04–06 · README Installation | UNPROVEN | C/M | Locks and paths exist. The check script omits slow tests, acceptance and Wasm in fast mode. Record clean and dirty roots, compiler, asset and binary receipts separately. |
| 4 | Resolve one request identically on every boundary | A02 A03 E06 E08 E09 · contract 1 | PARTIAL | C/M | `fp-core/subject.rs:102`, `fp-core/height.rs:31`, `document.rs:74`. Signed zeros, fractional ages and competing fields need M01. |
| 5 | Fit the 34-year-old and move his legs consistently | A05 A07 K02 K03 · README opening | PARTIAL | C/L | `body.rs:86`, `shape.rs:610`, `skeleton.rs:102` solve a volume target and place the rig. Replay the length change, both pivots, inertia, surface and attachments together. |
| 6 | Resolve the 42-month-old and test growth | A03 A09 C14 K01 · docs/growth-study | PARTIAL | C/XL | `fp-core/height.rs:19` interpolates the table. `shape.rs:53` blends proportions. No verified developmental internals or individual prediction interval. |
| 7 | Measure on the actual posed or bind skin | A06 L04 · docs/measurements | PARTIAL | C/M | `measure.rs:340–394`, `girth.rs`, `check_tapes.py`. The independent loop must exclude the arms or report a missing chest tape. Recheck the full grid. |
| 8 | Infer a fit with conflicting tapes and locks | A08 · README FAQ | NOT_STARTED | M/L | No observation optimizer in the request, fit or editor. Recover held-out dimensions and expose an incompatible lock. |
| 9 | Generate calibrated, reproducible populations | A09 A10 K02 K09 K10 | PARTIAL | M/XL | `form.rs`, `face.rs`, `physique.rs` supply conditional controls. Need joint uncertainty, rejection rates, held-out cohorts and independent draws beyond faces. |
| 10 | Pose, preserve side and limit all joints | A07 B01 B02 B05 K03–05 K12 | PARTIAL | C/L | `pose.rs:183`, `rig.rs:209`, `hand.rs`. 107 transforms, 79 controls, ten poses. Coupled stops, speed limits, scapular motion and self-contact remain incomplete. |
| 11 | Reach and oppose a thumb | B04 K05 G06 D08 | PARTIAL | C/L | `reach.rs:814` uses a 0.5 mm target tolerance. `grip.rs:418,458` solves five pinch modes. A skin gap and midpoint do not identify a loaded phalanx or a grasp. |
| 12 | Keep prescribed support through playback | B03 J02 E01 · docs/squat | PARTIAL | C/L | `motion.rs:569` and `gltf/support.rs:99` report samples before rounding. Independently bound delivered intervals and distinguish free motion from promised support (M05). |
| 13 | Walk, carry, recover and run | J03 J05 J06 J09–11 D04 D05 | PARTIAL | C/XL | `walk.rs:500` and `balance.rs` author foot paths. `loads.rs:331` reports their support demands without correcting the motion. Need supported strides, phase data, changing loads, recovery and flight. |
| 14 | Retarget recordings and learn transitions | B06 B07 | NOT_STARTED | M/XL | `Clip::named` and timed key replay supply neither marker retargeting nor a transition policy. Require held-out direction changes and foot/contact residuals. |
| 15 | Search the original reference atlas | C01 C02 · studies/README | WORKING | — | The source catalogue yields 243 labelled solids and both 22-part knee sections. This row covers construction and selection by the study driver only. |
| 16 | Complete the skeleton and articulated interfaces | C02–05 C08 K04 K07 K12 | PARTIAL | C/XL | `tools/sculpt/{axial,pelvis,lower}.py` and `atlas/mod.rs`. 113 of 206 bone entries, 35 cartilages, 23 discs. Missing 93 entries include the skull, shoulder girdles, arms and hands. M03 found 50 bone pairs crossing. Resolve interfaces in M03.2–3. |
| 17 | Place organs, vessels, nerves and compartments | C09–11 C14 C15 | NOT_STARTED | C/XL | No corresponding layers in `assets/anatomy.json`. A breathing calculation does not supply located lungs. Require named boundaries, routes, development and omissions. |
| 18 | Verify registration independently | C01 C16 G09 · contract 3 | PARTIAL | C/L | `atlas/transfer.rs` combines joint binding, attachment interpolation and nearby skin weights. CLI containment examines the first frame. Require withheld landmarks, orientations, swept tests and uncertainty. |
| 19 | Compare against permitted MR measurements | G09 | UNPROVEN | M/M | `mri_geometry.py` passed synthetic grid checks. Recovered the pinned part for `check_mri.py:81–112`. `docs/mri.md` is missing. Match planes in C16 and repeat the independent readings. |
| 20 | Derive relief from the tissues that act on it | C06 C12 C13 K06 K14 J07 J13 J14 | WRONG_APPROACH | C/XL | `shape.rs:224–328` draws relief while `atlas/transfer.rs` can move a muscle from the skin. This cannot independently predict bulging. Use a shared fitted volume and route, then validate a compressed fallback. |
| 21 | Account for segment mass and balance | D01 D04 J01 J02 K02 | PARTIAL | C/L | `mass.rs:466,555` integrates 15 segments and a support hull. `loads.rs:518` discloses a lever split. Test segment fractions, inertia, force and moment residuals with independent data. |
| 22 | Integrate gravity and contacts | D02 D03 J01 J04 J12 · docs/build | PARTIAL | C/XL | `fp-mbd/lib.rs:214`, `fp-mbd/cross.rs:254`, `fp-mbd/fall.rs:815`. Real solver bridge and rigid floor. No general moving-object loop, full ball-joint limits or verified world handoff. |
| 23 | Drive the body with muscle force | C06 C07 D05 J05 J08 J12 | NOT_STARTED | C/XL | 52 hip and leg muscles, ten tendons and ten ligaments are geometry. Need moment arms, activation, finite strength, energy accounting and perturbation recovery. |
| 24 | Run nominal fingertip and airway experiments | D06 D07 C10 F07 | PARTIAL | M/L | `biomechanics.rs:35,143` calls FrankenSim and budgets air. No individual material parameters, attached respiratory volumes or instrument feedback. |
| 25 | Describe restraint demand without overclaiming | D09 D10 · README Limitations | PARTIAL | C/L | `pulse.rs:196–216` returns an energy balance and unknown endpoints for one mass and a belt. Verify a separate articulated seated occupant with local contacts. |
| 26 | Qualify regional injury endpoints | D11–13 C14 · contract 6 | NOT_STARTED | C/XL | No validated bruise or fracture prediction. Require independent region, age, load-path and endpoint evidence. Missing support stays unknown. |
| 27 | Export the moving fit intact | E01 H06 K11 · README Status | PARTIAL | C/L | `gltf.rs`, `portrait/{mod,person}.rs`, `tests/exchange.rs`. Skinning, corrective shapes and detailed head exist. Verify the independent decode at all detail levels and poses, including the seams and material points (M04). |
| 28 | Supply a moving collision surface | E02 D03 K14 · contract 5 | PARTIAL | C/L | `collider.rs:123,247` reports signed distance, triangle, barycentrics and joint. A closest triangle at one instant cannot carry material history, velocity, refit validity or compliance (M04). |
| 29 | View current construction under measured light | H05 H15 · docs/build | WORKING | — | `studio.mjs` rendered fresh source views and an orbit. `check_exposure.mjs` checked the light including the secondary bounce. No skin or timing claim for a posed person. |
| 30 | Scrub motion, layers, sections and fields | E03 E04 L07 | PARTIAL | M/L | `studio.mjs`, `atlas/export.rs`, separate GLBs and cut studies. Need synchronised picking, clipping, errors and field overlays on a full moving fit within GPU limits. |
| 31 | Show a plausible adult surface at every angle | K01 K02 K06 K11 K13 · Status | PARTIAL | M/XL | `tools/sculpt` and `flexion/` cover a subset. Address shoulder, trunk, foot and elbow defects with level cuts and motion. Decide protected scope before any further external anatomy. |
| 32 | Produce distinctive faces over age and build | G02 K09 K10 H17 | PARTIAL | M/XL | `face.rs` has 12 correlated dimensions and ten target measurements. Of 18 additional controls, only two ear dimensions have surveyed spreads. `portrait/pigment.rs` is a colour study. Verify likeness, variation, age and repeatability blind. |
| 33 | Animate expression, eyes, breathing and speech | B08 G03 K08 J09 H10 | PARTIAL | M/XL | `portrait/visage.rs`, `motion.rs` and lid, lip and mouth scripts. Jaw, gaze and a turning head leave blinks, coordinated expression, spontaneous motion and timed speech to demonstrate. |
| 34 | Make hair and skin hold up in motion | G04 G05 G06 H07 H09 H11 H13 | PARTIAL | M/XL | `portrait/{hair,sway,micro,detail}.rs` and `gltf/shading.rs` implement geometry and maps. Need measured wet boundaries, grazing light, strand stability, skin strain, pad close-ups and varied lighting. |
| 35 | Verify the actual renderer and camera path | G07 H01–04 H12 H15 H16 | PARTIAL | C/L | Inspect `studio.mjs`, `check_receipts.mjs` and per-frame GPU flags. Recheck scattering units, shadows, temporal samples and cadence on the detailed export. Separate live draw, accumulation, readback and encoding. |
| 36 | Judge held-out live action and appearance | E05 E11 G08 H08 H14 | NOT_STARTED | C/XL | No completed independent comparison or adjudicated held-out series found. Preregister references, conditions and failures. Run both fixed and event-centred shots (M05). |
| 37 | Discover and correct requests programmatically | E06 L03 L05 · README Command reference | PARTIAL | M/M | `fp-cli/{args,guide,execute,main}.rs`, `tests/readme.rs`. Check real help, schemas, exits, dry runs and revision display. Reconcile hair, face data and Wasm scope with implementation. |
| 38 | Cancel without publishing partial data | E07 · contract 7 | PARTIAL | C/M | `fp-cli/artifact.rs:49` has staging and checkpoints. Check cancellation inside long work, races and disk errors. `fp-mbd/src/main.rs` writes directly to the new target. Include it in failure tests. |
| 39 | Keep synthetic records local and recoverable | E08 · README Privacy | PARTIAL | C/M | `fp-cli/store.rs:37,108,130` uses FrankenSQLite with identity checks. Verify concurrent duplicate saves, corrupt or older rows, permissions and minimal logs. Preserve original records during M01. |
| 40 | Replay the same result in browser and Node | E09 · README Browser or Node | PARTIAL | C/M | `fp-wasm/{lib,mechanics}.rs`, `scripts/web_check.cjs`. Includes reach, pinch, mass, balance and loads. Compare untrusted inputs, notices, parity, size and host cancellation (M01–02). |
| 41 | Pass clean automated acceptance | E10 L01–08 · docs/build | UNPROVEN | C/M | `scripts/accept.py`, `check_commit.py`, `fp-cli/tests/`. Verify the exact tested tree, locks and command list. A stale installed binary failing early leaves later checks unknown. |
| 42 | Meet cold, warm, batch and live budgets | E12 G07 H06.2 · contract 2 | UNPROVEN | M/L | No matching end-to-end distributions on the candidate. Compare time, peak memory, artifact size, error and availability across all four groups and detail levels, including misses. |
| 43 | Succeed from only the binary and examples | E13 · README Quick start | UNPROVEN | M/M | `robot-docs` and recovery hints exist. Run a new operator through JSON, stdin, invalid pose and file conflict. Record first attempts, retries, unexpected writes and redacted replay. |
| 44 | Exchange one contact at one time | F01 D08 · README opening | NOT_STARTED | C/L | No two-party record joining body, key, material site, clock, load, uncertainty and visible result. First cross-boundary experiment in M06. |
| 45 | Cook at a work surface | F02 · docs/consumers | NOT_STARTED | M/XL | Demonstrate human and robot ownership of a tool through grasp, occlusion, food transfer and release at a measured counter. |
| 46 | Enter and drive a cab | F03 D10 | NOT_STARTED | M/XL | The authored driving motion has no cab. Verify seat clearance, wheel and pedal reactions, lever travel and restraint response under motion. |
| 47 | Dance a supported combination | F04 B03 B06 | PARTIAL | M/XL | A timed plié is available in `motion.rs`. Measure turnout, foot roll, phrasing, flight and landing against independent reference and load histories. |
| 48 | Play keys, strings and wind instruments | F05 F06 F07 D06 D07 | NOT_STARTED | M/XL | Keyboard and bow poses and breath examples have no coupled instruments. Check key travel and release, string choice and bow slip, lip pressure, airflow and note timing separately. |
| 49 | Dress, move and undress one wearer | F08 F08.1 E02 | NOT_STARTED | C/XL | No qualified FrankenTextiles return payload here. Verify patch velocities, panel coordinates, pressure, ease and wearer invariance with clothing absent and present. |
| 50 | Migrate consumers with an exit path | F09 F10 · docs/consumers | NOT_STARTED | C/XL | No production cutover established in any of the four consumers. Pin versions, demonstrate replay and rollback per application, then decide retirement separately. |

### Where evidence breaks

**Which commands do real work?** `fp-cli/src/execute.rs:57–334` handles all 27. Discovery and diagnostics (`version`, `capabilities`, `robot-docs`, `doctor`, `schema`, `presets`, `limits`) return implemented data or checks. `discover` and `guide` are aliases. `parse`, `inspect`, `measure`, `anatomy`, `probe` and `joints` query requests and geometry. `create`, `portrait`, `pose`, `animate` and `reach` run fit, motion or export logic. `mass`, `balance`, `loads`, `breathe`, `finger` and `pulse` have distinct numerical models. `save`, `load` and `list` reach the store. Keyword, syntax-tree and call-path inspection found no Rust `todo!`, `unimplemented!`, empty function body or unsafe block. The five explicit panics found were in tests. A real handler can still return a result outside the model's competence. Read the qualifications and the unsupported-sample count even on success.

**One subject can have two IDs.** For a direct `fp_core::Request` with female sex, age `2.00000000046` years, mass 14 kg, inferred height and defaults, compare `r.resolve()?` to `r.resolve()?.request.resolve()?`. Both normalize age to 2.0000000005. The reference uses the incoming age and rounds the two heights to 0.8571530000 and 0.8571530001 m. The serialized identity includes that height. This is an arithmetic reproduction from source. Earlier normalization on the CLI can hide it. Separately, on the installed executable, `build.arms` of 0.0 and −0.0 gave different IDs. A repeated `mass_kg`, two disagreeing request locations and a numeric `data.fit.basis_sha256` were accepted. An old **string** pin was rejected. The current paths convert to `serde_json::Value` before disambiguation, select the first request and ignore a pin of the wrong type in the CLI envelope. Pin the cases on current Rust, CLI and Wasm before changing persisted identities.

**A simulation caveat can disappear.** `fp-mbd/src/clip.rs:400` writes the fall limitation to `Clip.note`. `fp-cli/src/artifact.rs:130` annotates the conventional animated GLB. `fp-wasm/src/lib.rs:137` passes sampled frames to the writer without the clip. The moving portrait in `fp-cli/src/execute.rs:212–260` goes directly to `portrait_glb` and publication. An appearance-study label cannot recover the missing source limitation. Both older binaries rejected `note` as an unknown field on all three CLI paths. The current finding comes from the writer call paths. It still needs an execution on this revision. Replaying a clip on a different fit also needs a clear account of which qualifications survive.

**The patella input is reproducible. The MR comparison is open.** Synthetic, in-memory DICOM arrays exercised four orientations and all six orders of three planes at 2.5 × 0.6 × 1.25 mm spacing. The reader recovered all 24 grids, rejected 144 invalid point indices and refused 18 malformed inputs. Regular subsampling still describes a valid grid, so keep the archive hash and expected slice count checks. The comparison requires a 30,051-byte individual `PATELLA_R` OBJ in metres (`cb9ddf7e797f`). Neither set of 24 rebuilt OBJ files matched. Both `anatomy/knee0.obj` batches contain the right patella but fail that reference check. Use `people anatomy --reference --search PATELLA_R -o FILE.obj --json` on the packed atlas. The older executable reproduced the pinned bytes that `check_mri.py::reference` accepts. All 448 vertices and 892 faces matched the tracked pack and both rebuilds. The script points to `docs/mri.md`, absent here. Even with perfect readings the current whole-solid projection can differ from a slice by 5 mm on C16's synthetic sphere. No medical images were used in these checks. G09 remains unverified.

**Can the original backlog finish the job? No.** The initial `br list --all --limit 0 --json` and export had 202 records, 23 closed, 41 in progress and 138 open. `br ready` returned 35. There were 36 open items without direct unfinished blockers, but G03.2 also had a blocked parent. All 172 coded plan headings had records. Another 24 coded records described finer work. Of 334 explicit blocking links, the transitive paths into F10 covered 158 records, 140 unfinished. **38 of the other 178 unfinished records had no blocking path into retirement.** The 39 parent links group work and give different scheduling results. Some omissions, such as optional tuning, may be reasonable. Others include scattering units, elbow clearance, supported carrying and detail reduction. A passing parent or a related link cannot decide their applicability.

**Unowned obligations at entry (`NO_BEAD`).** Searching descriptions, acceptance criteria, notes and comments as well as titles found broad owners for each family. The missing requirements were narrower. No explicit check required identity to be a fixed point under re-resolution, clip limitations to survive every presentation path, a complete disposition of distinct solid pairs, or the same loaded site to remain identifiable after detail reduction. B03 already tests interpolation. The missing decision is what a user can claim for the **delivered** sampling rate and whether a review actually includes the worst event. F01 and F08 cover separate round trips. They do not require one synchronized, counterfactual key, garment and render trace. F10 needs an explicit accounting for work outside its prerequisites. M01–M07 assign those gaps without starting parallel replacements for the existing solvers.

**What has reached other applications?** In read-only snapshots of FrankenTextiles `594ee941e5`, FrankenSim `dd065750a4`, FrankenThreeD `355a54dc8a` and FrankenRobotics `6d4b51791a`, the thirteen linked records were nine open, three deferred and one blocked. A search for the project and crate names in tracked Rust, manifests, Python and JS/TS found no named consumer integration there. Names alone would miss generic GLB loaders. The actual studio exercise proves a renderer path. It supplies no evidence of a physics, robotics or clothing cutover.

**Disposition after review.** The 19 new records comprise nine implementation or diagnostic tasks and ten independent checks. All have explicit paths into F10. Seven additional links among existing issues bring eight of the 38 previously disconnected obligations into the decision. The remaining 30 still need an applicability decision for each proposed migration. M03 and M03.1 are complete for the audited source. Those results do not qualify any interface. Use `br ready --json` to check live availability. The initial and revised inventories include concurrent work in the shared tracker and can differ from a particular Git export.

Of the original 38, the following eight now lead to F10. Each arrow points from a prerequisite to the task that requires it. For example, the link from J05.3 to D05 also brings in its existing prerequisite J05.2, giving J05.2 → J05.3 → D05 → B07 → F10. The 30 entries in the last column are the starting list for M07. Recompute it from the live graph before making a decision.

| Area | Newly linked | Still outside the blocking paths |
|---|---|---|
| Appearance and light | G03.2, H02 | H06.2, H07.2, H07.3, H08.2, H08.3, H11.2 |
| Dynamics and motion | J05.2, J05.3, J10 | J06.3, J07.2, J07.3, J07.4, J09.1, J09.2, J11, J13 |
| Form and movement | K05.1, K12, K12.1 | K06.1, K06.2, K08.2, K08.3, K08.4, K09.3, K11, K11.1, K11.2, K11.3, K11.4, K11.5, K13 |
| Documentation and editable surfaces | — | L03, fp-icy, fp-irj |

### Order of work and replay

1. **Get a trustworthy candidate.** L04–06, E06–10 and M01–02. Report the exact build on failure as well as success. Keep the installed executable separate. Replay both opening descriptions, the rejected inputs and the fall limitation before any cross-program comparison.
2. **Measure before fitting around a failure.** Run M03 on the reference alongside C01, G09 and the regional work. An early catalogue lookup for a missing vessel or lung must say unsupported. Positive coverage follows C09 and C11 in C15. Requiring that geometry to finish C01 would make C16 and then C03 wait on their own outputs.
3. **Make the same pad observable.** Work on B04, K05, E02 and K14 in parallel. Use M04 and M05 to follow one address and time interval into D08 and F01. Start with a deterministic two-body check. Retain the live key and separate garment for M06's final comparison.
4. **Earn each wider claim.** Run C06–16 and J01–14 against separate held-out measurements. Keep the G/H/K camera and form work moving in parallel. Record a repeatable rough shot now, then a clothed take and the independent panels. Use M07 and F10 to assess each actual consumer. Unknown support or an unreviewed critical condition keeps its existing implementation in service.

Local audit material is in `out/reality-20261223-dbc57de/` on the audit host. Open `review.html` offline to filter the 50 goals, search the crossing pairs, step through the hand films and trace prerequisites to F10. `evidence.json` holds the measurements and digests. The directory also includes the two rebuilds and raw receipts, independent geometry reports, the failed installed run, `historic/events.jsonl`, `capture.json` per shoot, original frames, films, RCH replies and the starting graph. Use fresh output directories on replay. The source solids came from Sculta `bdf85539`, executable digest prefix `dd66d8e4`. The studio used Chrome 159.0.8154.113, Metal and renderer Wasm digest prefix `911afb06fa2a`. Replay `scripts/rebuild.py`, both section checks, the [joint study](studies/README.md) and the following shots through `node scripts/studio.mjs INPUT --capture DIR`. Verify active flags on every frame. All four sets of source views used shadows and environment lighting with skin scattering off. Across all ten shoots the 138 PNG hashes matched the frame receipts. All requested feature flags agreed with execution. Decoding the four MP4s gave 114 frames in total. Their presentation times, shifted by each film's start time, agreed with the capture times to within 1 µs.

| Input | Options | Purpose |
|---|---|---|
| `first/body/shell.obj` | `--stage off --width 704 --height 820 --shots body:0:0:0:1:11,body:90:0:0:1:11,body:180:0:0:1:11,hand:0:10` | Front, side, back and hand, daylight |
| `first/portrait/portrait.obj` | `--stage off --light window --width 672 --height 688 --shots body:0:0:0:1.25,body:76:3:0:1.25,body:140:0:0:1.25` | Ear and jaw |
| Left `joint.glb` | `--shots body:16:6:0:1.22,body:145:4:0:1.22` | Opposing stills |
| Right `joint.glb` | `--film 24 --shots body:0:4:0:1.23:14,body:110:9:1:1.23:14,body:230:-6:2:1.23:14,body:360:4:3:1.23:14 --width 576 --height 672 --light window` | Camera orbit only |

For the rate control, export `animate --example adult --motion squat --seconds 2.5 --fps 8 -o FILE.glb --json`, vary adult/child and 8/24, then run `python3 scripts/check_squat.py --require-sole-report --intervals FILE.glb` on each. For the hand, use the [growth study](docs/growth-study.md) two-second walk at 60 Hz, compare the fixed camera window to `scripts/check_swing.py` with the **matching** `body.fpsolid`, and inspect the bracket around each minimum. Preserve the historical failure separately if the new candidate passes.

For the historical hand-only follow-up (`2bc7582e21a9`), the left time was 0.10208333469927311 s and the right time 0.45390624133870006 s. Each film runs from six frames before the sample to nine frames after it, end exclusive, using `--film 60 --width 672 --height 624 --light window --preset studio --staging none --stage off` and `hand:0:0:TIME:0.93:11` at both ends. The environment ran. Shadow maps and skin scattering were off. The unmodified viewer follows the left hand. For the right study only, the local copy of `web/studio.mjs` targeted `finger3-1.R` and `finger1-3.R` in place of the left joints. The subject, motion and renderer were unchanged. For the stills, take the hand at the sample and two frames either side, then `thumb:AZ:3:TIME:1.74:11` at the sample. The left azimuths were −12°, 0° and 24°, with signs reversed on the right. To check visibility, skin the file at `closest_sample.key` and `fraction`, map `(x,y,z)` to `(x,z,−y)`, and compare first-hit distance along both sight lines with each endpoint's distance. At the first oblique angle the leg hides its closest point by about 24 mm along that ray. At the other, the hand hides its point by about 3 mm. The camera variation is a diagnostic, outside the fixed comparison.

For the older moving portrait use `portrait --example woman --hair ponytail --motion walk --seconds 2 --fps 24 -o FILE.glb` and `--width 700 --height 748 --photo 64 --bounce 32 --light softbox --shots face:0:1:0:1.03:16,face:68:3:1.23:1.03:16,face:152:-3:1.9:1.03:16`. Shadows and skin scattering ran. The environment was off.

As a separate control, replay `scripts/check_receipts.mjs` on that head at 480 × 600, daylight, face azimuth 20°, elevation 0°, 26° vertical field of view, time zero. The local copy retained the altered file, six pictures, results and refusal. The normal live draw ran shadows, environment and scattering. The still used 32 lamp samples, shadows and scattering. Omitting the thickness hint disabled the request. Withholding shadows or either scattering step registered the corresponding missing feature. A 1,024-byte deformation budget gave `ANIMATION_GPU_LIMIT`. Three unchanged repeats of each baseline produced identical PNG bytes on this setup. This checks the diagnostics for specific planted faults. It places no bound on physical accuracy.
<!-- reality:end -->

## Original construction and photographic acceptance

1. Author all section profiles, curves, regional dimensions, constructive operations and attachment frames here. Run the separate native [Sculta](https://github.com/wrong-nebula/sculta) evaluator in strict mode without filesystem imports. Every cached solid must regenerate from source. No base mesh, external topology, learned body, rig, morph library, transferred skin weights, texture, scan mesh or downloaded HDR image is an input. Every appearance function and light is original.
2. Use published anthropometry, medical text, photographs, videos and permitted public MR slices to measure and challenge the results. Keep observations, uncertainty and held-out studies separate. Do not trace photographs onto skin, sample appearance, extract an isosurface from a scan or introduce private records into a repository, renderer or build. Exclude private data even from issue comments.
3. Derive numerical rest dimensions, skeleton, sockets, tendon routes and skin together. For each joint, record centre, axes, parent, limits, coupled motions, and whether each number is measured, authored or unresolved. Compare sectional contours, containment, tendon length, joint clearances, swept volume and external landmarks. Reject inverted cells, missing laterality and merged digits. Keep pressure, muscle activation and thermal state distinct from display shading.
4. Make the default inspection an untextured anatomical surface without a garment, clothing masks or painted shoes. Optional clothing comes exclusively from FrankenTextiles. A consumer binds its own garment to a versioned body. Never round-trip the body through another project's character system. Compare the garment-free fit before and after dressing.
5. **The visual target is live-action appearance in motion in FrankenThreeD.** Qualify calibrated portraits, eyes, expressive hands and dressed whole-body actions, in addition to geometry-only diagnostics. Inspect facial planes, catchlights, gaze coordination, lid closure, skin translucency, microstructure, hair silhouettes, fine shadows, contact flattening, breathing, weight transfer and acceleration. Compare front, oblique, profile and rear under moving lights, motion reversals, occlusions and static holds. Verify active renderer features. Record missing features instead of asserting that all were used.
6. Render a held-out set at playback speed and inspect transitions frame by frame. Maintain a fixed camera and exposure pair across revisions. Randomize comparisons to real footage with consent, report reviewer count, per-condition confusion, confidence and visible artifacts. Capture full failed clips. A visible mannequin impression in any required condition vetoes photographic acceptance. A technical pass, a single hero frame, a reference photo in the README or hand retouching cannot earn the claim. Publish only genuine reproducible runtime output with its recipe and limitations.

The [consumer ledger](docs/consumers.md) defines provider checks, downstream trials and reversible switch-over. Existing consumer paths continue until evidence supports adoption.

### G01 · Enforce source-only Sculta construction across all deliverables

`fp-67w` · P0 · Requires A01

A change to the README does not change what a binary loads.

Inventory runtime, authoring tools, docs and fixtures. Exclude historic meshes, weights, rig arrays, masks, textures, converter scripts and derivatives from active production paths. Require native Sculta with strict manifold and no filesystem input, source digests, and repeatable regeneration. Author materials and lights procedurally.

- **Unit and negative tests**  Reject path loads, unknown includes, unapproved file formats, cached fallbacks, nonzero exits and non-manifold parts. Check that removing any expected construction fails before publication.
- **End-to-end evidence**  Rebuild in an empty scratch directory with a narrow input list. Record Sculta revision, recipe hashes, part inventory, ordered geometry, output digests, reproducibility and failure receipts. Test Rust and Wasm isolation.

### G02 · Sculpt the cranium, jaw, ears, mouth and facial planes in Sculta

`fp-6b7` · P0 · Requires G01

A generic oval and painted features fail in profile and under moving light.

Use cranial sections, orbital rims, zygoma, infraorbital troughs, philtrum, vermilion roll, chin, jaw, nasal bridge, alae, nares and ear folds. Fit age-dependent craniofacial ratios, bilateral variation, soft-tissue pads and jaw articulation. Preserve lip seal and oral aperture.

- **Unit and negative tests**  Check silhouette curvature in at least three views, positive volume, nasal and lip landmark ordering, mandibular excursion and number of open boundaries. Test two sizes and both sides.
- **End-to-end evidence**  Compare original solid sections and rendered portraits against held-out face landmarks and profile silhouettes. Record camera calibration and errors for neutral, speech and smile. Reject fused lips, hollow cheeks, symmetric stamp features or clay-like shading.

### G03 · Build articulated eyes, lids, lashes and wet boundaries

`fp-1pl` · P0 · Requires G02, G03.1

People notice fixed highlights, gaze errors and lifeless blinks immediately.

Author sclera, iris, pupil, corneal bulge, canthi, eyelid margin, crease, tear meniscus and lash curves in Sculta. Compute original iris fibre and vascular detail. Couple binocular target, vergence, lid follow, saccades and blink phases. Keep reflected lights live.

- **Unit and negative tests**  Check gaze rays, both medial canthi, iris diameter, lid penetration during rotation, closed-lid coverage and light position dependence. Verify each eye moves continuously across frames.
- **End-to-end evidence**  Render an approach, look aside, blink and return at portrait scale under two moving lights. Inspect every frame at closure. Compare highlight, coverage, convergence and timing against real video with acquisition uncertainty.

### G04 · Grow original hair from scalp and brow curves

`fp-2gl` · P0

Hair needs volume, irregular roots and fine directional highlights at the silhouette.

Use Sculta guide curves and swept cross sections with root and tip radii. Generate seeded clumps, partings, flyaways, brows, short facial hair and age-dependent hairlines. Bind roots to the scalp and integrate damped motion and occlusion.

- **Unit and negative tests**  Reject floating roots, inverted taper, coincident fibres and random changes after an unrelated control edit. Check density, curl and scalp coverage in frontal and oblique sections.
- **End-to-end evidence**  Turn the head through a rim light, stop and reverse. Save close-ups, shadow and specular response, root distances, memory use, response to acceleration and live hair counts across detail levels.

### G05 · Author appearance functions from physical surface coordinates

`fp-95k` · P0 · Requires G01

Static colour and copied maps cannot respond consistently to shape, light and age.

Build analytic and seeded functions for pigment, capillary colour, surface oils, pore normals, wrinkles, pressure response, scattering and thickness. Use original procedural lighting. Keep material coordinates in rest space. Provide feature telemetry and no texture-library fallbacks.

- **Unit and negative tests**  Test deterministic seeds, color space, derivative filtering and seam continuity. Check energy bounds, rigid invariance under camera motion and deformation tracking. Ensure skin appearance never changes collision or inertial mass.
- **End-to-end evidence**  Run a controlled exposure sweep and a moving light on a hand and portrait. Compare diffuse and highlight widths, hue, multiscale variation, shadow falloff and temporal drift to independent photographs and clips.

### G06 · Resolve moving hand anatomy and high-frequency contact detail

`fp-ut7` · P0 · Requires A05, G05, K05

The point that presses the piano key should also visibly compress.

Construct each digit and web, palmar arch, thenar and hypothenar pads, nail plate, lunula, eponychium, skin creases, knuckles, extensor routes and veins with original Sculta geometry. Bind detail to named phalanges and pressure fields.

- **Unit and negative tests**  Test thumb opposition, contact patch location, crease movement and volume through flexion. Reject duplicate tips, welded fingers, intersecting nails and discontinuous hand frames.
- **End-to-end evidence**  Compare multi-angle macro frames and normal-force traces for a key press, a cylindrical grip and a bow hold. Publish per-digit geometric and temporal residuals against reference footage.

### G07 · Render real-time motion with the actual FrankenThreeD pipeline

`fp-mdp` · P0 · Requires A05, E03, H01, H03, H04, H05, H12, H02

A substitute offline image cannot verify live video realism.

Capture a pinned FrankenThreeD revision. Exercise its supported PBR, environment, shadows, temporal resolve, tone mapping and lens features under measured lighting and framing. Test skinned and rigid draws separately. Expose renderer identity, enabled features and any fallback. All modeled geometry comes from original Sculta sources.

Photographs and films already sum many frames with true soft shadows (H04, H12). The live view does not: one lamp casts, skin uses the curvature table, unshadowed lamps shine through bodies and nothing reflects light. Those four belong here, through FrankenThreeD's tracker, together with motion vectors checked against positions computed on the processor.

- **Unit and negative tests**  Fail a qualification run on absent WebGPU, retained source fallback, dropped skinning or stale camera. Test frame identity, motion history, resize, timestamp sequencing and reproducible fixed steps.
- **End-to-end evidence**  Replay a moving subject and moving camera under two lighting setups. Save full-rate raw frames, a local playable video, command, camera, timing, GPU errors and actual pass records. Compare stationary and animated skin separately.

### G08 · Run an independent live-action comparison for appearance and behavior

`fp-2fz` · P0 · Requires G03, G04, G05, G06, G07, H07, H08, H09, H10, H11, H14, K08, G03.2, H15, H16, H17, K09, K10, M05.3

Readable anatomy alone can still look like an artificial mannequin.

Freeze a protocol before scoring. Hold out references and unedited outputs across skin tones, age, stature, hair, facial movement, hands, and dressed action. Include unprompted perception of realism and time-localized artifact reports. Keep quantitative, technical and human evidence separate.

**A concrete check on power.** For the existing target of at most 55% correct identification of the photograph, a fixed, one-sided test can use 620 independent randomized comparisons in one condition. Let K count correct choices. Accept this numerical criterion at K ≤ 320. The exact binomial lower tail Σᵢ₌₀³²⁰ C(620,i) pⁱ(1−p)⁶²⁰⁻ⁱ is 0.04917 at p = 0.55 and 0.80048 at p = 0.50. Reproduce it with `sum(comb(620,i)*p**i*(1-p)**(620-i) for i in range(321))`. Confidence and power are different quantities. The threshold assumes one prespecified look and independent units. A strongly reversed preference also needs investigation for cues.

**Repeated reviewers change the test.** If 155 observers each repeat the same answer four times, 620 responses reduce to 155 independent choices. Under p = 0.55 the event K ≤ 320 now has probability `Pr(Binomial(155,0.55) ≤ 80) = 0.22129`. Simulate null and alternative panels with both observer and scene reuse, missing responses and all planned looks. Either sample independent units or calibrate an analysis that accounts for both clusters before recruiting. Freeze the target conditions, required per-condition power, invalidation rules, stopping rule and any multiplicity adjustment before scoring. A fixed horizon cutoff is invalid for repeated peeks. Keep H08.2 revision preferences and H08.3 tuning off the final references and panel. Unseen, missing or underpowered required conditions remain unqualified.

- **Unit and negative tests**  Randomize consented comparisons and log attempted, missing and unusable observations. Verify crops, compression and shot length match and that no evaluation photograph or frame enters the appearance generator.
- **End-to-end evidence**  Review synchronized temporal strips, real-time clips and camera changes. Report every condition separately. Any obvious mannequin impression, swimming detail, dead gaze, impossible gesture, clipped digit or absent human panel keeps the photographic claim open.

### G09 · Use public MRI as an independent anatomical measurement check

`fp-dy0` · P1 · Requires A01

Surface photographs cannot reveal internal compartment distances.

Use only permitted anonymized reference volumes. Read modality, orientation, physical spacing and acquisition limits. Establish orthogonal landmark distances on independent slices with documented error. Author shape changes in Sculta.

- **Unit and negative tests**  Test anisotropy, reversed axes, missing slice locations, decoy non-MR input and ambiguity. Keep a held-out measurement independent of the fit.
- **End-to-end evidence**  Report source terms, image sequence, region, spacing, blinded repeated measurements, agreement and comparison to the original Sculta structure. Carry uncertainty and distinguish single-subject evidence from population or clinical validation.

<!-- bridge:begin -->
## Photographic rendering through FrankenThreeD

The target is live action. These items make the renderer able to show skin, eyes and hair, give the project one complete person to film, and measure progress between human reviews. Cross-repository work goes through FrankenThreeD's own tracker.

Earlier checks below describe the inputs and failures that motivated each task. Treat undated observations as historical until reproduced on the candidate. The dated assessment above and the live issue graph take precedence over a readiness label or a contributor's earlier checkout. `Requires` lists direct blockers. `Feeds` names intended uses, including work that can proceed independently.

### H01 · Put exported skin on the FrankenThreeD path that scatters light

`fp-d4s` · P0 · Feeds G07, H14

The first material setup prevented the head from reaching the skin-scattering path. Retain the failure as a negative control.

Skin now takes the path that scatters, in the live view and in photographs. FrankenThreeD 2194ebf1 admits physical materials whose only extras are index of refraction, specular and clearcoat, and decides per object. `check_receipts.mjs` plants a missing pass and catches it; we reran it on 2026-12-22 and it passed. Transparent materials, anisotropy, sheen and transmission are still refused, one object at a time.

Left to do. Capture the adult head under window, rim and softbox light with scattering off and on, record the width of the shadow edge in each colour, and close. Better scattering in the live view belongs to G07, and pigment to H09.

- **Unit and negative tests**  A two-mesh scene with one physical and one standard material keeps the standard mesh on the fixed pipeline. Removing thickness turns scattering off and the receipt says so. An anisotropic hair material does not move the skin.
- **End-to-end evidence**  Capture the adult head front, oblique and close under window, rim and softbox light with scattering on and off. Log path per draw, active passes, thickness and shader identity. Measure the width of the red-to-dark transition across the nose shadow in millimetres. It must widen, with no saturated band.
- **Keep in mind**  Do not enable this before H02. With the present units it paints a red band along every shadow edge.

### H02 · Correct the length units in FrankenThreeD skin scattering

`fp-oyl` · P0 · Feeds H01, H09

The scattering table expects curvature per millimetre and receives a number about 350 times too large.

Landed in FrankenThreeD as 2194ebf1 and corrected in 74da9eff. Skin balls of 5, 20, 80 and 300 mm land on the right rows of the table in metres and in centimetres, and the red band is gone.

Left to do. Compare pictures of materials that are not skin, byte for byte, before and after the change, then close.

- **Unit and negative tests**  Shade spheres of radius 5, 20, 80 and 300 mm and read back the table coordinate. It must equal the reciprocal radius in millimetres within 5%. Repeat with the scene in centimetres.
- **End-to-end evidence**  Render the sphere row and the adult head before and after under one key light. Save both images, the measured transition widths and the shader digest. Check that non-skin materials are byte-identical.
- **Keep in mind**  A one-line fix with a large visual effect. It needs the reproduction and the sphere test more than it needs design.

### H03 · Make capture receipts report the passes that actually ran

`fp-6hq` · P0 · Feeds H01, G07, H08, E03

A receipt that lists shadows and studio lighting when neither ran will certify the wrong image.

Receipts now keep what was requested apart from what ran, with draws, shadows, exposure and whole-frame GPU time, and the studio exits with an error when a requested pass did not run. `check_receipts.mjs` plants four faults and names each; it passed again on 2026-12-22.

Left to do. Time per pass and shadow texel size in the live view, which need telemetry that FrankenThreeD's browser build does not export. H04, H05, H08 and H12 need only a truthful record, so they no longer wait for this.

- **Unit and negative tests**  Request each feature in a scene that cannot support it and expect a named refusal. Compare the pass list with a GPU timestamp query, so a zero-duration pass counts as absent.
- **End-to-end evidence**  Capture the head as exported and with physical extensions removed. The two receipts must differ in the ways the images differ. Store both as regression fixtures with a short readable diff.
- **Keep in mind**  Everything else in this group depends on being able to trust this record. fp-xqj owns the viewer and asks for the route to be recorded. This bead makes that record true. Where the renderer's own telemetry is wrong, report it upstream with the fixture.

### H04 · Give close-ups shadows and occlusion at portrait scale

`fp-u22` · P0 · Feeds G07, H14

The soft shadow under a nose and inside an ear is most of what makes a face look solid.

`--photo` gives every lamp its true soft edge by summing frames with one shadowed lamp each. `check_exposure.mjs` passed again on 2026-12-22: shadow edges at 10, 20 and 40 mm are 0.99, 2.01 and 4.10 mm wide against 0.98, 1.98 and 4.05 by geometry, and the bottom of a 10 mm slot receives 0.483 of the light against 0.447.

Left to do. Capture ear, nostril, eyelid, lips and fingers under each light, then close for photographs. The live view still casts from one lamp only; that moves to G07. Reflected light is H15.

- **Unit and negative tests**  A 10 mm post on a plane, lit by a 300 mm disc lamp at 1 m, must give a penumbra within 10% of the geometric width at three heights. Occlusion inside a 10 mm slot must match a cosine-weighted reference within 0.05.
- **End-to-end evidence**  Capture ear, nostril, eyelid, lips and fingers under each lighting setup, still and with the lamp moving. Log texel size, lamp count, penumbra widths and GPU time. Inspect moving frames for crawling edges.
- **Keep in mind**  The scale estimates come from reading the code. Measure them first and record the real numbers.

### H05 · Light the studio with sized lamps, a computed surround and a real exposure

`fp-82e` · P0 · Feeds G07, H14

Photographs are recognisable by their light: large soft sources, a surround reflected in the eyes, and a lens with an exposure.

The studio has five setups with lamps of real size, a computed sky, the AgX tone curve and a curved floor that takes the shadow. Exposure is a plain number, distances are fixed per setup, and no chart or grey card exists. Photographs of 128 and 256 frames show faint repeated outlines of the person on the backdrop, because each lamp is sampled at too few points for a distant shadow.

Left to do. Set exposure from aperture, shutter and sensitivity. Add the authored 24-patch chart and grey card. Choose the number of lamp points from the blur each shadow needs, and fail a photograph that still shows separate outlines. Check catchlights against the lamp's angle.

- **Unit and negative tests**  Furnace test: a white matte sphere in a uniform surround returns its albedo within 1%, and a rough dielectric does not gain energy. Doubling lamp output adds one stop. The grey card reads 18% at the metered exposure.
- **End-to-end evidence**  Capture head, hand and body under window, overcast, rim and softbox setups at 35, 85 and 135 mm equivalents. Log lamp list, exposure, chart errors and highlight clipping. Compare eye catchlight shape with the lamp's angular size.
- **Keep in mind**  Author every light source here. Keep the neutral diagnostic light for geometry review.

### H06 · Export one posable person with the detailed head, skin, eyes and hands

`fp-grt` · P0 · Feeds H14

The first exports separated the painted head from the grey body. H06.1 joined them. H06.2 still needs to qualify smaller representations.

`--detail person` on `create`, `pose` and `animate` exports one posable person with head, skin, eyes, teeth, brows and hair. Before H07.1, `check_person.py` passed on four people in four poses with no seam. Files occupied 56 to 63 MB. Of 58 MB for the average man, indices took 12, positions 9, normals 9, weights 9, colours 7 and tangents 5. The skin-sheet candidate occupied 98 to 110 MB. Remeasure size and seams on the exact candidate.

Left to do. Detail levels with stated budgets (H06.2). Aim for at most 40 MB full, 10 MB medium and 3 MB light, using 16-bit positions and normals, short indices per part and standard mesh compression, with an uncompressed option for exact work.

- **Unit and negative tests**  No open boundary or duplicate surface at the neck. Normals and colour are continuous there within one 8-bit level. The bind pose equals the neutral export to 1 µm. The person ID is unchanged by appearance. All nine influences survive, or the reduction error is reported.
- **End-to-end evidence**  Export four synthetic people, standing, seated, reaching and walking. Read each GLB with an independent parser. Capture neck, wrists and ankles through full head rotation. Log sizes, time, digests and any seam above tolerance.
- **Keep in mind**  b593b9f joins the portrait geometry to the body, so begin from that join. Coordinate with fp-6b7 and fp-2gl, which own the head and hair. Ship without scalp hair and accept it as an optional layer when fp-2gl lands.

### H07 · Cover the whole body in skin detail that never visibly repeats

`fp-2l0` · P0 · Requires H06.1 · Feeds H13, H14, G08

Skin on a forehead, a knuckle and a sole differ, and the eye finds a repeated tile at once.

Before H07.1, adult colour was stored per vertex and a 512-pixel tile repeated every 32 mm. The trunk showed horizontal bands and close portraits lacked visible pores. The adult sheets are now in `db52b74`. Check each available age and level separately.

Recheck the colour step between face and chest and the earlier seam difference of up to 65 levels. Then verify the ten regional exemplars (H07.2) and roughness at a distance (H07.3). Face colour is H17.

- **Unit and negative tests**  Autocorrelation of a rendered 200 mm patch shows no peak at the exemplar period. Mean and variance survive blending within 2%. Averaged roughness at four viewing distances matches a supersampled reference within 5%. Rest-space coordinates do not move with pose.
- **End-to-end evidence**  Capture ten regions at macro, portrait and full-body distance under a grazing moving lamp. Log map sizes, memory, texel density per region and the autocorrelation plots. Inspect seams between regions.
- **Keep in mind**  Extends the coordinate system in fp-95k. Every exemplar is an authored function. No photograph supplies a texture.

### H08 · Score every change against measurements of real people

`fp-p7z` · P0 · Feeds H14, G08

Without a number that moves, each round of face work is judged by whoever looked last.

No picture has been scored or compared blind. Every round of face work has been judged by whoever looked last, this review included. A diagnostic path trace of the same head on 2026-12-21, with full skin scattering and large lamps, still read as computer graphics, so much of the error is in the face itself.

Freeze a shot list with fixed cameras, lamps and exposure. For each skin region, compare statistics with permitted reference photographs held outside Git: contrast at each spatial scale, colour range against published skin reflectance, highlight width and strength, shadow transition colour, and silhouette curvature. Compare distributions of filter responses with a sliced transport distance, which measures how far one texture is from another without matching pixels. Report trends per region. Attribute each error to geometry, material, light or renderer by rendering the same shot in an offline path tracer, strictly as a diagnostic.

Split into H08.1 and H08.2 and H08.3, which can be worked on separately.

- **Unit and negative tests**  Blur, noise, gain and tiling added to a reference each raise the matching score. Two crops of the same reference score lower than two different regions. Identical inputs reproduce the score exactly.
- **End-to-end evidence**  Run the shot list on two revisions and publish a contact sheet, a table of scores with spread, and the five largest gaps in plain words. Keep reference files private and list source and licence for each.
- **Keep in mind**  The scoreboard steers work. It can never grant photographic acceptance, and neither can the path trace. Only the blind comparison in fp-2fz does that.

### H08.1 · Freeze the shot list, the references and the score

`fp-7rr` · P0 · Part of H08 · Feeds H08.2, H14

Two people looking at the same render disagree about whether it improved. A fixed camera and a fixed number do not.

Every review so far chose its own camera. On 2026-12-22 we took 91 photographs by hand and sorted the faults by eye. Nothing compares them with a real person, and FrankenThreeD's `flip_metric.mjs` compares only two renders of the same scene.

Write one command that photographs a fixed set: six adults of both sexes and four skin tones, from body, face, eye, mouth, ear, hand and foot distance, under softbox and daylight. Collect reference photographs whose terms allow private comparison, and keep them outside Git with source, licence, camera and light recorded. For each region compare contrast at each spatial scale, colour against published skin reflectance, highlight width, shadow edge colour and outline curvature. Compare filter responses with a sliced Wasserstein distance, which measures how far apart two textures are without matching pixels. Report where the distance comes from: the region, the scale and the direction that separate our picture from the reference most. Render the same shots of our own file in an offline path tracer, as a diagnostic only, to sort each error into shape, surface, light or renderer.

- **Unit and negative tests**  Blur, noise, gain and a repeated tile added to a reference each raise the matching score. Two crops of one reference score closer than two different regions. The same input gives the same score. A missing region or a changed camera fails the run.
- **End-to-end evidence**  Score 5811a1b and the next revision. Save the contact sheet, a table with the spread of each score, capture receipts, digests and the five largest gaps in plain words.
- **Keep in mind**  The score steers work and cannot grant photographic acceptance. Report each skin tone separately. The shots of 2026-12-22 in `out/reality-2026-12-22/images` show which views find faults. E11 (fp-f7x) keeps the wider set of reference tests from photographs and video. This is the fixed core it can build on.

### H08.2 · Compare revisions blind, and stop as soon as the answer is clear

`fp-dh3` · P1 · Part of H08 · Requires H08.1 · Feeds G08

A change that its author likes is often a change that nobody else can see.

No revision has been compared blind. The final comparison in G08 needs an independent panel and will be run rarely.

Show pairs of the same shot from two revisions in random order and side. Record which looks more like a photograph and where the fault is. Fit a Bradley–Terry model, which turns pairwise choices into one strength per revision. Use a nonnegative evidence process with initial value one and conditional expectation of each new multiplier at most one under the null. For a single predeclared comparison, crossing 20 then bounds false rejection by 5% over all looks. Verify the conditional model against clustered and ordered responses. An ordinary repeatedly refitted preference score alone carries no such guarantee.

- **Unit and negative tests**  Simulated reviewers who choose at random pass the 20 to 1 line in under 5% of 10,000 sessions, checked after every answer. A true 70% preference is found in a median of fewer than 60 pairs. Swapping sides changes nothing. A repeated file is rejected.
- **End-to-end evidence**  Run one session on two real revisions. Save the order, every answer, the running evidence, the fitted strengths and the marked faults.
- **Keep in mind**  Agents may rank to sort work. Only people count as evidence, and the two are never pooled.

### H08.3 · Let the score tune the numbers we now set by eye

`fp-ramc` · P1 · Part of H08 · Requires H08.1, H17 · Feeds H09, G08

About a hundred appearance constants were chosen by looking. A search is more patient than an eye.

Pore depth, oil, roughness, blush, vein strength, lid shade, iris rim, lash width and exposure are constants in code. Nobody has asked which of them move the picture closer to a photograph.

Expose these constants as named settings with a physical range from the literature. Search them with CMA-ES, a method that needs only the score and learns which settings trade against each other. Use half of the reference set to search and the other half to judge. Report the settings that matter most, in order, and those that hit the edge of their range, because those point at a missing effect.

- **Unit and negative tests**  Starting from detuned values, the search recovers known settings from a synthetic reference within 5%. The held-out score improves, or the run reports no gain. A setting that does nothing is reported as such. The same seed repeats the search.
- **End-to-end evidence**  One search on the face and one on the hand. Save settings before and after, search and held-out scores, sheets, and the ranking of what mattered.
- **Keep in mind**  It tunes light and surface and never shape. Keep every result inside its physical range. References measure the result; no pixel of them enters the product. If the held-out score does not move, stop and fix shape.

### H09 · Shade skin with two highlights and scattering set by its pigments

`fp-6nu` · P0 · Requires H17 · Feeds G08

Skin has an oily film over a rougher layer, and red light travels several times further through it than blue.

Photographs now spread light inside skin by a measured profile: 0.51, 0.23 and 0.18 mm for red, green and blue, within 1.1% of theory (`web/skin.mjs`, `scripts/skin_light.py`). Light also passes through thin parts by their real thickness. Every skin tone uses the same three distances, there is one highlight, and the live view still uses the curvature table.

Left to do. Derive spread and colour together from melanin, blood and layer thickness, with the melanin layer on top. Add the second, sharper highlight of skin oil with regional strength. Compare with the Monte Carlo slab at five melanin levels and with a permitted photograph. The live version goes to FrankenThreeD's tracker.

- **Unit and negative tests**  The profile integrates to the surface albedo within 1%. Total reflectance matches a Monte Carlo slab at five melanin levels within 3%. Scattering does not leak across lips, lids or fingers. Uniform light gives the same mean colour with scattering on or off.
- **End-to-end evidence**  Capture four skin tones, ears against a lamp, a hand over a light, and a moving rim light. Log parameters, reflectance against published ranges, GPU time and the residual to the diagnostic path trace.
- **Keep in mind**  Tone presets must span real pigmentation evenly. Report scores for each tone separately.

### H10 · Refract the iris through a wet cornea

`fp-vsw` · P0 · Requires G03.1 · Feeds G08

People judge life in the eyes first, and a flat painted iris looks painted from any angle but straight ahead.

The globe is one opaque surface with an iris painted at 16 pixels per millimetre. Mirrored windows and sky are now whole (5811a1b), and in a softbox photograph that mirror covers half the iris and turns it grey. There is no depth between cornea and iris.

Author a recessed iris disc and a separate cornea shell with the correct bulge, chamber depth and index. Shade refraction analytically in the eye material, so no transparent draw is needed. Add limbal softening, light gathered on the iris opposite the lamp, a tear film with its own smooth highlight and a meniscus along the lid. Vary the sclera with vessels and lid shadow. The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here.

- **Unit and negative tests**  Trace rays through the authored cornea and compare apparent iris displacement with Snell refraction within 0.1 mm at 0, 30 and 60 degrees. The pupil stays round from the front at three diameters. The highlight moves with the lamp and not with the iris.
- **End-to-end evidence**  Capture an eye macro and a portrait while the camera orbits and gaze shifts 20 degrees. Log parallax, highlight positions and pipeline. Compare with video of a real eye under a recorded lamp.
- **Keep in mind**  fp-1pl owns eyelids, lashes, blinks and gaze. This bead owns what light does inside the eye. A two-surface study eye is enough to begin.

### H11 · Shade hair as fibres that catch, pass and share light

`fp-fij` · P0 · Feeds G08

Hair has a white highlight near the root side, a coloured one beyond it, and a glow when lit from behind.

Scalp hair, brows, lashes and their motion landed on main (1f19eab, bf3f348) as plain opaque strands. The anisotropy extension is gone, so hair no longer moves the scene off the good pipeline. Hair still has one highlight and no light passing through or between strands, and it breaks into a pattern at body distance.

Implement separate surface-reflection, transmission and internal-reflection terms for a tilted-scale fibre, plus a scattering approximation between neighbouring strands. Draw strands as camera-facing ribbons with coverage-based antialiasing below one pixel. Cast soft shadows from strand density. Set colour from eumelanin and pheomelanin amounts. The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here.

Split into H11.1 and H11.2, which can be worked on separately.

- **Unit and negative tests**  A single fibre's lobes sum to no more than one at every angle. A white furnace around light hair loses under 5%. Highlight offsets follow the scale tilt. Coverage is constant as a strand crosses pixel boundaries.
- **End-to-end evidence**  Turn cropped, straight, curled and tied hair, brows and lashes through key and rim light. Log strand count, GPU time, flicker between frames and memory. Compare highlight positions with reference video.
- **Keep in mind**  fp-2gl owns growth and geometry. Agree on strand tangents, radius, root coverage and melanin attributes with it before either side fixes the format.

### H11.1 · Draw hair thinner than a pixel without a pattern

`fp-r15` · P0 · Part of H11 · Feeds H14, H11.2

At body distance the hair is the first thing that says video game.

At full-body distance the scalp shows a screen-door pattern with black pixels, and it crawls in film. In a face photograph the lashes turn pale orange, although the live view draws them dark. Grey hair reads as ribbons. Strands are opaque triangles, so a strand narrower than a pixel is either drawn whole or missed.

Give each strand a coverage equal to its true width over its drawn width. Never draw a strand narrower than one pixel, and thin its coverage instead. In photographs, resolve coverage by a different random threshold in each of the summed frames. In the live view use the renderer's alpha-to-coverage or hashed coverage with temporal filtering. Find out why photographs lighten the lashes: test the skin-spreading pass in `web/skin.mjs`, focus blur and light through thin parts one at a time.

- **Unit and negative tests**  A 0.07 mm strand crossing pixel boundaries keeps its mean darkness within 2% at 0.5, 2 and 8 m. A field of parallel strands has no spectral peak at the pixel grid. Lash colour in a photograph matches the live view within one just-noticeable difference under the same light. Removing coverage must fail the grid test.
- **End-to-end evidence**  Photograph and film crop, bob, coils and grey hair at body, face and eye distance, still and turning. Log strand count, drawn widths, flicker per region and frame time, with before and after crops.
- **Keep in mind**  Measure at the picture size people will watch. PinkCreek landed the hair and dropped the anisotropy extension so that hair stays on the fixed pipeline. Keep it there.

### H11.2 · Give hair its three kinds of light

`fp-qtw` · P0 · Part of H11 · Requires H11.1 · Feeds G08

Dark hair shows a white band and, lower down, a coloured one. Light hair glows from behind. Painted hair does neither.

Hair is a plain opaque material with one highlight. It has no light through the strand, no coloured second highlight and no light passed between strands. Colour comes from four fixed shades tied to skin tone in `portrait/hair.rs`.

Implement surface reflection, transmission and internal reflection for a fibre with tilted scales, normalised so that a strand never returns more light than it receives. Approximate light passed between strands by dual scattering, which estimates how many strands the light crossed. Take that count from the shadow map. Set colour from eumelanin and pheomelanin, independent of skin tone. The shader belongs in FrankenThreeD, whose checkout is off limits from this repository: file a small reproduction there and pin the revision that lands.

- **Unit and negative tests**  A single fibre's lobes sum to at most one at every angle. Light hair in an even surround returns within 5% of the light it should. Highlight offsets follow the scale tilt. Black, brown, red, blond and grey land inside published reflectance ranges.
- **End-to-end evidence**  Turn five hair colours and four styles through key and rim light. Log lobe energies, highlight positions against reference video, GPU time and memory.
- **Keep in mind**  Keep root coverage, radius, tangent and melanin as the shared strand format agreed with G04.

### H12 · Capture motion as full-rate frames with a lens and a shutter

`fp-0tg` · P0 · Feeds G07, H14

The target is footage of a person, and the studio can only save stills.

`--film FPS` with `--photo N` and `--shutter DEGREES` makes numbered frames and a video, with a moving camera and depth of field. The same command gives identical frames, blur matches its predicted width, and a wrong frame count fails. On 2026-12-22 we filmed 58 frames of a walk in 17 s with none dropped.

Left to do. Ten-second takes of walk, head turn, hands and moving camera at 24 and 60 frames per second, flicker by region in motion, and focus distance and aperture as options. H14.1 uses this at once.

- **Unit and negative tests**  The same command gives identical frames twice. A dropped or repeated frame fails the run. Motion vectors for a rotating forearm match analytic displacement within 0.1 pixel. A static shot has frame-to-frame change below one 8-bit level.
- **End-to-end evidence**  Record 10 s of walk, head turn, hand flexion and a moving camera at 24 and 60 frames per second. Log time per frame, dropped frames, flicker per region and pass list. Review at speed and frame by frame.
- **Keep in mind**  fp-mdp owns acceptance of the pipeline. This is the instrument it needs.

### H13 · Fold, stretch and flush skin where the body moves

`fp-5kk` · P0 · Requires H07 · Feeds E05

A knuckle wrinkles when straight and whitens when bent. Static maps stay the same.

All relief and colour is fixed in rest space. Nothing responds to joint angle, pressure or stretch.

Compute stretch of each surface patch from rest to posed shape. Where skin is compressed, raise authored crease patterns along the principal direction. Where it is stretched, smooth fine relief and pale the colour. Use contact pressure, once available, to blanch fingertips and lips.

- **Unit and negative tests**  Rigid motion produces zero stretch and no change. Pure compression raises creases across the compressed direction only. Response is continuous in time and symmetrical on both sides.
- **End-to-end evidence**  Film elbow, knuckles, knee, forehead and neck through their ranges at macro scale. Log stretch extremes, crease depth and flicker, and compare fold direction with reference photographs.
- **Keep in mind**  Uses the pressure field from D06 when present. Appearance must never feed back into collision or mass.

### H14 · Film one believable person turning, looking and walking

`fp-ggv` · P0 · Requires H01, H04, H05, H06, H07, H08.1, H11.1, H12, H14.1, H15, H17, G02.2, G02.3, G02.4, G03.1, G04.1, K02, K08, J09, F08.1 · Feeds G08

One complete shot exposes faults that a dozen component studies hide.

Each part can be captured, and the parts have now been filmed together once: a 2.4 s walk. It read as a good game character.

Produce one 10 s take from the public command line: an adult with hair and complete skin turns, meets the camera, blinks, smiles slightly, shifts weight and takes three steps under a window setup. Follow it with a portrait and a hands shot from the same export. List every visible fault with time, region and likely owner, and open a bead for each one that has none.

- **Unit and negative tests**  The take rebuilds from a clean checkout with one command. The receipt shows every required pass executed. No interpenetration, open seam or foot slip above the existing limits. Frame time and memory are reported at 1080p and 4K on the owner's Mac.
- **End-to-end evidence**  Publish raw frames, video, command, digests, scores from H08 and the fault list. The owner views it at full speed before anyone reads the scores.
- **Keep in mind**  fp-gnz and fp-2fz keep the full protocol. This is a checkpoint. It makes no claim of photorealism and passing it does not close fp-2fz or fp-gnz. H14.1 films the rough take from today on, so this is a last pass and not a first look.

### H14.1 · Film the rough take now, and again after every landing

`fp-y29` · P0 · Part of H14 · Feeds H14

Thirteen tasks stood between today and the first complete shot. The tools to film a rough one already exist.

We filmed a walk of 58 frames at 24 per second in 17 s on 2026-12-22. It showed at once what stills had hidden: a rigid trunk, frozen open hands, crawling hair and a blank stare.

Write one command that films a fixed 10 s take from main: turn, meet the camera, shift weight, take three steps, then a portrait and a hands shot. Use whatever main can do today and mark what is missing, such as a blink or clothing. Run it after every landing that touches appearance, shape or motion. Keep each take beside the previous one, and open or update an issue for every new fault.

- **Unit and negative tests**  The command fails on a dropped or repeated frame, a pass that was requested and did not run, foot slip over the existing limit, or a missing segment. A planted hair or shadow fault is visible in the side-by-side. The same revision films identically twice.
- **End-to-end evidence**  Film 5811a1b as the baseline. Save raw frames, video, command, digests, receipts, time per frame and a fault list with time, body region and owner.
- **Keep in mind**  This is a rehearsal. It makes no claim and grants no acceptance. H14 keeps the full list for the finished take. Keep the take short enough to run in under 15 minutes on the owner's Mac.

### H15 · Let light bounce between skin, floor and walls

`fp-n9i` · P0 · Feeds H14, G08

Light skin returns more than half the red light that reaches it. Between two folds that light lands again, so real creases glow warm where ours turn black.

The original one-lamp accumulation left the armpit, earlobe gap and inner thighs black. `scripts/studio.mjs --photo` now supports a reflected bounce. The exposure fixture includes colour transfer. Qualify the response on the posed person as well.

Verify the sampled bounce against this design. In a share of the frames, cast a ray from a lamp, find where it lands on the posed person, floor or backdrop, and place a small cosine lamp there with the colour that surface reflects. This is instant radiosity, one bounce at a time. A spotlight cannot cover a hemisphere, so split it into narrower ones with their solid angles counted. Choose landing points from an even sequence, limit the brightening near a corner, and report the energy that limit removes. FrankenThreeD's `animation_raycast.mjs` can find the points. Order the frames so that a run can stop early at a stated noise level.

- **Unit and negative tests**  Two plates at a right angle match the closed-form form factor within 3%. Inside a matte sphere of reflectance r, the first bounce adds r times the direct light within 3%. No picture is brighter than an even surround allows. A black room gives the old picture exactly. A red wall must tint a white ball, or the test fails.
- **End-to-end evidence**  Photograph armpit, ear, neck under the chin, clasped fingers and the squat with bounce off and on. Log frame shares, removed energy, noise against frame count and time. Compare crease colour with the references of H08.1.
- **Keep in mind**  Photographs only. The live view needs FrankenThreeD's own probes and belongs to G07. Shape faults must still be fixed at the shape: reflected light will soften the earlobe gap and must not be used to hide it.

### H16 · Finish the picture the way a camera does

`fp-egg` · P1 · Requires H08.1 · Feeds H14, G08

People have seen a million photographs and know how a lens and a sensor treat light, even if they could not say so.

A picture ends with the AgX tone curve and a fine dither. It has no lens softness, no glow around bright highlights, no sensor noise and no grain, and every plane in focus is sharp to the pixel.

In linear light and before the tone curve, apply the blur of a stated lens and pixel, a faint wide glow, and corner darkening from the lens geometry. Then add noise whose variance is one part proportional to light and one part constant, as in a real sensor. Give each camera preset a named focal length, aperture and sensitivity. Keep a switch that turns the whole chain off for measurement.

- **Unit and negative tests**  An edge chart returns the stated resolution within 5%. Noise variance is linear in brightness with the stated slope. Glow conserves energy within 0.5%. Noise differs between frames and repeats for the same seed. Diagnostic captures have the chain off, and the receipt says which.
- **End-to-end evidence**  Photograph the chart, face and body at three sensitivities. Compare the noise spectrum and edge spread with a reference photograph. Run the blind comparison of H08.2 with the chain on and off, at equal sharpness.
- **Keep in mind**  This must not hide faults. Every fault review uses the chain off. If the chain wins only by blurring, reduce it. Order matters: optics, then sensor, then tone curve.

### H17 · Colour each face from its own pigment and blood

`fp-2gg` · P0 · Requires H07.1 · Feeds H09, G08

Two strangers never share freckles, and a blush on dark skin does not look like a rash.

`portrait/pigment.rs:223` adds the same blush to every tone in display units: 17.3 levels off green. On light skin (197) that removes about 14% of the green light on the cheek. On deep skin (67) it removes about 35%. Photographs of deep skin show red patches and streaks. The colour field also sits in the same place on every head, so all twelve numbered faces share their blotches, and pores do not show at portrait distance.

Describe skin by two amounts, melanin and blood, with maps over the face. Compute colour from both by published absorption, so more blood multiplies the light that returns and never subtracts a constant. Take the regional pattern (cheeks, nose, ears, lids, lips, beard shadow) as a mean, and draw each person's own variation, moles and freckles from the face number. Give nose, cheek, forehead and chin their own pore size and spacing. Replace the four palettes with a continuous melanin setting, and keep the four names as presets. A blush lies under the melanin, so its light crosses that layer twice. The ratio before and after is therefore the same at every tone, which is what the first test measures.

- **Unit and negative tests**  A set rise in blood changes the ratio of returned green to red by the same factor, within 10%, at five melanin levels. The present code must fail that test. The colour fields of two face numbers correlate below 0.2 after the regional mean is removed. Regional colours stay inside published ranges for each tone. Numbering a face still changes no measurement.
- **End-to-end evidence**  Photograph five tones and eight numbered faces from the front, the side and close up under softbox and daylight. Log Lab values by region against published means, pore contrast at each distance and map memory.
- **Keep in mind**  Compare H07.1 with its predecessor on the same camera and light. In the earlier trial the body was yellower than the face. The cheek-to-chest step in a* and b* was 4.8 for the man and 4.6 for the woman, against 4.2 and 3.2 before the change. Close that step first. If two pigments cannot reach the published colour of a region, add bilirubin yellow before any free tint.

### F08.1 · Dress one person in FrankenTextiles clothing for the film

`fp-zch` · P0 · Part of F08 · Requires E02 · Feeds H14

The film shows a person in ordinary life, and that person wears clothes.

F08.1 supplies the separate garment for the clothed take in H14. F08 covers garments in general and waits for flesh mechanics and activity contacts. FrankenTextiles can drape a drafted garment on a body. Its README records the known-answer tests.

Hand FrankenTextiles one adult as a versioned wearer: skin, a slightly offset collider, tapes and the motion of the H14 take at a fixed rate. Receive a plain T-shirt and trousers as separate geometry with their own material, one mesh per frame or a skinned form with corrections. Put both in the studio scene. Hide skin that cloth covers, and record which triangles.

- **Unit and negative tests**  The body file is byte-identical before and after dressing. No cloth vertex lies inside the skin by more than 0.5 mm in any frame. A changed body revision refuses the old garment. A garment one size too small is reported and never drawn as fitting. Removing the garment restores the first picture.
- **End-to-end evidence**  Dress the woman and the man of the shot list, standing and through the walk. Log pattern identity, penetration, stretch, frames dropped, solve time and the receipts from both projects.
- **Keep in mind**  Clothing comes only from FrankenTextiles. Work there goes through its own tracker (`ftx-e6y8`, `ftx-3s66`). FrankenPeople never drafts a garment. If the garment solver is not ready for a moving wearer, dress the standing shots first and film the walk without the claim.

## Believable form and complete movement

Better light on the wrong shape is a better picture of a mannequin. These items repair what the eye notices first and add the joints that human movement needs.

### K01 · Remove the cut armpits and adult torso from child bodies

`fp-k4s` · P0 · Feeds A09

A child has to look like a child before any pediatric claim is worth making.

An earlier candidate reported 162 of 162 motions without a crossing and armpit and groin edges under 42 degrees across six ages and both sexes. Repeat on the identified build and compare the actual authored sections. The existence of a growth study and of a height table does not demonstrate developmental anatomy.

Give prepubertal bodies their own trunk, shoulder, hip and limb sections in place of a scaled adult. Blend into the adult families through adolescence. Remove muscle relief below the ages at which it appears. Repair the axillary and inguinal transitions at the source sections.

- **Unit and negative tests**  No surface normal turns by more than 60 degrees across an edge at the armpit or groin at any supported age. Shape, volume and joints change continuously from 2 to 21 years. Stature and mass errors stay within the existing limits.
- **End-to-end evidence**  Render ages 3, 5, 8, 11, 14 and 17 for both sexes from four directions, standing and with arms raised. Compare head height, shoulder, trunk and leg ratios with published growth references and log each residual. Keep the two failing tests in the regular run.
- **Keep in mind**  Coordinate with fp-irj, whose author is editing these files.

### K02 · Fit body weight with regional fat instead of one widening factor

`fp-rnt` · P0 · Feeds A09, H14, K06, K10.1, K11.3

Two people of equal height and weight differ mostly in where they carry it.

Ten girths and breadths follow ANSUR II and NHANES surveys, and mass closes exactly (6b10e0b, fff1bfc). Segment masses do not follow. For the average man the trunk holds 53% of body mass against 43% published, each thigh 10.9% against 14.2%, each upper arm 2.0% against 2.7%. This error feeds every joint moment.

Left to do. Move segment masses inside two standard deviations of published values without losing the girths, First cut the body where the surveys cut it: a different hip plane may explain part of the gap, since thigh girths already match. Then move real volume. Give lungs and flesh their own densities. Choose the most probable fat distribution when tapes are given, and report its spread.

- **Unit and negative tests**  Mass closes to the existing tolerance. Removing a tape widens the reported spread. Thickness never becomes negative. Adding 1 kg changes every site smoothly. Segment mass fractions move toward published means for adults.
- **End-to-end evidence**  Fit a grid of height, mass and fat for both sexes. Publish silhouettes, tapes, segment masses and residuals against held-out survey means. Ask viewers to name sex and rough build from an untextured render, and record the answers.
- **Keep in mind**  Layered tissue in fp-n87 comes later. This changes the outer shape now with data that already exists.

### K03 · Let the pelvis tilt, drop and rotate

`fp-b27` · P0 · Feeds J03, J06, B05

The pelvis drives walking, sitting, lifting and dancing. Ours slides but cannot turn.

Three pelvis controls exist, with signs, limits and still feet tested, and the walk turns and drops the pelvis (7985a4c).

Left to do. Compare the shares of hip and spine in bending with published ratios, show a side drop and a seated tilt, and add the version field to clips. Then close: J03 and J09 need only the controls, which are on main.

- **Unit and negative tests**  Zero reproduces every existing pose exactly. Tilting the pelvis with feet planted moves both hips correctly and leaves the feet within 0.1 mm. Left and right signs are mirror images. Bad limits fail before export. A nonzero angle must change the exported channel.
- **End-to-end evidence**  Export a forward bend, a side drop, a seated tilt and a walk. Log joint angles, foot drift, trunk orientation and skin folds. Compare the bend's hip and spine shares with published ranges.
- **Keep in mind**  Old clip files must still load. A version field must say whether pelvis angles are present.

### K04 · Move the collarbone and shoulder blade with the arm

`fp-b3p` · P1 · Feeds B05

About a third of raising an arm comes from the shoulder blade.

`rig.rs::collar` supplies clavicle assistance during arm elevation. A separate registered moving blade remains open in C04.1 and K04. At the 2026-12-22 checkpoint a T-pose added 4.9% to the average man's volume and 4.4% to the woman's. Retain the end-range refusal and measure the new split of motion.

Couple clavicle elevation and protraction and scapular rotation to arm elevation by published rhythm curves, with a separate shrug and reach control. Constrain the blade to glide on the ribcage. Rebind the shoulder skin to follow it.

- **Unit and negative tests**  The coupling is smooth through 180 degrees and mirrored. The blade stays within 3 mm of the rib surface. Zero elevation gives the present rest pose. Overhead reach grows and all limits still hold.
- **End-to-end evidence**  Render flexion, abduction and cross-body reach from front, back and above every 15 degrees. Log rhythm ratio, clearance, skin overlap and reach distance, and compare the ratio with published motion studies.
- **Keep in mind**  Shoulder shading is still abrupt according to the notes on fp-q25. Test whether correct motion removes part of that before adding more correctives.

### K05 · Give the thumb a saddle joint so it can oppose

`fp-w0r` · P0 · Feeds G06, D08, C04.3

A hand that cannot touch thumb to finger cannot hold a knife, a bow or a pen.

The saddle thumb and pinch are in `5a00307`. The earlier candidate reached each fingertip but a thumb curled flat on the palm turned over up to 47 triangles.

Reproduce the inversion count on the candidate, repair any remaining folds, and recheck the loaded site through M04.

- **Unit and negative tests**  The thumb pad reaches each fingertip on hands of three sizes. Rotation follows from the two free angles. No joint passes its limit and the web of the thumb does not invert.
- **End-to-end evidence**  Export pinch, key grip, cylinder grip and flat hand for three people. Log pad distance, contact normals, joint angles and skin overlap in the web.
- **Keep in mind**  Skin around the thumb base will need new correctives. Record where the present ones fail.

### K06 · Shape the skin from the bone, muscle and fat beneath it

`fp-09l` · P1 · Requires K02, C12.1, C06.2, C06.3 · Feeds C15

Surface anatomy is the visible result of what lies under the skin. Ours is drawn on.

Muscle relief comes from hand-tuned Gaussian bumps in `shape.rs` and `form.rs`. The internal anatomy is a separate set of parts that the surface does not consult. Changing a muscle does not change the skin, and nothing makes the two agree.

Solve the resting skin as an elastic membrane wrapped over bones and muscles with a regional fat thickness between them. Penalise bending and thickness error, forbid penetration, and hold measured tapes and total mass. Keep the current surface as the starting guess and as the fallback. Remove each bump once the solved surface explains it.

- **Unit and negative tests**  A sphere inside a layer of known thickness returns the exact offset surface. Enlarging one muscle raises the skin over it and nowhere distant. No structure pierces the skin in any example body. The result is independent of mesh density within 0.5 mm.
- **End-to-end evidence**  Solve lean, average and heavy adults of both sexes. Compare sections with public MRI distances and landmarks with held-out surface measurements. Log thickness maps, contact, mass closure and every bump that remains.
- **Keep in mind**  This changes the method and not the target. The current approach cannot reach anatomical realism, because its surface and its interior are unrelated. C06.1 fills the space under the skin with muscles of the right volume. This then lets the skin follow them. Keep the shapes of K11 as the fallback. It waits for the fat map, the shoulder and the trunk muscles, and no longer for organs, growth and every small bone.

### K07 · Author the pelvis so the hip muscles have somewhere to attach

`fp-dij` · Closed on b869016. The hip bones, sockets, cartilage and pelvic joints are in the catalog, and every hip muscle starts on bone. The same path (one bone group, tied to the rig, attachments checked) now serves C03.1, C04.1, C04.2 and C04.3.

### K08 · Move the face with named muscle actions

`fp-n5q` · P0 · Feeds H14, G08, B08

A face that only opens its jaw is a mask, however good its skin.

The measured checkout has jaw, gaze and head motion. Recheck each named action, skin slide and timing control in the delivered export before crediting a separate study.

Author about thirty independent actions named for the muscles that cause them, such as inner brow raise, lid tighten, cheek raise, nose wrinkle, lip corner pull, lip press and lip part. Give each a pull direction, an attachment area and a falloff along the skin. Slide skin over the skull and never through it. Correct the pairs that interact, above all lids with cheeks and lips with jaw. Add gentle asymmetry and different onset and release timing.

- **Unit and negative tests**  Every action at zero gives the rest face. Each moves only its region. Any pair from 0 to 1 has no inverted triangle, and lips and lids close without crossing. Every action moves its region by a stated minimum, so an empty shape fails. Lip volume changes by under 5%. Export through morph targets survives an independent reader.
- **End-to-end evidence**  Capture every action at half and full strength, then a real smile, a frown, a blink and three speech shapes in motion under a moving lamp. Log penetration, volume, closure gaps and timing. Compare motion directions with reference video.
- **Keep in mind**  Coordinate with fp-6b7 for the face mesh and fp-1pl for lids. fp-d62 keeps speech, gaze planning and instrument contact, and builds on these actions. Agree on the resting lips, lids and region names with G02.2, G03.1 and K09.2 before landing.

### K09 · Give every person a face of their own

`fp-677` · P1 · Feeds G08, A10

The earlier panel of numbered faces appeared closely related. Test distinguishability across seeds and condition on the fitted body.

`face.rs` draws 12 correlated dimensions. Ten have target landmarks. Of the 18 further variations, two use surveyed ear spreads and 16 use estimated spreads. Earlier views showed little variation in lids, iris size, brows, lips and ear folds. The same seed draws the same deviations across sexes. Measure the realized distributions after fitting and clipping.

Three parts: a joint distribution of facial measurements from published surveys (K09.1), separate Sculta controls for the features people recognise each other by (K09.2), and proof that faces are told apart and read as the intended sex (K09.3).

- **Unit and negative tests**  Each part has its own. Together: face 0 stays the average face, a number still names one person for good, and every generated face passes the lid, lip, lash and intersection checks.
- **End-to-end evidence**  A sheet of 24 numbered people of both sexes and four tones under one light, with the nearest and farthest pairs marked and the check results.
- **Keep in mind**  Facial proportions of ancestry groups overlap widely. Offer measured variation and never a stereotype switch. Skin tone and face shape stay independent controls.

### K09.1 · Build the distribution of faces from published surveys

`fp-036` · P1 · Part of K09 · Feeds K09.2

Features vary together. A wide jaw with a narrow nose is rare for a reason, and independent draws ignore it.

Correlations exist for 12 dimensions from one survey. The other 18 spreads are mostly estimates, drawn independently. No published table covers all pairs.

Collect means, spreads and correlations by sex, age and population for head, orbit, nose, lip, jaw and ear measurements, each with source and sample size. Where a pair was never measured, complete the matrix with the largest determinant. That completion exists and is unique whenever any valid completion exists, and it assumes no extra relation. Condition on what the user supplied by the usual Gaussian formula. Give men and women their own means and their own draws, and extend the tails to three standard deviations. Draw again when a face fails the shape checks, and report how often.

- **Unit and negative tests**  The matrix is positive definite, and the entries of its inverse are zero exactly at the unmeasured pairs. 20,000 draws reproduce every published mean, spread and correlation within sampling error, before faces that fail the checks are removed. The share removed is under 2%, and the shift it causes is reported. Fixing one measurement shifts the others by the hand-calculated amounts. Two tables that contradict each other are reported, not averaged silently.
- **End-to-end evidence**  A table of every number with its source, a list of unmeasured pairs, and plots of drawn against published values by sex. Report the share of the total variation that the 30 controls can express.
- **Keep in mind**  Facts only: copy no survey's scan, landmark cloud or model file. Record which populations are missing. If a survey gives only means and spreads, keep its features independent and say so.

### K09.2 · Shape lids, brows, lips, nose and ears as separate features

`fp-aul` · P1 · Part of K09 · Requires K09.1, G02.2, G02.3, G02.4, G03.1, K14 · Feeds K09.3

People recognise a face by its eyes, brows and mouth more than by the width of its skull.

The authored head has one eyelid fold, one brow line, one lip outline and one ear. The fit scales them.

Add Sculta controls with a stated range for lid fold height and hooding, slant and opening of the eye, iris and visible white, brow height, arch and thickness, nose bridge, tip, wing and nostril, upper and lower lip fullness and bow, ear outline, fold and lobe, chin shape, jaw angle, cheek fullness, and brow ridge. Tie each to a measurement of K09.1 where one exists. Make each control local, so that moving a lid leaves the lip alone.

- **Unit and negative tests**  Each control moves its own region by at least 1 mm at two standard deviations and moves the others by under 0.05 mm. Any 200 random faces pass `check_lids`, `check_mouth`, `check_lashes`, `check_brows` and `check_portrait`. Expression at full strength still closes lids and lips. A control wired to the wrong region fails.
- **End-to-end evidence**  A strip for every control at minus two, zero and plus two standard deviations, from the front and the side, plus 24 random faces. Log the check results and rebuild digests.
- **Keep in mind**  PinkCreek's facial actions (K08) use the same lids and lips. Agree on region names first. Do this after the present face faults are repaired, or every face will inherit them.

### K09.3 · Prove that faces are told apart and read as the right sex

`fp-kmc` · P1 · Part of K09 · Requires K09.2, H17 · Feeds K09

Variation in millimetres is worthless if a viewer cannot see it.

Nothing tests identity. By inspection, the woman of the example set has the man's skull and jaw.

Render 40 people bald, in one skin tone and one light. Measure the distance between faces in units of the drawn distribution. Ask people two things in random order: same person or not, for two views, and which sex. Report hit rate, false alarms and sensitivity.

- **Unit and negative tests**  The harness gives chance level for shuffled labels and near-perfect scores for identical against very different heads. At least 90% of adult faces are named as the intended sex without hair. Sensitivity for same-person decisions is at least 2. Nearest pairs are listed.
- **End-to-end evidence**  Save renders, order, answers, per-face scores, the confusion table and the ten most confused pairs.
- **Keep in mind**  Some real faces are ambiguous. Report the rate for photographs under the same protocol if permitted references exist, and aim for that rate instead of perfection.

### K10 · Let faces and bodies grow old

`fp-lca` · P1 · Requires K09.2, K10.1, K10.2 · Feeds A09, G08

The 72-year-old looks like a 30-year-old with grey hair and spots.

The earlier age study changed hair colour, freckles and a few shading terms. Skin appeared as tight at 72 as at 28. K10 owns wrinkles, sag and posture with age. A09 qualifies growth and composition.

Two parts: the slow changes of shape (K10.1) and the folds of skin (K10.2). Both follow one age setting, with a second setting for sun and weathering, because people of one age differ widely.

- **Unit and negative tests**  Each part has its own. Together: ages 20 to 90 change smoothly, height and mass still close, and viewers place five ages in the right order at least 90% of the time.
- **End-to-end evidence**  One man and one woman at 25, 40, 55, 70 and 85, face and body, neutral and smiling, under raking light.
- **Keep in mind**  Ageing varies by person and skin tone. Give ranges, and never tie deep skin to the wrinkle rates of light skin.

### K10.1 · Move fat, skin and bone the way age does

`fp-fk8` · P1 · Part of K10 · Requires K09.2, K02 · Feeds K10.2

Age shows in outline and proportion before it shows in lines.

No shape control depends on adult age. Grown adults of 20 and 80 share the same spine, ears, lids and cheeks.

Add published rates for ear length (about 0.22 mm a year), nose tip droop, thinning lips, hollow temples and midface, jowls, heavier upper lids and lower-lid fat, neck bands, a more curved upper spine, height lost with age, and fat moved from limbs to trunk. Lower tissue along the skin by a sag that grows with age and local fat, held at the retaining ligaments of the face.

- **Unit and negative tests**  Every rate returns its published value within its reported spread. Tissue volume is unchanged by sag within 1%. The retaining points do not move. At 25 the shape is the present one. Reversing the sag direction fails.
- **End-to-end evidence**  Ages 25 to 85 in steps of ten from the front and side. Log each measurement against its source, volume, height and mass.
- **Keep in mind**  Posture change belongs in the rest skeleton, so check that seated and walking clips still pass.

### K10.2 · Fold skin into wrinkles at the spacing its layers give

`fp-2sc` · P1 · Part of K10 · Requires K10.1, H07.1, K08.1 · Feeds H13

Wrinkles are a mechanical event. Skin is a stiff film on a soft bed, and it buckles at a spacing set by its thickness.

The skin sheets include painted detail. Without a link to the motion that made a line, a smile cannot deepen it.

Choose fold lines at right angles to the pull of each facial muscle and along published skin tension lines elsewhere. Solve one smooth direction field over the surface from those anchors. Set the spacing by the film rule: wavelength = 2πh(E_f/3E_s)^(1/3), with h the stiff layer's thickness and E_f and E_s the plane-strain stiffness of film and bed. Set the depth from how far compression exceeds the critical strain, plus a permanent part that grows with age and sun. Fine lines, crow's feet and forehead folds then come from three layer thicknesses. Store relief and keep the largest folds as geometry.

- **Unit and negative tests**  A flat patch under compression gives the predicted wavelength within 5% and no fold below the critical strain. Fold lines cross the pull of the named muscle at 90 ± 15 degrees. Zero age and zero strain give smooth skin. The direction field has no singular point on forehead or cheek. Swapping film and bed stiffness must fail.
- **End-to-end evidence**  Forehead, eye corner, mouth corner and neck at five ages, neutral and in action, under raking light. Log wavelength, depth and direction against published profilometry.
- **Keep in mind**  H13 owns creases at joints and uses the same rule there. Layer values are published for few sites; state each assumption. If one film rule cannot match both fine lines and forehead folds, use two stacked layers before adding hand-placed lines.

### K11 · Repair the adult body that photographs expose

`fp-h9e` · P1 · Feeds H14, K06

The body reads as a mannequin because of a handful of shapes, and each can be named.

Photographs of six adults on 2026-12-22 show the same faults on all of them. The method of K06 will replace hand-placed relief, but it waits for bones and muscles that do not exist yet.

Four regional repairs in the source sections and shape fields: shoulder and armpit (K11.1), back and seat (K11.2), front of the trunk (K11.3), knees and feet (K11.4). Do each by changing the authored section, never by a new shading trick.

- **Unit and negative tests**  Each part has its own. Together: mass, height, tapes, joints and all existing fit tests hold, and the packed assets rebuild byte for byte.
- **End-to-end evidence**  The shot list before and after, on six adults, under raking light and as grey geometry.
- **Keep in mind**  Check the latest evidence on fp-icy, fp-irj and fp-k4s before editing these sources. Reproduce each regional correction independently on the shared model.

### K11.1 · Rebuild the shoulder, armpit and collarbone

`fp-tzw` · P1 · Part of K11 · Requires L04 · Feeds K04, K11

Every upright photograph shows a square notch where the arm meets the chest.

With arms down, the armpit is a dark rectangular notch in front and behind. Two crossing ridges stand in for the collarbones and meet in a T at the throat. The shoulder has no deltoid edge. In a T-pose body volume rises 4.9% for the man, 4.4% for the woman and 3.8% for the heavy man, so flesh is created as the arm lifts.

Author the front and back folds of the armpit as the lower edges of the chest and back muscles, meeting the arm in a hollow. Give the collarbone its S-shaped line with a hollow above it, and the deltoid its three heads. Extend the shoulder correctives so that lifting the arm moves flesh and does not add any.

- **Unit and negative tests**  No edge at the armpit turns by more than 60 degrees on any adult of the grid. Volume from stand to T-pose changes by under 1.5%. The chest tape passes under both arms and around the trunk only. No new self-intersection in stand, A, T, reach or overhead poses.
- **End-to-end evidence**  Front, back and oblique views at 0, 45, 90 and 135 degrees of lift on six adults. Log edge angles, volumes, tapes and overlap counts.
- **Keep in mind**  WildCliff's trial that separates the arm from the chest tape restores the armpit arch. L04 lands it first, and this continues from there. Sources: `tools/sculpt/trunk.py`, `skeleton.py` and `flexion/shoulder.rs`.

### K11.2 · Give the back a spine, shoulder blades and a seat

`fp-vli` · P1 · Part of K11 · Requires L04 · Feeds K11

From behind, the figure is a flat board.

The back has no furrow along the spine, no edge of a shoulder blade and no column of muscle beside the spine. Two hard vertical lines run down the side of the back in oblique light. The seat is a low flat shelf with little fold under it.

Author the spinal furrow and the two muscle columns, the inner edge and lower corner of each blade, the lower edge of the trapezius, the dimples above the seat, the gluteal mass and its fold. Scale relief by muscularity and body fat, so that a heavy back is smooth.

- **Unit and negative tests**  Furrow depth, blade position and gluteal projection fall within published ranges at three levels of fat. Relief fades to zero above 35% fat. No surface curvature line runs unbroken from shoulder to hip, which catches the present seam. Buttock girth and mass are unchanged.
- **End-to-end evidence**  Rear and three-quarter rear views of six adults under raking light, standing, bending and seated. Log depths, projections and girths.
- **Keep in mind**  Bones are the reference: use the packed spine and pelvis to place landmarks. The shoulder blade arrives with C04.1.

### K11.3 · Soften the trunk's centre line and let a heavy belly hang

`fp-e43` · P1 · Part of K11 · Requires L04, K02 · Feeds K11

A ruled line from throat to navel marks the body as made of two halves.

A hard vertical groove runs the whole length of the front on every adult, women and heavy people included. The lower edge of the chest is a straight horizontal line. The heavy man has a ring around the waist, a lean face and thin wrists.

Limit the midline groove to lean, muscular bodies and break it at the breastbone, ribs and navel. Curve the lower edge of the chest. Shape abdominal fat as an apron that hangs from the ribs and folds above the pubic bone when it is thick enough. Carry fat to face, neck, wrists and fingers by the regional shares of K02.

- **Unit and negative tests**  Groove depth is zero above 25% fat for women and 20% for men. Left and right stay mirror images. Face and wrist girths of heavy adults come within one standard deviation of the surveys. Mass closes exactly. Belly depth grows faster than its width with added fat.
- **End-to-end evidence**  Front, side and oblique views at 12, 20, 30 and 40% fat for both sexes. Log girths against survey values, groove depth and mass.
- **Keep in mind**  K02 owns how much fat each region gets. This owns the shape it takes.

### K11.4 · Shape the knees, ankles, feet and toes

`fp-35o` · P1 · Part of K11 · Requires L04 · Feeds K11

Bare legs look moulded below the thigh.

A crease circles the leg above the kneecap. The kneecap has no edge and no fat pad below it. Toes are near-identical balls in a row. Foot veins are painted in a star.

Author the kneecap, the muscle bulges above it, the tendon and the pads beside it, the shin edge, both ankle bones at their different heights, the heel cord, the arch and five toes with their own lengths, joints and nails. Replace the star by a branching vein path with relief.

- **Unit and negative tests**  The inner ankle bone sits higher and further forward than the outer one. Toe lengths follow surveyed ratios and no two toes match. The crease above the knee is gone at 0 to 20 degrees and forms behind the knee past 60. The footprint for balance is unchanged within 1 mm, or `loads` baselines are remeasured.
- **End-to-end evidence**  Knees at 0, 30, 60, 90 and 130 degrees, and feet from five views, on six adults. Log landmark heights, toe ratios, footprint and overlap.
- **Keep in mind**  Balance and gait use the footprint, so tell PinkCreek and WildStork before the sole changes. Sources: `tools/sculpt/extremities.py` and `trunk.py`.

### K12 · Stop a bent elbow from passing through the upper arm

`fp-g6h` · P1 · Feeds B05, J07.3

The program accepts an elbow angle at which its own forearm cuts into its own upper arm.

`people pose` allows an elbow of 0 to 145 degrees. `scripts/mesh_overlap.py` finds no crossing up to 135 degrees on an average man and woman and about 500 crossing pairs of triangles at 145. On a man of 118 kg crossings start by 130 degrees (252 pairs). No existing check bends an elbow that far.

Let the flesh stop the joint: find, for each person, the angle at which forearm and upper arm touch, and make it the limit with a reason that names the contact. Then add a corrective that flattens the two surfaces against each other, so that the angle can return towards 145 degrees.

- **Unit and negative tests**  No crossing at the reported limit on 20 adults from 47 to 135 kg. One degree past it is refused and names the contact. The limit falls as arm girth grows. The check fails on the present build. The same limit applies in the command line, Wasm, clips and `reach`.
- **End-to-end evidence**  Sweep the elbow in steps of five degrees on 20 adults. Log limit, contact area, overlap pairs and volume, and photograph the bend at the limit.
- **Keep in mind**  Do the same for the knee against the thigh and calf while the tool is open. Add the sweep to the regular checks. The numbers are in `out/reality-2026-12-22`.

### K13 · Decide and complete the external anatomy of adults

`fp-wir` · P2 · Requires K11 · Feeds C15

Full anatomical realism includes features that this body silently omits.

Adult surfaces have no nipples and no external genital anatomy, and neither the README nor `people anatomy` says so. No issue mentions either.

First record the owner's decision on what the adult surface should include and what the default shows. Until then, report both as absent in `people anatomy` and in the README's table. If the owner wants them, author them as clinical landmarks from published measurements, for adults only, off by default and present in the anatomy catalog.

- **Unit and negative tests**  The catalog names each feature as present or absent. The default export is unchanged. The option is refused outside adult ages. Landmark positions fall within published ranges.
- **End-to-end evidence**  The recorded decision, the catalog output before and after, and the refusal log.
- **Keep in mind**  Needs the owner's answer before any modelling. The README's rule for people under 18 stays as it is.

### G02.2 · Correct the lips and the corners of the mouth

`fp-tse` · P0 · Part of G02 · Feeds K08.2, H14, K09.2

In profile the mouth looks pinched shut, and the line between the lips runs out past them.

Close photographs of twelve faces show a small mouth with a crease behind each corner, a dark line longer than the lips, and an upper lip with little volume. `check_mouth.py` passes, because it tests for visible teeth and deep slits and not for shape.

End the lip seam in a rounded corner with the small muscular knot beside it. Give the upper lip its bow and centre bulge, the lower lip its two pads, and both a raised border. Fade the seam line before the corner. Shape the groove above the lip and the hollow below it.

- **Unit and negative tests**  The seam ends within 1 mm of the end of the red lip. Lip heights, width and projection in profile lie within published adult ranges by sex. Jaw opening from 0 to 32 degrees has no crossing. A lip narrower than its seam must fail.
- **End-to-end evidence**  Front, oblique, profile and close views of eight adults with the mouth closed, parted and open. Log each measurement and rebuild digests.
- **Keep in mind**  Compare the end-range result of candidate M recorded on fp-6b7 with the current jaw. Agree on the rest shape with K08.2 before testing the lip actions. See `tools/sculpt/oral.py` and `face.py`.

### G02.3 · Attach the ear and let light treat it as skin

`fp-dv8` · P0 · Part of G02 · Feeds H14, K09.2

The ear looks like a separate piece of orange plastic with a black slot under it.

A black gap shows under every earlobe where the lobe should join the cheek. The ear is redder and shinier than the face beside it. On deep skin its ridges carry wiry white highlights. The far ear glows through in some views.

Join the lobe to the head along a real attachment line, with free and attached forms. Give the ear its rim, inner fold, bowl, front flap and notch with skin-like thickness. Match its roughness and pigment to the skin beside it, and let thin parts pass light by their real thickness.

- **Unit and negative tests**  No open slot is visible from ten directions around the lobe. Colour across the join is continuous within two 8-bit levels. Ear length and width stay within the survey used by `face.rs`. Light through a 3 mm rim matches the photon walk in `scripts/skin_light.py` within 15%.
- **End-to-end evidence**  Ear at five angles under key, rim and back light on four skin tones. Log gap depth, colour step, thickness and highlight peak.
- **Keep in mind**  Ear length is one of the survey dimensions, so refit after reshaping. Source: `tools/sculpt/auricle.py`. It can be done beside G02.2 and G02.4, but the packed portrait `assets/` file can only be rebuilt by one at a time: agree on the order.

### G02.4 · Round the midface and clear the crease from brow to ear

`fp-6q2` · P0 · Part of G02 · Feeds H14, K09.2

The face is a set of flat planes with hard edges between them.

The cheek is flat between nose and ear. A crease runs from the tail of the brow to the ear. A bag-shaped shadow sits under each eye even on young adults. The jaw is square on both sexes.

Author the cheekbone, the cheek pad and the soft change from lower lid to cheek. Remove the brow-to-ear crease from the source sections. Give men and women their own brow ridge, forehead slope, cheek fullness and jaw angle. Let the hollow under the eye grow with age and leanness and be absent at 20.

- **Unit and negative tests**  No line of high curvature joins brow tail and ear. Cheek projection, facial width ratio and jaw angle differ between the average man and woman by published amounts. The profile passes `check_profile.py`. A flat test cheek must fail.
- **End-to-end evidence**  Grey geometry and skin under raking light for the average man and woman and six numbered faces, from five views. Log curvature maps, angles and projections.
- **Keep in mind**  Judge the grey geometry first: colour hides form. C03.1 will later supply the skull that this rests on. Sources: `tools/sculpt/planes.py`, `temple.py` and `ocular.py`.

### G03.1 · Give eyelids thickness, a tear line and a shaded white

`fp-oez` · P0 · Part of G03 · Feeds H10, H14, K09.2

An eye without a wet edge looks like a sticker.

Close photographs show a lid that ends in a knife edge against a bright, even, bluish white. No wet line catches the light. The mirror of the softbox covers half the iris and hides its colour. The whites stay bright under the upper lid.

Give each lid margin its 2 mm shelf with the lash line on the outer edge. Run a thin tear line along the lower lid with its own smooth highlight. Add the pink corner of the eye. Shade the white by the lid above it, and colour it with faint vessels, warmer towards the corners. Place studio lamps so that catchlights sit where a photographer puts them, and check their size against the lamp's angle.

- **Unit and negative tests**  Margin width is 1.5 to 2.5 mm along the whole lid and survives a blink. The tear line follows the lid within 0.1 mm during gaze. The white is darker under the upper lid than at the centre by a stated ratio. The catchlight's angular size matches the lamp within 10%. A zero-width margin fails.
- **End-to-end evidence**  Eye close-ups on four people looking ahead, aside and up, with a blink, under two lights. Log margin width, tear line continuity, brightness ratios and highlight size.
- **Keep in mind**  Works with the present painted iris. H10 then puts depth behind the cornea. Tell PinkCreek, whose blink closes these margins. Source: `tools/sculpt/ocular.py`, shared with G02.4.

### G04.1 · Finish the haircut at the nape, the bob and grey hair

`fp-7id` · P0 · Part of G04 · Feeds H14

A haircut that ends in a ruled line looks like a cap.

On the crop the nape is cut off square across the neck. The bob has a hard rectangular clump standing beside it. Grey hair shows as wide flat ribbons, and the hairline at the forehead is a comb of equal spikes.

Taper density and length at nape, temples and forehead, with fine short hairs past the main line. Break the bob's outer clump into strands and tuck it behind or over the ear. Give grey hair the same width as other hair and mix it strand by strand. Add a few stray hairs.

- **Unit and negative tests**  Density at the nape falls to zero over at least 15 mm. No clump boundary is straight for more than 10 mm in any view. Strand width does not depend on colour. Roots stay on the scalp in all styles and the hair motion tests still pass. The present nape fails the taper test.
- **End-to-end evidence**  Crop, bob, ponytail and coils in dark and grey, from five views and in a head turn. Log density profiles, clump outlines, strand counts and collision results.
- **Keep in mind**  The existing hair path is in `1f19eab` and `bf3f348`. Coordinate `hair.rs` edits with current work.

### K14 · Name the regions of the skin once, for everyone

`fp-zxig` · P1 · Feeds H08.1, H17, K09.2, C12.1, H13

Five tasks need to know where the cheek ends, and each is about to invent its own answer.

Regions exist as separate formulas in `pigment.rs`, `limbs.rs`, `micro.rs`, the skin sheets, facial actions and girth rows. They can disagree on the location of a lip.

Define one table of named skin regions as smooth weights over the resting surface: about 40 on the face and 40 on the body, each with a side, a parent and its neighbours. Weights are functions of rest position, sum to one everywhere and move with every fit. Serve the table to paint, relief, expression, fat, measurement and scoring, and add `people regions` to list them and export a coloured view.

- **Unit and negative tests**  Weights sum to one within 1e-6 at every vertex. Left mirrors right. Every vertex keeps its region through all fits and poses. No region is empty on the smallest or the largest body. Two neighbours that swap names fail.
- **End-to-end evidence**  Coloured front, back, face, hand and foot views for a man, a woman and a child. Log area by region, neighbours and the digest of the table.
- **Keep in mind**  Take the names that WildStork and PinkCreek already use where they agree, and ask both before freezing the list. Adopt it file by file as each owner lands work, without a flag day.

## Real anatomy, one region at a time

The atlas holds legs, pelvis, spine and ribs. The parts above and beyond them were described as single large tasks behind a chain of blockers, so nobody could start. K07 showed the way that works: one bone group, tied to the rig, with attachments checked. These items repeat it, and C06.1 replaces muscles drawn one by one with muscles that share a real space. They split C03, C04 and C06 below, which keep the full scope.

### C03.1 · Author the skull and jaw inside the fitted head

`fp-za1` · P1 · Part of C03 · Feeds C08, C06.5, K08.3, K09.2

The face slides over a skull, the jaw turns in a socket, and the head has neither.

The atlas has 113 bones and none above the first neck vertebra. The jaw is a joint with no bone. Facial actions are told to slide skin over the skull and have no skull to test against.

Author the vault, forehead, orbits, cheekbones, nasal opening, upper jaw, base with its opening for the spine, and the lower jaw with its condyles and sockets, from Sculta sections. Fit them inside the present head by skin thickness at about twenty named points with published tissue depths by sex and build. Seat the existing teeth in both jaws. Turn the jaw about its real condyles, with the forward slide that opening needs.

- **Unit and negative tests**  Bone lies inside the skin everywhere, at the published depth within two standard deviations at every named point. The jaw opens 40 mm between the front teeth without crossing the skull. Orbit and eye share a centre within 1 mm. Skull breadth, length and jaw width match the survey head. A skull scaled by 5% must fail.
- **End-to-end evidence**  Six views bare, in section and under translucent skin for a man, a woman and a wide head. Log depth at each point, condyle path, clearances and source digests.
- **Keep in mind**  Refit for every numbered face, since skull and skin must agree. Published tissue depths come from forensic studies; record population and sample size. C08 keeps palate, tongue, hyoid and airway.

### C03.2 · Give vertebrae, ribs and pelvis joints their real form

`fp-ldkg` · P1 · Part of C03 · Feeds C06.3, C05

Muscles and ligaments attach to the parts of a vertebra that ours do not have.

Close photographs show vertebrae as stacked spools with stubs. Ribs end in square cuts, and their curve does not twist. `tools/sculpt/axial.py` builds them from ovals and pipes.

Author body, arch, spinous process, side processes and the four joint faces for each region of the spine, with sizes by level from published tables. Give each rib its head, neck, tubercle, angle, twist and groove, and taper it into its cartilage. Keep every named frame that other code uses.

- **Unit and negative tests**  Body height, width and canal size match published values by level within 10%. Joint faces of neighbours meet with a gap of 1 to 3 mm through the rig's spine range. No rib crosses another or leaves the skin in any preset. Rib volume tapers to its cartilage without a step. A swapped level fails.
- **End-to-end evidence**  Spine and cage in six views, flexed, extended and twisted. Log sizes by level, gaps, twist and digests.
- **Keep in mind**  The disc and rib counts are right already; change form and not identity.

### C04.1 · Add the collarbone and shoulder blade

`fp-p342` · P1 · Part of C04 · Feeds K04, C06.2, C06.3, K11.2

The whole arm hangs from two bones that are missing.

The rig has joints for collarbone and shoulder blade and no bone in either. The upper arm bone does not exist, so the shoulder socket has nothing on either side.

Author the S-shaped collarbone and the blade with its spine, acromion, coracoid, socket and three edges. Place the socket at the rig's shoulder joint and the blade on the ribs. Name the attachment areas of the trapezius, rhomboids, serratus, rotator cuff, deltoid, biceps and chest muscles.

- **Unit and negative tests**  Both solids are closed and mirrored. The socket centre lies within 1 mm of the rig's joint. The blade clears the ribs by 2 to 10 mm at rest. The skin over the collarbone and the blade's spine is 2 to 8 mm thick on a lean adult. Sizes fall within published ranges by sex. A left blade used on the right fails.
- **End-to-end evidence**  Six views with ribs and translucent skin for a man, a woman and a heavy adult. Log clearances, landmark depth and sizes.
- **Keep in mind**  The same path as K07, which proved it: one bone group, tied to the rig, with attachments checked. K04 moves these bones.

### C04.2 · Add the bones of the upper arm and forearm

`fp-4qpq` · P1 · Part of C04 · Feeds C06.2, C06.4, C04.3

The forearm turns because two bones cross. Ours has none.

No humerus, radius or ulna exists in the atlas.

Author the humerus with its head, tubercles, shaft twist, both epicondyles, and the two joint surfaces of the elbow, plus the ulna with its hook and the radius with its round head and lower end. Turn the radius around the ulna for palm up and palm down, and check the rig's twist against it. Name muscle attachment areas and the cartilage faces.

- **Unit and negative tests**  The elbow hinge axis lies within 1 mm of the rig's. Radius and ulna never cross from full palm up to palm down and keep contact at both ends. Carrying angle and lengths fall within published ranges. Nothing leaves the skin in any preset.
- **End-to-end evidence**  Elbow at five angles and forearm at five turns, bare and in section. Log axis error, clearances, contact gaps and lengths.
- **Keep in mind**  Expect the skin at the wrist to need another twist distribution once the bones show the real one.

### C04.3 · Add the bones of the wrist and hand

`fp-loeb` · P1 · Part of C04 · Requires C04.2, K05 · Feeds C06.4, G06, D08

Hands are the best part of the surface and have nothing inside.

Each hand should hold 27 bones. The atlas has none, although the rig moves every finger joint.

Author eight wrist bones, five hand bones and fourteen finger bones for each side, with joint faces and the sesamoids of the thumb. Fit them to the rig's finger joints for each person. Derive knuckle position in the skin from the bone, and report where they disagree.

- **Unit and negative tests**  Exactly 27 bones a hand, named and mirrored. Joint centres match the rig within 0.5 mm. Fist, pinch and flat hand have no bone crossing and no bone outside the skin. The thumb saddle allows the K05 range. A missing or duplicated bone fails.
- **End-to-end evidence**  Flat, fist, pinch and key grip from palm, back and side for three hand sizes. Log centre errors, clearances and skin depth over each knuckle.
- **Keep in mind**  Use the saddle thumb in `5a00307`. Recheck transformed finger axes and actual skin clearance after fitting.

### C04.4 · Repair the heel, knee ends and foot bones

`fp-sifz` · P1 · Part of C04 · Feeds C05

The parts of the skeleton that carry the body are the crudest.

The heel bone is a ball. The two knuckles at the lower end of the thigh bone meet in a sawtooth edge. Tarsal bones are plain ovals.

Author the heel with its body, lower tubercles and three upper faces, the ankle bone with its pulley, and the wedge-shaped midfoot bones of the arch. Join the thigh bone's knuckles by a smooth notch with their two different radii.

- **Unit and negative tests**  No edge on a joint face turns by more than 15 degrees. The heel's lowest point sits under the skin's heel contact within 3 mm. Arch height falls within published ranges. The knee keeps its cartilage clearance from 0 to 130 degrees. The present condyles fail the edge test.
- **End-to-end evidence**  Foot from five views, knee ends from below, and a section through the arch. Log edge angles, clearances, arch height and digests.
- **Keep in mind**  The knee study in fp-ts8 uses these surfaces. Tell its owner before the contact faces move.

### C06.1 · Share each limb's space among its muscles by volume

`fp-wxdh` · P1 · Part of C06 · Requires C12.1 · Feeds C06.2, C06.3, C06.4, C06.5, K06

Real muscles fill a limb with no gaps and no overlap. Drawn one at a time, they never will.

The 52 leg muscles are separate lofts with hand-set radii. Nothing makes their volumes right, fills the space between bone and skin, or stops overlap. The fitted man's thigh holds 10.9% of body mass, against about 14% published, and no part of the model could notice.

Treat it as sharing out space. Take the region between bone and the inner face of the fat (C12.1). Give each muscle a centre line from origin to insertion and a target volume from published regressions on height and mass. Assign every point to the muscle with the lowest cost, measured as distance to the centre line minus a weight. For any set of targets that add up to the region there are weights that meet them exactly, found by maximising a concave function. This is semi-discrete optimal transport. Fit section curves to each cell and loft them in Sculta, so every shipped solid still regenerates from source. Solve a smooth flow from origin to insertion inside each cell for its fibre directions. Whole pieces are not guaranteed by the method, so test for them.

- **Unit and negative tests**  Three discs with known targets reproduce the closed-form boundary. Every muscle meets its target volume within 1% before lofting and 3% after. Overlap is under 0.5% of volume and unfilled space under 2%, reported as connective tissue. Every cell is one connected piece from origin to insertion. Fibres never leave their muscle. Targets that exceed the region are refused, with the shortfall named.
- **End-to-end evidence**  Solve both legs of a lean, an average and a heavy adult. Compare five sections with published cross sections. Log volumes, overlap, gaps, iterations and time, before and after.
- **Keep in mind**  Legs first, since their bones and attachments exist. If the targets do not fit the region, the skin is wrong: send that to K02. The shipped files stay Sculta sources, as G01 requires. If thin or sheet-like muscles come out ragged, keep those as lofts, remove their space first and share the rest.

### C06.2 · Add the shoulder and upper arm muscles

`fp-sksl` · P1 · Part of C06 · Requires C06.1, C04.1, C04.2 · Feeds K06, J12

The shape of a shoulder is muscle.

No arm muscle exists.

Add deltoid in three parts, the four rotator cuff muscles, teres major, biceps with two heads, brachialis, coracobrachialis and triceps with three heads, with named bone areas, tendons and wrapping surfaces. Take volumes from published imaging of the upper limb and share the space by C06.1.

- **Unit and negative tests**  Origins and insertions lie on bone within 1 mm. Volumes meet their targets. Moment arms at shoulder and elbow have the right sign through the range and lie within published spread over 80% of it. Nothing leaves the skin at rest, in reach and overhead.
- **End-to-end evidence**  Arm at rest, raised and bent from four views for three adults. Log volumes, attachment error, moment arm overlays and containment.
- **Keep in mind**  Compare the deltoid's edge with the surface made in K11.1 and record the difference for K06.

### C06.3 · Add the trunk and neck muscles

`fp-5bqm` · P1 · Part of C06 · Requires C06.1, C03.2, C04.1 · Feeds K06, C10

Posture, breath and the visible shape of the torso come from muscles that are missing.

No muscle exists above the hip.

Add chest muscles, serratus, the four layers of the abdomen with their sheath, the back columns, latissimus, trapezius, rhomboids, intercostals, diaphragm, and the main neck muscles. Model sheets as thin solids on the ribs and share the remaining volume by C06.1.

- **Unit and negative tests**  Sheets keep a positive thickness and never pass through ribs or each other. The diaphragm closes the chest. Attachments lie on bone or on the named sheath. Volumes meet their targets. Bend, twist and reach keep everything inside the skin.
- **End-to-end evidence**  Front, back and side with skin off, layer by layer, at rest, twisted and reaching for three adults. Log volumes, thickness, crossings and containment.
- **Keep in mind**  Large. Land the outer muscles that shape the skin first, then the deep ones. C10 needs diaphragm and intercostals.

### C06.4 · Add the forearm and hand muscles with their tendons

`fp-tkmp` · P1 · Part of C06 · Requires C06.1, C04.3 · Feeds G06, D08

A finger moves because a muscle near the elbow pulls a tendon through the wrist.

Fingers turn on joints with no tendon. The surface shows drawn tendons on the back of the hand.

Add the forearm flexors and extensors, their tendons through the wrist, the sheaths and pulleys that hold them against the fingers, and the small muscles of thumb, little finger and palm.

- **Unit and negative tests**  Every tendon stays inside its sheath and within 1 mm of its bone at each pulley through a fist. Fingertip pull moves the correct joints and no others. Excursion matches published values within their spread. Removing a pulley makes the tendon bow out, and the test sees it.
- **End-to-end evidence**  Fist, pinch, spread and wrist bend from both sides for three hands. Log excursion, moment arms, crossings and skin clearance.
- **Keep in mind**  Instruments and tools (D08, F05, F06) depend on this. The drawn tendons of the surface should then follow these.

### C06.5 · Add the muscles of the face and jaw

`fp-5q0d` · P1 · Part of C06 · Requires C06.1, C03.1 · Feeds C08, K08

Expressions are named after muscles that the model does not contain.

PinkCreek is authoring about thirty facial actions as shape changes with a pull direction. There is no muscle behind any of them.

Add masseter, temporalis and the two pterygoids as solids sized by C06.1, and the thin facial muscles as strips from bone to skin. Check the pull direction of each authored action against its strip.

- **Unit and negative tests**  Every action's mean displacement points along its muscle within 25 degrees. Strips stay between skull and skin at rest and in action. The jaw muscles close the jaw and open against the right sign. A reversed strip fails.
- **End-to-end evidence**  Face with skin off at rest and in eight actions. Log angle between muscle and motion for each action, thickness and crossings.
- **Keep in mind**  Report disagreements to K08 and do not change its shapes from here.

### C12.1 · Map the thickness of fat over the body

`fp-w9y7` · P1 · Part of C12 · Requires K14 · Feeds C06.1, K06, J07.1

Everything under the skin starts where the fat ends, and we do not know where that is.

Body fat is one number that widens the surface. No map says how thick the layer is anywhere. C12 owns tissue layers and waits for organs and growth.

Collect published skinfold and ultrasound thickness at 20 or more sites by sex, age and body fat. Spread them over the surface with a Gaussian process, a smooth estimate that also reports its own uncertainty, using distance along the skin. Condition it on the total: the map times area and density must equal the person's fat mass, less the published share stored inside. Return the inner surface, skin moved inwards by the map.

- **Unit and negative tests**  At every site the map returns the published mean within its spread. Fat mass closes within 1%. Thickness is positive everywhere and thin over shin, eyelid and back of hand. The inner surface has no crossing at armpit, groin or between fingers. Uncertainty grows with distance from a site. Swapping the sexes changes hip and belly the right way.
- **End-to-end evidence**  Maps and five sections for lean, average and heavy men and women. Compare with held-out sites and permitted public MRI distances. Log closure, minimum thickness and uncertainty.
- **Keep in mind**  Keep the skin fixed: this finds what is under it. If fat does not fit, the outer shape is wrong, so report that to K02. If sites conflict between studies, prefer ultrasound to calipers and widen the stated uncertainty.

## Physical motion through FrankenSim

FrankenSim already solves articulated bodies, contact and soft solids. These items connect a fitted person to it one testable step at a time: check, balance, correct, fall, track, then compare with measured people.

### J01 · Load a fitted person into the FrankenSim articulated solver

`fp-lkz` · Closed. An optional crate, `fp-mbd`, hands a fitted person to FrankenSim's articulated solver as 15 links. Its 11 tests pass on 2026-12-22: mass and inertia survive, free fall, a pendulum and a one-foot stance match hand calculation, and joint loads agree with `loads.rs`. Joint limits, contact and muscles are not handed over yet; see J04 and J12.

### J02 · Keep the default squat balanced over its feet

`fp-7xj` · P0

The first motion a new user plays is one that would tip a person over.

The default squat is balanced at 2, 2.5 and 4 s with 32 to 55 mm to spare. At 1.5 s 4 of 37 samples leave the feet. Plié, reach and wave are balanced. The default walk leaves the feet in 2 of 61 samples for the average man (18 mm) and the tall man (4 mm).

Left to do. Stop early with a reason when a joint limit prevents balance. Fast tempo, the walk and carried loads need the general method: J03.1 and J10. Close this after the report for impossible depth.

- **Unit and negative tests**  At default speed no sample leaves the feet for any example body, with at least 10 mm to spare, including both direction changes. Feet do not move. Joint limits hold. Faster tempo degrades with a report and never silently.
- **End-to-end evidence**  Run all example bodies at three tempos with and without a carried load. Log margin over time, depth, joint angles, friction and moments. Capture the side view at the bottom.
- **Keep in mind**  Reuse the walk's pelvis solver. J03 later replaces both with one general method. Add the check to the standard test run, because the fault was visible in our own report.

### J03 · Turn any authored clip into motion a body could perform

`fp-3kt` · P1 · Requires J02, K03, J01, J03.1, J03.2 · Feeds J05, B06, B07

Reporting that a motion is impossible is useful. Returning the nearest possible one is what animators and robots need.

Each preset is balanced by its own special case or not at all. `loads` describes a violation and changes nothing.

For a clip and a contact schedule, find the closest motion whose total momentum change is explained by contact forces inside the friction cones and foot outlines. Solve first for the centre of mass path and angular momentum as a convex program, then for joint angles that realise it, and repeat until they agree. Hold hand and foot targets, joint limits and speed limits. Return the changes made and the price of each constraint.

Split into J03.1 and J03.2, which can be worked on separately.

- **Unit and negative tests**  A feasible clip returns unchanged. A shifted squat returns to balance. An impossible leap returns an infeasibility certificate that names the constraint. Results converge as the time step halves.
- **End-to-end evidence**  Process every preset and three deliberately broken clips. Log distance from the original, contact force history, friction use, solve time and iterations. Capture before and after side by side.
- **Keep in mind**  This still assumes joint torque is unlimited. J05 adds strength.

### J03.1 · Find the nearest path of the body's centre that the feet can support

`fp-roso` · P1 · Part of J03 · Feeds J03.2, J10

Most impossible motion can be seen from two curves: where the centre of mass goes and how fast the body turns.

`balance.rs` moves the pelvis with a formula written for the squat and another for the walk. The default walk still leaves the feet in 2 of 61 samples, by up to 18 mm, for the average and the tall man. Squats faster than about 2 s leave them as well: 4 of 37 samples at 1.5 s.

For a clip and its contact schedule, find the centre of mass path and spin nearest to the original for which ground forces exist inside the friction cones and the foot outlines. Force times lever arm makes the problem non-convex, so alternate: fix the path and solve for forces, then fix the forces and solve for the path. Each half is a convex program for FrankenSim's quadratic solver. When a half has no answer, its solver returns a certificate. Translate it into a sentence: which contact, when, and how much force is missing. A certificate from one half proves only that this path, or this plan of forces, cannot work. The vertical balance alone is convex, so its certificate rules out every motion with that contact schedule. Say which kind was found.

- **Unit and negative tests**  A feasible clip returns unchanged to rounding error. A path shifted 5 cm returns inside the feet. A leap with no push-off is refused by the vertical balance, and that certificate checks by hand. A path that one half rejects but another path could satisfy is never reported as impossible. The objective never rises between rounds. Halving the time step changes the path by under 2 mm.
- **End-to-end evidence**  Run every preset at three speeds on six adults. Log distance from the original, force history, friction use, rounds, time and certificates. Plot before and after.
- **Keep in mind**  Uses only the mass model we have, so it can start now. State that rounds reach a local answer. The published starting point is centroidal dynamics. Stop rule: if alternation has not settled within 30 rounds on the presets, solve both halves together with a trust region.

### J03.2 · Recover the joint angles that follow the supported path

`fp-qadf` · P1 · Part of J03 · Requires J03.1, J01 · Feeds J05, J06.2, J10

A path of the centre of mass is not yet a motion.

No solver spreads a correction over the whole body. Each preset has its own.

Find joint angles near the original whose centre of mass and spin follow the path of J03.1, with hands and feet held, joint and speed limits kept and small accelerations preferred. Use FrankenSim's momentum matrix from the 15-link model. Alternate with J03.1 until both agree, and return a clip with a list of what changed.

- **Unit and negative tests**  Centre and spin match within 1 mm and 1% of peak. Planted feet move by under 0.1 mm. Every joint and speed limit holds. The changed clip passes `loads` with no unsupported sample. A clip with contradictory hand targets is refused by name.
- **End-to-end evidence**  Every preset and three broken clips, before and after on film. Log changes by joint, rounds, residuals and time.
- **Keep in mind**  When this passes on squat and walk, delete the two special cases in `balance.rs`.

### J04 · Let the body stand, slump, fall and land under gravity

`fp-v9p` · P1 · Requires J01 · Feeds D03, J05, J12

The simplest proof that dynamics are real is a body that falls down when nobody holds it up.

The optional solver (`bf6dbc1`) can drop a person, let one go from standing or hold them up. FrankenSim moves 15 links and solves contact with friction. Passive joints, stops and contact points come from this project. The result can be saved as a clip.

Verify the separate locked solver build, fall replay and limitations in M02. J12 moves joint stops, passive terms and contacts into FrankenSim's own world.

- **Unit and negative tests**  Free fall matches the closed form. Total energy never rises without work. Contact force averages to body weight at rest. Halving the step changes the landing time by under 1%. No limb passes its limit or sinks more than 2 mm.
- **End-to-end evidence**  Drop, slump and stand four body types. Log energy, momentum, contact forces, penetration, limit impulses and step refinement. Film each and check that resting positions look like a person lying down.
- **Keep in mind**  Impact numbers here are not injury predictions. The qualification text must travel with the exported clip.

### J05 · Follow a clip using only the strength a person has

`fp-2ys` · P1 · Requires J03, J04, J05.1 · Feeds D05

Weight and effort become visible when the body has to work for each position.

No controller exists. fp-f1j asks for one that is driven by muscles and depends on muscle geometry that will take a long time. FrankenSim has no trajectory optimiser, but it has a quadratic solver (`fs-solver/src/qp.rs:711`).

At each step choose joint accelerations, contact forces and torques together, minimising tracking error under the equations of motion, friction cones and torque limits. Take limits by joint, angle and speed from published strength data, scaled by the person's muscle and age. Add small ankle, hip and step recovery. Report saturation and failure plainly.

- **Unit and negative tests**  With generous limits it reproduces a feasible clip within 2 degrees. With weak limits it fails at the joint predicted by hand calculation. A side push below the threshold recovers and one above it falls. Runs repeat exactly.
- **End-to-end evidence**  Perform squat, walk, carry and a push at three strength levels. Log torque use, tracking error, contact forces, solve time and failure times. Compare normal and weak runs on film.
- **Keep in mind**  Remove fp-f1j's need to invent a controller. When muscles exist, they replace the torque limits and nothing else changes. J05.1, the strength table, needs nothing else and is ready now. FrankenSim's world already limits muscle and motor force (J12).

### J06 · Match the walk to measured human gait

`fp-j1o` · P1 · Requires K03, J01, J06.1, J06.2 · Feeds D05

Everyone is an expert on how people walk.

Six adults at default speed peak at 2.1 to 3.0 N·m/kg at the hip, 1.9 to 2.8 at the ankle and 1.1 to 1.4 at the knee. Published peaks at hip and ankle are about 1 to 1.5. The pelvis now turns by a fixed 5 degrees. Arms still follow a sine wave, the trunk is rigid and the hands stay open.

Collect published mean and spread curves for joint angles, moments, ground force, pelvis motion and arm swing across speeds, with sources and terms. Fit the gait parameters to them for each person's size with J03's constraints in force. Let arms follow from momentum balance in place of a timer. Keep a held-out speed.

Split into J06.1 and J06.2, which can be worked on separately.

- **Unit and negative tests**  Every curve lies within two standard deviations over at least 90% of the cycle at three speeds. Ground force has two peaks. Speed, step length and cadence stay consistent. Children use child data or are reported as unqualified.
- **End-to-end evidence**  Generate slow, normal and fast walks for four people. Publish overlay plots, residual tables, foot slip and videos from the side and front. Include the held-out speed.
- **Keep in mind**  Published averages only. No recorded motion is copied into the product.

### J06.1 · Collect gait curves and score the walk against them

`fp-taoj` · P1 · Part of J06 · Feeds J06.2, J11

The walk has been called wrong three times, and each time from two or three numbers.

Peaks at default speed for six adults are 2.1 to 3.0 N·m/kg at the hip, 1.9 to 2.8 at the ankle and 1.1 to 1.4 at the knee. Published peaks at hip and ankle are about 1 to 1.5. No curve is compared over the cycle. Thighs are 3 points of body mass too light and the trunk about 10 too heavy, which changes every moment.

Record published mean and spread over the cycle for joint angles, moments, powers, ground force, pelvis motion, arm swing, step length and cadence at three or more speeds, with source, sample and terms. Add `people loads --against gait`, which overlays a clip and reports the share of the cycle inside two standard deviations. Report how much of each error comes from mass and how much from motion by swapping in published segment masses.

- **Unit and negative tests**  A published mean scored against itself is 100% inside. A curve shifted by 10% of the cycle fails. Units, sign and side conventions are checked with one hand-worked frame. A missing curve is named, never counted as a pass.
- **End-to-end evidence**  Score the present walk for six adults at three speeds. Save overlays, the table of failures and the split between mass and motion.
- **Keep in mind**  Averages from publications only. The score is the target for J06.2 and must exist first.

### J06.2 · Solve one stride as the cheapest motion that repeats

`fp-4wkv` · P1 · Part of J06 · Requires J06.1, J03.2 · Feeds J11, D05

People walk the way they do because other ways cost more. An authored sine wave cannot know that.

`walk.rs` sets fixed phases, 5 degrees of pelvis turn and 4 of drop, and swings the arms on a timer. The hands stay open and still and the trunk is rigid. Hip moments are about twice the laboratory's.

Write half a stride of the 15-link model as Fourier series, with the other half its mirror image. Minimise joint effort divided by strength, plus a term for smoothness, subject to the equations of motion, contact inside the feet, foot clearance, speed and joint limits. FrankenSim has inverse dynamics and velocity derivatives, and no trajectory optimiser, so write the outer loop as a sequence of quadratic programs here. Arms, trunk and pelvis move because that lowers the cost. Report whether a small push dies out from the growth factors of the cycle.

- **Unit and negative tests**  A pendulum recovers its natural period and motion. Doubling the number of terms changes joint angles by under 1 degree. The stride repeats to rounding error. Arm swing appears with the arm terms set to zero at the start. At least 90% of the cycle lies inside two standard deviations at a speed that was not used for tuning. Making the arms massless must remove their swing.
- **End-to-end evidence**  Slow, normal and fast strides for six adults, with overlays from J06.1, cost by joint, iterations, time, and film from the side and front.
- **Keep in mind**  Keep the authored walk until this passes on all six. Solve offline and store the few coefficients per body type, so export stays fast. Stop rule: if the solver does not converge on all six adults, fit the same Fourier terms directly to the curves of J06.1 with the constraints of J03 in force. That gives a measured walk without claiming why people walk that way.

### J07 · Bake simulated flesh into shape corrections for the renderer

`fp-3rt` · P1 · Feeds C13

Bent joints need flesh that keeps its volume. The viewer cannot run a tissue solver, and it does not have to.

Skin corrections are drawn and do not conserve volume, as `flexion.rs` says. Measured on 2026-12-22 against standing, for a man, a woman and a heavy man: T-pose +4.9, +4.4 and +3.8%; plié +8.7, +8.4 and +5.0%; sitting +2.6, +3.6 and +0.1%; hips at 110 degrees +0.4, +1.3 and −3.5%. Flesh barely changes volume, so each of these is error.

Embed one thigh and knee in a coarse volume mesh with bone as moving boundary and separate stiffness for muscle and fat. Solve offline across a grid of joint angles with self-contact. Subtract linear skinning and compress the difference to a few shapes with smooth angle-dependent weights. Ship those as ordinary morph targets or in the existing corrective path. Extend to elbow, shoulder and hip once the knee passes.

- **Unit and negative tests**  Compression keeps 95% of the correction's energy and the largest error is under 1 mm. Limb volume changes by under 2% through flexion. No element inverts. The bind pose is untouched. Two mesh sizes agree within 1 mm. A deliberately soft cage must fail the volume check.
- **End-to-end evidence**  Compare linear skinning, today's correctives and the baked shapes at nine knee angles on three bodies. Log section areas, volume, contact, bone clearance, export size and frame time.
- **Keep in mind**  Tissue stiffness must come from cited measurements and be reported as uncertain. FrankenSim's tetrahedral mesher handles simple solids, so budget time for a robust cage. This is the first slice of fp-1cr.

### J07.4 · Cancel the volume error of today's corrections with one pressure per region

`fp-krzj` · P1 · Part of J07 · Feeds K11.1, J07.2

Solved flesh is months of work. Most of the error it would remove is one number per body region.

The average man gains 3.8 litres in a T-pose and 6.8 in a plié. Spread over a shoulder or a hip that is a layer about a centimetre thick, enough to see.

For each region that a joint bends, move the skin along its normal by a smooth weight times one unknown pressure, and choose the pressure so that the region keeps its resting volume. Volume is a cubic in that unknown, so one Newton step from the linear estimate is enough, and a second confirms it. Hold the skin over bone, where flesh is thin (C12.1 once it exists, girth sites until then). Apply it in the library and store it with the existing correction shapes, so exports carry it.

- **Unit and negative tests**  A cylinder bent by linear skinning returns to its closed-form volume within 0.1%. Whole-body volume changes by under 1% in every preset and at every single-joint limit on six adults. The resting pose is untouched. No new self-intersection. Skin over shin, elbow point and collarbone moves by under 1 mm. The present build must fail.
- **End-to-end evidence**  The volume table of 2026-12-22 (14 poses, three bodies) before and after, sections at shoulder, hip and knee, and photographs of T-pose and plié. Log pressures by region and pose.
- **Keep in mind**  This fixes the amount of flesh and not where it goes. J07 replaces it joint by joint. Keep it as the fallback where no solved shape exists. The script is `out/reality-2026-12-22/scripts/volume.py`.

### J08 · Collect leg muscle parameters with their sources

`fp-u4m` · P1 · Requires K07 · Feeds C07

Muscle force needs numbers for fibre length, tendon length, area and fibre angle. The project has none.

FrankenSim supplies activation, force curves and wrapped tendon paths. It has no parameter set, no elastic tendon and no fibre angle. C07 assumes that parameters exist.

Tabulate the leg muscles already in the catalog with architecture values from published dissection and imaging studies. Record source, sample, age, sex, spread and scaling rule for each number. Compute moment arms from the authored paths and compare them with published curves. Mark each missing value as missing.

- **Unit and negative tests**  Every number has a source and unit. Scaling to another body preserves operating fibre range. Moment arms equal the derivative of path length within 1%. Peak joint torque from the table lies within published strength ranges or is flagged.
- **End-to-end evidence**  Produce a report for hip, knee and ankle across their ranges on three bodies, with overlays, residuals and a coverage table. List parameters to request from FrankenSim, including tendon stretch and fibre angle.
- **Keep in mind**  Facts and measurements only. Check the terms of every source and copy no model files.

### J09 · Keep a standing person alive with breath, sway and shifting weight

`fp-yhv` · P0 · Feeds H14

Viewers recognise a statue in under a second. Living people never hold still.

The `stand` pose is constant. Breathing exists as a separate pressure example that never moves the exported chest. The pelvis controls this needs are on main.

Generate an idle clip of any length. Drive sway with a balance model of an inverted pendulum with delayed ankle and hip correction, tuned to published centre-of-pressure statistics. Expand ribs and belly by a stated tidal volume and rate. Add occasional weight transfer, small head and hand motion and gaze changes. Use a seed, so a clip can be repeated.

Split into J09.1 and J09.2, which can be worked on separately.

- **Unit and negative tests**  Sway area, speed and frequency content fall within published ranges for healthy adults. Lung volume change matches the requested breath within 5%. Feet do not slide. A frozen clip must fail the sway check. The clip loops without a jump and the same seed reproduces it exactly.
- **End-to-end evidence**  Record 30 s idles for four people. Log centre of pressure, volume, joint speeds and contact margin. Show a frozen frame beside the idle at full speed and note which looks alive.
- **Keep in mind**  Keep amplitudes small. Overdone idle motion looks worse than stillness.

### J09.1 · Breathe, sway and shift weight while standing

`fp-rwjx` · P0 · Part of J09 · Feeds J09, H14.1

A person who stands still is still moving everywhere.

The standing pose is a constant.

Drive sway with an inverted pendulum corrected by delayed ankle and hip responses, tuned to published centre-of-pressure statistics. Widen ribs and belly by a stated breath volume and rate, with the shoulders rising slightly. Shift weight from leg to leg at natural intervals, with the pelvis dropping on the free side. Make the clip loop and repeat from a seed.

- **Unit and negative tests**  Sway area, speed and spectrum fall inside published ranges for healthy adults. The change in trunk volume matches the breath within 5%. Feet move by under 0.1 mm. A frozen clip fails the sway test and a doubled amplitude fails the upper bound. The loop has no jump in position or speed.
- **End-to-end evidence**  30 s for four adults. Log centre of pressure, volume, joint speeds, margin and film beside a frozen frame.
- **Keep in mind**  Keep it small. The pelvis controls it needs are already on main.

### J09.2 · Move the eyes, lids and hands when nothing happens

`fp-jblc` · P0 · Part of J09 · Requires K08.1 · Feeds J09, G03, H14

A fixed stare and flat open hands are what a viewer notices first in our film.

Gaze is constant in every preset and nobody blinks. In the walk both hands stay open with straight fingers, as if cast.

Give gaze a target and let the eyes reach it in jumps whose peak speed follows the published relation to their size, with the head following late for large turns, and small drifts and jumps while looking. Blink 10 to 20 times a minute with a fast close and a slower open, more often with a large gaze shift, and let the lid follow the eye. Rest the hands in their natural curl, more bent towards the little finger, loosened and swung by the arm's motion with a short lag.

- **Unit and negative tests**  Jump speed and duration follow the published curve within 10%. Both eyes meet at the target within 0.2 degrees. Lids close fully in every blink and never cross. Blink intervals pass a test against the published distribution. No finger is straight at rest. A frozen gaze fails. The same seed repeats the clip.
- **End-to-end evidence**  A 20 s portrait and a 10 s walk for two adults. Log gaze, speed against size, blinks, lid gap and finger angles, with a frame-by-frame sheet of one blink.
- **Keep in mind**  Check that K08 supplies the lid action before enabling blinks. Gaze and hands can proceed independently. G03 keeps the shape of lids and tears. B08 (fp-d62) keeps speech and planned gaze.

### J10 · Lean and step so that a load can be carried

`fp-k5li` · P1 · Requires J03.2 · Feeds F02, J11

Pick up a heavy bag in one hand and your whole body leans away from it. Ours does not notice.

`people loads` on a walk with 20 kg in the left hand finds the centre of pressure outside the feet in 61 of 61 samples, by up to 154 mm, with ankle moments of 4.7 N·m/kg. The motion is the same as without the load. No issue owned this; J02 lists carried loads as open.

Add the load to the mass model before the path of J03.1 is solved, at the hand or hands that hold it. Let trunk lean, hip shift, free arm and step width share the correction by their cost. Report the lean, and the heaviest load the person can hold before a stated joint runs out of strength.

- **Unit and negative tests**  Zero load returns the plain walk. The lean points away from the load and mirrors when the load changes hands. No sample is unsupported at 5, 10 and 20 kg. Two equal loads give no lean. An impossible load is refused and names the joint.
- **End-to-end evidence**  Six adults with 0, 5, 10 and 20 kg in the left, right and both hands, standing and walking. Log margin, lean, step width, moments and film from the front.
- **Keep in mind**  Compare lean and step width with published load-carriage studies. This also serves the commissary cook of F02.

### J11 · Walk fast, then run

`fp-j4s5` · P2 · Requires J06.2, J05.1 · Feeds D05, F04

A human body that cannot hurry is half a body.

`people animate --motion walk --speed 2.0` is refused, because the hip would pass its 20 degree limit of extension. At 1.6 m/s the hip peaks at 3.55 N·m/kg and 4 of 61 samples are unsupported. No task covers running.

Raise the speed in J06.2 step by step from the last solution. Let pelvis turn, cadence and push-off carry the extra stride. Allow a contact schedule with a flight phase and let cost choose between walking and running. Add a landing with a bent knee and forefoot, midfoot or heel strike.

- **Unit and negative tests**  Walking reaches 2.0 m/s with every limit held. The cheapest gait changes from walk to run between 1.8 and 2.3 m/s, where people change. In flight only gravity acts, checked on the centre of mass. Peak ground force in a 3 m/s run lies between two and three body weights.
- **End-to-end evidence**  Speeds from 0.8 to 4 m/s for four adults. Log gait chosen, cadence, stride, cost of transport, ground force and film.
- **Keep in mind**  Report the speed at which each body runs out of strength instead of faking a sprint.

### J12 · Load the person into FrankenSim's world with limits, tendons and muscles

`fp-qzbb` · P1 · Requires J04, J01 · Feeds C06, C07, J05, D03

FrankenSim already steps bodies with contact, joint stops, wrapped tendons and muscles in one world. We rebuild parts of it by hand.

`fp-mbd` hands over 15 links and leaves joint limits, passive stiffness and contact points to our own code. Ball-joint limits are listed and not enforced by the solver. FrankenSim's `fs-runtime` loads a model description with tendons that wrap spheres and cylinders (`articulated/wrap.rs`), muscles with activation, force-length and force-velocity curves, contacts and limits, and tests a 29-joint humanoid. C06 and C07 were written before we knew this and ask us to build it.

Write the fitted person as that model description in memory: links, inertias, joints, limits, contact shapes, exclusions, passive joint terms, and the atlas muscles as wrapped paths between their named attachments. Load it, step it and read back poses. Keep the present bridge as the reference to compare against. List what FrankenSim's muscles lack, which today is fibre angle and an elastic tendon, and file those upstream.

- **Unit and negative tests**  Mass, centre and inertia survive to 1e-9. Free fall, pendulum and one-foot stance match the present bridge within 0.1%. A knee driven past its stop is held by the solver. Path length and moment arms equal our own within 1% for every leg muscle, and the arm equals the derivative of length. A muscle with a swapped origin fails.
- **End-to-end evidence**  Load six adults. Drop, stand and swing each through both paths. Log differences, step time, solver receipts and every muscle that could not be expressed. Report how fast a second of motion runs, since J05 will call it thousands of times.
- **Keep in mind**  Pin a clean FrankenSim revision and record it. Keep this outside the default build with `fp-mbd`. Start with the falls in `bf6dbc1`. If a clean revision cannot load the leg muscles, show the skeleton with limits and contacts separately and record the missing capability upstream.

### J13 · Let soft tissue lag, wobble and settle

`fp-j3dd` · P1 · Requires J07.2 · Feeds H14, J11

Flesh arrives late. Without that, a walking body looks carved.

Every point of the skin follows the bones exactly. Nothing in the tracker asks for secondary motion of soft tissue, although hair already swings.

Take the tissue cage of J07, find its lowest vibration shapes around each region, and drive them with the acceleration of the bones. Keep five to ten shapes for each thigh, calf, belly, seat, chest, breast and upper arm, with a second-order term for large motion. Each shape is one damped spring, so step it with its exact solution, which cannot blow up at any frame rate. Export the result as morph tracks. Set stiffness and damping from published vibration tests.

- **Unit and negative tests**  A held pose stays still. A step in acceleration gives the closed-form ring and decay. 24, 60 and 240 frames per second agree within 2% of peak. Volume changes by under 1%. Doubling the damping shortens settling by the predicted factor. Lean bodies move less than heavy ones. Rigid tissue removes the effect.
- **End-to-end evidence**  Walk, heel drop and a stop from a walk for lean, average and heavy adults of both sexes. Log peak lag, frequency and decay by region against published values, and film each with the effect off and on.
- **Keep in mind**  Keep it subtle: too much is worse than none. It reads motion and never changes the balance result. If exact tissue shapes are late, use the same springs on the regions of K14 and replace the shapes later.

### J14 · Flatten flesh against seats, floors and hands

`fp-nixw` · P1 · Requires J07.1 · Feeds C13, F03, H14

A seated person today floats a little above the seat and keeps a round thigh.

The seated preset has no seat. Feet meet the floor as if both were stone. FrankenSim has a tested contact step for soft bodies with embedded surfaces (`fs-solid/src/flex_contact_step.rs`), and nothing here calls it. C13 waits for full anatomy.

Press the tissue cage of J07 against a flat or gently curved support with the body weight that D04 gives that contact. Solve the resting shape, store it as a correction driven by contact force, and apply it to thighs and seat on a chair, heels and forefoot on a floor, and forearm or palm on a table. Return the pressure map, so that skin can pale under load.

- **Unit and negative tests**  Total contact force equals the weight carried within 2%. The surface lies on the support within 0.5 mm and never below it. Volume changes by under 1%. Peak and mean seat pressure fall within published ranges for a flat hard seat. Zero load gives the unloaded shape. Halving the cage size changes the outline by under 1 mm.
- **End-to-end evidence**  Six adults on a hard seat, standing on a floor and leaning a forearm on a table. Log force, area, pressure map, depth, volume, iterations and photographs from the side and below.
- **Keep in mind**  Tissue stiffness is uncertain: run low, middle and high values and show all three. H13 uses the pressure map for colour. C13 keeps contact of the full anatomy, and D03 the contact of rigid bodies.

## Keeping main honest

Small items that stop the record and the program from drifting apart.

### L01 · Check every commit locally before it reaches main

`fp-e0y` · Closed on d28e44a. `scripts/check_commit.py` checks a commit in a clean checkout, in 73 s once built. Its fast set leaves out the acceptance run, which is how L04 went unnoticed. Installing the push hook is the owner's choice.

### L02 · Stop debug builds from crashing in the reach command

`fp-rxd` · Closed. Debug builds of `people reach` no longer crash, and a test validates every command definition.

### L03 · Say plainly in the README what the body still lacks

`fp-f2d` · P1

A reader should learn the limits before they find them.

The README inventory landed in `33cd6a2`. Verify it using the same binary that ships and reconcile the descriptive text with the public bindings.

State the limitations of age detail, external coverage, soft-tissue motion, running and load response. Keep surveyed variation distinct from estimated controls, and identify the detailed export's hair and the Wasm mechanics subset.

- **Unit and negative tests**  A test compares the table's counts with `people anatomy --json` and fails when they differ. Every command in the table runs.
- **End-to-end evidence**  Follow the README from a clean checkout and log each command and result. Ask someone who has not seen the project to list what it cannot do.
- **Keep in mind**  Keep it factual and brief. The plan holds the reasoning.

### L04 · Make the acceptance script pass on main

`fp-t6wl` · P0 · Feeds E10, K11.1, K11.2, K11.3, K11.4

The full acceptance run failed at the previous checkpoint. A current clean replay is required.

At `5811a1b`, `python3 scripts/accept.py` exited 1 on the adult with `chest tape includes left arm`. With arms down the horizontal cut joined chest and upper arms into one loop. An exploratory run skipped that failure and passed the remaining steps. Keep the complete gate.

`6a9d5c0` changed chest tape handling and `c48c5bd` announces omissions in fast checks. Recheck the actual cut and the reason for a missing value independently. Confirm the full command list, worker exit and artifact checks. Distinguish omitted acceptance from its last known result.

- **Unit and negative tests**  The script passes on all built-in people. Chest girth for the six adults agrees with the independent section within 0.1 mm and with the survey within two standard deviations. A body whose arms touch the chest returns a reason and no number. Restoring the old armpit fails again.
- **End-to-end evidence**  Run the full gate on the commit before and after. Save both logs, tapes for the grid, digests and exit codes.
- **Keep in mind**  Check the latest results on fp-cfu and fp-icy. Report the first failing invocation and retain the rest of the log. Worker refusal leaves the result unverified.

### L05 · Print the source revision in `people version`

`fp-38uk` · P1 · Feeds E10, H08.1

Nobody can tell which build made a file.

`people version` prints 0.1.0 for every build. On this Mac the binary in `~/.cargo/bin` was older than main and gave no sign of it. Exported files carry the body digest and not the program that wrote them.

At build time record the commit, whether the tree had changes, the target and the digests of the packed assets. Print them in `version` and `version --json`, and write them into every export's metadata. A build from an archive without Git says unknown. Do not read the clock, so that two builds of one commit stay identical.

- **Unit and negative tests**  Two clean builds of one commit give the same bytes. An edited file marks the build as changed. A build without Git works and says unknown. The metadata survives an independent GLB reader. Wasm reports the same fields.
- **End-to-end evidence**  Build from a clean clone, an edited tree and an archive. Save the three outputs and the metadata of one export each.
- **Keep in mind**  Add a line to `scripts/check_commit.py` that warns when the installed binary is older than main. The owner wants a current Mac binary at all times.

### L06 · Build the pinned Sculta as part of verification

`fp-h4i2` · P1 · Feeds E10

The promise that every shape regenerates from source is only as good as the last time someone tried.

`scripts/rebuild.py` looks for `/dp/sculta/target/release/sculta`, which does not exist on this Mac, and stops. After we built the pinned revision bdf8553 from an archive, two passes matched `assets/` byte for byte. The Sculta checkout itself has moved on to 729f70e.

Add an option that exports the pinned revision with `git archive` into the output folder, builds it there and uses it, leaving the Sculta checkout untouched. Keep the built program by revision for later runs. Refuse a program whose revision is not the pinned one, unless a flag accepts it. Add the pass to the full gate.

- **Unit and negative tests**  A clean machine with only the checkouts passes with one command. A changed recipe, a changed asset and a wrong Sculta revision each fail by name. A second run reuses the build. The Sculta checkout's status is unchanged.
- **End-to-end evidence**  Run from a clean clone. Save revisions, build time, digests of both passes and exit codes.
- **Keep in mind**  Also test the present Sculta head and report differences, so that a later change of pin is a known quantity.

### L07 · Draw the whole anatomy overlay within the shader limit

`fp-hky7` · P1 · Feeds E04

The one view that shows bones, muscles and skin together does not open.

`people anatomy --example adult --layer all --overlay` exports 17 MB with 244 separate meshes. The studio stops with `THREE_NODE_PROGRAM_LIMIT: Native node shader byte budget exceeded`. Bones alone (171 meshes) and single layers draw. The only mention in the tracker is on a closed issue.

Find which material exceeds the budget. Merge parts that share a material and a layer into one mesh, and keep the part number per vertex so that picking still works. Keep translucent skin on the simplest material that can be translucent. Stay within the limit; do not ask to raise it.

- **Unit and negative tests**  Every layer and the full overlay draw on Metal with a receipt. Merged and separate exports give the same picture and the same part under the same pixel. Part names, sides and counts are unchanged. A deliberately heavy material still fails with a clear message.
- **End-to-end evidence**  Photograph all layers and the full overlay, standing and seated. Log meshes, draws, shader bytes, file size and picked parts.
- **Keep in mind**  More anatomy is coming, so test with four times the present number of parts.

### L08 · Check the whole program by its symmetries

`fp-3yse` · P1 · Feeds E10

Swapped sides, wrong signs and lost units hide from tests that compare against the program's own output. A symmetry needs no reference.

Single modules have mirror tests. Nothing checks a whole request. A probe on 2026-12-22 found that posing twelve left and right pairs adds no error of its own, and that the resting body is uneven by design: up to 2.1 mm in the face and 0.9 mm elsewhere, which no document states.

Add one test that sends related requests through the whole program and compares the answers. Mirror the request: shape, pose, walk, loads and export mirror, apart from a stated authored difference. Change units: nothing changes. Turn the ground plan: loads turn with it. Double body density: every force doubles and no angle moves. Scale a person and slow the walk to the same Froude number, speed squared over leg length times gravity: moments per weight and height stay the same. Reverse a slow motion: static loads are unchanged.

- **Unit and negative tests**  Each relation has a planted fault that it must catch: a swapped side, a flipped axis, an inch read as a centimetre, a force that ignores mass. Tolerances are stated in millimetres and newtons and follow from the arithmetic.
- **End-to-end evidence**  Run on six people and every preset in under a minute. Log the largest difference for each relation with the point or joint where it occurs.
- **Keep in mind**  Write down the authored asymmetry of the face once and test against it, so that an accident cannot pass as a choice.
## One person through every handoff

These are the specific missing checks found at `dbc57de`. Numbers in parentheses refer to the vision checklist above. The short experiments can fail early, before building out a complete activity. Keep the source of every number visible from the consuming side. For each implementation there is a separate acceptance task. The dependency runs from the test to the capability under test.

Use synthetic requests, real compiled assets and the existing readers where possible. Record the exact command, code and asset digests, input, frame, units, thresholds and their source, result, counts including unknowns, time and peak memory, exit and first failure. Keep original media and numerical failures. New scripts should explain a failed claim without a source checkout of another revision. Use `br ready --json` for availability. The order here follows the person through the system.

### A change to one component has limited consequences

| Change in a replay | Evidence that may survive after an identity check | Evidence to recompute |
|---|---|---|
| Equivalent unit spelling or field order | Canonical subject, fit and unchanged artifacts | Parser and envelope check |
| Equal height, different source | Only separately established geometric equivalence | Subject identity, attribution and every subject-bound record |
| Basis, growth reference, shape or attachment | Original input and its original result as history | Affected fit, registration, mass, site maps, transfers, motion and dependent qualifications |
| Playback rate, retiming, weight truncation or level | Verified source geometry where still identical | Delivered path, clearance, time-dependent loads and any comparison using the changed representation |
| Light, camera, shutter or encoder | Verified geometric traces with their original clock | Visibility, timing of displayed events, image comparisons and review |
| Solver, garment or prop | Verified body identities and unaffected rest maps | Interaction trajectory, returns, load history and rendered interaction |
| Changed scoring rule, reference set or eligibility | Raw inputs and observations still covered by their permissions | Affected claims under the new protocol, recorded beside their earlier results |

Report the result of **execution**, the **measured property** and the **claim** separately. A command can run successfully, measure a crossing and leave the material response unknown. If a step is cancelled after producing a temporary result, record the last accepted sample and confirm no partial file, database row or duplicate downstream event is visible.

**Which prerequisites matter?** Keep the first key control independent of F01. The real sleeve comparison comes after F05, F08 and the H03 receipt checks. Hold D05's loaded tray and push recovery for J10 and J05.3, B05's combined envelope for K12, and F05's finger and wrist claims for K05.1 and K12.1. G07 needs H02's scattering units and the closed-eye comparison in G08 needs G03.2. These are completion checks. Early experiments can proceed in parallel. A research option such as H08.3 tuning needs an explicit disposition in M07 only when assessing its use.

### M01 · Resolve one identity before accepting a saved request

`fp-r590` · P0 · M · Checklist 3–6, 37–40

A direct female request with inferred height, 14 kg and age 2.00000000046 years rounds to age 2.0000000005. Request::resolve uses the original age for the first height, producing a different identity when the normalized request is resolved again. Different encodings of zero in build.arms can also split a record. CLI envelopes select the first request or ID and can ignore a non-string model pin.

Validate the incoming domain before rounding. Retain the existing numeric precision per field. Canonicalize signed zero in all nine build controls without rounding distinct nonzero values together. Interpolate from normalized age, preserving the distinction between supplied and inferred height. Reject duplicate JSON object members before collapsing to a map. Validate every supplied request, identity, model and basis field, including nested alternatives. Preserve documented unpinned inputs. Fail conflicting or wrongly typed evidence with a field path and repair hint. Handle existing records by explicit compatible read or diagnosed opt-in migration. Never silently rekey a database.

**Compatibility decision.** Parse a bounded byte stream into a duplicate-aware representation in every text entry point, including escaped names. A caller handing over an already materialized JSON object must be told that duplicate detection is no longer possible. Preserve existing IDs outside the demonstrated ambiguities. Before changing any identity rule, count affected synthetic rows and test the collision of two legacy rows that would become equal. Never guess which one to overwrite.

- **Unit and negative tests**  Exercise both age endpoints and adjacent out-of-range values, half steps, equivalent metric and customary inputs, negative zero and missing versus supplied height. Round trip every accepted request twice. Invalid inputs must leave the output and store unchanged. Also reject inferred height at 5.00000000001 y before canonicalization can round it into the allowed interval.

- **End-to-end evidence**  Use both README sentences, raw SI, stdin and a saved result on the library, CLI, Wasm and local store. Check normalized bytes, identity, height source and replay. Retain an older row and a conflicting row. Show the migration or refusal and the unchanged original.

### M01.1 · Try to split one subject across Rust, CLI, Wasm and storage

`fp-da9d` · P0 · M · Verification of M01 · Requires M01

Build a versioned, synthetic input corpus with expected equivalence classes, distinct classes and refusals. Use independent decimal interpolation to check the first two girl table entries, 85.7153 and 86.5904 cm. Distinguish an optional missing pin from null, a number or a mismatched string. Check both raw text API and typed Request paths. Use the existing store for a single synthetic row. Wider concurrency and recovery qualification belongs to E08.

**Transport tests.** Pass the exact same synthetic UTF-8 payload through file, stdin and Node, with whitespace, reordered members and an escaped duplicate name. Accept semantically identical replay subjects only when all supplied pins agree. Record a redacted mismatch path, never an actual user's measurements. Check byte limits before allocation and bounded depth before normalization.

Original description cases are a 34-year-old man, 5 ft 11 in, 185 lb, 12% fat with long legs, and a 3.5-year-old girl of 37.5 lb with normal reference height. Test round-trip, changed pose and changed clothing separately from a changed build or reference.

**Expected distinctions.** For inferred height at 2.00000000046 years, compare a second resolution of the normalized request. Under the existing decimal policy the rounded age is 2.0000000005 and the canonical reference height is 0.8571530001 m. Test both incoming values and replays, plus all nine build controls with signed zero and nonzero neighbours. Do not change IDs of unaffected requests. Keep a typed case outside the CLI since early parsing can hide the discrepancy.

- **End-to-end evidence**  Add a cross-host identity replay beside scripts/web_check.cjs. Take a CLI path, generated Node bindings and a fresh store path. Start with the 42-month reference and one explicit 0.990448 m input, then run the decimal and envelope corpus. From a fresh directory run parse --input -, inspect, save and load, paired to native and generated Node/Wasm calls using the same bytes. Capture class, code, differing field, stored row count and byte deltas. A lost rejection or unexpected write fails the script.

### M02 · Preserve motion limitations through every export and replay

`fp-23c5` · P0 · M · Checklist 12, 22, 27, 37–40

A fall carries Clip.note. The ordinary animate path annotates the GLB after sampling. Direct sample-to-writer paths in Model.animate and moving portraits lose the original note. A safety or model caveat must remain visible wherever the motion is used.

Carry typed source, scope and limitations alongside sampled frames in a shared high-level export operation. Preserve Clip.note as bounded text, separately from measured status. Include model, body basis, fit identity when known, clock, frame and replay status. Make the ordinary JSON, detailed GLB, moving portrait, Wasm and native paths preserve the same source warning or report explicit lack of support. Keep bare clips usable. When adapting to another fit, declare the retarget and invalidate fit-dependent evidence.

**What survives.** At `fp-cli/src/input.rs::timeline` a saved motion becomes just a clip and rate. Preserve the source there. Changing only the light preserves the kinematics. Changing the time grid invalidates playback and derived loads. A new fit invalidates addresses, contacts, forces and inherited bounds even if animation keys can be reused. Refit or reject incompatible model pins explicitly. A bare clip has unknown origin. Neither a copied note nor a successful retarget may reinstate prior evidence.

**Byte limit.** Retain the 2,000-byte rule after escape decoding and teach discovery how to describe it. JSON Schema maxLength alone counts characters. A reader that rejects the field, as both older binaries did, must return a useful incompatibility error before writing anything.

- **Unit and negative tests**  Test a warning with quotes, line breaks and Unicode, absent and oversized notes, conflicting identifiers, no samples, reversed time, failure before publication and raw kinematic samples with no source record. User text cannot grant a qualification.

- **End-to-end evidence**  Send a tagged synthetic clip through animate, animate --detail person, portrait and Wasm. Decode JSON and GLB extras externally. Repeat on a changed fit, checking the retained source caveat, explicit scope change and unknown current loads. Preserve existing legitimate clip reuse.

### M02.1 · Read the warning back from each delivered motion artifact

`fp-w407` · P0 · M · Verification of M02 · Requires M02

Test the high-level native, CLI and Node exports on one minimal bounded clip and a real separate fp-mbd fall. Compare the source, report, motion JSON and every supported GLB path by decoding the binary headers and extras independently. Treat unsupported combinations as typed refusals, never as passes of an export.

**An easy mismatch to reproduce.** `fp-cli/src/guide.rs` advertises JSON Schema `maxLength: 2000`, which counts characters. `Clip::validate` checks UTF-8 bytes. Use 2,000 ASCII bytes, 1,000 and 1,001 copies of é, paired surrogate escapes and invalid Unicode. Keep the byte limit. Make discovery and runtime agree on the extra byte constraint. Exercise a version that rejects notes, a current reader and an unaware third-party GLB player. Verify the original file metadata independently of the player's display.

- **End-to-end evidence**  Extend fp-cli/tests/playback.rs and scripts/web_check.cjs with the same motion JSON and a command that accepts a clip from the separate locked fp-mbd test run. Keep the actual return code and publication decision per writer. Create a fall, export both details and a moving head, and open each supported artifact through a second reader. Log origin, target fit, sampled interval, qualification state, warning location and missing paths. A missing solver leaves the real-fall row unverified. An injected string alone cannot close the task.

### M03 · Enumerate strict crossings between original reference solids

`fp-8loq` · P0 · S · Checklist 15–18, 20

Testing each closed surface and asking whether it lies within the skin misses two structures passing through each other. The SCLANAT2 reference with digest 75a5667900e564d52a7aa4214f5a81b1c24821675a6b8a2b166c50f1c57eaa1f yielded 403 strict crossing pairs among 29,403. TIBIA_L triangle 10 edge 0 pierces TALUS_L triangle 187 (zero-based).

Read the original integer micrometre coordinates and enumerate unordered part pairs. Cull disjoint boxes, then test both directions with exact signed tetrahedral volumes. Retain one reconstructible witness per strict edge-interior to face-interior piercing pair, source digest, IDs, layers and all pair denominators. A missing hit means only that no such witness was found. Do not collapse containment, touch or unresolved contacts into clearance. Verify the original Sculta credit, contiguous zlib streams and valid source grouping. Record the actual content digest independently of any stored claims. Syntactically valid new assets require fresh measurement.

**Cost check.** Compare exhaustive triangle loops on tiny inputs to part boxes and per-triangle bounds. Use exact predicates on the survivors. Record all pairs, rejected boxes, candidate faces visited, peak memory and time. Dense coincident boxes are a worst case. Bound malformed input before allocation. Interrupted processing cannot yield a complete inventory.

- **Unit and negative tests**  Use a crossing, an edge or vertex touch, coplanarity, containment, far boxes, reversed winding and face order. Reject malformed sizes, counts, indices, truncated payloads and duplicate part IDs. Verify the result without changing the pack. Include a segment of length one coordinate unit, near-coplanar large coordinates, a zero-area face, a corrupt index header, overlapping or trailing compressed ranges and an excessive claim of decoded bytes. Publish no partial list on failure.

- **End-to-end evidence**  Run python3 scripts/check_atlas_pairs.py assets/anatomy.fpsolid and repeat on first/anatomy/anatomy.fpsolid and second/anatomy/anatomy.fpsolid under a fresh scripts/rebuild.py output. Require deterministic machine-readable output. Record timings and memory externally so they cannot change the report. Run the reader on both clean rebuild outputs and the tracked pack. Record digests, part and candidate counts, layer totals, strict pair set, integer vertices and determinant signs. Save failures and keep diagnostic findings distinct from parser exit status.

### M03.1 · Independently replay every reference crossing witness

`fp-3cei` · P0 · S · Verification of M03 · Requires M03

Decode original bytes independently in tests and solve each reported segment against its triangle using rational arithmetic. Verify the segment parameter and all three barycentric coordinates lie strictly inside. Contrast acceleration with exhaustive enumeration on small asymmetric solids. Compare the original reference pair set to an independent BVH as a second check, without using a substitute renderer. A general triangle-overlap query can also include touching or coplanar cases. Resolve any additional candidates by the strict predicate before treating them as a disagreement. Keep the two raw sets.

**Proof boundary.** The two compact controls are exact rational strict intersection and full source-pair coverage. No part, side, ID or pair may be skipped. Equality at either end of the segment or on any triangle edge is a negative in this test. Check the 29,403-pair denominator, including all pairs rejected by pruning. A no-witness pair carries no clearance, containment or anatomical verdict.

- **End-to-end evidence**  Run python3 scripts/test_atlas_pairs.py on the audited pack and both fresh builds. Verify the actual command's status, stdout and failure path. For a separate broad-phase oracle use a second numerical mesh reader on the packed coordinates. Preserve the pair-set differences, even when empty. Run tests on temporary synthetic copies and two clean Sculta outputs. On the audited digest alone, explain any discrepancy from 243 parts, 403 crossing pairs, 50 bone pairs and 74 muscle pairs. Require identical pair identities and independent witnesses. A later input digest gets a fresh reported comparison, never a silent reset.

### M03.2 · Decide which anatomical interfaces may meet and where

`fp-foz0` · P0 · L · Checklist 16–20, 23 · Requires M03.1

The reference measurement includes 26 foot and ankle bone pairs and 24 rib and vertebra pairs. A bone crossing and an intended musculotendinous attachment cannot be judged by one global distance threshold.

Define a symmetric interface catalogue keyed by source, side, part pair and permitted local attachment patch. Separate forbidden penetration, apposition, intentional insertion, containment, uncertainty and missing evidence. Record units, measurement basis, direction and an independently justified error budget. Identify contained closed components and ambiguous boundary cases. Forbid blanket pair exceptions. Route actual geometry repairs to the owners of those Sculta regions.

**Give the right owner a repairable finding.** Bind a permission to both surfaces and the measured neighborhood of the insertion. Resolve overlap with a forbidden region in favour of inspection. Report the earliest breach, its maximum extent if known, and each unresolved interval. Examine the TIBIA_L and TALUS_L witness before extending any permission. Recheck approved interfaces when either mesh or binding changes.

- **Unit and negative tests**  Verify pair symmetry and patch locality. Mirror left and right, translate just beyond a permitted insertion, nest a small solid, duplicate an attachment and corrupt the source digest. Every undecided pair stays explicit. No body-wide assurance follows from a clean reference. Test coincidence, tangency, one part inside a hollow cavity and open or nonorientable input. Containment needs a validated interior rule. Boundary ambiguity cannot count as clearance.

- **End-to-end evidence**  Reconcile the full pair inventory against policy, inspect the worst bone and soft-tissue witnesses in orthogonal sections from the same source, report dispositions by region and list every remaining unexplained pair with its owner and revision.

### M03.3 · Challenge interface decisions on fitted and moving anatomy

`fp-hwhh` · P1 · L · Verification of M03.2 · Requires M03.2, C16

Obtain fitted vertices and topology from the public layer export. Compare rest, flexion, extension and intervening times with an independent reader and labelled sections. Bound swept intervals where supported, recording unresolved narrow events without credit. Include the ankle and rib interfaces and explicit unsupported developmental transfers. The deliverable is a calibrated detector with an honest report of defects. C03, C04 and C15 own subsequent repairs and regional qualification.

**Scope check.** At the reference pose classify actual surfaces before recasting them as material contacts. At other times corroborate a triggered finding independently at least once inside the returned bracket. Deliberately change only an attachment permission to confirm the measured geometry report stays identical. Distinguish observed, bounded and ambiguous findings.

**Historical control.** With body `d78db9184d9e` and atlas `75a5667900e5`, run `people anatomy --example adult --layer bone --preset stand --overlay -o FILE.glb --json`, repeat for `woman` and for `squat`, and export each again without the overlay to OBJ. Check `node scripts/check_registration.mjs FILE.glb`. All 58,168 bone vertices passed the envelope check per export. Both formats still gave 50 crossing pairs in each stance and 53 in each squat. Squatting added both femur–tibia pairs, both femur–hip pairs and C1–C2, and removed both fibula–talus pairs from the strict set. Test the ability to reproduce a changing pair set while all points remain inside the outer skin. These controls describe that older build. Remeasure the candidate independently.

**Equal counts, different pairs.** On the same historical control, repeat those exports with `--layer muscle` and run `node scripts/check_registration.mjs --muscles FILE.glb`. Compare all 1,326 pairs and retain the part IDs. Each standing fit had the same 74 strict pairs as the reference. Each squat had 92, with only 88 in common. The adult squat retained 68 reference pairs and added 24. The woman squat retained 64 and added 28. Check both the missing and the additional names. Use `node scripts/test_registration.mjs FILE.glb NEW_DIR` with a fresh directory per adult pose to separate malformed input, an escaped vertex and an internal crossing. These witnesses alone cannot classify attachments.

- **End-to-end evidence**  Extend the registration driver to accept the fit export, region policy, matching pack and a time window. Log tested and skipped pairs per frame and swept interval. Refuse to use an initial frame for a whole-clip claim. Run the two adult profiles and the growth example on independent builds. Save region, pair, sample or bracket, residual range, section view, input digest, policy state and uncertainty. A found error is useful test evidence. Positive regional qualification requires resolution or explicit exclusion.

### M04 · Keep one material site across moving skin, collider and detail levels

`fp-7wwi` · P0 · L · Checklist 5, 10–11, 27–28, 44, 49

Collider::query returns a triangle, barycentrics and a dominant transform for the current frame. The joined head, truncation to four skin influences and an eventual clothing proxy can change topology or motion. Repeating a nearest-point query after motion may select an adjacent finger.

Keep an authoritative rest-surface address with topology and fit fingerprints, side, region, primitive, triangle and barycentric coordinates. Preserve the anatomical correspondence state separately. Transfer via an explicit map for each derived mesh. Return point, oriented normal, velocity, coverage and error in named frames. Preserve source coordinates across seams. Invalidate on refit. An absent map makes that target unsupported.

**At an address discontinuity**, retain the old site until an explicit release or transfer event. Store the old and new IDs and interpolation weights at seams. If several candidate patches are within the uncertainty bound, report the ambiguity. A closed hand must never acquire an adjacent finger's force history by being closer to the last sample.

**Transfer and work.** For barycentric weights bᵢ and posed vertices xᵢ, x = Σ bᵢxᵢ. Hold b fixed at a material site. Transfer a force with the transpose, fᵢ = bᵢf. Then Σ fᵢ = f, Σ xᵢ × fᵢ = x × f and Σ fᵢ · vᵢ = f · v. A displaced proxy needs the additional moment and velocity from its changing offset. At a sliding sample account for Σ xᵢ dbᵢ/dt separately. Conflating that speed with material velocity would charge friction for a moving query on stationary skin.

- **Unit and negative tests**  Check an interior point, seam and boundary, degenerate triangle, opposing fingertips, swapped side, rigid-motion covariance and a refit with unchanged vertex count. Distinguish an unmapped point from one on a nearby part. Refuse stale state before advancing a contact. A zero-area triangle cannot supply a normal. Compare an orientation-preserving basis change with a reflected fixture using the correct winding, side and axial-vector conventions.

- **End-to-end evidence**  Carry a pad, wrist, elbow and sole through reach, pinch and squat. Compare the source and each supported export with an independent decoder, including the detailed person. Report distances, normal angle, velocity, unresolved points and coverage by region. Do not wait for an unreleased level to support the current pair.

### M04.1 · Prove that a moving site survives export and fails after refit

`fp-rzgq` · P0 · M · Verification of M04 · Requires M04

Reconstruct the material point from public index, weight, inverse bind, animation and correction data. Compare the public source and the detailed surface, including four versus full weights where available. Test independent glTF [X,Z,−Y] conversion. Require explicit lack of coverage for unavailable proxies. Re-run for each new H06.2 and E02 representation before enabling that path.

**Select a representation on error first.** Compare the rest map, a naive nearest-triangle assignment and a reduced mesh constrained to preserve the patch. Test first contact, a near tie, a seam and mid-flexion. Report position, angular, velocity and local stretch error per site, including the worst supported case and fraction unavailable. Among candidates passing the same site limits, prefer the smallest and fastest. Failing a critical site makes that level display-only for the interaction.

**Mechanical check.** A point placed just above a seam can produce a nonzero returned moment even at zero normal velocity. Check the force resultant, moment about a second origin and virtual work independently. Move the nearest query over a motionless hand to verify no invented material velocity or tangential work.

- **End-to-end evidence**  Add a site-map replay using the independent glTF reader. Accept a source dump, mapping, delivered GLB and public query transcript. On every available target verify both the forward and inverse lookup, the fingerprint and unsupported-site response. Record bind and animated position, orientation and velocity residuals by site, frame, level and source. Include misses, failures and extrema without omitting occluded sites. Replay all mutations. A coincident position with a mismatched address must fail.

### M05 · Say when delivered motion preserves a promised contact

`fp-ujpc` · P0 · L · Checklist 12–14, 27, 35–36

A 2.5 s adult squat on the historical body d78db9184d9e held at keys yet travelled 2.929 mm at a midpoint at 8 fps. The same statistic at 24 fps was 0.338 mm. Exported channels and the player's interpolation define the delivered path. Measurements on the authoring samples alone cannot certify it.

State the rate, playback interpolation, serialized precision, support patch, target, interval and result for each promised hold. Retain ordinary kinematic exports with honest status. Provide an explicit verified-delivery request that bounds the actual exported intervals or rejects before publication with a failing bracket and recovery. Keep the 2 mm squat criterion and the separate floor and clearance criteria. A budget limit means unknown.

**Publication policy.** For the squat, travel must be strictly below 0.002 m and sole heights inside [−0.0015, 0.0015] m inclusive. A witnessed travel of exactly 2 mm fails. A height of exactly 1.5 mm alone does not. Pass only if the whole bound fits the permitted set. Fail a proved breach. Refine a straddling bound or report unknown. An ordinary export remains usable with a conspicuous unverified flag. A verified request can offer a new rate as a separate choice. No invisible rate change, clipping, interpolation change or relaxed limit.

**Bound the interpolation error.** For a twice differentiable point path with ‖x″‖ ≤ A over h seconds, its maximum deviation from its endpoint chord is at most Ah²/8. Use both bodies' bounds for relative motion. Add decoded position and timing error, with a speed bound for time uncertainty. For a fixed target also bound the chord’s distance from the target. Split at keys and discontinuities and keep the worst endpoint or interior witness. `sole_bounds.py` works in key fraction and lacks directed rounding. Scale to the correct interval and keep numerical evidence distinct from a rigorous enclosure.

- **Unit and negative tests**  Exercise one interval, endpoints, an interior extremum, shortest rotation, wrong interpolation, f32 rounding, nonuniform spacing, a changing support, missing weights, empty or truncated samples and exhaustion. Do not infer force or balance from passing geometry.

- **End-to-end evidence**  Test adult and child 2.5 s squats at 8 and 24 fps and a deliberately perturbed interior key. Run scripts/check_squat.py --require-sole-report --intervals on the actual GLBs. Compare raw versus requested assurance and record bytes, rate, intervals, travel, floor minima, bounds and decision.

### M05.1 · Falsify impossible playback guarantees with an independent player

`fp-0u1y` · P0 · M · Verification of M05 · Requires M05

Generate a small artificial trajectory with a known interior violation. Exercise both the existing full GLB reader and the requested delivery mode. Check the report against the decoded artifact and a second time evaluator. Confirm a feasible case is accepted and a failed verified request publishes nothing.

**Compare equal promises.** Run uniform oversampling and targeted subdivision on the same source trajectories, decoded keys and required limits. Report how many trajectories each can actually classify at equal work, then compare the work needed for equal coverage. Keep a case where the worst time is neither a key nor a midpoint. Compare native and browser interpretation including float conversion, with unsupported transform stacks listed.

**Analytical fixture.** A scalar drift of 12u(1−u) mm over normalized time u ∈ [0,1] starts and ends at zero and reaches 3 mm. The curvature bound of 24 mm per squared unit fraction gives exactly 3 mm over the whole interval and 0.75 mm per half, in addition to each half's chord. A second path 14u(1−u)² mm reaches only 1.75 mm at the midpoint but 56/27 mm at one third. A midpoint-only reader misses that breach. Include a bound just touching the threshold to force the rounding policy.

**Decision under test.** Require displacement < 0.002 m, sole height between −0.0015 m and 0.0015 m inclusive, and no unaccounted or unresolved interval in a verified squat. Check both boundaries with representable values just inside and outside. Reject a replay carrying the correct name and ID but different interpolation bytes.

- **End-to-end evidence**  Extend scripts/test_squat.py with a public binary mode for ordinary, requested and refused delivery. Capture the source motion document, output hashes and independent interval report for each rate. Include times expressed in seconds as well as playback fractions. Compare adult and child, both sides and both frame rates to a denser independent sweep on current clean assets. Preserve the older 8 fps result as a historical control. Fail false assurances even if both present-day clips pass. Print the earliest witness and worst bracket, counts, limits and external reader status.

### M05.2 · Film the measured closest approach as well as the comparison shot

`fp-9hgu` · P1 · M · Checklist 11–12, 34–36

On the historical two-second 60 Hz walk, left and right closest samples lay near 0.102 and 0.454 seconds. The fixed 12-frame review covered 1.0–1.8 seconds. It passed the camera test while missing both events.

Derive an additional shot list from the independent per-side event brackets on the exact delivered file. Retain the fixed comparison unchanged. Capture before, inside and after the bracket, including a camera that separates the two surfaces. Bind each frame to input, site, camera, light, time, enabled features and measurement digest. Report missing, occluded and unresolved events.

**Protect comparability.** Fix the hero shots and exposure before looking at the new extrema. Select added shots by a deterministic rule over all measured events including both sides. Store the ordered source times, requested times and decoded frame times separately. Keep a still of any event shorter than one frame and label it diagnostic. Do not insert it into the full-rate evidence.

**Two sides.** Add explicit side selection for the current left-only hand and thumb camera targets in web/studio.mjs. The historical walk with GLB digest 2bc7582e21a9dbda929b370cd87418f76635ee449ab0cead1b562de5116951eb returned samples at 0.10208333469927311 s and 0.45390624133870006 s. For each, 15 frames at 60 Hz starting six frames earlier include the sample at index 6. Recompute times on each new build. The fixed 1.0–1.8 s comparison remains unchanged.

- **Unit and negative tests**  Exercise simultaneous and disjoint events, ties, zero and end times, intervals shorter than a video frame, timebases that do not divide and swapped sides. Keep motion time independent of orbit time. Do not use closest distance as a contact or force decision.

- **End-to-end evidence**  Capture both review sets on a neutral hand-only study through FrankenThreeD. Retain original frames, full-rate playback and diagnostic stills at explicit times. Inspect both views against the reported distances. A passing camera test cannot replace human inspection.

### M05.3 · Reject a perfect camera receipt that misses the event

`fp-vnti` · P1 · S · Verification of M05.2 · Requires M05.2

Independently reconstruct source time from the player's actual sample times and the decoded film presentation order. Match measurement side, event bracket, source bytes and raw frame receipts. If the bracket lies between encoded frames, require a separately labelled exact-time diagnostic in addition to neighbouring playback.

**Camera check.** `web/studio.mjs` follows `finger3-1.L` for the hand and `finger1-3.L` for the thumb. Assert the actual joint and side at the measured sample. Decode the camera matrices and project both measured endpoints on the correct surfaces. Treat a missing view, occluded endpoint, clipped point or foreground surface as unobservable. Never infer 3D clearance from a pixel gap.

- **End-to-end evidence**  Extend scripts/test_hand_film.py with a separate event check accepting the exact file, sweep result and per-side capture directories. Verify decoded timestamps, measured source time, side, frame hashes, lens, camera target and feature receipts before awarding coverage. Replay a two-second 60 Hz walk and the unchanged 12-frame control. Print predicted versus observed times, maximum offset, frame count, feature flags, event coverage and all mutation outcomes. Review decoded playback and the exact-time stills. Preserve the failures.

### M06 · Trace a single key strike from fitted finger to reaction and picture

`fp-grzf` · P0 · L · Checklist 11, 22, 24, 44, 47, 49–50 · Requires M04.1

The opening promise connects a single fingertip to a piano key and to a dressed arm in view. Independent clips, a pad-depth calculation and separate round trips cannot show that the pictured finger caused a motion. An early experiment can expose the wrong site or time convention before wider adoption.

Make one bounded, synthetic, reversible experiment using the public fitted patch, a passive translating key and a separately identified cuff boundary. Exercise approach, compression, release and separation in one ordered trace. Assign each body and reaction to one owner, record material points, clock, relative motion, load and uncertainty. Keep the test object outside the body. Feed findings into F01 and D08. Label an analytical key and cuff as fixtures. No garment physics or adoption credit follows. This control uses a prescribed analytic motion and the fitted site. It must be runnable before F01 and independent of a finished piano or garment.

**Causal ordering.** For each accepted step, exchange positions and velocities, locate contact, propose one pair of signed impulses at a common time, and advance both sides once. A retry starts from the last accepted state including tangential memory. Trial impulses, abandoned steps and presentation frames cannot generate extra notes. Authoritative key travel and the sound event come from the instrument.

**Independent mechanical identities.** With site velocity v = Jq̇ + ∂x/∂t and generalized load τ = Jᵀf, check f · v = τ · q̇ + f · ∂x/∂t. For a pair, measure power as f · (v₁ − v₂). It need not vanish during slip or compression. Include the material storage, dissipation, external drives and fixed support reactions. At impact compare integrated impulse and kinetic energy jumps, with exactly one accepted increment per owner. Separate momentum checks from energy checks.

- **Unit and negative tests**  Hold the wrist path fixed and lift just the striking finger. The key event must disappear. Restore contact. With a prescribed constant test force at rest, halve the mass of the unconstrained test key and check its initial acceleration doubles before any stop. Then restore the coupled drive and recompute travel and reaction. Swap side, shift the clock, duplicate a load or relabel an unresolved bone and require a detected discrepancy. Check release clears history.

- **End-to-end evidence**  Drive one fitted hand into and out of contact and replay the signed trace with a second reader. Show the key horizon, contact site and equal and opposite impulse before adding a consumer. Keep runs separated by fit and show that a changed body cannot reuse the old contact.

### M06.1 · Replay the key strike against an independently solved control

`fp-hetu` · P0 · M · Verification of M06 · Requires M06

Solve an isolated prescribed contact independently and reconcile positions, times, force integral, reaction moment, actuator work, stored energy and loss on a common origin. Then replay the fitted fixture and an unloaded wrist-matched control. Express the same trial in a second rigid frame and with another presentation rate.

**A hand-computable case.** Apply +2 N in Y at a site 0.03 m along X about a joint turning at 4 rad/s about +Z. Expect +0.06 N m, +0.12 m/s in Y and 0.24 W. Move the site another 0.01 m in X at the same angle and expect +0.08 N m and 0.32 W. An implementation applying both forces at the wrist fails even when net force agrees. Translate the origin, balance paired moments and compare with central differences of the independently reconstructed site.

- **End-to-end evidence**  Add a trace replay alongside tests/exchange.rs accepting the two participants' separately recorded events and the analytical input. Fail if either trace is absent or empty, if every comparison was skipped, or if a previously applied impulse is repeated. Run both controls at step h and h/2 and record reference, uncertainty, work residuals, sample count, first divergence, event bracket and all accepted and rejected ownership combinations. A visually convincing clip without a force record must fail.

### M06.2 · Replay the same strike with a real separate sleeve and renderer

`fp-ndt9` · P1 · L · Verification of M06 · Requires M06.1, F05, F08, M05.1, M02.1, H03

Use actual supported consumer revisions, a fitted synthetic adult, a separate FrankenTextiles garment, an instrument contact, the return load and a FrankenThreeD clothed capture. Identify matching fit, site, garment patch, clock, key transform and sound event. Compare a changed finger at the same wrist and a changed cuff at the same fit. Record a later refit with fresh maps. Do not edit sibling checkouts.

**Failure attribution.** Compare a bare mechanical control, a prescribed cuff, a real sleeve under motion and a full replay. Use the same clock and independent instrument log. In a passive visualization pass dressing cannot change the trajectory. With two-way mechanics, record the changed trajectory and balance the additional garment reactions. Check the unchanged rest body and the removal of all garment state.

**Clock test.** Choose one instrument sample that falls between camera frames. Map source seconds to sound samples and presentation intervals using declared rates, offsets and uncertainty. Require a one-to-one match of expected event identities, including re-strikes, and preserve the events at their source times. Inject a one-frame lead and a repeated event. Report the signed offset, matching ambiguity and uncompensated delay before any alignment.

- **End-to-end evidence**  Add an integration replay that consumes versioned traces from the three owners and synchronized camera directories without modifying consumer repositories. Require a full ledger of expected responses, including the control with no key strike. Decode synchronized raw frames, sound-event log, solver trace and body and garment payloads independently. Inspect dressed action and a separate hand close-up before, during and after the press. Record contact and release discrepancies, garment slip and missing conditions. Provide reproduction and rollback instructions for each downstream pin.

### M07 · Account for every qualification before a consumer retires its model

`fp-0p7u` · P1 · M · Checklist 3, 19, 35–36, 40–43, 50

In the initial graph 38 unfinished items were outside the explicit dependency closure of F10. Some concern live playback, elbow collisions, carrying loads, detail reduction and appearance. A related issue cannot decide whether a given migration needs that work.

Construct a read-only comparison between the durable graph and a versioned per-consumer claim matrix. Distinguish required, excluded with reason, superseded with replacement proof and unknown. List every unresolved record outside the dependency closure. Keep hard blockers for actual prerequisites. Separate applicability, implementation status, evidence validity and the decision to switch. No changes to issue states from the checker. Read the graph from a snapshot. The report itself must never wait for F10 or depend on closing all the issues that it inspects.

**What counts as a decision.** Freeze an expected list of applications, capabilities, critical conditions, revisions, clocks, tolerances and required checks independently of the live tracker. Join observations onto that list. A missing, repeated or stale row cannot vanish from the denominator. For every consumer show the first unmet prerequisite, its evidence owner, the smallest replay and which earlier implementation stays in service. F10 remains a human migration decision.

**Invalidation examples.** An equivalent unit spelling preserves a normalized fit. A changed height source changes the identity. Changing only lighting calls for new visibility and image evidence. New maps or weight truncation call for a new site and playback check. A solver change invalidates interaction results and dependent captures. Revised eligibility, scoring or references require a fresh decision, preserving the earlier result and redacted raw evidence where permitted.

- **Unit and negative tests**  Exercise a grouping-only child, a reopened prerequisite, a reference change, a missing sibling pin, a new unclassified task, a closed task with no replay, a cycle and a superseded issue. Require independent decisions for visuals, contact, dynamics and injury. An omitted applicable record blocks adoption. A completed audit or an exploratory diagnostic must never become a deployment permit. An opt-out must name the excluded claim, reviewer, rationale and revision.

- **End-to-end evidence**  Run on the full export and on controlled copies for the four consumers. Report blocking paths, nonblocking omissions, evidence age by revision, reviewer and exact reason for each exclusion. A dry-run refusal is the expected present decision. Positive switch evidence stays with F10.

### M07.1 · Prove retirement fails closed on missing or stale evidence

`fp-9jd6` · P1 · M · Verification of M07 · Requires M07

Construct a small synthetic graph with an independently enumerated path set. Compare checker output to a second graph traversal and the live br export. Check that an approved narrow use cannot grant a stronger or adjacent use. Separate a successful negative test from a successful migration. Exclude volatile dates and absolute work paths from stable comparison keys. Retain them in local provenance where appropriate. Reuse a result only if every input affecting the claim matches.

**Expected populations.** Count every planned combination of consumer, claim, model, source, protocol and critical condition before executing tests. Require exactly one final disposition per combination. Keep all retries. A retry cannot silently erase a hard failure or create an extra success. Verify that deleting every observation of the weakest condition still leaves it in the report as missing.

**Report a set difference.** Start from an independently frozen requirements list. Verify both missing evidence and evidence with no matching requirement. Repeat from a clean process with reordered issue and dependency rows and demand the same decisions. A report whose unsupported rows were filtered by a caller must never acquire a broader scope.

- **End-to-end evidence**  Add a script that accepts a read-only issue export, expected claim list, evidence manifest and consumer revision pins. Test synthetic pass, broken obligation, missing manifest, valid exclusion, superseded record, refusal and all-current snapshot as separate cases. For each named consumer, capture the counted population, explicit closure, outstanding obligations, exclusions, complete input fingerprints and rollback path. Include one fully evidenced synthetic pass and one live refusal. Verify no change to the tracker, the user's private data or any sibling repository.

### Experiments before choosing a default

Compare paired candidates on the same frozen inputs, assets, tolerances and hardware, with a separate synthetic or analytical control whose result is known. Change one mechanism at a time. A lower average cost cannot compensate for a missed contact or an unexplained refusal.

| Decision | Alternatives and control | Required observation |
|---|---|---|
| How to fit the shape | Current volume solve, regional composition and tissue-constrained fit. Hold height and total mass fixed | Withheld tapes, sectional areas, per-segment mass and inertia, landmark drift, bias by group and fits refused |
| How to move a muscle | Current skin transfer, independent attachment path, then the compressed deformation. Keep one untouched insertion out of the fit | Line of action, excursion, thickness, volume, crossing and surface error. Change only activation at fixed pose to expose a circular test |
| Which contact site to ship | Nearest triangle, rest map and constrained reduction on the same pinching hand | Address persistence, normal and velocity through a near tie, returned moment about the wrist, error and coverage at each level |
| Which motion to deliver | Current sample rate, denser uniform keys, adaptive keys and honest refusal | Independent swept residual, missed events, feasible fraction, bytes and time. Separate a more accurate encoding from a changed motion |
| What changes a picture | Hold pose, lens and lamp fixed. Vary only shape, relief, scattering or hair. Repeat under a held-out light and motion | Per-region error, temporal flicker and blind preference with identical crop and compression. A material calibration image cannot stand in for a dressed action |

**Measure cost where the user pays it.** E12 should split cold process, model read, fit, pose, registration, query, write, import and first complete frame. On a warm process record setup separately, run paired orders AB and BA and keep every timing. For 24 and 60 Hz ten-second trials expect 240 and 600 presented frames respectively for the half-open interval. Report frame times against 41.67 and 16.67 ms, missing or duplicate presentations, p50, p95, maximum, sample count, peak memory and artifact size. The live path must account for the entire frame including updates. For accumulated capture report elapsed seconds per finished frame, shutter samples and light samples. Compare H06.2's 40, 10 and 3 MB targets on actual files. Keep host, worker and browser build receipts. Where no latency budget exists, publish distributions and agree a prospective budget with the consumer before claiming a pass.

<!-- bridge:end -->

## Contracts and invariants

1. **Request and resolution.** Normalize explicit quantities in one library. Give an inferred height a named source. Preserve measurements, priors, uncertainty and locked parameters. A stable subject ID represents normalized input and reference provenance. Skin detail, pose, seed, clip, world geometry, software revision and asset checksum belong in separate reproducibility metadata. Reject ambiguous mixtures and out-of-domain extrapolation. Store personal data only on request.
2. **Fitted rest state.** Evaluate the original Sculta construction, solve continuous measurements, then recompute the rig and bind matrices. Compare the actual surface with the brief. Keep a single index space for poses of the same topology. A controller, a wearable, a muscle insertion and a skin contact can reference it in different ways. Rebinding after a shape change is mandatory. Budget fits by measured cold and warm latency, memory, and bounds on error.
3. **Anatomical correspondence.** Retain source element ID, concept ID, side, original frame, transform, source uncertainty, fit residuals and attachment type. Distinguish a rigid element, a curve with moving via points, a pressure compartment and a deformable solid. Every stage reports missing parts and unsupported transfers. Age-dependent ossification, sutures, growth plates and geometries require independent developmental data. Uniform scaling of an adult is only a visual study.
4. **Motion and frame conventions.** Use metres, seconds, kilograms and a right-handed space, +X anatomical left, −Y forward, +Z up. User angle controls use degrees, integrators use radians. Explicitly transform both rotations and points on export. Resolve requests through validated controls, anchor constraints and an IK residual. Feed a feasible motion goal into a separate tracking controller with finite actuation. Do not silently clip or teleport.
5. **Mechanics.** Separate contact geometry from rendering detail. A contact carries time, frame, normal, two material points, relative velocity, force or impulse, surface coordinates and contact history. Use equal and opposite reactions. Integrate using a bounded step and check momentum, energy, constraint drift and refinement. A solved pose alone cannot establish balance. Retain a contact's actual phalanx, pad or tool surface in the Jacobian.
6. **Qualification.** Scoring survives a changed model only if the source, test set, model, solver, metric and tolerances remain applicable. Check fit, visual likeness, registration, motion, forces, physiological response and clinical endpoints separately. Keep measured, inferred, simulated, illustrative, unknown and outside-model states machine-readable. A numeric force alone cannot determine tissue injury.
7. **Execution.** Rust kernels take typed data and deterministic sample times. The native Asupersync boundary owns cancellation and publication, and FrankenSQLite stores normalized requests locally. The Wasm host loads the same kernels. Write new outputs atomically where supported, leave existing paths intact, and test cancellation before publication. Provide discovery, short actionable failures, stable schemas and replayable commands. Limit input, sample count, memory and output size.

## Acceptance scenarios

| Scenario | Must be demonstrated | Evidence that would stop adoption |
|---|---|---|
| Male, 34, 5 ft 11 in, 185 lb, 12% fat, long legs | Correct SI request, explicit composition assumptions, longer measured legs at constant stature and mass, bind consistency across exports | Silent unit guesses, anatomical claims from a shape control, or unchanged leg geometry |
| Girl, 42 months, 37.5 lb, normal height | Named growth reference, override precedence, age-appropriate proportions, independent pediatric anatomy before pediatric mechanics | Adult tissue rules silently applied to a child |
| Commissary cook | Reach a real work surface, take and release an implement, transport food through contact, maintain support | Floating tools, intersecting knuckles, body clipping a counter, discontinuous load transfer |
| Forklift and passenger vehicle | Enter, sit, reach wheel, levers and pedals, handle vehicle motion, test residuals at each restraint contact | Moving the pelvis through a seat or converting total force to an injury label |
| Classical ballet | Independently observed phrasing, foot roll, controlled turnout, balance, takeoff and landing under gravity | Ankle rotation compensating for absent hip range, slipping support or arbitrary root motion |
| Piano and strings | Use the correct phalanx, key travel, normal force, instrument transforms, bow contact and sound-event time | A note plays without contact, a wrist intersection, a bow moving across the wrong string |
| Clothing | Identical rest person and moving collision surface, pressure and ease diagnostics, no human-form dependency on the garment solver | Sleeve drift under elbow motion or a stale collision proxy after a refit |

## Competing approaches and discriminating experiments

| Decision | Plausible alternative | Cheapest informative test | Reconsider when |
|---|---|---|---|
| Build surfaces and internals from shared stations | Unified volumetric body as the first deliverable | Compare socket centers, containment and material paths for two builds in a knee bend | A registration cannot meet held-out landmark or contact error bounds |
| Bounded interpolation | Branching analytic section families | Refit fixed measurements in imperial and metric units, change one proportion at a time, inspect derivatives | Extreme measurements cause discontinuities or controlled variation collapses |
| Indexed body surface with optional contact detail | One simplified hull for everything | Place the same probe on finger pad, middle phalanx and forearm | A reduced proxy changes contact identity, timing or load beyond its error budget |
| Deterministic kinematic clip then dynamics | Pure tracking policy | Measure planted foot drift, support, energy and achievable torques in the same squat | Feet stay fixed through unachievable impulses or the commanded pose is unreachable |
| Explicit unknown injury outcomes | Single load threshold | Change duration and area at fixed impulse and test predictions against independent records | Only adopt a validated regional endpoint in its documented domain |
| CLI, Rust and Wasm from one core | Independent host-specific generation | Compare normalized IDs, frame transforms, surface and logs under the same inputs | A boundary invents defaults or disagrees beyond stated tolerance |

Run these tests before adding model complexity. Preserve counterexamples and inspect the actual scene. A failed transfer is evidence for a better representation. A passing topology test cannot close a tissue mechanics issue.

## Design candidates and prioritization

Each row groups five distinct ideas considered together. The first two in each row have direct tests on the first reusable person. The rest depend on stronger data or mechanics. These candidates preserve scope for experiments without obligating consumers to load every layer.

| Area | First pair | Subsequent experiments |
|---|---|---|
| Shape | Unit-safe descriptions, measured tape inversion | Conditional crews, bilateral asymmetry, uncertainty sampled fits |
| Anatomy | Addressable Sculta solids, sectional knee study | Attachment optimization, routed tendon pulleys, developing skeletal stages |
| Motion | Bounded pose edits, contact-point IK | Support transitions, recorded gesture retargeting, facial and respiratory coordination |
| Dynamics | Integrated mass properties, passive hard stops | Muscular tracking, soft-tissue contact, regional injury calibration |
| Inspection | Standalone interactive scene, independent export reader | Cross-section timeline, load-field comparison, multi-camera reference alignment |
| Integration | Queryable CLI, explicit local records | Coupled instrument contacts, shared wearer exchange, reversible portfolio migration |

## Dependency and release policy

Issue codes link to the durable graph. Use the dated inventory above for the measured baseline and `br list --all --limit 0 --json` for current counts. The historical reasoning record precedes A01. G01–G09 supersede its source recommendations. F10 is the common decision point. Use priority 0 for a prerequisite of the first end-to-end person, 1 for functional completeness and 2 for dependent extensions. An implementation can be demonstrated while a qualification issue remains open. The final adoption decision requires all intended consumers and the external evidence applicable to their use.

Before closing an item, run its focused unit, negative and end-to-end checks with actual generated solids and record the exact input, tool revision, exit status, denominator, observed quantities, residuals and failures. For a visual item inspect front, side and oblique views, the extrema and the transitions. Keep references and held-out checks separate. Prefer an independent reader to serializing and deserializing with the same implementation. Do not publish private records or media. Use synthetic profiles in reproducible examples.

## Foundations and the first person

### A01 · Bring up the safe Rust workspace beside its two sibling libraries

`fp-tzk` · P0 · Requires fp-c8b

Every consumer needs the same subject and units from one authoritative Rust implementation.

Wire fp-core, franken-people, fp-cli and a Wasm boundary with resolver 3, a dated nightly, forbid unsafe, license-file and lockfile. Link the sibling fs-biomech and f3d-math libraries. Keep all body contracts here. Keep DB dependencies off Wasm.

- **Unit and negative tests**  Resolve the dependency graph offline. Reject a build with a missing sibling and document exact checkout expectations. Check the license byte for byte.
- **End-to-end evidence**  From a fresh target run locked check, format, lint and tests. Log rustc, features, resolved paths, sibling revisions and exit values.

### A02 · Parse the two example descriptions and explicit SI or imperial inputs

`fp-dk3` · P0 · Requires A01

The shortest route from text to parameters should have unambiguous units with no silent guesses.

Build a small grammar for years and months, woman, man, girl, boy, height including ft and in, mass, percent fat and leg proportions. Produce a normalized typed request and reject leftovers or contradictory sources.

- **Unit and negative tests**  Test both owner sentences, fractional pounds, punctuation, duplicate measures, zero and negative values, 12 inches after feet, missing units, nonfinite and unknown tokens.
- **End-to-end evidence**  Compare JSON from text, structured input and equivalent flags. Record original source units separately from stable identity and ensure failures name a usable correction.

### A03 · Resolve preschool reference height explicitly

`fp-42w` · P0 · Requires A02

A parent or agent can ask for normal height without asserting an individual measurement.

Transcribe the WHO standing height M columns for months 24 through 60 for both sexes with source links. Interpolate neighboring months linearly. Prefer a supplied height and never extrapolate this table.

- **Unit and negative tests**  Assert 42-month female 990.448 mm, male 998.515 mm, both endpoints and a fractional month. Refuse outside coverage when a prior is requested.
- **End-to-end evidence**  Generate the child example. Log the table and resolved height. Compare a measured override. Confirm a teenager without a numeric height receives actionable guidance.

### A04 · Construct all body surfaces and rig landmarks from original Sculta source

`fp-tvu` · P0 · Requires A01, G01

Every vertex needs an editable construction independent of existing human models.

Author original cross sections, joint axes, digits, soles, hands, neck and skull in metres or explicit millimetres. Compile only from local recipes with a pinned, separate native Sculta process in strict mode with filesystem loading disabled. Preserve full-file hashes, surface indices and labels through welding and binding. Keep the Rust decoder equally strict in Wasm. Exclude all imports, external mesh or texture samples, inherited rigs, pretrained shape bases and conversion of scans into meshes.

- **Unit and negative tests**  Detect extra vertices, open boundaries, inconsistent winding, flipped sides, corrupted lengths and substituted data. Recompute the digest on bytes actually parsed. Reject unsupported model revisions and any external geometry loads.
- **End-to-end evidence**  Run the native authoring process twice in clean directories with no model cache, network or private files. Independently compare all output positions, faces, part lineage, index limits, topology and digests. Check malformed and absent inputs before allocation.

### A05 · Fit the Sculta surface and rest skeleton together and expose residuals

`fp-xuh` · P0 · Requires A03, A04

The same stature and mass can occur with different leg ratios and body composition.

Drive original section and skeletal controls with age, sex, muscle prior and limb proportions. Preserve age-dependent cranial and trunk ratios. Solve height and mass on the final surface, expose volume assumptions, measured leg ratio, achieved dimensions, corrections and infeasibility. Share this exact fit with the contact, anatomy and visual paths.

- **Unit and negative tests**  Hold mass and height fixed while changing fat and leg settings. Check monotonic direction, finite shape and joints, continuous transitions with age and a deliberately unreachable target. Distinguish authored controls from measured composition.
- **End-to-end evidence**  Run all four examples on the original Sculta build. Log parameters, fit residuals, achieved leg length, limits, time and identity. Show the preschool child has age-specific proportions and the long-leg request alters the rig.

### A06 · Define wearer measurements and validate them on the fitted surface

`fp-cfu` · P1 · Requires A05

Garments, ergonomics and instrument sizing should use the same subject at the same reference posture.

Provide SI landmarks, segment lengths, an indexed waist loop and cross sections for chest, hip and limbs. Record method, side and posture with each result. Return missing when the tape cannot be unambiguously isolated.

- **Unit and negative tests**  Check units, ordering, scale covariance, disconnected loops and rigid motion invariance. Never replace missing lengths with zero.
- **End-to-end evidence**  Measure the adult and child directly from exported triangles. Compare against the independent measurements, logging unavailable fields and disagreement by method.

### A07 · Resolve landmarks and named contacts through one rest skeleton

`fp-bix` · P1 · Requires A05

Multiple independent sets of limb lengths would drift when a long-leg control changes.

Map named indices for shoulder, elbow, finger, pelvis, hip, knee, ankle, toes, neck and head to the fitted joint hierarchy. Keep side in anatomical space. Make world transforms, parents and offsets queryable.

- **Unit and negative tests**  Check parents precede children, uniqueness, feet below hips at rest and bilateral ordering. Verify unexpected names produce a typed refusal.
- **End-to-end evidence**  Inspect a rest and a bent body by joint. Compare segment lengths through motion and log world-space points, source names and maximum discrepancy.

### A08 · Support measured inverse fitting with conflicting observations

`fp-2rn` · P1 · Requires A06

Artists need to reconcile a brief with tape and scan evidence without fitting noise.

Add uncertainty per observation, variable bounds and locked dimensions. Use the native surface model for tape targets and a constrained step for leg lengths. Expose the sensitivity matrix and unresolved directions.

- **Unit and negative tests**  Check rank deficiency for height and mass alone. Perturb each reading, compare finite differences, and ensure impossible simultaneous locks identify the conflicting subset.
- **End-to-end evidence**  Fit withheld tapes for known and extreme cases. Save predictions before revealing held-out values and record per-field bias, error and abstentions.

### A09 · Qualify age, growth and body composition beyond artist sliders

`fp-84u` · P1 · Requires A08, K01, K02

A stronger inference needs independent evidence at the requested age and body type.

Separate growth-chart, skeletal maturity and composition priors. Version reference population, acquisition, uncertainty and applicability. Include prepubertal, adolescent and older adult cases. Use measured composition only in the validated domain.

- **Unit and negative tests**  Check birthdays, growth reference transitions, continuity of segment ratios, unit conversions and out-of-domain abstention. Preserve muscle mass and adiposity as different observables.
- **End-to-end evidence**  Use consented held-out quantitative shape and composition records. Report bias and coverage by age, sex, stature and outlier bins including failures.

### A10 · Generate reproducible populations without erasing variation

`fp-nad` · P2 · Requires A08, K09

A kitchen or wardrobe should not contain scaled clones.

Sample correlated dimensions conditional on evidence, using a recorded seed and named substreams for morphology, proportions, asymmetry and appearance. Respect constraints and expose rejected draws.

- **Unit and negative tests**  Replay in reordered batches. Verify fixed parameters stay fixed and report infeasible covariance or rare-tail requests explicitly.
- **End-to-end evidence**  Create a mixed synthetic crew, export distinct fitted rigs and log pairwise differences, prior support, retries, identity stability and residual distributions.

## Poses, actions and motion

### B01 · Enforce joint limits before any animation or export

`fp-l2e` · P0 · Requires A02

Arbitrary animation rotations can make a convincing yet impossible posture. Enforce a clearly stated policy before accepting them.

Declare bilateral flexion, ankle and arm conventions, supported spine and hand degrees, conservative ranges and a strict validation API. Document evidence separately from engineering limits. Check every frame.

- **Unit and negative tests**  Probe inside, on and outside each boundary on both sides and with NaN. Reject negative flexion and a valid endpoint pair with an invalid intermediate request.
- **End-to-end evidence**  Try hyperextension in pose, animation and structured input. Log joint, interval, requested angle, frame and repair. Verify refusal publishes no geometry.

### B02 · Pose the fitted skin in anatomical coordinates

`fp-q25` · P0 · Requires B01, A07

A pose must deform the actual rig with coherent foot and finger landmarks.

Map local rotations to fitted bone frames, distribute torso motion, preserve twist bones, and keep root transform explicit. Evaluate forward kinematics and surface weights in the same engine as rest shape. Map ground to zero and expose support drift.

- **Unit and negative tests**  At rest compare skin to the reference up to translation. Test left-only changes and sagittal signs, inverse binds, articulation length and finite transforms under extreme permitted poses.
- **End-to-end evidence**  Pose both examples seated, standing and reaching. Save side and front views, world-space ground extrema, joint deltas and identity error.

### B03 · Sample deterministic keyframes with planted support for a squat

`fp-68a` · P0 · Requires B02

A plausible action requires the hips to retreat and descend while the feet remain grounded.

Provide custom timed poses and reusable motion presets. Interpolate with bounded easing, sample the final time explicitly, anchor foot position and publish any residual slip or lift. Mark authored motion kinematic.

- **Unit and negative tests**  Test non-monotone times, frame caps, one frame, reversal, range preservation, floor drift and endpoint equality. Perturb ankle compensation to demonstrate slip sensitivity.
- **End-to-end evidence**  Run a squat down and back up for both examples. Compare hip path, trunk inclination, knee direction and foot travel against reference views and log differences.

### B04 · Solve contact-constrained reach and report infeasible targets

`fp-cxs` · P1 · Requires B02

Kitchen tools and keys require endpoint constraints across statures.

Add a two-bone seed with pole vector and a bounded damped least squares refinement in local coordinates. Preserve handedness and joint limits. Report residual in millimetres, conditioning and active constraints.

- **Unit and negative tests**  Test unreachable, collinear and mirrored targets, near-singular straight elbow, short arms, and perturbations across a branch boundary. Check numerical against analytic Jacobians.
- **End-to-end evidence**  Reach the same fixed handle with two bodies. Log target and achieved transform per iteration and a failure with closest feasible point. Replay the accepted pose on the full skin.

### B05 · Track coupled joint envelopes and velocity limits

`fp-4pn` · P1 · Requires B03, B04, K03, K04, K12

A set of individually valid angles can still create an impossible shoulder or folded hip.

Introduce pose-dependent swing and twist bounds, velocity and acceleration limits, and explicit comfort versus hard limits. Derive safe interpolation intervals and never silently clamp authored data.

- **Unit and negative tests**  Probe compound hip rotation, overhead scapula motion and a valid pair of poses joined too quickly. Compare continuous extrema with dense samples.
- **End-to-end evidence**  Retarget a reach and squat to a shorter subject. Log the first invalid time and joint, a slower feasible alternative and unchanged hard stops.

### B06 · Retarget recorded motion without foot skating

`fp-cep` · P1 · Requires B05, D03, J03

Professional motions require phase, balance and measured contact timing.

Read a documented BVH subset and a landmark track with timestamps and confidence. Fit bone correspondence and root path, segment stance, solve contacts with position and momentum costs, then resample.

- **Unit and negative tests**  Check axis swaps, missing joints, duplicated frames, yaw wrap, asymmetric step, irregular times and uncertain ground plane. Fail on unknown skeleton mapping.
- **End-to-end evidence**  Retarget one open walking sequence to adult and child bodies. Compare cadence, stride and stance slip with reserved frames, logging omissions and retarget error.

### B07 · Learn a library of transitions driven by physical state

`fp-s0w` · P2 · Requires B06, D05, J03

Forklift entry, turns and catching balance cannot start with a discontinuous reset.

Build transitions keyed by support phase, center of mass velocity, occupied hands, object state and reachable targets. Blend only compatible states, then reintegrate controlled forces.

- **Unit and negative tests**  Reject mismatched contacts, root jumps, body swaps and velocity spikes. Replan under a displaced prop.
- **End-to-end evidence**  Sequence walking, stopping and lifting. Record world transforms, discontinuity metrics, support changes and controller effort before and after transitions.

### B08 · Animate expression, gaze and speech with independent controls

`fp-d62` · P2 · Requires B06, C08, K08

An instrument player needs gaze, jaw and lip motion that do not destroy embouchure.

Map facial rigid groups and local expression controls. Resolve gaze targets, blink state, jaw limits and phoneme timing with precedence for lip contact. Support editable curves.

- **Unit and negative tests**  Probe crossed gaze, jaw opening, eye closure, competing phonemes and jaw penetration. Check symmetry at rest and intended asymmetry in motion.
- **End-to-end evidence**  Compare a synthetic spoken cue and a wind-instrument entry against time-aligned observations. Log viseme and pressure phase, occlusion and collision failures.

## Anatomical structures

### C01 · Author the anatomical catalog and map its Sculta solids to the moving rig

`fp-laj` · P1 · Requires A07

An animation transform cannot stand in for a bone, tendon or organ.

Construct structures from sections, sweeps, offsets and booleans in Sculta. Use stable original identifiers and searchable anatomy names with laterality, parent system, attachment frame, reference citations and uncertainty. Exclude prebuilt anatomy, meshes and imported segmentations. Distinguish schematic, constructed, observed and qualified properties.

- **Unit and negative tests**  Check atomic ownership, membership, orientation, units, nonempty triangles, valid indices, unresolved laterality, missing anatomy and source reproducibility. Reject external loads and unknown identifiers explicitly.
- **End-to-end evidence**  On two builds inspect named knee, rib, muscle, vessel, tendon and lung lookups. For missing anatomy, require the supported catalogue's explicit absence result. Require positive vessel and lung inspections in C15 after C11 and C09. Log wrong-compartment and surface errors with denominators, provenance and unsupported regions. Keep developmental anatomy unqualified until independently verified.

### C02 · Build a Sculta knee study with attachments and opposing muscle paths

`fp-ts8` · P1 · Requires C01, B02

A small anatomically busy region exposes mapping mistakes early.

Model distal femur and condyles, tibia, fibula, patella, joint surfaces, menisci, tendon routes, cruciate and collateral links with named materials. Derive scale from the fitted leg. Distinguish illustration from solved geometry.

- **Unit and negative tests**  Check left and right mirror orientation, nonzero areas, front of patella, lateral fibula and positive path lengths. Do not interpret watertightness as anatomical fidelity.
- **End-to-end evidence**  Evaluate with native Sculta in strict scene mode. Inspect front, side and oblique images against anatomy references. Save geometry diagnostics and describe remaining simplifications.

### C03 · Construct axial anatomy including vertebrae and rib cage in Sculta

`fp-dng` · P1 · Requires C16, K07, C03.1, C03.2

Torso motion depends on joints between individual vertebrae and support from ribs and pelvis.

Author the skull, mandible, cervical through lumbar vertebrae, sacrum, coccyx, individual paired ribs, costal cartilage, sternum and pelvic girdle from original sections and sweeps. Give each a local frame. Respect costal attachments, disc gaps, foramina, individual curvature and development.

- **Unit and negative tests**  Check ordering, rib counts by class, non-inverted landmarks, clearances, orientation and source hashes. Verify the first rib and floating ribs differ in their attachments.
- **End-to-end evidence**  Measure withheld landmark distances by level in orthogonal views. Record study population, image orientation, uncertainty, mismatched anatomy and missing developmental coverage.

### C04 · Register detailed limb bones and cartilage

`fp-gir` · P1 · Requires C16, C02, C04.1, C04.2, C04.3, C04.4

Render rig segments split long bones for deformation and cannot substitute for cortical geometry.

Fit clavicles, scapulae, humeri, radii, ulnae, carpals, metacarpals, phalanges, femora, tibiae, fibulae, patellae, tarsals and metatarsals. Store cortical and trabecular regions and cartilage interfaces.

- **Unit and negative tests**  Check digit counts, thumb and hallux exceptions, lateral bones, surface orientation, opposing facet separation and cortical thickness positivity.
- **End-to-end evidence**  Inspect neutral, flexed and loaded Sculta assemblies. Log side-specific attachment error, thickness, collision volume and invalid elements.

### C05 · Constrain joints with ligaments, capsules and moving contact

`fp-nuk` · P1 · Requires C03, C04

Healthy knees couple rolling, sliding, patellar tracking and ligament recruitment.

Represent ligament bundles with attachment regions, slack, stiffness and tension-only laws. Include articular contact, discs, cartilage compliance, menisci and capsule limits. Separate anatomical and solver stop events.

- **Unit and negative tests**  Check slack motion, tensile response, conservation of internal pair forces and a perturbation that tightens one bundle. Compare hinge and migrating center predictions.
- **End-to-end evidence**  Simulate passive knee flexion and a drawer test against independent translation and force curves. Record joint path, pressure, rejected states and load history.

### C06 · Route muscle bellies, tendons, aponeuroses and fascia

`fp-hn1` · P1 · Requires C04, C03, K07, C06.1, C06.2, C06.3, C06.4, C06.5

A muscle must pull through an anatomically credible path across every pose.

Represent origins and insertions, fiber direction, pennation, via points, retinacula, tendon sheaths, wrapping surfaces and multiarticular paths. Include an attachment catalog by body region.

C06.1 to C06.5 build this region by region. The bellies come from sharing a limb's real space by published volumes, and not from separate lofts. The paths use FrankenSim's tendons, which already wrap spheres and cylinders and return moment arms (J12), so do not write another router.

- **Unit and negative tests**  Check signed moment arms by perturbing length, continuity across wrap changes, antagonist signs, penetration and nonnegative tendon stretch.
- **End-to-end evidence**  Sweep ankle, knee, elbow, shoulder and fingers. Compare moment arm and excursion curves to held-out anatomical references. Log missing and provisional paths.

### C07 · Advance musculotendon force and activation

`fp-dee` · P1 · Requires C06, D01, J08, J12

Plausible effort changes under load, speed and fatigue.

Use force-length, force-velocity, delayed activation, passive elasticity, tendon strain energy and bounded capacity. Resolve fiber and tendon equilibrium and report unmet demand.

FrankenSim now has activation, force-length, force-velocity and passive curves (`fs-control/src/actuators/muscle.rs`), and active fibre stress on a soft solid (`fs-material/src/active_tissue.rs`). What is missing there is fibre angle, an elastic tendon and fatigue. Build those upstream and use the rest.

- **Unit and negative tests**  Check isometric, isotonic, eccentric and slack cases, zero activation, fatigue and recovery. Derive work balance including losses and active supply.
- **End-to-end evidence**  Drive a controlled extension with and without load. Log excitation, fiber length, tendon tension, equilibrium residual, joint work and independent calibration error.

### C08 · Reconstruct skull, jaw, hyoid and oral soft tissue

`fp-xr7` · P1 · Requires C03, C06, C03.1

Airflow and articulation require a moving airway and contact geometry.

Define teeth, palate, temporomandibular motion, tongue, lips, cheeks, nasal and oral paths, larynx, hyoid and salivary interfaces. Couple seal area to instrument contact.

- **Unit and negative tests**  Test open and closed seal, tongue occlusion, opposing jaw surfaces, pressure signs and conservation of chamber volume.
- **End-to-end evidence**  Compare articulation and mouthpiece contact in orthogonal sections. Log leak flow and contact area while varying jaw and lip activation independently.

### C09 · Place organ compartments and boundaries

`fp-0hl` · P1 · Requires C03

An outside surface cannot locate the vulnerable organs in a crash.

Represent brain and CSF, thorax, pleura, heart, lungs, diaphragm, abdominal wall, liver, spleen, stomach, bowel, kidneys, bladder and pelvic organs with region-appropriate variants and suspensions.

- **Unit and negative tests**  Check containment within cavities, positive volume, correct organ side, shared interface consistency and deformation Jacobians.
- **End-to-end evidence**  Register selected subjects with reserved image landmarks. Report volume and distance errors per organ, local confidence, breathing phase and exclusions.

### C10 · Couple respiratory mechanics and cardiopulmonary motion

`fp-sdg` · P1 · Requires C09, C07

Breathing should move the thorax and affect instrument airflow and garment contact.

Advance pressure, two lung volumes, airway resistance, rib excursion and diaphragm travel. Distinguish a prescribed flow from pressure-driven flow and record circulation inputs independently.

- **Unit and negative tests**  Check closed airway, asymmetric resistance, reserve depletion and conservation across respiratory and surface clocks. Bound tissue strain.
- **End-to-end evidence**  Compare resting breaths and long musical phrases. Record flow, chest circumference, pressure, reserve, recovery and unsatisfied commands with synchronized timestamps.

### C11 · Map vascular, neural and connective pathways

`fp-1x8` · P2 · Requires C09, C04

Regional function and pressure depend on routes that pass between structures.

Store arterial, venous, lymphatic and nerve paths, fascial planes, major plexuses and named compartments with evidence and spatial bounds. Distinguish visibility from simulated transport.

- **Unit and negative tests**  Check continuity, branching and direction, laterality, crossing free spaces and attachment tracking through flexion.
- **End-to-end evidence**  Trace representative limb and torso branches through moving sections. Log gaps, implausible stretch, occlusion and coverage against independent reference measurements.

### C12 · Build deformable fat and skin layers from measurements

`fp-n87` · P1 · Requires C04, C09, A09, C12.1

A body-fat percentage alone does not determine the regional distribution of fat.

Separate subcutaneous from visceral depots, dermis, epidermis, connective septa and sliding interfaces. Fit nonnegative thickness with a global mass/volume ledger and regional observations.

- **Unit and negative tests**  Check nonnegative density and thickness, conservation when fat redistributes, fixed mass constraints, inverted cells and shear under sliding.
- **End-to-end evidence**  Compare neutral and compressed sections against withheld tissue depth observations. Log regional bias, volume and transfer errors in adults and separately in younger subjects.

### C13 · Couple flesh deformation to contact and muscle bulging

`fp-1cr` · P1 · Requires C12, C06, J07, J14

Skinning alone loses volume around deep flexion and misses changing muscle shape.

Implement a coarse volumetric mesh with incompressibility controls, sliding fascia, tendon passage and surface embedding. Refine locally under load. Reject inversion and unstable steps.

- **Unit and negative tests**  Check patch tests, incompressibility, time refinement, muscle bulge under fixed volume, remeshing transfer and penetrations.
- **End-to-end evidence**  Bend an elbow and compress a sleeve over contracting muscle. Compare section area, landmark shift, reaction force and energy history under refinement.

### C14 · Qualify developmental anatomy separately

`fp-3p1` · P1 · Requires A09, C03, C04, C09, C12

Children differ in ossification, proportions, tissue makeup and strength.

Model growth plates, cranial development, dental stages, segment proportions, joint laxity and evolving tissue properties using age-specific evidence. Keep unresolved ages unknown.

- **Unit and negative tests**  Test transitions near stage boundaries, absent centers of ossification, monotonically indexed maturity and explicit refusal of unsupported adult parameter reuse.
- **End-to-end evidence**  Check available age-stratified imaging or published landmarks. Report subject counts, fit, tissue evidence and unavailable pediatric outcomes without pooling adults.

### C15 · Complete regional anatomical coverage and cross-layer reconciliation

`fp-6rj` · P2 · Requires C11, C13, C14, K06, M03.3

Users need a truthful answer to what exists in a specific region and how it behaves.

Reconcile named Sculta structures, variants, non-rigid interfaces, fluids, appendages, eyes, ears and connective tissues against a versioned taxonomy. Record planned, illustrated, registered, simulated and qualified separately.

- **Unit and negative tests**  Check dangling IDs, duplicate synonyms, contradictory sides, units, coverage denominators and mass assigned twice to nested tissues.
- **End-to-end evidence**  Traverse every region in both directions from image to mesh and from load to tissue. Record omissions, sample provenance, unresolved topology and practical limits of resolution. Repeat the C01 vessel and lung lookups on two builds and require positive, independently checked structures. Include the interface verdicts and unknowns from M03.3.

### C16 · Verify Sculta anatomy correspondence on independent landmarks

`fp-gwp` · P1 · Requires C01, G09

Shape transfer can move a bone through the skin or move an organ across compartments even when body height matches.

Fit a smooth deformation through many left and right landmarks plus the midline. Separate rigid segment motion from shape change. Keep per-part residuals, Jacobian signs, outside-skin fraction and unresolved classification. Use age-specific evidence for children.

**Match the measurement to the plane.** At `dbc57de`, `scripts/check_mri.py::compare` projects the whole solid on a direction and subtracts a width observed on one slice. Treat this as a projection comparison. A sphere of radius 12.5 mm has a 25 mm projected width. A plane 7.5 mm off centre cuts a chord of 2√(12.5² − 7.5²) = 20 mm. Two exact 40-pixel readings at 0.5 mm per pixel give a 5 mm residual and a 2 mm reading allowance on that path. A matched-plane check must recover 20 mm and zero residual. Test the central and off-centre planes, orientation reversal, anisotropic spacing, an oblique cut, a missing plane and the metre to millimetre conversion.

Replay `people anatomy --reference --search PATELLA_R -o FILE.obj --json` before using G09. The historical binary 48109526cea3 with atlas 75a5667900e5 reproduced all 30,051 bytes (SHA-256 cb9ddf7e797f54afe9438b0e764688e09a1a6f2d1cd7262d68d3923441ec2a20). All 448 vertices and 892 triangles matched both native builds. Recheck the candidate, preserve the old digest and restore the missing provenance and acquisition instructions in docs/mri.md. Keep a separate receipt for any changed part. Record both frames, handedness, slice offset, thickness, landmark rule and uncertainty. Compare a section or a bounded slice slab in the same frame. Verify independent repeated readings on withheld planes. If alignment is unknown, retain the measured projection and withhold the registration verdict. Keep all actual images and identifiers out of fixtures and logs.

- **Unit and negative tests**  Withhold alternate anchors, perturb the correspondence table and detect inverted arms, folded cells, gaps and double-counted elements. Require agreement across source units.
- **End-to-end evidence**  Compare adult profiles in orthogonal sections at rest and in motion. Log worst offending parts, calibration data, transfer uncertainty and withheld errors. Disable quantitative use where support is missing.

## Force, balance and world interaction

### D01 · Allocate segment mass, center of mass and inertia

`fp-kkd` · P1 · Requires A07

Changing limb length changes loads even for the same total mass.

Integrate rest volume elements or closed slices by anatomical ownership. Resolve overlapping structures into disjoint mass regions. Derive segment inertia about local centers and transform with the parallel axis theorem.

- **Unit and negative tests**  Compare a sphere and offset box to analytic tensors, check positive eigenvalues and test conservation when a segment is subdivided. Reject negative residual mass.
- **End-to-end evidence**  Compare two equal-mass profiles with different leg ratios. Record mass closure, global center, principal moments, sampling convergence and age-specific assumptions.

### D02 · Solve passive articulated dynamics with hard stops

`fp-x3h` · P1 · Requires B02, D01, J01

An unsupported arm should fall under gravity and respond to loads independent of playback rate.

Assemble spatial inertias, generalized coordinates and joint limits. Integrate fixed substeps with contact impulses and complementarity residuals. Report work from motors and dissipative stops.

- **Unit and negative tests**  Cross-check a frictionless pendulum, constrained chain energy, free fall, impulse response, joint stop and zero-force drift. Refine dt and compare the limit.
- **End-to-end evidence**  Release a seated forearm then drive the wrist. Log force, torque, energy, constraint violation, step refinement and any missed event.

### D03 · Solve floor and object contact using moving surfaces

`fp-0j5` · P1 · Requires D02, B03, J04

Ground reaction and friction determine whether authored motion can execute.

Build broadphase bounds, swept narrow phase and contact manifolds including heel and toes. Solve unilateral normal impulses and Coulomb friction against moving static or dynamic partners. Feed residuals to the controller.

- **Unit and negative tests**  Check resting stack, inclined plane slip transition, fast thin surface, symmetric impulse transfer, moving belt and frame reversal. Bound penetration across refinements.
- **End-to-end evidence**  Use a squat and a sliding box. Record every transition between stick, slide and separation, impulse imbalance, maximum penetration, and wasted actuator work.

### D04 · Estimate inverse loads and support on a sampled clip

`fp-ggw` · P1 · Requires B03, D01

A planted foot in a rendering may hide an impossible motion.

Differentiate center trajectories and angular momentum, include gravity and carried loads. Solve a constrained wrench split with explicit assumptions. Publish unbalanced residuals where contacts are missing.

- **Unit and negative tests**  Use static weight, mirrored stance, asymmetric carry, acceleration with known force and unsupported center. Vary sample rate and perturb noisy measurements.
- **End-to-end evidence**  Run a squat at several durations. Log support polygon margin, estimated center of pressure, peak moments and unexplained forces. Separate inference from measured reactions.

### D05 · Track locomotion with bounded muscles and recovery

`fp-f1j` · P1 · Requires D03, D04, C07, J05, J06, J05.3, J10

The agent needs an honest failure when strength, balance or friction is insufficient.

Track support phase and desired endpoints with feedforward loads and constrained feedback. Allocate activation and torque respecting capacity, delay and fatigue. Detect falls and request recovery steps.

- **Unit and negative tests**  Test weak actuator, impossible lift, push recovery and loss of floor friction. Compare against an unbounded control and ensure actuator work is accounted.
- **End-to-end evidence**  Carry a tray, disturb lateral balance, and replay a recovery and a fall. Log accepted and rejected phases, torque saturation, footstep changes and drift.

### D06 · Evaluate layered pad contact through FrankenSim

`fp-ian` · P1 · Requires A01

Instrument and tool users need pressure response before a whole-body solver exists.

Use fs-biomech Layered with the published-in-code FINGERTIP card. Expose indentation and speed, series pressure, area and reaction, and return an explicit domain error at full compression. Identify unvalidated parameters.

- **Unit and negative tests**  Check zero contact, increasing pressure, loss under positive speed, no tension on release and finite domain boundaries. Compare to direct library evaluation.
- **End-to-end evidence**  Sweep depths through contact and saturation via CLI. Capture pressure and force with units, error classification and no implied injury.

### D07 · Advance a lip and lung airflow example with volume accounting

`fp-cw6` · P1 · Requires A01

A wind player cannot supply endless air or exhale while drawing an incompatible flow.

Use Chest, Thorax, OralSeal and OpenBreath with an identified example card. Advance millisecond pressure and flow segments. Emit initial and final air volume, inflow and outflow.

- **Unit and negative tests**  Check finite bounds, zero flow, demand against inspiratory effort, reserve exhaustion and integrated volume closure. Keep pediatric calibration explicitly absent.
- **End-to-end evidence**  Play a short synthetic phrase and a recovery. Log signed pressure, air budget and first failed step through the installed CLI.

### D08 · Bind digits to real tool and instrument contacts

`fp-54r` · P1 · Requires B04, D06, K05

A bow stick can rest on a middle phalanx while the tip curls past it.

Connect three-link Digit state and FGR2 middle offsets to named fitted joints. Preserve eight state values per digit, local coordinate conventions and tendon interactions. Keep distal and middle modes independent.

- **Unit and negative tests**  Reproduce the FrankenSim middle bearing fixture, test rigid re-expression, at least 10 mm free-tip clearance there and infeasible reach. Perturb retained pad history.
- **End-to-end evidence**  Close on a key, rod and handle under load. Log contact site, normal and tangential forces, target error, slip, rebound and state after release.

### D09 · Simulate a bounded restraint pulse and expose load history

`fp-vn1` · P1 · Requires A02

A physically interpretable vehicle example is useful before individual injury criteria are available.

Start with a one-dimensional occupant mass in a decelerating cabin, slack belt, unilateral spring and damping. Time-integrate acceleration, relative travel, load and energy with a refinement check. Label model limitations and absent injury evidence.

- **Unit and negative tests**  Check unforced equilibrium, slack, no tensile reversal, impulse and work balance, dt convergence, invalid stiffness, speed and duration. Reject unstable input.
- **End-to-end evidence**  Run the same pulse at two masses and compare restraint engagement and peak force with units. Publish unknown for fracture and bruising and no occupant safety verdict.

### D10 · Add the seated driver and multibody restraint geometry

`fp-6zg` · P1 · Requires D03, D09, C05

A single lumped mass cannot locate where the restraint applies load.

Add seat cushion, steering wheel, pedals, belt webbing path and retractor, airbag pressure surface, vehicle pulse and posture-specific hand and foot loads. Track head, chest, pelvis and femur separately.

- **Unit and negative tests**  Verify belt routing and slack, no initial embed, time-of-contact ordering, momentum exchange, passive response and sensor frame conventions.
- **End-to-end evidence**  Replay an independently described sled configuration. Compare segment excursions, belt loads and acceleration traces to held-out corridors. Log missing channels and retained uncertainty.

### D11 · Resolve localized blunt tissue loading

`fp-fcu` · P1 · Requires D10, C13

Contact force alone does not imply a bruise or identify a damaged tissue.

Transfer boundary traction to an embedded local volume with force and moment closure. Advance viscoelastic stress, strain rate, pressure duration and tissue state. Preserve the original unfiltered sampling clock.

- **Unit and negative tests**  Compare indentation of a layered block, mesh and time convergence, history and contact area dependence. Refuse extrapolation beyond material support.
- **End-to-end evidence**  Replay a calibrated blunt-contact experiment. Record spatial and temporal resolution, histories and comparison to measured pressure. Leave bruising unknown without outcome calibration.

### D12 · Resolve bone load paths and candidate fracture initiation

`fp-t52` · P1 · Requires D10, C04

A universal force threshold ignores direction, section geometry and loading rate.

Use subject-specific cortex and trabeculae in a validated region. Resolve bending, compression and torsion with anisotropic material evidence and continuity across interfaces. Track energy and mesh sensitivity.

- **Unit and negative tests**  Use three-point bending and torsion analytic cases then independent specimens. Require convergence and correct sign under reversed loading.
- **End-to-end evidence**  Compare load-displacement and location against a withheld test. Emit candidate initiation only inside a documented material and loading envelope, retaining unknown otherwise.

### D13 · Calibrate regional injury endpoints independently

`fp-bm3` · P1 · Requires D11, D12, C14

Agents must distinguish an unknown injury outcome from evidence of no injury.

Build separate outcome models for bruising, fracture and internal organ damage. Bind model version to anatomy, rate, subject cohort, clock, signal filters and load case. Separate cohort-level risk from individual diagnosis.

- **Unit and negative tests**  Test out-of-domain abstention, unsupported child results, missing channels, calibration leakage, uncertainty interval width and signal-filter sensitivity.
- **End-to-end evidence**  Run blinded evaluation by endpoint and population with independent reviewers. Record sample sizes, false positives, false negatives, calibration, unresolved bias and the scope of any approval.

## Exchange, visual quality and agent operation

### E01 · Export a portable skinned and animated glTF binary

`fp-isv` · P0 · Requires B03

A usable rig must survive import in a real downstream application.

Emit glTF 2.0 GLB with SI lengths, right-handed Y up, fitted hierarchy, inverse binds, normalized skin influences, normals and time channels. Document any weight truncation and distinguish animation from static geometry.

- **Unit and negative tests**  Test rest identity, valid indices and offsets, normalized quaternions, nonnegative partition of unity, increasing timestamps and shortest-path signs. Read exported bytes independently.
- **End-to-end evidence**  Load both owner examples with a glTF reader. Compare sampled wrist, toe and knee positions against CPU FK. Run external validation and inspect a moving pose without network dependencies.

### E02 · Export an inspectable surface and a separate clothing collider

`fp-tss` · P0 · Requires B02

A drape proxy may simplify digits and cannot replace the complete skin.

Write triangle OBJ geometry for the posed figure and a separate checked clothing skin. Expose winding, units, origin, cap and hull policies. Distinguish successful conversion from no intersections.

- **Unit and negative tests**  Test invalid indices, flipped winding detection, wrist and ankle cap policies and consistency with the source point map.
- **End-to-end evidence**  Compile the surface in strict native Sculta with filesystem loads disabled, render it through FrankenThreeD and check front and side views. Report counts, bounding dimensions, shell status and contact limitations independently.

### E03 · Provide a local FrankenThreeD motion and layer viewer

`fp-xqj` · P0 · Requires E01, H03

Agents need the actual production renderer and consistent cameras across revisions.

Use the FrankenThreeD WebGPU renderer and verified active features for orbit, pause, scrub, calibrated framing, phase labels and layer inspection. Offer neutral diagnostic geometry, separate portrait and hand studies, and optional dressed performance. Keep all clothes outside the human form.

- **Unit and negative tests**  Test empty input, last frame, changed size, clipping, near and far, missing browser capabilities, keyboard navigation, reduced motion and explicit reports of renderer fallback.
- **End-to-end evidence**  Save multi-view frames and playback evidence from a local build. Record the exact active route, device, shaders, exposure and effects. Review proportion, shading, penetrations, foot drift, joint direction and hand placement.

### E04 · Inspect registered structures in section with contact fields

`fp-t4i` · P1 · Requires C02, E03, L07

A compelling cutaway must explain what carries load and what is illustrative.

Add part picking, isolate and ghost controls, arbitrary section planes and layer order. Map force arrows and stress scalars through persistent element IDs with physical units and a missing-data color.

- **Unit and negative tests**  Check handedness, depth ordering, cut plane arithmetic, color scale and matrix mapping. Withhold an unavailable field without substituting zeros.
- **End-to-end evidence**  Inspect the knee through flexion. Compare selected landmarks in cutaway and rest mesh, load sign and occluded structures. Log source IDs and unresolved occlusions.

### E05 · Qualify photographic human appearance and expression in motion

`fp-gnz` · P0 · Requires C12, E03, G08, H13

The requirement is for viewers to perceive footage of living people under practical camera and lighting conditions.

Drive original Sculta face, scalp, ocular, hand and body detail with anatomy and expression. Evaluate subject-space pigmentation, pores, oil, scatter, anisotropic fibres and nails from original functions. Exclude pre-existing material maps, lighting images and models. Allow optional garment payloads produced by FrankenTextiles only.

- **Unit and negative tests**  Check stable material coordinates, seam continuity, scleral occlusion, moving highlights, nonintersecting lids and fibres, deformation at every expression extreme, temporal aliasing and geometry invariance across lighting and wardrobe changes.
- **End-to-end evidence**  Review held-out unedited FrankenThreeD footage of four synthetic subjects in portrait and clothed actions with close face and hand views, lateral travel, motion reversals and relighting. Record genuine blind human judgments, artifact timestamps, renderer telemetry and regressions. A single frame or renderer success is insufficient.

### E06 · Give agents discovery, correction and a stable JSON interface

`fp-5s3` · P0 · Requires A02

Agents should learn the tool with one invocation and recover without parsing prose.

Implement people, help per verb, capabilities, robot-docs, triage, version and schema output. Accept --json globally, handle likely synonyms and show corrections on typos. Stable exit dictionary and data-only stdout.

- **Unit and negative tests**  Test every read verb without a terminal, JSON shape, misplaced flags, typo hints, invalid fields, deterministic bytes, empty success and no ANSI.
- **End-to-end evidence**  Pipe parsed requests between commands, including one bad unit and one impossible knee. Log argv, distinct output streams, exit, corrective command and retry count.

### E07 · Orchestrate local requests with Asupersync and safe artifact writes

`fp-3va` · P0 · Requires A05, E06

Large animation jobs must acknowledge failure and avoid overwriting work.

Use an owned runtime context, bounded request and frame counts, cooperative cancellation at phase boundaries, explicit destinations and dry runs. Admit only complete artifacts and publish their digest. Fail on collisions.

- **Unit and negative tests**  Test canceled work, invalid output paths, duplicate destinations, malformed and oversized JSON. Keep private model data out of logs.
- **End-to-end evidence**  Run create, inspect, pose and animate with valid and corrupted input. Repeat a successful output path and prove the original survives. Record cancellation and publication separately. Inject short writes, cancellation and destination races in the separate `fp-mbd` clip writer as well.

### E08 · Persist normalized requests in FrankenSQLite

`fp-rjv` · P1 · Requires E06

A named model should survive a new process without hidden cloud state.

Create a versioned local store with parameterized statements, stable content IDs and a validated read path. Opt in with a file path. Do not store scans or silently migrate foreign databases.

- **Unit and negative tests**  Check idempotent save, concurrent or conflicting handles, invalid records, injection strings, unknown schema and tampered digest.
- **End-to-end evidence**  Save and load both requests across processes. Compare canonical JSON and identity, missing ID behavior and locked database diagnostics. Record backend and schema.

### E09 · Run the same solver locally in Wasm

`fp-wiz` · P1 · Requires A05, B02

A browser or agent can use a local model without a service or native installation.

Expose narrow byte and JSON bindings. Admit model bytes once, cap sizes, avoid transferring a filesystem path to a worker, and return deterministic outputs or structured errors.

- **Unit and negative tests**  Test invalid bytes, repeat calls and incompatible versions. Check geometry unit conversions and JSON schema against native code.
- **End-to-end evidence**  Run a real Wasm module with local model bytes. Compare representative adult and child results, topology and residuals against a native run when available. Log versions and parity limits.

### E10 · Run logged CLI and artifact acceptance on a clean checkout

`fp-0r1` · P1 · Requires E07, E01, E02, L01, L02, L04, L05, L06, L08, M01.1, M05.1

Source checks cannot prove exported geometry, motion or failure recovery.

Add independent binary tests and an explicit model-required driver. Test both owner requests, all demographic presets, discovery, invalid data, file conflicts, snapshots and exit codes. Distinguish failed, skipped and absent dependencies.

- **Unit and negative tests**  Deliberately corrupt a GLB offset, violate a joint stop and withhold the model. Ensure the harness detects each fault, reports counts and returns failure when a required lane is unavailable.
- **End-to-end evidence**  Run from an empty output location. Retain machine-readable steps, inputs, digests, durations, errors and final counts. Cross-check README commands against observed output.

### E11 · Set visual and numeric reference tests from photographs and video

`fp-f7x` · P1 · Requires E03, E10

Perfectly consistent synthetic tests can reproduce an inaccurate pose.

Track license and source, camera direction, pixel scale, visibility, frame times, joint annotation uncertainty and hold-out selection. Keep reference files outside Git unless explicitly cleared.

- **Unit and negative tests**  Test mirrored landmark assignments, frame offset, camera scale ambiguity, occlusions and degenerate projection. Never infer force from a silhouette alone.
- **End-to-end evidence**  Compare one frontal photo and a side video against renders. Report hip, knee, ankle and trunk differences by phase, error ranges, observed failures and review decisions.

### E12 · Measure warm generation and frame throughput

`fp-jbz` · P2 · Requires E10, E09

Quick generation must be measured on representative workloads.

Separate asset validation, model load, morph evaluation, FK, skinning, serialization, persistence and presentation. Record cold and warm samples, CPU, memory, dimensions, compiler, batch size and thread count.

- **Unit and negative tests**  Check identical output across cache hits, invalidation after coefficient or model changes, bounded memory under repeated work and ordered reductions.
- **End-to-end evidence**  Run a parameter sweep for all four groups and varied clip lengths. Publish medians and tails with sample counts, relative changes and no extrapolated platform claims.

### E13 · Prove agent success from a cold context

`fp-3ck` · P1 · Requires E06, E10

The intended users should be able to perform unfamiliar tasks without project lore.

Give a fresh operator only the binary, two descriptions and target artifacts. Measure command attempts, helpful corrections, unprompted side effects and deterministic replay. Include direct JSON and stdin.

- **Unit and negative tests**  Pin regressions for each failed attempt, cover all exit categories and compare failed and corrected invocations. Verify help without model, network or writable home.
- **End-to-end evidence**  Replay a recipe from scratch, including an out-of-range joint and duplicate file. Log redacted transcript, first attempt result and final artifacts, without inventing a pre-existing CLI baseline.

## Real activities and replacement across the suite

### F01 · Specify a common person, activity and contact protocol

`fp-9zu` · P1 · Requires A06, B04, D08, M06.1

A recipe, garment and instrument should all be able to use the same person identity and frame history.

Define versioned, bounded requests and results for rest mesh, actions, observations, collision patches, constraints, external wrenches and step handshake. Own coordinates, topology version and identity here. Document clock, frame, units and replay semantics.

- **Unit and negative tests**  Reject a mixed reference, stale topology, time reversal, unit mismatch and duplicate contacts. Verify a local transformed contact conserves work and momentum.
- **End-to-end evidence**  Round trip a saved person into independent kitchen, clothing and music fixtures. Replay a joint command and a contact return. Record schema, digests, timestamps, frame errors and state resets.

### F02 · Prepare a meal at a commissary station

`fp-bto` · P1 · Requires F01, D05

The cook has to occupy space, support a load and coordinate both hands with moving props.

Implement stance, turn, reach, grasp, transport, tilt, pour, plate and recover with work surface and vessel contacts. Expose individual steps, schedule constraints, grip release and infeasible reach diagnostics.

- **Unit and negative tests**  Probe high shelf, crowded tools, wet grip, short reach and unexpected object mass. Check no teleports, no unsupported load, safe clearance and no slipping through a counter.
- **End-to-end evidence**  Run a station for two statures and one obstructed layout. Log object path, work, balance margin, grasp forces, collisions and frame videos. Compare to a clothed preparation reference.

### F03 · Operate a forklift and enter a seated cab

`fp-auf` · P1 · Requires F01, D05, D10

Seat, pedal, wheel, operator visibility and load all matter together.

Model entry, seat and restraint contacts, both hands, foot transfer, steering, head rotation, pedal stroke, mirrors and view occlusions. Take vehicle pose as an external input and return control motion and force.

- **Unit and negative tests**  Test foot beyond reach, obstruction, moving seat, occluded line of sight, simultaneous incompatible grips and loss of support. Compare cab and world transforms during a turn.
- **End-to-end evidence**  Execute entry, approach, lift and reverse for two adult bodies. Log contact site, clearance, visibility cone and force per step. Record an infeasible case and avoid safety certification language.

### F04 · Perform a physically grounded classical dance combination

`fp-0qz` · P1 · Requires F01, B06, D05

Expressive motion tests timing, balance, coordinated gaze and the difference between training and anatomy.

Create an original phrase of plié, tendu, port de bras, relevé and landing. Parameterize tempo, skill, turnout and floor. Enforce subject-specific strength, hip rotation, foot support and gaze limits. Use rights-cleared technique demonstrations.

- **Unit and negative tests**  Measure heel lift, contact switching, segment speed, angular momentum, timing error and recovery on a slippery landing. Reject impossible turnout and unreachable tempo.
- **End-to-end evidence**  Render the phrase from synchronized front, side and moving views. Compare a professional reference using held-out landmarks, rhythm, contact timing and independent dance review. Keep technique quality open until reviewed.

### F05 · Play a keyboard with two articulated hands

`fp-yqb` · P1 · Requires D08, F01, K05.1, K12.1

A timed wrist path misses the contact and release that drive a note.

Map score times and finger assignment to key geometry, key travel, pad compression, wrist motion, pedaling and a two-way event stream. Use hand span to choose fingering or report infeasibility.

- **Unit and negative tests**  Test overlapping notes, thumb crossing, repeated keys, black-key clearance, impossible chord spans, late release and partial depression. Check work across the moving key.
- **End-to-end evidence**  Play a scale and chord passage against the instrument. Log requested and realized onsets, velocity, contact chain, wrong notes, pedal delay and synchronized audio and frame evidence.

### F06 · Play a bowed string instrument with visible contact mechanics

`fp-7h6` · P1 · Requires D08, F01

A string may touch the middle phalanx while the tip remains clear. Both arms must cooperate.

Model violin and cello support separately. Attach bow grip, finger pads and intermediate phalanges to measured strings. Advance bow speed, normal force, direction and stop state against the instrument clock.

- **Unit and negative tests**  Check grazing and missed contacts, string crossing, wrong side bowing, simultaneous fingers, moving strings and force closure. Preserve link identity in every sample.
- **End-to-end evidence**  Play an original shift, vibrato and bow reversal passage. Record hand span and contact identity, bow force, string motion, note timing, audio and matching hand close-ups.

### F07 · Bind embouchure, fingering and breath to wind instruments

`fp-r5c` · P2 · Requires C08, C10, D07, F01

Lip position, pressure and finite air reserve have to agree with the note stream.

Connect mouth geometry, oral seal, air path, diaphragm driver and valves to an instrument port. Integrate pressure and flow on a subclock and resynchronize with hand and face animation.

- **Unit and negative tests**  Probe leakage, exhausted reserve, delayed valve, occlusion and opposing pressure. Verify mass and volume budgets including inhalation.
- **End-to-end evidence**  Perform a phrase with a planned rest and a deliberately overlong note. Log seal, airflow, pressure, lung volume, valve timing and termination reason alongside sound and animation.

### F08 · Drive garment fitting, dressing and moving contact

`fp-f3f` · P1 · Requires C13, E02, F01

A wearer should retain identity across sizing, draping and motion.

Expose one versioned wearer surface, measurement table, collision skin, regional compliance and velocities. Advance the cloth boundary using paired contact forces and preserve material-space correspondence. Keep garment construction outside the body library.

- **Unit and negative tests**  Test seams against raised arms, overlapping contacts, incompatible topology, rebind after growth, a garment too small and stationary cloth on a breathing torso.
- **End-to-end evidence**  Fit and dress two body shapes. Replay reach and squat. Save pattern identity, pressure, drift, stretch, intersections, concealed skin and multi-view results for a downstream garment consumer.

### F09 · Publish a consumer migration kit and compatibility suite

`fp-vu7` · P1 · Requires F01, E08, E09, E10, M02.1

Retiring independent body models requires a measurable replacement for every consumer.

Inventory API families for kitchen, instruments, garments, vehicles, graphics and future clients. Provide adapters for axes, clocks and commands, golden traces, drift tolerances, compatibility versions, parallel comparison and a rollback path.

- **Unit and negative tests**  Exercise stale clients, unknown fields, missing contact ownership, swapped left and right, model-digest mismatch and topology changes. Fail incompatible versions explicitly.
- **End-to-end evidence**  Run clients against the shared library and command protocol from clean roots. Save path and dependency graphs, golden deltas, upgrade and rollback results. Keep consumer code unchanged until parity is demonstrated.

### F10 · Qualify the shared implementation before retiring older human models

`fp-6ga` · P1 · Requires A10, B07, B08, C15, D13, E04, E05, E11, E12, E13, F02, F03, F04, F05, F06, F07, F08, F09, M06.2, M07.1

The source of truth should earn each application through evidence and a reversible cutover.

Maintain a matrix by demographic, anatomy, pose, instrument, contact, injury endpoint, consumer, runtime and operating range. Require independent evidence for each claimed capability, preserve unknowns and assign owners for remaining gaps.

- **Unit and negative tests**  Detect stale references, missing subgroups, changed revisions, release regressions, bad attribution and accidental disclosure of subject data. Fault inject a failed cutover with restoration of the prior consumer.
- **End-to-end evidence**  Repeat cold generation and real application scenarios on the release candidate. Log versions, acceptance denominators and failures. After owner-directed migration, verify consumers have no alternate source of truth and preserve rollback paths.
