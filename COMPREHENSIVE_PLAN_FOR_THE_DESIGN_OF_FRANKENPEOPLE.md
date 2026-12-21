# FrankenPeople design and qualification plan

**A subject has one set of measurements and a family of explicitly related representations.** A chef's wrist pose should agree with the sleeve, the knife grip and the collision query, even when the wrist model used to compute force is more detailed than the one used for rendering.

The [README](README.md) describes the running implementation. This plan includes proposed and as yet unqualified work. The [durable issue graph](.beads/issues.jsonl) tracks implementation and verification. Search by code or run `br show ID --json` to see a task with its prerequisites and closure evidence. No task count is a measure of anatomical completeness.

## Ownership and direction

FrankenPeople owns identity, shape, growth priors, joint frames, anatomy, motion, mass distribution, contact sites, surface and evidence for a human. A garment, instrument or vehicle contributes the world geometry, material and controls it owns. A downstream solver can supply richer dynamics, but it must identify the person and return its loads, times and frames. Disallow parallel mutable copies of the body that independently change limb lengths or invert axes.

The previous experiment used external body assets. Its geometry, rig data, renderings and qualification results are retired. The authority for this design is original Sculta construction throughout, including individual internal structures, mechanical contact surfaces, face, hair and eyes. Retain the request parser, SI conventions, tested mathematical operations and interaction libraries where their meaning remains applicable. Verify every dependency on changed geometry again.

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

`fp-1pl` · P0 · Requires G02

People notice fixed highlights, gaze errors and lifeless blinks immediately.

Author sclera, iris, pupil, corneal bulge, canthi, eyelid margin, crease, tear meniscus and lash curves in Sculta. Compute original iris fibre and vascular detail. Couple binocular target, vergence, lid follow, saccades and blink phases. Keep reflected lights live.

- **Unit and negative tests**  Check gaze rays, both medial canthi, iris diameter, lid penetration during rotation, closed-lid coverage and light position dependence. Verify each eye moves continuously across frames.
- **End-to-end evidence**  Render an approach, look aside, blink and return at portrait scale under two moving lights. Inspect every frame at closure. Compare highlight, coverage, convergence and timing against real video with acquisition uncertainty.

### G04 · Grow original hair from scalp and brow curves

`fp-2gl` · P0 · Requires G02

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

`fp-ut7` · P0 · Requires A05, G05

The point that presses the piano key should also visibly compress.

Construct each digit and web, palmar arch, thenar and hypothenar pads, nail plate, lunula, eponychium, skin creases, knuckles, extensor routes and veins with original Sculta geometry. Bind detail to named phalanges and pressure fields.

- **Unit and negative tests**  Test thumb opposition, contact patch location, crease movement and volume through flexion. Reject duplicate tips, welded fingers, intersecting nails and discontinuous hand frames.
- **End-to-end evidence**  Compare multi-angle macro frames and normal-force traces for a key press, a cylindrical grip and a bow hold. Publish per-digit geometric and temporal residuals against reference footage.

### G07 · Render real-time motion with the actual FrankenThreeD pipeline

`fp-mdp` · P0 · Requires A05, E03

A substitute offline image cannot verify live video realism.

Capture a pinned FrankenThreeD revision. Exercise its supported PBR, environment, shadows, temporal resolve, tone mapping and lens features under measured lighting and framing. Test skinned and rigid draws separately. Expose renderer identity, enabled features and any fallback. All modeled geometry comes from original Sculta sources.

- **Unit and negative tests**  Fail a qualification run on absent WebGPU, retained source fallback, dropped skinning or stale camera. Test frame identity, motion history, resize, timestamp sequencing and reproducible fixed steps.
- **End-to-end evidence**  Replay a moving subject and moving camera under two lighting setups. Save full-rate raw frames, a local playable video, command, camera, timing, GPU errors and actual pass records. Compare stationary and animated skin separately.

### G08 · Run an independent live-action comparison for appearance and behavior

`fp-2fz` · P0 · Requires G03, G04, G05, G06, G07

Readable anatomy alone can still look like an artificial mannequin.

Freeze a protocol before scoring. Hold out references and unedited outputs across skin tones, age, stature, hair, facial movement, hands, and dressed action. Include unprompted perception of realism and time-localized artifact reports. Keep quantitative, technical and human evidence separate.

- **Unit and negative tests**  Randomize consented comparisons and log attempted, missing and unusable observations. Verify crops, compression and shot length match and that no evaluation photograph or frame enters the appearance generator.
- **End-to-end evidence**  Review synchronized temporal strips, real-time clips and camera changes. Report every condition separately. Any obvious mannequin impression, swimming detail, dead gaze, impossible gesture, clipped digit or absent human panel keeps the photographic claim open.

