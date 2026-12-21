# FrankenPeople design and qualification plan

**A subject has one set of measurements and a family of explicitly related representations.** A chef's wrist pose should agree with the sleeve, the knife grip and the collision query, even when the wrist model used to compute force is more detailed than the one used for rendering.

The [README](README.md) describes the running implementation. This plan includes proposed and as yet unqualified work. The [durable issue graph](.beads/issues.jsonl) tracks implementation and verification. Search by code or run `br show ID --json` to see a task with its prerequisites and closure evidence. No task count is a measure of anatomical completeness.

## Ownership and direction

FrankenPeople owns identity, shape, growth priors, joint frames, anatomy, motion, mass distribution, contact sites, surface and evidence for a human. A garment, instrument or vehicle contributes the world geometry, material and controls it owns. A downstream solver can supply richer dynamics, but it must identify the person and return its loads, times and frames. Disallow parallel mutable copies of the body that independently change limb lengths or invert axes.

The previous experiment used external body assets. Its geometry, rig data, renderings and qualification results are retired. The authority for this design is original Sculta construction throughout, including individual internal structures, mechanical contact surfaces, face, hair and eyes. Retain the request parser, SI conventions, tested mathematical operations and interaction libraries where their meaning remains applicable. Verify every dependency on changed geometry again.

<!-- reality:begin -->
## Where the project really stands

Checked on 2026-12-21 at `b593b9f`, with FrankenThreeD `153caf69` and FrankenSim `7100cf62bc`. Replace this section when it is next measured. Do not append to it.

**In short.** The foundation works: a description becomes a fitted, rigged, posable body with reproducible files and careful reports. The three larger goals do not. The head reads as a video game character and the body as a grey mannequin. The anatomy covers the legs, spine and ribs. FrankenSim drives a fingertip, a chest and a mouth seal, and it has never moved a body.

| Goal | Status | Evidence | Next |
|---|---|---|---|
| Fit a described adult to height and mass | Working | Mass and height close to rounding error for the adults tested | A08, A09 |
| Fit children | Broken here | Two tests and `scripts/accept.py` fail on a stature error of 0.02 mm. A fix was in progress | K01 |
| Look like the described person | Partial | A fitted woman reads as male. The boy has adult muscles and cut armpits. A heavy adult is a box with lean limbs | K01, K02 |
| Portable rigged and animated export | Working | Exchange tests pass with an independent reader | E01 |
| Command line and Wasm | Working | Both suites pass. A debug build of `reach` crashes | L02 |
| Photographic head | Partial | Waxy uniform skin, painted brows, no lashes or hair, flat eyes, drawn-on creases | G02–G05, H01–H11 |
| Photographic whole person | Not started | No export joins the head and skin to a body | H06, H14 |
| Rendering through FrankenThreeD | Partial | Our skin material lands on the path without scattering, studio light or cascades, and the receipt says otherwise | H01–H05 |
| Footage | Not started | The studio saves stills only | H12 |
| Facial expression | Not started | Jaw, gaze and head only | K08 |
| Complete anatomy | Partial | 243 parts. No skull, jaw, shoulder girdle, arm or hand bones. Muscles in the legs only. No organs, vessels, nerves, fat or skin | K07, C03–C12 |
| Surface that follows the anatomy | Wrong approach | Muscle relief is hand-placed bumps unrelated to the muscles beneath | K06 |
| Human range of movement | Partial | No pelvis rotation, shoulder blade motion or thumb opposition | K03–K05 |
| Physically possible motion | Partial | Three of four example walks stay within a centimetre of balance. The default squat needs support up to 25 cm outside the feet | J02, J03 |
| Measured gait | Partial | Hip and ankle moments are two to three times laboratory values | J06 |
| Body dynamics in FrankenSim | Not started | No code calls its articulated, contact or solid solvers | J01, J04, J05 |
| Muscle and flesh mechanics | Not started | Skin corrections are artistic and do not conserve volume | J07, J08, C05–C13 |
| Kitchen, vehicle, dance and instruments | Stub | Authored clips with nothing to touch | F01–F07 |
| Replacement for other human models | Not started | No consumer has switched | F08–F10 |
| Photographic acceptance | Not started | No appearance or photographic task has ever been closed | G07, G08, E05 |

**Would finishing the earlier 79 tasks close the gap?** No, for three reasons.

1. *Goals without a task.* Nothing covered the renderer path that hides skin scattering, its wrong length units, portrait shadows, studio light, a whole textured person, video capture, a likeness score, pelvis, shoulder blade and thumb joints, or any use of FrankenSim's body solvers.
2. *Wrong order.* Photographic acceptance waited for organ and fat layers. Expression was required at priority 0 and built at priority 2. Bounded control waited for every muscle. All ten unblocked tasks were already claimed, so no other agent could begin.
3. *Wrong method.* Better bumps will not become anatomy, and better correction curves will not become tissue.

**What a renderer fix can and cannot do.** We rendered the same head in an offline path tracer with full skin scattering and large lamps, as a diagnostic only. It looked better and still looked artificial. Shape, fine skin detail, eyes and hair hold most of the remaining error, so both efforts must run together and H08 has to say which one is winning.

**Order of work.** First make evidence trustworthy and remove visible faults: H02, H03, L01, K01, J02. Next build the first complete shot: H01, H04–H08, H12, K02, K03, K08, J09, then H14. In parallel, connect the solver: J01, J03, J04, J05, J06. Then replace drawn anatomy and artistic corrections with solved ones: K07, J07, J08, K06 and the C series. The blind comparison in G08 is still the only way to claim photorealism.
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

`fp-ut7` · P0 · Requires A05, G05, K05

The point that presses the piano key should also visibly compress.

Construct each digit and web, palmar arch, thenar and hypothenar pads, nail plate, lunula, eponychium, skin creases, knuckles, extensor routes and veins with original Sculta geometry. Bind detail to named phalanges and pressure fields.

- **Unit and negative tests**  Test thumb opposition, contact patch location, crease movement and volume through flexion. Reject duplicate tips, welded fingers, intersecting nails and discontinuous hand frames.
- **End-to-end evidence**  Compare multi-angle macro frames and normal-force traces for a key press, a cylindrical grip and a bow hold. Publish per-digit geometric and temporal residuals against reference footage.

### G07 · Render real-time motion with the actual FrankenThreeD pipeline

`fp-mdp` · P0 · Requires A05, E03, H01, H03, H04, H05, H12

A substitute offline image cannot verify live video realism.

Capture a pinned FrankenThreeD revision. Exercise its supported PBR, environment, shadows, temporal resolve, tone mapping and lens features under measured lighting and framing. Test skinned and rigid draws separately. Expose renderer identity, enabled features and any fallback. All modeled geometry comes from original Sculta sources.

