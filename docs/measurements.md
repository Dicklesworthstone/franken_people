# Measuring the fitted body

Use the same request and body revision for a garment, an instrument and a motion study. Keep the subject `id`, `model`, `basis_sha256`, `posture` and measurement method with every result. A subject ID identifies inputs. A new model can give the same subject different dimensions.

```sh
people measure --example adult --json
people measure --example child --paths --json
people joints --example child --bind --json
people measure --example adult --section 0,0,1.0 --normal 0,0,1 --preset seated --paths --json
```

The first two commands return `frankenpeople.measurements/1` inside the CLI's `data` object. Named measurements always use the unposed fit (`fitted_bind`), even when a saved document includes a pose. The third command returns the matching landmark heads and tails. The fourth cuts the **posed** skin horizontally one metre above the origin. It returns every closed ring in descending order of area and counts open components. Omit `--preset` for a bind cut or use `--preset saved` for a document's pose.

Coordinates are metres in right-handed body space. Positive X points to the subject's left, negative Y forward and positive Z up. Areas are square metres and mass is in kilograms. Convert a glTF position `[x,y,z]` back to body space as `[x,-z,y]`.

An arbitrary cut returns `frankenpeople.section/1`. The CLI and Wasm both keep the subject ID, model, basis digest, axes and units beside the section. With `frame: "fitted_bind"`, the cut uses the exact fitted vertices and `pose` is null. With `frame: "posed"`, `posture` keeps the requested label and `pose` gives the resolved controls. Keep both when comparing two documents labelled `saved`. A cut returns every ring, including rings that a named measurement would withhold.

To repeat a named cut, copy its full `plane.origin_m` and `plane.normal` without rounding. Give each triple as one comma-separated argument. A negative first coordinate works in either form, `--section -1.5e-18,0,1` or `--section=-1.5e-18,0,1`. In the same fit and runtime the enclosing ring of a measured site should reproduce both ordered paths exactly. Select the ring with `contains_origin`. The largest ring on a limb's plane can belong to the torso.

## Three ways to measure a waist

| Field | What it follows |
|---|---|
| `values.waist_loop_m` | The closed chain of 160 fitted vertices in `waist_vertex_indices` order. The chain can vary in height. |
| `sections` entry named `waist_m`, then `ring.contour_m` | The intersection of the fitted triangles with a horizontal plane through the mean position of those vertices. The path follows hollows. |
| `values.waist_m`, also `ring.tape_m` | The convex hull of that intersection. A taut tape spans hollows without compressing the surface. |