### G09 · Use public MRI as an independent anatomical measurement check

`fp-dy0` · P1 · Requires A01

Surface photographs cannot reveal internal compartment distances.

Use only permitted anonymized reference volumes. Read modality, orientation, physical spacing and acquisition limits. Establish orthogonal landmark distances on independent slices with documented error. No scan, segmented mesh, sampled appearance or private metadata enters the model. Author shape changes manually in Sculta.

- **Unit and negative tests**  Test anisotropy, reversed axes, missing slice locations, decoy non-MR input and ambiguity. Keep a held-out measurement independent of the fit. Restrict private inputs to explicit local use.
- **End-to-end evidence**  Report source terms, image sequence, region, spacing, blinded repeated measurements, agreement and comparison to the original Sculta structure. Carry uncertainty and distinguish single-subject evidence from population or clinical validation.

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

The issue codes below correspond to 79 linked work items. The historical reasoning record precedes A01. G01–G09 supersede its source recommendations. F10 is the common decision point. Use priority 0 for a prerequisite of the first end-to-end person, 1 for functional completeness and 2 for dependent extensions. An implementation can be demonstrated while a qualification issue remains open. The final adoption decision requires all intended consumers and the external evidence applicable to their use.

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

`fp-84u` · P1 · Requires A08

A stronger inference needs independent evidence at the requested age and body type.

Separate growth-chart, skeletal maturity and composition priors. Version reference population, acquisition, uncertainty and applicability. Include prepubertal, adolescent and older adult cases. Use measured composition only in the validated domain.

- **Unit and negative tests**  Check birthdays, growth reference transitions, continuity of segment ratios, unit conversions and out-of-domain abstention. Preserve muscle mass and adiposity as different observables.
- **End-to-end evidence**  Use consented held-out quantitative shape and composition records. Report bias and coverage by age, sex, stature and outlier bins including failures.

### A10 · Generate reproducible populations without erasing variation

`fp-nad` · P2 · Requires A08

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

`fp-4pn` · P1 · Requires B03, B04

A set of individually valid angles can still create an impossible shoulder or folded hip.

Introduce pose-dependent swing and twist bounds, velocity and acceleration limits, and explicit comfort versus hard limits. Derive safe interpolation intervals and never silently clamp authored data.

- **Unit and negative tests**  Probe compound hip rotation, overhead scapula motion and a valid pair of poses joined too quickly. Compare continuous extrema with dense samples.
- **End-to-end evidence**  Retarget a reach and squat to a shorter subject. Log the first invalid time and joint, a slower feasible alternative and unchanged hard stops.

### B06 · Retarget recorded motion without foot skating

`fp-cep` · P1 · Requires B05, D03

Professional motions require phase, balance and measured contact timing.

Read a documented BVH subset and a landmark track with timestamps and confidence. Fit bone correspondence and root path, segment stance, solve contacts with position and momentum costs, then resample.

- **Unit and negative tests**  Check axis swaps, missing joints, duplicated frames, yaw wrap, asymmetric step, irregular times and uncertain ground plane. Fail on unknown skeleton mapping.
- **End-to-end evidence**  Retarget one open walking sequence to adult and child bodies. Compare cadence, stride and stance slip with reserved frames, logging omissions and retarget error.

### B07 · Learn a library of transitions driven by physical state

`fp-s0w` · P2 · Requires B06, D05

Forklift entry, turns and catching balance cannot start with a discontinuous reset.

Build transitions keyed by support phase, center of mass velocity, occupied hands, object state and reachable targets. Blend only compatible states, then reintegrate controlled forces.

- **Unit and negative tests**  Reject mismatched contacts, root jumps, body swaps and velocity spikes. Replan under a displaced prop.
- **End-to-end evidence**  Sequence walking, stopping and lifting. Record world transforms, discontinuity metrics, support changes and controller effort before and after transitions.

### B08 · Animate expression, gaze and speech with independent controls

`fp-d62` · P2 · Requires B06, C08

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
- **End-to-end evidence**  Inspect a named knee, rib, muscle, vessel, tendon and lung on two builds. Log wrong-compartment and surface errors with denominators, provenance and unsupported regions. Keep developmental anatomy unqualified until independently verified.

### C02 · Build a Sculta knee study with attachments and opposing muscle paths

`fp-ts8` · P1 · Requires C01, B02

A small anatomically busy region exposes mapping mistakes early.

Model distal femur and condyles, tibia, fibula, patella, joint surfaces, menisci, tendon routes, cruciate and collateral links with named materials. Derive scale from the fitted leg. Distinguish illustration from solved geometry.