- **Unit and negative tests**  Fail a qualification run on absent WebGPU, retained source fallback, dropped skinning or stale camera. Test frame identity, motion history, resize, timestamp sequencing and reproducible fixed steps.
- **End-to-end evidence**  Replay a moving subject and moving camera under two lighting setups. Save full-rate raw frames, a local playable video, command, camera, timing, GPU errors and actual pass records. Compare stationary and animated skin separately.

### G08 · Run an independent live-action comparison for appearance and behavior

`fp-2fz` · P0 · Requires G03, G04, G05, G06, G07, H07, H08, H09, H10, H11, H14, K08

Readable anatomy alone can still look like an artificial mannequin.

Freeze a protocol before scoring. Hold out references and unedited outputs across skin tones, age, stature, hair, facial movement, hands, and dressed action. Include unprompted perception of realism and time-localized artifact reports. Keep quantitative, technical and human evidence separate.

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

### H01 · Put exported skin on the FrankenThreeD path that scatters light

`fp-d4s` · P0 · Requires H02, H03 · Feeds G07, H14

Light passes through real skin. Today the renderer can do that and no FrankenPeople head can reach it.

FrankenThreeD has two draw paths. Its fixed pipeline has skin scattering, studio image lighting, cascaded shadows, temporal antialiasing and motion vectors for skinned meshes. Its node pipeline has none of them. `visualMotion()` in `tools/ingest/three_node_scene_capture.mjs:554` refuses any `MeshPhysicalMaterial` or transparent material, and one refusal moves the whole scene. Our exporter writes index of refraction and clearcoat, so three.js builds physical materials. `web/studio.mjs:54` then sets thickness only on physical materials. The fixed pipeline needs thickness and refuses physical materials, so scattering is unreachable. Rendering the same head with those extensions removed switched on image lighting, cascades and probe lighting.

Preferred: FrankenThreeD admits index of refraction, clearcoat and anisotropy in its fixed pipeline, and decides per draw instead of per scene. The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here. Interim, on our side: export skin without the extensions in the studio profile, set thickness and attenuation whatever the material class, and keep cornea, tear film and lips from demoting the skin. Fail a studio capture that reports skin on the node pipeline.

- **Unit and negative tests**  A two-mesh scene with one physical and one standard material keeps the standard mesh on the fixed pipeline. Removing thickness turns scattering off and the receipt says so. An anisotropic hair material does not move the skin.
- **End-to-end evidence**  Capture the adult head front, oblique and close under window, rim and softbox light with scattering on and off. Log path per draw, active passes, thickness and shader identity. Measure the width of the red-to-dark transition across the nose shadow in millimetres. It must widen, with no saturated band.
- **Keep in mind**  Do not enable this before H02. With the present units it paints a red band along every shadow edge.

### H02 · Correct the length units in FrankenThreeD skin scattering

`fp-oyl` · P0 · Ready to start · Feeds H01, H09

The scattering table expects curvature per millimetre and receives a number about 350 times too large.

`animation_render.mjs:2021` calls `f3d_sss_surface_curvature(normal, input.world, 0.35)`. In a scene measured in metres, any surface with a radius under about 35 cm lands at the end of the table, so a forehead and a nostril scatter alike. Captured result: a red band along the shadow edge on forehead, cheek and scalp. With 0.001 in a scratch copy the band disappeared and the skin softened slightly.

The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here. Replace the constant with a scene length unit that defaults to metres. Document the unit next to the lookup table.

- **Unit and negative tests**  Shade spheres of radius 5, 20, 80 and 300 mm and read back the table coordinate. It must equal the reciprocal radius in millimetres within 5%. Repeat with the scene in centimetres.
- **End-to-end evidence**  Render the sphere row and the adult head before and after under one key light. Save both images, the measured transition widths and the shader digest. Check that non-skin materials are byte-identical.
- **Keep in mind**  A one-line fix with a large visual effect. It needs the reproduction and the sphere test more than it needs design.

### H03 · Make capture receipts report the passes that actually ran

`fp-6hq` · P0 · Ready to start · Feeds H01, G07, H08, E03

A receipt that lists shadows and studio lighting when neither ran will certify the wrong image.

`capture.json` listed `pcss` and `studio-softbox` for a head drawn without either, and gave the same list when both were active. `web/studio.mjs:126` copies the requested preset, not the executed passes. AGENTS.md asks for active features to be recorded.

Record, per frame and per draw, the pipeline, the executed passes with GPU timings, the shadow map texel size on the subject, the light count, exposure, and every fallback with its reason. Separate requested, available and executed. Make `scripts/studio.mjs` exit nonzero when a requested feature did not execute, unless a flag accepts it.

- **Unit and negative tests**  Request each feature in a scene that cannot support it and expect a named refusal. Compare the pass list with a GPU timestamp query, so a zero-duration pass counts as absent.
- **End-to-end evidence**  Capture the head as exported and with physical extensions removed. The two receipts must differ in the ways the images differ. Store both as regression fixtures with a short readable diff.
- **Keep in mind**  Everything else in this group depends on being able to trust this record. fp-xqj owns the viewer and asks for the route to be recorded. This bead makes that record true. Where the renderer's own telemetry is wrong, report it upstream with the fixture.

### H04 · Give close-ups shadows and occlusion at portrait scale

`fp-u22` · P0 · Requires H03 · Feeds G07, H14

The soft shadow under a nose and inside an ear is most of what makes a face look solid.

On the fixed pipeline the ear casts a stepped shadow and the nose a hard-edged one. By inspection, the first cascade spans roughly 3 m, or about 4 mm per texel, the ambient occlusion radius is 1.8 m and the contact shadow length 0.35 m. Those suit a room. Only one light casts, so the softbox setup's lamps leave no shadows.

Fit the nearest shadow map to the subject's bounds for the current lens, aiming for 0.3 mm per texel on a face. Give every studio lamp a shadow and derive penumbra width from lamp size and distance. Scale occlusion radius and contact length to the subject, near 20 mm and 10 mm on a face. The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here.

- **Unit and negative tests**  A 10 mm post on a plane, lit by a 300 mm disc lamp at 1 m, must give a penumbra within 10% of the geometric width at three heights. Occlusion inside a 10 mm slot must match a cosine-weighted reference within 0.05.
- **End-to-end evidence**  Capture ear, nostril, eyelid, lips and fingers under each lighting setup, still and with the lamp moving. Log texel size, lamp count, penumbra widths and GPU time. Inspect moving frames for crawling edges.
- **Keep in mind**  The scale estimates come from reading the code. Measure them first and record the real numbers.

### H05 · Light the studio with sized lamps, a computed surround and a real exposure

`fp-82e` · P0 · Requires H03 · Feeds G07, H14