All named circumferences use this last convention. With `--paths`, `path_m` lists the skin polygon and `taut_m` lists its hull. Close each polygon from the last point back to the first. The reported lengths already include this edge. The [editor](forms.md#edit-two-fits-in-the-browser) displays centimetres rounded to one decimal place. Use the unrounded metres for calculations.

## Where the planes pass

Trunk planes face up. Each limb plane is perpendicular to the line joining the two indicated joint heads, with its normal pointing toward the first. A percentage gives distance from the first endpoint toward the second. The centres are fitted rig landmarks and carry modelling uncertainty.

| Site | Plane origin |
|---|---|
| `neck_m` | 38% from `neck02` to `neck03` |
| `chest_m` | 60% from the waist mean to the midpoint of the shoulders |
| `waist_m` | Waist mean |
| `hips_m` | Midpoint of the hips |
| `thigh_m` | 38% from hip to knee |
| `calf_m` | 32% from knee to ankle |
| `ankle_m` | 90% from knee to ankle |
| `upper_arm_m` | 52% from shoulder to elbow |
| `forearm_m` | 30% from elbow to wrist |
| `wrist_m` | 94% from elbow to wrist |

Prefix each of the last six names with `left.` or `right.`. Each section records its plane, side, method and number of closed loops enclosing the origin. Other disconnected loops can belong to separate limbs. The cutter joins triangle intersections by shared edge index. It assigns vertices exactly on the plane to the nonnegative side.

### When to withhold a number

Use the reason alongside a null value and null ring. Keep the missing state through comparisons and exports. A missing tape has no numeric length. The last two reasons apply only to builds that check both upper-arm axes.

| Reason | Interpretation |
|---|---|
| `open_contour` | A cut component failed to close. |
| `no_enclosing_contour` | No loop surrounds the plane origin. |
| `multiple_enclosing_contours` | The origin lies inside more than one loop. |
| `chest_includes_arm` | The chest tape also encloses an upper-arm axis. |
| `upper_arm_axis_unavailable` | The chest plane cannot be checked against both upper-arm axes. |

A single closed loop can include an arm where the upper arm touches the torso. The [independent check](../scripts/check_tapes.py) tests where each shoulder-to-elbow segment crosses the plane. Some earlier fits return a number for a joined chest and arm. Reject that result even if its perimeter agrees with the triangle cut. The check cannot establish clearance at other heights.

## Lengths and landmarks

- `height_m` spans the vertical extent of the fitted skin. `hip_height_m` and `shoulder_height_m` use the Z coordinates of the corresponding midpoints. `torso_m` joins those midpoints. The breadths join the left and right joint heads.
- On each side, `femoral_span_m` and `shank_span_m` join hip to knee and knee to ankle. `leg_m` averages the two side sums. `knee_height_m` and `ankle_height_m` use the corresponding head's Z coordinate.
- `upper_arm_span_m` and `forearm_span_m` join shoulder to elbow and elbow to wrist. `arm_m` sums these spans. `hand_span_m` joins the wrist to the tail of `finger3-3` on that side. The tail comes from the bind landmark report. The glTF joint matrices alone cannot recover it.
- `mass_proxy_kg` uses the volume of the closed fitted surface at a uniform 980 kg/m³. This assumption supplies no tissue composition, strength, compression, garment ease or allowance for motion.

These sites describe one synthetic surface at specific stations. The model does not search for maximum calf or chest girth. It supplies no population error bars, fit guarantee or clinical interpretation.

## Reproduce the independent check

Use a fresh output directory and a release CLI from the same checkout as the solid. Keep Python assertions enabled. The first command records the raw CLI events, GLBs and paths. The second repeats the audit without fitting again. The third deliberately damages copies of real records.

```sh
python3 scripts/check_measurements.py out/tapes --export target/release/people
python3 scripts/check_measurements.py out/tapes
python3 scripts/test_measurements.py out/tapes
```

The seven synthetic fits are adult, woman, muscular, child, boy, short and tall. Each supplies a GLB, a compact report, a report with paths and a bind skeleton. The audit checks all 107 pivots, the ordered waist indices, the length fields and 16 sections per fit. It reconstructs cuts from raw GLB positions and triangles, then compares both perimeters, both paths and the area enclosed by the skin contour.

Missing sites fail this example set and remain visible in the JSON output. Read `missing` for the model's reason and `arm_errors` for the independent chest check by side. A joined chest can have one closed loop and excellent numerical agreement with an earlier model's reported length. It still fails. When the model withholds the tape, the audit keeps the candidate count and the independent arm check without supplying a length. The compact CLI acceptance check also writes all 16 sections to the profile's `-tapes.json` file before rejecting a missing tape.

At the depth of each upper-arm axis, `arm_axis_gaps_m` gives the horizontal distance from the tape edge to the axis on that side. Positive is outside. A nonpositive distance fails the check. An arm that misses the plane or falls outside the tape's depth range gets an error and no gap. The other side retains its own result.

The allowed differences for this file round trip are below 0.01 mm for paths, perimeters and the waist chain, 0.001 mm for other lengths and joint centres, and 0.001 kg for the volume-derived mass. The audit divides the absolute area difference in square metres by the reconstructed skin perimeter in metres and applies the 0.01 mm distance limit. These limits describe numerical agreement with exported coordinates. They say nothing about how closely the model fits a person.

### Replay the native planes exactly

Add `--replay` when capturing a fresh directory to exercise the CLI parser and section cutter on all 112 planes. This adds one fit per plane. The next two commands use the saved outputs.

```sh
python3 scripts/check_measurements.py out/repeated --export target/release/people --replay
python3 scripts/check_measurements.py out/repeated --replay
python3 scripts/test_measurements.py out/repeated --replay
```

`sections.jsonl` retains the arguments, executable digest, exit status and both output streams. The audit matches each command to the original measurement by its request and plane. It checks the fitted frame, model, basis, coordinates and candidate count. For each available tape the enclosing ring must match exactly, including the first point and every edge split on both paths. A closed loop can still be unsuitable as a chest tape. A withheld site counts toward `replay.planes` only. Read `replay.replayed` for the number of recovered rings.

Use the same executable throughout capture. The checker rejects mixed binary digests, missing cuts and extra commands. Older directories without a replay log still support the independent GLB check above.

### Compare Wasm with the CLI

Build the [Node.js bindings](build.md) from the same revision and install the [glTF validator](surface-study.md). Use the seven requests in `out/tapes` from the CLI run above. Choose a fresh directory for the Wasm capture.

```sh
node scripts/check_form_exports.cjs out/js/fp_wasm.js out/tapes out/web-tapes \
  out/qa/node_modules/gltf-validator --tapes-only
python3 scripts/check_measurements.py out/web-tapes --wasm
python3 scripts/test_measurements.py out/web-tapes --wasm
python3 scripts/check_measurements.py out/web-tapes --wasm --compare-cli out/tapes
```

The first command refits each request, validates its bind GLB and saves the module digest, GLB digest, inspection, compact and detailed measurements, and joint response. It also replays every reported plane through `Model.section` and checks both ordered paths of every available tape. The counts distinguish planes from recovered rings. Wasm returns only units and landmarks for a joint query. The capture records the frame argument separately and takes the subject and model identity from the same live model's inspection.

The next two commands reconstruct the Wasm measurements and challenge the checks with damaged copies. Only the final command reads both sets of results. It audits each GLB independently, then compares requests, identities, qualifications, values, heads, tails, section planes, missing reasons and complete paths. A CLI export can have a different default pose. Both audits read the bind vertices and inverse bind matrices. A comparison of file hashes alone cannot establish agreement.