- **Unit and negative tests**  Check left and right mirror orientation, nonzero areas, front of patella, lateral fibula and positive path lengths. Do not interpret watertightness as anatomical fidelity.
- **End-to-end evidence**  Evaluate with native Sculta in strict scene mode. Inspect front, side and oblique images against anatomy references. Save geometry diagnostics and describe remaining simplifications.

### C03 · Construct axial anatomy including vertebrae and rib cage in Sculta

`fp-dng` · P1 · Requires C16

Torso motion depends on joints between individual vertebrae and support from ribs and pelvis.

Author the skull, mandible, cervical through lumbar vertebrae, sacrum, coccyx, individual paired ribs, costal cartilage, sternum and pelvic girdle from original sections and sweeps. Give each a local frame. Respect costal attachments, disc gaps, foramina, individual curvature and development.

- **Unit and negative tests**  Check ordering, rib counts by class, non-inverted landmarks, clearances, orientation and source hashes. Verify the first rib and floating ribs differ in their attachments.
- **End-to-end evidence**  Measure withheld landmark distances by level in orthogonal views. Record study population, image orientation, uncertainty, mismatched anatomy and missing developmental coverage.

### C04 · Register detailed limb bones and cartilage

`fp-gir` · P1 · Requires C16, C02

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

`fp-hn1` · P1 · Requires C04, C03

A muscle must pull through an anatomically credible path across every pose.

Represent origins and insertions, fiber direction, pennation, via points, retinacula, tendon sheaths, wrapping surfaces and multiarticular paths. Include an attachment catalog by body region.

- **Unit and negative tests**  Check signed moment arms by perturbing length, continuity across wrap changes, antagonist signs, penetration and nonnegative tendon stretch.
- **End-to-end evidence**  Sweep ankle, knee, elbow, shoulder and fingers. Compare moment arm and excursion curves to held-out anatomical references. Log missing and provisional paths.

### C07 · Advance musculotendon force and activation

`fp-dee` · P1 · Requires C06, D01

Plausible effort changes under load, speed and fatigue.

Use force-length, force-velocity, delayed activation, passive elasticity, tendon strain energy and bounded capacity. Resolve fiber and tendon equilibrium and report unmet demand.

- **Unit and negative tests**  Check isometric, isotonic, eccentric and slack cases, zero activation, fatigue and recovery. Derive work balance including losses and active supply.
- **End-to-end evidence**  Drive a controlled extension with and without load. Log excitation, fiber length, tendon tension, equilibrium residual, joint work and independent calibration error.

### C08 · Reconstruct skull, jaw, hyoid and oral soft tissue

`fp-xr7` · P1 · Requires C03, C06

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

`fp-n87` · P1 · Requires C04, C09, A09

A body-fat percentage alone does not determine the regional distribution of fat.

Separate subcutaneous from visceral depots, dermis, epidermis, connective septa and sliding interfaces. Fit nonnegative thickness with a global mass/volume ledger and regional observations.

- **Unit and negative tests**  Check nonnegative density and thickness, conservation when fat redistributes, fixed mass constraints, inverted cells and shear under sliding.
- **End-to-end evidence**  Compare neutral and compressed sections against withheld tissue depth observations. Log regional bias, volume and transfer errors in adults and separately in younger subjects.

### C13 · Couple flesh deformation to contact and muscle bulging

`fp-1cr` · P1 · Requires C12, C06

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

`fp-6rj` · P2 · Requires C11, C13, C14

Users need a truthful answer to what exists in a specific region and how it behaves.

Reconcile named Sculta structures, variants, non-rigid interfaces, fluids, appendages, eyes, ears and connective tissues against a versioned taxonomy. Record planned, illustrated, registered, simulated and qualified separately.

- **Unit and negative tests**  Check dangling IDs, duplicate synonyms, contradictory sides, units, coverage denominators and mass assigned twice to nested tissues.
- **End-to-end evidence**  Traverse every region in both directions from image to mesh and from load to tissue. Record omissions, sample provenance, unresolved topology and practical limits of resolution.

### C16 · Verify Sculta anatomy correspondence on independent landmarks

`fp-gwp` · P1 · Requires C01, G09

Shape transfer can move a bone through the skin or move an organ across compartments even when body height matches.

Fit a smooth deformation through many left and right landmarks plus the midline. Separate rigid segment motion from shape change. Keep per-part residuals, Jacobian signs, outside-skin fraction and unresolved classification. Use age-specific evidence for children.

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

`fp-x3h` · P1 · Requires B02, D01

An unsupported arm should fall under gravity and respond to loads independent of playback rate.

Assemble spatial inertias, generalized coordinates and joint limits. Integrate fixed substeps with contact impulses and complementarity residuals. Report work from motors and dissipative stops.