Photographs are recognisable by their light: large soft sources, a surround reflected in the eyes, and a lens with an exposure.

`web/scene.mjs` uses a hemisphere light with directional and point lights. The studio passes no environment map, exposure, depth of field or motion blur, although the renderer accepts options for focus, blur and image lighting. Catchlights are single pixels and cheeks have no reflected surround. Downloaded skies are forbidden.

Describe each setup as physical lamps with size, distance, colour temperature and luminous output. Compute the surround analytically from the same lamps, bounce cards and walls, and prefilter it for rough and smooth reflection. Set exposure from aperture, shutter and sensitivity, and apply one film-like response. Add a synthetic 24-patch chart and grey card, authored from published reflectances, to every calibration shot.

- **Unit and negative tests**  Furnace test: a white matte sphere in a uniform surround returns its albedo within 1%, and a rough dielectric does not gain energy. Doubling lamp output adds one stop. The grey card reads 18% at the metered exposure.
- **End-to-end evidence**  Capture head, hand and body under window, overcast, rim and softbox setups at 35, 85 and 135 mm equivalents. Log lamp list, exposure, chart errors and highlight clipping. Compare eye catchlight shape with the lamp's angular size.
- **Keep in mind**  Author every light source here. Keep the neutral diagnostic light for geometry review.

### H06 · Export one posable person with the detailed head, skin, eyes and hands

`fp-grt` · P0 · Ready to start · Feeds H14

There is no file today that contains a realistic person. There is a painted head and, separately, a grey body.

`people portrait` writes a head study with procedural maps. `people create` and `people animate` write the whole body with one untextured material named `Neutral anatomical inspection`. No export joins them, so photographic acceptance of a moving person cannot even be attempted.

Add an appearance option to `create`, `pose` and `animate` that emits the fitted body with the portrait head, eyes, teeth, brows, hair and regional skin under one skeleton. Share vertices and normals across the neck join. Keep the neutral surface as the default. Provide full, medium and light detail levels with stated triangle, texture and memory budgets, and one naming scheme for skin, eye, mouth, nail and hair materials.

- **Unit and negative tests**  No open boundary or duplicate surface at the neck. Normals and colour are continuous there within one 8-bit level. The bind pose equals the neutral export to 1 µm. The person ID is unchanged by appearance. All nine influences survive, or the reduction error is reported.
- **End-to-end evidence**  Export four synthetic people, standing, seated, reaching and walking. Read each GLB with an independent parser. Capture neck, wrists and ankles through full head rotation. Log sizes, time, digests and any seam above tolerance.
- **Keep in mind**  b593b9f joins the portrait geometry to the body, so begin from that join. Coordinate with fp-6b7 and fp-2gl, which own the head and hair. Ship without scalp hair and accept it as an optional layer when fp-2gl lands.

### H07 · Cover the whole body in skin detail that never visibly repeats

`fp-2l0` · P0 · Requires H06 · Feeds H13, H14, G08

Skin on a forehead, a knuckle and a sole differ, and the eye finds a repeated tile at once.

The head uses 512-pixel maps on one repeating 32 mm tile, or 62.5 µm per texel, with the same round pores everywhere. Colour is stored per vertex. The body has no skin detail. A unique map at that resolution over about 1.9 m² would need nearly 490 million texels, so one unique texture cannot be the answer.

Split detail by scale. Store colour, veins, freckles and creases uniquely at about 0.2 mm per texel. Author fine relief as small regional exemplars for forehead, nose, cheek, lip, neck, trunk, back of hand, palm, sole and scalp, each with direction and pore shape. Combine exemplars by random hexagonal patches with histogram-preserving blending, which keeps contrast where patches overlap. Convert normal variation lost to filtering into roughness, so distant skin does not turn to plastic.

- **Unit and negative tests**  Autocorrelation of a rendered 200 mm patch shows no peak at the exemplar period. Mean and variance survive blending within 2%. Averaged roughness at four viewing distances matches a supersampled reference within 5%. Rest-space coordinates do not move with pose.
- **End-to-end evidence**  Capture ten regions at macro, portrait and full-body distance under a grazing moving lamp. Log map sizes, memory, texel density per region and the autocorrelation plots. Inspect seams between regions.
- **Keep in mind**  Extends the coordinate system in fp-95k. Every exemplar is an authored function. No photograph supplies a texture.

### H08 · Score every change against measurements of real people

`fp-p7z` · P0 · Requires H03 · Feeds H14, G08

Without a number that moves, each round of face work is judged by whoever looked last.

No visual or photographic bead has ever been closed and no test measures likeness. A diagnostic path trace of the same head, with full skin scattering and large lamps, still reads as computer graphics. Most of the remaining error is therefore in the face itself, and renderer work alone will not close it.

Freeze a shot list with fixed cameras, lamps and exposure. For each skin region, compare statistics with permitted reference photographs held outside Git: contrast at each spatial scale, colour range against published skin reflectance, highlight width and strength, shadow transition colour, and silhouette curvature. Compare distributions of filter responses with a sliced transport distance, which measures how far one texture is from another without matching pixels. Report trends per region. Attribute each error to geometry, material, light or renderer by rendering the same shot in an offline path tracer, strictly as a diagnostic.

- **Unit and negative tests**  Blur, noise, gain and tiling added to a reference each raise the matching score. Two crops of the same reference score lower than two different regions. Identical inputs reproduce the score exactly.
- **End-to-end evidence**  Run the shot list on two revisions and publish a contact sheet, a table of scores with spread, and the five largest gaps in plain words. Keep reference files private and list source and licence for each.
- **Keep in mind**  The scoreboard steers work. It can never grant photographic acceptance, and neither can the path trace. Only the blind comparison in fp-2fz does that.

### H09 · Shade skin with two highlights and scattering set by its pigments

`fp-6nu` · P0 · Requires H01, H02 · Feeds G08

Skin has an oily film over a rougher layer, and red light travels several times further through it than blue.

FrankenThreeD has one highlight lobe and a curvature-indexed table. It has no screen-space or volume diffusion and no light through thin parts such as ears and nostrils. We export one thickness, 2.5 mm, for the whole head.

Use two specular lobes with regional oil and roughness. Replace the table with a normalised diffusion profile that conserves energy, evaluated in screen space with depth and normal rejection. Derive its colour and distance from melanin, haemoglobin, oxygenation and layer thickness using published tissue optics, so skin tone is a physical setting and not a tint. Export thickness per region and transmit light through thin parts. The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here.

- **Unit and negative tests**  The profile integrates to the surface albedo within 1%. Total reflectance matches a Monte Carlo slab at five melanin levels within 3%. Scattering does not leak across lips, lids or fingers. Uniform light gives the same mean colour with scattering on or off.
- **End-to-end evidence**  Capture four skin tones, ears against a lamp, a hand over a light, and a moving rim light. Log parameters, reflectance against published ranges, GPU time and the residual to the diagnostic path trace.
- **Keep in mind**  Tone presets must span real pigmentation evenly. Report scores for each tone separately.

### H10 · Refract the iris through a wet cornea

`fp-vsw` · P0 · Requires H01 · Feeds G08

People judge life in the eyes first, and a flat painted iris looks painted from any angle but straight ahead.

The globe is one opaque surface with an iris painted at 16 pixels per millimetre. There is no depth between cornea and iris, no lid-edge thickness, no tear line that holds a highlight, and the sclera is an even grey. FrankenThreeD has no eye refraction, and a transparent cornea would push the scene onto the wrong pipeline.

Author a recessed iris disc and a separate cornea shell with the correct bulge, chamber depth and index. Shade refraction analytically in the eye material, so no transparent draw is needed. Add limbal softening, light gathered on the iris opposite the lamp, a tear film with its own smooth highlight and a meniscus along the lid. Vary the sclera with vessels and lid shadow. The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here.

- **Unit and negative tests**  Trace rays through the authored cornea and compare apparent iris displacement with Snell refraction within 0.1 mm at 0, 30 and 60 degrees. The pupil stays round from the front at three diameters. The highlight moves with the lamp and not with the iris.
- **End-to-end evidence**  Capture an eye macro and a portrait while the camera orbits and gaze shifts 20 degrees. Log parallax, highlight positions and pipeline. Compare with video of a real eye under a recorded lamp.
- **Keep in mind**  fp-1pl owns eyelids, lashes, blinks and gaze. This bead owns what light does inside the eye. A two-surface study eye is enough to begin.

### H11 · Shade hair as fibres that catch, pass and share light

`fp-fij` · P0 · Requires H01, G04 · Feeds G08

Hair has a white highlight near the root side, a coloured one beyond it, and a glow when lit from behind.

FrankenThreeD has no hair model and no strand shadows. The unmerged hair work in `out/hair.patch` approximates highlights with anisotropy, which currently forces the whole scene onto the node pipeline. Brows are painted colour with no fibres, and there are no lashes.

Implement separate surface-reflection, transmission and internal-reflection terms for a tilted-scale fibre, plus a scattering approximation between neighbouring strands. Draw strands as camera-facing ribbons with coverage-based antialiasing below one pixel. Cast soft shadows from strand density. Set colour from eumelanin and pheomelanin amounts. The change belongs in FrankenThreeD, whose checkout is off limits from this repository. Give its tracker a minimal reproduction, let its own agents land the change with the owner's agreement, then pin the revision here.

- **Unit and negative tests**  A single fibre's lobes sum to no more than one at every angle. A white furnace around light hair loses under 5%. Highlight offsets follow the scale tilt. Coverage is constant as a strand crosses pixel boundaries.
- **End-to-end evidence**  Turn cropped, straight, curled and tied hair, brows and lashes through key and rim light. Log strand count, GPU time, flicker between frames and memory. Compare highlight positions with reference video.
- **Keep in mind**  fp-2gl owns growth and geometry. Agree on strand tangents, radius, root coverage and melanin attributes with it before either side fixes the format.

### H12 · Capture motion as full-rate frames with a lens and a shutter

`fp-0tg` · P0 · Requires H03 · Feeds G07, H14

The target is footage of a person, and the studio can only save stills.

`scripts/studio.mjs` captures separate poses. It has no frame sequence, no encoded video, no shutter and no depth of field, although the renderer accepts options for blur and focus. Shimmer, crawling pores and sliding feet are invisible in stills.

Add a sequence mode with a fixed time step independent of render speed, deterministic seeds and enough warm-up frames for temporal filters. Pass focus distance, aperture, shutter angle and camera moves. Save raw frames plus a playable video with its command. Check skinned motion vectors against positions computed on the processor.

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

`fp-ggv` · P0 · Requires H01, H04, H05, H06, H07, H08, H12, G03, G04, K02, K08, J09 · Feeds G08

One complete shot exposes faults that a dozen component studies hide.

Photographic acceptance in fp-gnz waits for full fat, organ and tissue layers. That leaves no earlier point at which anyone must look at a whole moving person. The project can therefore finish many parts without learning that the sum looks wrong.

Produce one 10 s take from the public command line: an adult with hair and complete skin turns, meets the camera, blinks, smiles slightly, shifts weight and takes three steps under a window setup. Follow it with a portrait and a hands shot from the same export. List every visible fault with time, region and likely owner, and open a bead for each one that has none.

- **Unit and negative tests**  The take rebuilds from a clean checkout with one command. The receipt shows every required pass executed. No interpenetration, open seam or foot slip above the existing limits. Frame time and memory are reported at 1080p and 4K on the owner's Mac.
- **End-to-end evidence**  Publish raw frames, video, command, digests, scores from H08 and the fault list. The owner views it at full speed before anyone reads the scores.
- **Keep in mind**  fp-gnz and fp-2fz keep the full protocol. This is a checkpoint. It makes no claim of photorealism and passing it does not close fp-2fz or fp-gnz.

## Believable form and complete movement

Better light on the wrong shape is a better picture of a mannequin. These items repair what the eye notices first and add the joints that human movement needs.

### K01 · Remove the cut armpits and adult torso from child bodies

`fp-k4s` · P0 · Ready to start · Feeds A09

A child has to look like a child before any pediatric claim is worth making.

The built-in boy, 8 years, 128 cm and 26 kg, shows a notch cut behind each armpit, a hard horizontal line where the trunk meets the thighs, adult abdominal relief and an adult face on a large cranium. The leg gap is boxy. Two tests at b593b9f also fail because facial growth moves the crown and stature misses by 0.02 mm. That fix was in progress in `shape.rs` when this was written.

Give prepubertal bodies their own trunk, shoulder, hip and limb sections in place of a scaled adult. Blend into the adult families through adolescence. Remove muscle relief below the ages at which it appears. Repair the axillary and inguinal transitions at the source sections.

- **Unit and negative tests**  No surface normal turns by more than 60 degrees across an edge at the armpit or groin at any supported age. Shape, volume and joints change continuously from 2 to 21 years. Stature and mass errors stay within the existing limits.
- **End-to-end evidence**  Render ages 3, 5, 8, 11, 14 and 17 for both sexes from four directions, standing and with arms raised. Compare head height, shoulder, trunk and leg ratios with published growth references and log each residual. Keep the two failing tests in the regular run.
- **Keep in mind**  Coordinate with fp-irj, whose author is editing these files.

### K02 · Fit body weight with regional fat instead of one widening factor

`fp-rnt` · P0 · Ready to start · Feeds A09, H14, K06

Two people of equal height and weight differ mostly in where they carry it.