- **Unit and negative tests**  Cross-check a frictionless pendulum, constrained chain energy, free fall, impulse response, joint stop and zero-force drift. Refine dt and compare the limit.
- **End-to-end evidence**  Release a seated forearm then drive the wrist. Log force, torque, energy, constraint violation, step refinement and any missed event.

### D03 · Solve floor and object contact using moving surfaces

`fp-0j5` · P1 · Requires D02, B03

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

`fp-f1j` · P1 · Requires D03, D04, C07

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

`fp-54r` · P1 · Requires B04, D06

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

`fp-tss` · P1 · Requires B02

A drape proxy may simplify digits and cannot replace the complete skin.

Write triangle OBJ geometry for the posed figure and a separate checked clothing skin. Expose winding, units, origin, cap and hull policies. Distinguish successful conversion from no intersections.

- **Unit and negative tests**  Test invalid indices, flipped winding detection, wrist and ankle cap policies and consistency with the source point map.
- **End-to-end evidence**  Render the surface using Sculta and check front and side views. Report counts, bounding dimensions, shell status and contact limitations independently.

### E03 · Provide a local FrankenThreeD motion and layer viewer

`fp-xqj` · P0 · Requires E01

Agents need the actual production renderer and consistent cameras across revisions.

Use the FrankenThreeD WebGPU renderer and verified active features for orbit, pause, scrub, calibrated framing, phase labels and layer inspection. Offer neutral diagnostic geometry, separate portrait and hand studies, and optional dressed performance. Keep all clothes outside the human form.

- **Unit and negative tests**  Test empty input, last frame, changed size, clipping, near and far, missing browser capabilities, keyboard navigation, reduced motion and explicit reports of renderer fallback.
- **End-to-end evidence**  Save multi-view frames and playback evidence from a local build. Record the exact active route, device, shaders, exposure and effects. Review proportion, shading, penetrations, foot drift, joint direction and hand placement.

### E04 · Inspect registered structures in section with contact fields

`fp-t4i` · P1 · Requires C02, E03

A compelling cutaway must explain what carries load and what is illustrative.

Add part picking, isolate and ghost controls, arbitrary section planes and layer order. Map force arrows and stress scalars through persistent element IDs with physical units and a missing-data color.

- **Unit and negative tests**  Check handedness, depth ordering, cut plane arithmetic, color scale and matrix mapping. Withhold an unavailable field without substituting zeros.
- **End-to-end evidence**  Inspect the knee through flexion. Compare selected landmarks in cutaway and rest mesh, load sign and occluded structures. Log source IDs and unresolved occlusions.

### E05 · Qualify photographic human appearance and expression in motion

`fp-gnz` · P0 · Requires C12, E03, G08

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
- **End-to-end evidence**  Run create, inspect, pose and animate with valid and corrupted input. Repeat a successful output path and prove the original survives. Record cancellation and publication separately.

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

`fp-0r1` · P1 · Requires E07, E01, E02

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

`fp-9zu` · P1 · Requires A06, B04, D08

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

`fp-yqb` · P1 · Requires D08, F01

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

`fp-vu7` · P1 · Requires F01, E08, E09, E10

Retiring independent body models requires a measurable replacement for every consumer.

Inventory API families for kitchen, instruments, garments, vehicles, graphics and future clients. Provide adapters for axes, clocks and commands, golden traces, drift tolerances, compatibility versions, parallel comparison and a rollback path.

- **Unit and negative tests**  Exercise stale clients, unknown fields, missing contact ownership, swapped left and right, model-digest mismatch and topology changes. Fail incompatible versions explicitly.
- **End-to-end evidence**  Run clients against the shared library and command protocol from clean roots. Save path and dependency graphs, golden deltas, upgrade and rollback results. Keep consumer code unchanged until parity is demonstrated.

### F10 · Qualify the shared implementation before retiring older human models

`fp-6ga` · P1 · Requires A10, B07, B08, C15, D13, E04, E05, E11, E12, E13, F02, F03, F04, F05, F06, F07, F08, F09

The source of truth should earn each application through evidence and a reversible cutover.

Maintain a matrix by demographic, anatomy, pose, instrument, contact, injury endpoint, consumer, runtime and operating range. Require independent evidence for each claimed capability, preserve unknowns and assign owners for remaining gaps.

- **Unit and negative tests**  Detect stale references, missing subgroups, changed revisions, release regressions, bad attribution and accidental disclosure of subject data. Fault inject a failed cutover with restoration of the prior consumer.
- **End-to-end evidence**  Repeat cold generation and real application scenarios on the release candidate. Log versions, acceptance denominators and failures. After owner-directed migration, verify consumers have no alternate source of truth and preserve rollback paths.