The fit reaches the requested mass by one transverse factor. At 260 lb and 38% fat the factor is 1.32: the trunk becomes a box, while forearms, calves and hands look lean. The README already reports light thighs and a heavy trunk. A fitted woman of 32, 5 ft 5 in and 135 lb, reads as male at a glance: broad square shoulders, pectoral relief and little breast volume.

Solve for thickness changes at named sites, including abdomen, flank, hip, buttock, breast, front and back of thigh, calf, upper arm, back and chin. Use sex- and age-dependent priors from published skinfold and circumference surveys. Meet mass and any supplied tapes exactly, and choose the most probable distribution among those that fit. Report the prior, the active limits and the spread.

- **Unit and negative tests**  Mass closes to the existing tolerance. Removing a tape widens the reported spread. Thickness never becomes negative. Adding 1 kg changes every site smoothly. Segment mass fractions move toward published means for adults.
- **End-to-end evidence**  Fit a grid of height, mass and fat for both sexes. Publish silhouettes, tapes, segment masses and residuals against held-out survey means. Ask viewers to name sex and rough build from an untextured render, and record the answers.
- **Keep in mind**  Layered tissue in fp-n87 comes later. This changes the outer shape now with data that already exists.

### K03 · Let the pelvis tilt, drop and rotate

`fp-b27` · P0 · Ready to start · Feeds J03, J06, B05

The pelvis drives walking, sitting, lifting and dancing. Ours slides but cannot turn.

The walk's own header says the rig has no pelvic rotation, and the exported clip has no pelvis rotation channel. Because of that the legs take the whole stride, the trunk stays square to the road and the arms swing on a timer.

Add three pelvis angles with stated signs and limits. Compensate in the lumbar joints so the chest can stay level. Share hip and spine contribution with published lumbopelvic ratios in bending. Expose the controls in the command line, schema and clip format, with zero as the default.

- **Unit and negative tests**  Zero reproduces every existing pose exactly. Tilting the pelvis with feet planted moves both hips correctly and leaves the feet within 0.1 mm. Left and right signs are mirror images. Bad limits fail before export. A nonzero angle must change the exported channel.
- **End-to-end evidence**  Export a forward bend, a side drop, a seated tilt and a walk. Log joint angles, foot drift, trunk orientation and skin folds. Compare the bend's hip and spine shares with published ranges.
- **Keep in mind**  Old clip files must still load. A version field must say whether pelvis angles are present.

### K04 · Move the collarbone and shoulder blade with the arm

`fp-b3p` · P1 · Ready to start · Feeds B05

About a third of raising an arm comes from the shoulder blade.

The rig has clavicle and glenoid joints. No preset or control moves them, and the clavicle channel is constant in the exported walk. Raised arms therefore pinch at the shoulder, and the reach is shorter than a real one.

Couple clavicle elevation and protraction and scapular rotation to arm elevation by published rhythm curves, with a separate shrug and reach control. Constrain the blade to glide on the ribcage. Rebind the shoulder skin to follow it.

- **Unit and negative tests**  The coupling is smooth through 180 degrees and mirrored. The blade stays within 3 mm of the rib surface. Zero elevation gives the present rest pose. Overhead reach grows and all limits still hold.
- **End-to-end evidence**  Render flexion, abduction and cross-body reach from front, back and above every 15 degrees. Log rhythm ratio, clearance, skin overlap and reach distance, and compare the ratio with published motion studies.
- **Keep in mind**  Shoulder shading is still abrupt according to the notes on fp-q25. Test whether correct motion removes part of that before adding more correctives.

### K05 · Give the thumb a saddle joint so it can oppose

`fp-w0r` · P0 · Ready to start · Feeds G06, D08

A hand that cannot touch thumb to finger cannot hold a knife, a bow or a pen.

The pose controls offer one thumb flexion value. Opposition, abduction and rotation at the thumb base are missing, though fp-ut7 and the instrument beads test for them.

Add flexion, abduction and coupled axial rotation at the first carpometacarpal joint, with limits from published ranges. Couple the end joints and the palm arch. Extend finger reach targets to pad-to-pad pinch.

- **Unit and negative tests**  The thumb pad reaches each fingertip on hands of three sizes. Rotation follows from the two free angles. No joint passes its limit and the web of the thumb does not invert.
- **End-to-end evidence**  Export pinch, key grip, cylinder grip and flat hand for three people. Log pad distance, contact normals, joint angles and skin overlap in the web.
- **Keep in mind**  Skin around the thumb base will need new correctives. Record where the present ones fail.

### K06 · Shape the skin from the bone, muscle and fat beneath it

`fp-09l` · P1 · Requires K02, C03, C04, C06, C12 · Feeds C15

Surface anatomy is the visible result of what lies under the skin. Ours is drawn on.

Muscle relief comes from hand-tuned Gaussian bumps in `shape.rs` and `form.rs`. The internal anatomy is a separate set of parts that the surface does not consult. Changing a muscle does not change the skin, and nothing makes the two agree.

Solve the resting skin as an elastic membrane wrapped over bones and muscles with a regional fat thickness between them. Penalise bending and thickness error, forbid penetration, and hold measured tapes and total mass. Keep the current surface as the starting guess and as the fallback. Remove each bump once the solved surface explains it.

- **Unit and negative tests**  A sphere inside a layer of known thickness returns the exact offset surface. Enlarging one muscle raises the skin over it and nowhere distant. No structure pierces the skin in any example body. The result is independent of mesh density within 0.5 mm.
- **End-to-end evidence**  Solve lean, average and heavy adults of both sexes. Compare sections with public MRI distances and landmarks with held-out surface measurements. Log thickness maps, contact, mass closure and every bump that remains.
- **Keep in mind**  This changes the method and not the target. The current approach cannot reach anatomical realism, because its surface and its interior are unrelated.

### K07 · Author the pelvis so the hip muscles have somewhere to attach

`fp-dij` · P0 · In progress · Feeds C03, J08, C06

The hip bones, sockets, cartilage and both pelvic joints are in the catalog, and every hip muscle starts on bone. Still open: the front spine of the hip bone comes through the skin in the seated pose and the squat.

Before this work the catalog had 234 parts: 111 bones, 52 muscles, 28 cartilages, 23 discs, 10 ligaments and 10 tendons. It had no hip bones, so the gluteal and thigh muscles floated beside an isolated sacrum and the femoral heads sat in no socket. It still has no skull, jaw, hyoid, collarbones, shoulder blades, arm or hand bones, and its muscles are all in the legs.

Author ilium, ischium and pubis for each side with the sacroiliac joints, symphysis, socket, rim and the named attachment areas. Derive the socket centre from the rig's hip joint and check it against the femoral head. Include sex differences in inlet and subpubic angle. Reattach the existing hip muscles to named sites.

- **Unit and negative tests**  The solid is closed and mirrored. The femoral head clears the socket by the cartilage thickness through the full range. Every hip muscle origin lies on bone within 1 mm. Nothing leaves the skin in any example pose.
- **End-to-end evidence**  Render the pelvis with thighs in six views, standing, seated and in a squat. Compare breadth, socket spacing and angles with published ranges for both sexes. Log clearance, attachment error and containment.
- **Keep in mind**  A slice of fp-dng pulled forward, because the hip loads and the pelvis motion both depend on it. The rest of the axial skeleton stays there.

### K08 · Move the face with named muscle actions

`fp-n5q` · P0 · Ready to start · Feeds H14, G08, B08

A face that only opens its jaw is a mask, however good its skin.

The pose controls have jaw, gaze and head motion. There is no blink, brow, cheek, nose or lip action. fp-gnz and fp-2fz are priority 0 and both test expression, but its only task, fp-d62, is priority 2 and sits behind motion retargeting and the full oral anatomy.

Author about thirty independent actions named for the muscles that cause them, such as inner brow raise, lid tighten, cheek raise, nose wrinkle, lip corner pull, lip press and lip part. Give each a pull direction, an attachment area and a falloff along the skin. Slide skin over the skull and never through it. Correct the pairs that interact, above all lids with cheeks and lips with jaw. Add gentle asymmetry and different onset and release timing.

- **Unit and negative tests**  Every action at zero gives the rest face. Each moves only its region. Any pair from 0 to 1 has no inverted triangle, and lips and lids close without crossing. Every action moves its region by a stated minimum, so an empty shape fails. Lip volume changes by under 5%. Export through morph targets survives an independent reader.
- **End-to-end evidence**  Capture every action at half and full strength, then a real smile, a frown, a blink and three speech shapes in motion under a moving lamp. Log penetration, volume, closure gaps and timing. Compare motion directions with reference video.
- **Keep in mind**  Coordinate with fp-6b7 for the face mesh and fp-1pl for lids. fp-d62 keeps speech, gaze planning and instrument contact, and builds on these actions.

## Physical motion through FrankenSim

FrankenSim already solves articulated bodies, contact and soft solids. These items connect a fitted person to it one testable step at a time: check, balance, correct, fall, track, then compare with measured people.

### J01 · Load a fitted person into the FrankenSim articulated solver

`fp-lkz` · P0 · Ready to start · Feeds D02, J02, J03, J04, J06

FrankenSim can already solve articulated bodies. FrankenPeople has never handed it one.

The only FrankenSim crate in use is `fs-biomech`, for the fingertip pad, chest and mouth seal. Body motion is authored, and `loads.rs` differentiates it with our own code. FrankenSim's `fs-mbd` has tested inverse, forward and free-floating dynamics (`articulated.rs:2452`, `:2624`, `:2843`).

Add an optional crate that maps the fifteen segments, their masses and inertias, joint frames, axes and limits to an `fs-mbd` model with a free root. Keep it out of the default build, since it brings in about fifty local crates. The solver model has fewer joints than the 107 in the rig, so state how spine, neck, fingers and toes are lumped and report the pose error that causes. Convert units and axes once, at that boundary. Then run `loads` and the solver on the same clips and explain every difference.

- **Unit and negative tests**  Total mass, centre and inertia survive the conversion to 1e-9 on an asymmetric person, so a swapped side or axis cannot pass. A static stance on one foot returns body weight and the hand-calculated ankle, knee and hip moments. A pendulum and a falling body match closed forms. Joint signs agree for every control the reduced model keeps, and dropped controls are listed. `loads` and the solver agree within 1% wherever the contact split is not ambiguous.
- **End-to-end evidence**  Replay squat, walk, wave and carry for four people through both paths. Log moments per joint and time, the largest differences with their cause, solver version and digests.
- **Keep in mind**  FrankenSim's `fs-la` build script needs `FRANKENSIM_DEPGRAPH_SALT` or its own cargo configuration. Its `fs-biomech` tree had uncommitted edits, so pin a clean revision. This bead gives fp-x3h its solver.

### J02 · Keep the default squat balanced over its feet

`fp-7xj` · P0 · Requires J01

The first motion a new user plays is one that would tip a person over.

`people loads --example adult --motion squat` reports 37 of 61 samples with the centre of pressure outside the feet, by as much as 24.7 cm. The worst moments are halfway down and halfway up, where the centre of mass is about 11 cm behind the ankles and still moving. The held bottom position is itself 4 cm behind the heels. The preset interpolates between two authored poses with nothing to balance it. The walk had the same fault and was corrected in afd6ad5.

Solve pelvis travel, trunk lean, ankle angle and arm position so the centre of pressure stays inside the feet with a margin, at the requested depth and tempo. When a person's limits make the depth impossible, stop at the lowest balanced position and say so. Cover squat and plié. Sitting down needs a declared seat contact, so report it separately and never as balanced on the feet.

- **Unit and negative tests**  At default speed no sample leaves the feet for any example body, with at least 10 mm to spare, including both direction changes. Feet do not move. Joint limits hold. Faster tempo degrades with a report and never silently.
- **End-to-end evidence**  Run all example bodies at three tempos with and without a carried load. Log margin over time, depth, joint angles, friction and moments. Capture the side view at the bottom.
- **Keep in mind**  Reuse the walk's pelvis solver. J03 later replaces both with one general method. Add the check to the standard test run, because the fault was visible in our own report.

### J03 · Turn any authored clip into motion a body could perform

`fp-3kt` · P1 · Requires J01, J02, K03 · Feeds J05, B06, B07

Reporting that a motion is impossible is useful. Returning the nearest possible one is what animators and robots need.

Each preset is balanced by its own special case or not at all. `loads` describes a violation and changes nothing.

For a clip and a contact schedule, find the closest motion whose total momentum change is explained by contact forces inside the friction cones and foot outlines. Solve first for the centre of mass path and angular momentum as a convex program, then for joint angles that realise it, and repeat until they agree. Hold hand and foot targets, joint limits and speed limits. Return the changes made and the price of each constraint.

- **Unit and negative tests**  A feasible clip returns unchanged. A shifted squat returns to balance. An impossible leap returns an infeasibility certificate that names the constraint. Results converge as the time step halves.
- **End-to-end evidence**  Process every preset and three deliberately broken clips. Log distance from the original, contact force history, friction use, solve time and iterations. Capture before and after side by side.
- **Keep in mind**  This still assumes joint torque is unlimited. J05 adds strength.

### J04 · Let the body stand, slump, fall and land under gravity

`fp-v9p` · P1 · Requires J01 · Feeds D03, J05

The simplest proof that dynamics are real is a body that falls down when nobody holds it up.

Nothing in the project integrates motion forward in time. FrankenSim has free-floating dynamics, joint limits and frictional contact, and its tests include a standing humanoid with 35 degrees of freedom.

Give the feet, hands, knees, pelvis, back and head simple contact shapes fitted to the skin. Integrate with fixed substeps, passive joint stiffness and damping from published values, and hard stops at the joint limits. Offer standing with ankle, hip and knee support, and a passive fall. Export the result as a clip.

- **Unit and negative tests**  Free fall matches the closed form. Total energy never rises without work. Contact force averages to body weight at rest. Halving the step changes the landing time by under 1%. No limb passes its limit or sinks more than 2 mm.
- **End-to-end evidence**  Drop, slump and stand four body types. Log energy, momentum, contact forces, penetration, limit impulses and step refinement. Film each and check that resting positions look like a person lying down.
- **Keep in mind**  Impact numbers here are not injury predictions. The qualification text must travel with the exported clip.

### J05 · Follow a clip using only the strength a person has

`fp-2ys` · P1 · Requires J03, J04 · Feeds D05

Weight and effort become visible when the body has to work for each position.

No controller exists. fp-f1j asks for one that is driven by muscles and depends on muscle geometry that will take a long time. FrankenSim has no trajectory optimiser, but it has a quadratic solver (`fs-solver/src/qp.rs:711`).

At each step choose joint accelerations, contact forces and torques together, minimising tracking error under the equations of motion, friction cones and torque limits. Take limits by joint, angle and speed from published strength data, scaled by the person's muscle and age. Add small ankle, hip and step recovery. Report saturation and failure plainly.

- **Unit and negative tests**  With generous limits it reproduces a feasible clip within 2 degrees. With weak limits it fails at the joint predicted by hand calculation. A side push below the threshold recovers and one above it falls. Runs repeat exactly.
- **End-to-end evidence**  Perform squat, walk, carry and a push at three strength levels. Log torque use, tracking error, contact forces, solve time and failure times. Compare normal and weak runs on film.
- **Keep in mind**  Remove fp-f1j's need to invent a controller. When muscles exist, they replace the torque limits and nothing else changes.

### J06 · Match the walk to measured human gait

`fp-j1o` · P1 · Requires J01, K03 · Feeds D05

Everyone is an expert on how people walk.

The adult walk peaks at 3.0 N m/kg at the hip and 2.4 to 2.5 at the ankle, where laboratories report about 1 to 1.5. Knee flexion reaches 48 degrees in swing, where about 60 is typical. The arms follow a sine wave and the pelvis never rotates.

Collect published mean and spread curves for joint angles, moments, ground force, pelvis motion and arm swing across speeds, with sources and terms. Fit the gait parameters to them for each person's size with J03's constraints in force. Let arms follow from momentum balance in place of a timer. Keep a held-out speed.

- **Unit and negative tests**  Every curve lies within two standard deviations over at least 90% of the cycle at three speeds. Ground force has two peaks. Speed, step length and cadence stay consistent. Children use child data or are reported as unqualified.
- **End-to-end evidence**  Generate slow, normal and fast walks for four people. Publish overlay plots, residual tables, foot slip and videos from the side and front. Include the held-out speed.
- **Keep in mind**  Published averages only. No recorded motion is copied into the product.

### J07 · Bake simulated flesh into shape corrections for the renderer

`fp-3rt` · P1 · Ready to start · Feeds C13

Bent joints need flesh that keeps its volume. The viewer cannot run a tissue solver, and it does not have to.

`flexion.rs` says its corrections are artistic and do not enforce constant volume. FrankenSim has tested near-incompressible solids (`fs-solid/src/hyper3/mixed.rs`) and embedded soft bodies, and no FrankenPeople code uses them.

Embed one thigh and knee in a coarse volume mesh with bone as moving boundary and separate stiffness for muscle and fat. Solve offline across a grid of joint angles with self-contact. Subtract linear skinning and compress the difference to a few shapes with smooth angle-dependent weights. Ship those as ordinary morph targets or in the existing corrective path. Extend to elbow, shoulder and hip once the knee passes.

- **Unit and negative tests**  Compression keeps 95% of the correction's energy and the largest error is under 1 mm. Limb volume changes by under 2% through flexion. No element inverts. The bind pose is untouched. Two mesh sizes agree within 1 mm. A deliberately soft cage must fail the volume check.
- **End-to-end evidence**  Compare linear skinning, today's correctives and the baked shapes at nine knee angles on three bodies. Log section areas, volume, contact, bone clearance, export size and frame time.
- **Keep in mind**  Tissue stiffness must come from cited measurements and be reported as uncertain. FrankenSim's tetrahedral mesher handles simple solids, so budget time for a robust cage. This is the first slice of fp-1cr.

### J08 · Collect leg muscle parameters with their sources

`fp-u4m` · P1 · Requires K07 · Feeds C07

Muscle force needs numbers for fibre length, tendon length, area and fibre angle. The project has none.

FrankenSim supplies activation and force curves but no parameter set, no elastic tendon and no fibre angle. fp-dee assumes parameters exist.

Tabulate the leg muscles already in the catalog with architecture values from published dissection and imaging studies. Record source, sample, age, sex, spread and scaling rule for each number. Compute moment arms from the authored paths and compare them with published curves. Mark each missing value as missing.

- **Unit and negative tests**  Every number has a source and unit. Scaling to another body preserves operating fibre range. Moment arms equal the derivative of path length within 1%. Peak joint torque from the table lies within published strength ranges or is flagged.
- **End-to-end evidence**  Produce a report for hip, knee and ankle across their ranges on three bodies, with overlays, residuals and a coverage table. List parameters to request from FrankenSim, including tendon stretch and fibre angle.
- **Keep in mind**  Facts and measurements only. Check the terms of every source and copy no model files.

### J09 · Keep a standing person alive with breath, sway and shifting weight

`fp-yhv` · P0 · Requires K03 · Feeds H14

Viewers recognise a statue in under a second. Living people never hold still.

The `stand` pose is constant. Breathing exists as a separate pressure example that never moves the chest of the exported body, and fp-7h6 waits for full thoracic anatomy.

Generate an idle clip of any length. Drive sway with a balance model of an inverted pendulum with delayed ankle and hip correction, tuned to published centre-of-pressure statistics. Expand ribs and belly by a stated tidal volume and rate. Add occasional weight transfer, small head and hand motion and gaze changes. Use a seed, so a clip can be repeated.

- **Unit and negative tests**  Sway area, speed and frequency content fall within published ranges for healthy adults. Lung volume change matches the requested breath within 5%. Feet do not slide. A frozen clip must fail the sway check. The clip loops without a jump and the same seed reproduces it exactly.
- **End-to-end evidence**  Record 30 s idles for four people. Log centre of pressure, volume, joint speeds and contact margin. Show a frozen frame beside the idle at full speed and note which looks alive.
- **Keep in mind**  Keep amplitudes small. Overdone idle motion looks worse than stillness.

## Keeping main honest

Small items that stop the record and the program from drifting apart.

### L01 · Check every commit locally before it reaches main

`fp-e0y` · P0 · Ready to start · Feeds E10

Main should never hold a commit that fails its own tests.

b593b9f fails two tests on a clean export: `fit::profiles` and `form::tests::adult_controls_fade_in_continuously`. Both come from a stature error of 0.02 mm in younger bodies. `scripts/accept.py` stops at the same check, so its later steps did not run. There is no continuous integration, and the owner prefers builds on the Mac. `cargo fmt --all` also walks into FrankenSim and fails on someone else's edits.

Add one script that checks a clean export of the commit, so uncommitted files cannot hide or cause a failure. Run formatting for our four crates, clippy, unit, integration, Wasm and Python checks as parallel parts with a time limit each. Print one line per part and keep full logs. Provide a fast subset and the full run. Offer it as a pre-push hook that the owner can choose to install.

- **Unit and negative tests**  A planted test failure, format fault, lint and stale asset digest each stop the run and name the part. A missing tool counts as a failure. An uncommitted edit does not change the result.
- **End-to-end evidence**  Run it on b593b9f and expect the two known failures, then on the fix and expect success. Log duration per part, revisions of both siblings, test counts and exit codes.
- **Keep in mind**  Aim for two minutes in the fast run. The measured full set on this Mac was 74 s for the library tests and 43 s for the knee test, run in parallel on a busy machine, once built. Record sibling revisions, since a path dependency compiles whatever is in that folder.

### L02 · Stop debug builds from crashing in the reach command

`fp-rxd` · P1 · Ready to start · Feeds E10

Anyone who runs a debug build of `people reach` gets a panic instead of help.

`people reach --help` in a debug build panics with `Argument group name must be unique: 'Reach' is already in use`. Release builds skip that check. A tested one-line patch and a regression test already exist in `out/reach-startup-crash.patch`.

Review and land the patch, with credit to its author. Keep the test that validates every subcommand definition.

- **Unit and negative tests**  The command definition check passes and fails again when the attribute is removed. Every subcommand prints help in a debug build.
- **End-to-end evidence**  Run help for all commands in debug and release. Log exit codes and compare the text.
- **Keep in mind**  PinkCreek wrote the patch and may be about to land it. Ask first.

### L03 · Say plainly in the README what the body still lacks

`fp-f2d` · P1 · Ready to start

A reader should learn the limits before they find them.

The README says anatomy is under construction. It does not say that the skull, pelvis, collarbones, shoulder blades and every arm and hand bone are absent, that muscles exist only in the hips and legs, that no export combines skin with a whole body, or that FrankenSim drives only the finger, breath and seal examples. `~/.cargo/bin/people` on the build machine was also one body version behind main.

Add a short table of what is present, partial and absent for appearance, anatomy, movement and mechanics, each with a command that shows it. Generate the part counts from the catalog. Update it when a bead changes a row.

- **Unit and negative tests**  A test compares the table's counts with `people anatomy --json` and fails when they differ. Every command in the table runs.
- **End-to-end evidence**  Follow the README from a clean checkout and log each command and result. Ask someone who has not seen the project to list what it cannot do.
- **Keep in mind**  Keep it factual and brief. The plan holds the reasoning.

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

The issue codes in this plan correspond to 113 linked work items. The historical reasoning record precedes A01. G01–G09 supersede its source recommendations. F10 is the common decision point. Use priority 0 for a prerequisite of the first end-to-end person, 1 for functional completeness and 2 for dependent extensions. An implementation can be demonstrated while a qualification issue remains open. The final adoption decision requires all intended consumers and the external evidence applicable to their use.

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

`fp-4pn` · P1 · Requires B03, B04, K03, K04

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
- **End-to-end evidence**  Inspect a named knee, rib, muscle, vessel, tendon and lung on two builds. Log wrong-compartment and surface errors with denominators, provenance and unsupported regions. Keep developmental anatomy unqualified until independently verified.

### C02 · Build a Sculta knee study with attachments and opposing muscle paths

`fp-ts8` · P1 · Requires C01, B02

A small anatomically busy region exposes mapping mistakes early.

Model distal femur and condyles, tibia, fibula, patella, joint surfaces, menisci, tendon routes, cruciate and collateral links with named materials. Derive scale from the fitted leg. Distinguish illustration from solved geometry.

- **Unit and negative tests**  Check left and right mirror orientation, nonzero areas, front of patella, lateral fibula and positive path lengths. Do not interpret watertightness as anatomical fidelity.
- **End-to-end evidence**  Evaluate with native Sculta in strict scene mode. Inspect front, side and oblique images against anatomy references. Save geometry diagnostics and describe remaining simplifications.

### C03 · Construct axial anatomy including vertebrae and rib cage in Sculta

`fp-dng` · P1 · Requires C16, K07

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

`fp-hn1` · P1 · Requires C04, C03, K07

A muscle must pull through an anatomically credible path across every pose.

Represent origins and insertions, fiber direction, pennation, via points, retinacula, tendon sheaths, wrapping surfaces and multiarticular paths. Include an attachment catalog by body region.

- **Unit and negative tests**  Check signed moment arms by perturbing length, continuity across wrap changes, antagonist signs, penetration and nonnegative tendon stretch.
- **End-to-end evidence**  Sweep ankle, knee, elbow, shoulder and fingers. Compare moment arm and excursion curves to held-out anatomical references. Log missing and provisional paths.

### C07 · Advance musculotendon force and activation

`fp-dee` · P1 · Requires C06, D01, J08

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

`fp-1cr` · P1 · Requires C12, C06, J07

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

`fp-6rj` · P2 · Requires C11, C13, C14, K06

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

`fp-f1j` · P1 · Requires D03, D04, C07, J05, J06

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

`fp-tss` · P1 · Requires B02

A drape proxy may simplify digits and cannot replace the complete skin.

Write triangle OBJ geometry for the posed figure and a separate checked clothing skin. Expose winding, units, origin, cap and hull policies. Distinguish successful conversion from no intersections.

- **Unit and negative tests**  Test invalid indices, flipped winding detection, wrist and ankle cap policies and consistency with the source point map.
- **End-to-end evidence**  Render the surface using Sculta and check front and side views. Report counts, bounding dimensions, shell status and contact limitations independently.

### E03 · Provide a local FrankenThreeD motion and layer viewer

`fp-xqj` · P0 · Requires E01, H03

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

`fp-0r1` · P1 · Requires E07, E01, E02, L01, L02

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
