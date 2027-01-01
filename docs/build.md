# Building and verifying FrankenPeople

## Inputs

The runtime consumes only checked-in data packs. The optional [builders](../assets/README.md) can reproduce these from original sources without another project's cache. The native store requires no system SQLite installation. No asset download runs at build time.

Use the nightly in [rust-toolchain.toml](../rust-toolchain.toml), Cargo resolver 3 and the committed lockfile. Workspace code forbids unsafe Rust. This lint is a statement about our own crates. It makes no guarantee about third-party transitive dependencies. Path dependencies are outside Cargo's checksum pinning. The following Git trees identify a development checkout. Check for uncommitted changes in all of these inputs when reproducing results.

| Sibling | Path | Git tree |
|---|---|---|
| FrankenThreeD | `crates/f3d-math` | `b5319606d33855fc8998c53177b55f15d740f6c3` |
| FrankenThreeD | `crates/f3d-core` | `3f0b61dd91fe9ae775b02d2156f3b49218a5455f` |
| FrankenSim | `crates/fs-biomech` | `a065eca93302e230ce27ebe5ca5f355ab5358522` |
| FrankenSim | `data/anatomy/human` | `707cee8ff95204155738a393c9e9a228159417c3` |

The two FrankenThreeD trees are local and are not on GitHub. To build from GitHub alone, use these public revisions. The workspace tests, Clippy with warnings denied, the release build and the Wasm build have been run against them.

| Repository | Public commit |
|---|---|
| [FrankenThreeD](https://github.com/Dicklesworthstone/franken_threed) | `48a9e48c0d648da6a9b9cafa359ff938bfb678fb` |
| [FrankenSim](https://github.com/Dicklesworthstone/frankensim) | `6a5cb443dd503592e322c95e40697cf0634c5a4e` |

Include the sibling workspace manifests. The biomechanics crate compiles `flexion.json` and `contact_patch.rs` from its sibling data directory. A subsequent airway edit in the development checkout also reads `buccal.rs`. Match the data directory to the code under test. A remote build needs these inputs even if the synchronizer only discovers the crate directory.

`cargo fmt --all` reads every workspace member of both siblings, so it needs full checkouts. A sparse checkout is enough to build the command line tool.

Sculta `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b` is the separate authoring program for the [complete surface and anatomy](../assets/README.md) and [knee study](../studies/README.md).

The command line uses clap for bounded arguments, Asupersync 0.7.0 for the current-thread runtime and request context, FrankenSQLite 0.6.0 for explicit local storage, and tempfile for same-directory publication without replacement. The synchronous model uses serde and serde_json with round-trip float parsing, sha2 for identity and asset integrity, miniz_oxide for bounded atlas inflation, and png for procedural material textures. The glTF test reader is a dev dependency. The browser binding uses wasm-bindgen 0.2.128.

## Native checks

The [surface study](surface-study.md) gives the CLI and browser comparison, full-motion checks and joint overlays. The [portrait study](portrait.md) gives the separate eyelid and jaw checks.

```bash
rustc --version --verbose
cargo tree --locked -p fp-cli --depth 1
cargo fmt --all --check
cargo test --locked --workspace
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo build --locked --release -p fp-cli
python3 scripts/accept.py target/release/people --output out
```

On RCH-managed hosts use `RCH_REQUIRE_REMOTE=1 rch exec -- cargo ...` for heavy commands. Worker admission and exit status are separate. A queue timeout supplies no test result. The acceptance script runs the actual binary in a new directory, prints the directory on its first line and leaves a JSON Lines log of invocations, output, diagnostic streams, durations and statuses. Each run gets a separate directory.

A GLB test must include an independent reader. Use the [squat check](references.md) with its animation exports. For a skeleton containment check run the following.

```bash
target/release/people anatomy --example adult --layer bone,disc --overlay -o out/body.glb
node scripts/check_registration.mjs out/body.glb
```

Verify the packed bytes against two independent source-only builds with `python3 scripts/rebuild.py out/verify`. For all four example bodies, run `python3 scripts/qualification.py target/release/people out/check --poses stand a-pose t-pose seated squat reach drive piano violin plie`. Each output has a log and verified hash. Run `blender -b -noaudio --factory-startup -t 2 --python-exit-code 4 -P scripts/mesh_overlap.py -- out/check/*.obj` to inspect triangle intersections using Blender's independent BVH. This check reads coordinates only. Zero intersections at those poses cannot establish collision freedom throughout motion.

Check distinct structures before fitting with `python3 scripts/check_atlas_pairs.py assets/anatomy.fpsolid`. A zero exit means the scan completed. Inspect `crossing_pairs` and the source triangles in `witnesses`. The atlas has 357 such pairs. The [findings in the plan](../COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md#evidence-from-this-run) are for an earlier one with 403. After a change, [`list_atlas_pairs.py`](../scripts/list_atlas_pairs.py) finds the pairs again through Blender, without sharing code. When both lists agree, put the new digests into `scripts/test_atlas_pairs.py`. To compare all three packs, run `python3 scripts/test_atlas_pairs.py assets/anatomy.fpsolid out/verify/first/anatomy/anatomy.fpsolid out/verify/second/anatomy/anatomy.fpsolid`. The scan cannot rule out containment or contact along a boundary.

For the right patella input to `scripts/check_mri.py`, use `people anatomy --reference --search PATELLA_R -o out/PATELLA_R.obj --json`. This exports the single reference part in metres. The Sculta knee batch contains several parts in millimetres. Check the OBJ against the pinned digest before comparison. See the [measurement limits](../COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md#where-evidence-breaks) for the distinction between a full projection and a slice.

`python3 scripts/check_readme.py target/release/people out/readme` follows the README: it runs every command in it from top to bottom in one empty folder.

### Which commit made this file?

`people version` prints the commit that the program was built from, whether its sources had changed since, the target, the commits of the two siblings and the digests of the packed assets. `people --version` gives the first twelve digits, with a `+` after changed sources. Every GLB carries the same facts under `asset.extras.program`, and an OBJ has the short form in its header. A build without Git, such as one from an unpacked archive, says `unknown`. No clock goes in, so two builds of one commit in one folder are the same file.

`python3 scripts/check_revision.py out/revision` builds a clean checkout twice, an edited one, an archive and the browser module, and compares what each says.

### Check a commit

`python3 scripts/check_commit.py` tests a commit instead of your working tree. It makes its own checkout in `target/check-commit` with links to the siblings, so an uncommitted file can neither hide nor cause a failure.

| Command | What runs |
|---|---|
| `check_commit.py` | Formatting of the four crates, Clippy, the unit tests, the quick integration tests, and whether every Python file compiles. HEAD unless you name another commit |
| `check_commit.py REF --full` | Also the slow tests, Wasm, the release acceptance run and [two source builds of all three models](../assets/README.md) with the pinned Sculta compiler |
| `check_commit.py --install-hook` | Runs the first set before every `git push` and stops the push if a part fails |

At the end it says so if the `people` on this machine is older than the commit. Parts run side by side. Each prints one line with its time, and a failed one names what broke. Full logs, the commit, sibling revisions and all exit codes go to `summary.json`. A missing tool or a part that runs past `--limit` seconds counts as a failure. Each commit keeps its own build folder. A dirty copy stops the run. Managed hosts run Cargo tests on the worker and require a remote completion receipt. The full run keeps its Sculta results in `replay/summary.json` beside the logs.

## FrankenSim solver bridge

[fp-mbd](../crates/fp-mbd) turns a fitted person into a rigid tree for FrankenSim's articulated solver. It has its own lockfile and stays outside the workspace, because the solver needs 48 FrankenSim crates. Cargo also reads the manifests of full `asupersync`, `frankentorch`, `franken_numpy` and `franken_networkx` checkouts next to this one. The first build takes several minutes.

```bash
cd crates/fp-mbd
cargo test --locked
cargo run --locked -- "28y man 178cm 78kg" left.thigh=13 right.thigh=9
```

The second command prints the links, the controls that are kept with their axes and limits, the controls that are dropped, and the distance from the rig in every named pose. It exits with 1 if mass, centre of mass or inertia differ by more than 1e-9. It was tested against FrankenSim `cc946af504109cf9b29eea98585b0060b5f97f7d` and Asupersync `351d40b8714eb3f9704886c9c0043c00e022f91f`.

The pelvis is a free root. Elbows, knees and ankles are hinges, and the solver refuses angles outside their limits. The spine, neck, shoulders, wrists and hips are ball joints. Their limits are listed and the solver does not enforce them.

The solver has 15 links where the rig has 107 joints. In four people and ten poses the pelvis and legs matched exactly, the trunk was within 1.5 mm and the head within 6 mm. Raised arms were up to 71 mm off, because the solver has no collarbones. A forearm misses half the turn of the palm, up to 37 degrees. The centre of mass of the whole person was up to 6 mm off.

The same program compares `people loads` with the solver:

```bash
cargo run --locked -- "28y man 178cm 78kg" --motion walk --fps 24 --carry left=8
```

It prints the peak moment at 14 joints three times: from `loads`, from the solver on exactly the same motion, and from the 15 links. It exits with 1 if the first two differ by more than 1 percent at any joint. Four people squatted, waved, walked, and walked with a tenth of their weight in the left hand:

- On the same motion the largest difference at a joint was 0.41 percent in the walks and 0.003 percent in the other clips.
- The total ground force agreed to 0.0001 percent of body weight in the squat and the wave. In the walks at 24 frames per second it differed by 2 to 3 percent where a foot lands or leaves, because both sides differentiate the frames in their own way. At 96 frames per second the three people tried were within 0.6 percent.
- With 15 links the legs keep these values. The wrists were within 2 percent, the elbows 3, the neck 4, the shoulders 6 and the waist 10.

### Let gravity act

```bash
cargo build --locked --release
target/release/fp-mbd "28y man 178cm 78kg" --fall slump --clip slump.json > slump-report.json
people animate "28y man 178cm 78kg" --clip slump.json -o slump.glb
```

| Start | What happens |
|---|---|
| `--fall slump` | A standing person is let go. No muscle holds them |
| `--fall drop` | The same from half a metre up. `--height 1.2` changes that |
| `--fall stand` | Springs at the ankles, knees, hips, trunk and neck hold them up |

FrankenSim moves the 15 links and solves contact with friction. This crate adds what relaxed joints do ([sources](references.md#relaxed-joints)), stops at the ends of their ranges, contact points fitted to the skin within 0.8 mm, and round bars that keep one limb out of another. A step that ends more than 1 mm deep or gains more than 0.02 J is repeated in halves.

The report lists energy, momentum, the push of the ground, depth, the use of every joint's range and the push of its stop. The program exits with 1 if anything sinks more than 2 mm, if one step gains more than 0.1 J, or if a joint passes the end of its range. A run of 3.5 seconds usually takes under a minute. One of 24 took eight, because the contact solver kept refusing its steps.

A man, a woman, a girl of eight and a heavy man were dropped, let go and held up, each with steps of 1 and 0.5 ms:

- Nothing sank more than 1.05 mm into the ground or 1.01 mm into a limb. No joint used more than 98.3 percent of its range.
- No step gained more than 0.018 J, and energy never rose above the start. The highest start had 1,617 J.
- At rest the ground carried 99.86 to 100.10 percent of body weight.
- With half the step, the four drops landed within 0.16 percent of the same time. A free fall differs from the closed form by 0.03 mm in 1.2 m, and that difference halves with the step.
- The four dropped people, the woman and the girl came to rest flat on their backs. The two men who were let go sat down and folded over their legs. Half the step gave the same poses, with the centre of mass within 3 mm in height and 68 mm along the floor.
- The saved clip puts every limb within 90 mm of the solver. Skin goes up to 23 mm into the ground, because flesh does not flatten here.

**Limits of the study.** Small changes can decide whether someone ends up on their back or folded over. Floor and flesh are rigid, so the solver reports the push of an impact as a mean over 10 ms. None of these numbers predicts an injury. The clip summarizes these limits in its `note`. Keep the clip and the full solver report with any exports.

### Motion playback

```bash
people animate "28y man 178cm 78kg" --clip slump.json -o saved.json --json
people portrait --example woman --clip saved.json --fps 20 -o replay.glb --json
```

For an animation or a moving portrait, compare the CLI's `data.note` and `data.playback` with `asset.extras.note` and `asset.extras.playback` in the GLB. The saved JSON puts them under `report` and keeps the original warning in `clip.note`. Only the clip supplies the warning. Changing a saved report cannot change that text. In Node, pass the JSON string to `Model.animate` or `Model.animate_portrait` with a duration and a frame rate. The duration applies only to a named motion. A clip supplies its own key times.

`source` records the declared fit, model, basis digest and rate where known. A model or basis pin that disagrees with the installed data stops the export. With a bare clip the missing fields and comparisons are `null`. The outer fields record the fitted person and requested rate for this take. Keys can add samples between clock ticks. Use the glTF time accessor for the exact grid. Replaying on another fit moves the controls to that body. Contact sites, loads and other fit-dependent results must be measured again. The `loads` report records its own uniform sampling grid.

#### Replay the warning from the delivered bytes

Build `people`, the [Node binding](#webassembly) and `fp-mbd` from matching sources. Run the solver build from `crates/fp-mbd` so Cargo picks up its configuration. When invoking Cargo from elsewhere, supply the solver's `.cargo/config.toml` with `--config`.

For a partial checkout on a managed worker, include the compile-time data from the same pinned sibling revisions. Asupersync needs `assets/dashboard.html`. FrankenSim reads `Cargo.lock`, `constellation.lock` and both `manifest.tsv` and `properties.tsv` in `data/matdb/seed-v1/breath-woodwind-exhaled-coltman1966-nederveen1969/`. The thermochemistry tests also use `crates/fs-thermochem/tests/data/psychrolib_si_grid.tsv`. Keep their original relative paths.

Use a fresh directory, a trusted copy of the older CLI which rejects `clip.note`, and a local Khronos `gltf-validator` module. The default player is the sibling Three.js tree used by the viewer. Set `--three` to another copy of that tree if needed.

```bash
python3 scripts/check_playback.py target/release/people out/js/fp_wasm.js out/playback \
  --solver crates/fp-mbd/target/debug/fp-mbd --legacy "$PEOPLE_BEFORE_NOTES" \
  --validator "$GLTF_VALIDATOR"
node scripts/web_check.cjs out/js/fp_wasm.js "$GLTF_VALIDATOR" \
  out/playback/short-motion.json out/playback/fall-motion.json
```

The reader reopens inspection surfaces, moving heads, nine-weight surfaces and joined people. It compares each animation sampler with the source keys and requested rate. It also checks publication against a dry run and expects a typed refusal for nine weights on the joined person. The ordinary four-weight surface plays in an unmodified Three.js animation mixer. A player can animate a file without showing its warning. Read the warning independently, including after changing fit or rate.

Keep `events.jsonl`, the original solver output, both streams of every command and the emitted files together. The final successful event counts files read back, damaged copies rejected, player runs, dry runs and refusals separately. An interrupted log with no final result leaves the study unverified.

## Viewer

Use a complete sibling checkout of FrankenThreeD with its Three.js r186 tree and built `out/browser-probe/f3d_runtime.js` and Wasm module. Node serves one or more models on a loopback URL. The viewer requires WebGPU. Headless checks also need Playwright Core and Chrome. Set `CHROMIUM_PATH` outside macOS.

```bash
node scripts/studio.mjs out/check/adult.glb
# For scripted captures, in another shell
npm install --prefix out/vis --ignore-scripts playwright-core
node scripts/studio.mjs out/check/adult.glb --capture out/review --shots body,body:45:0:1.25,face:30
```

Open the printed URL. Drag to turn and scroll to zoom, or focus the picture and use the arrows and +/− keys. The bar switches between files, cameras and lights. A motion repeats until you pause it or move the time slider. Reduced motion starts paused. A live portrait opens at eye level with a high key light, fill and rim. Whole figures and scripted captures keep daylight as their default.

In the studio preset, choose **Photograph** to hold the displayed pose and sum the light from the same view. This uses `--photo 96 --bounce 48`. **Save PNG** saves just the picture at the size of the window when the exposure began. **Back to live** keeps the camera and leaves the motion paused at that instant. For a longer exposure use the [command line](#photographs). `node scripts/check_live.mjs MOVING.glb OTHER.glb` exercises the controls, checks both cameras and reads the downloaded PNG.

Shots use `view:azimuth:elevation:seconds:scale`. On a whole body, `shoulder`, `elbow`, `hand`, `thumb` and `fingertip` follow the posed joint. They default to the left. Use `.L` or `.R` to require that side. For example, `--clay --shots shoulder.R:-157:24:0,shoulder.R:-157:24:1.25` follows the right upper arm from behind into a squat. Both shoulder and elbow views require the joint. Their centres are rig pivots. For a `people portrait` export, use `head` for the live framing, `portrait` for a tighter crop, or a detail such as `ear`. Inspect the output PNGs together with `capture.json` for input digests and warnings. `requested` holds the preset that was asked for. `executed` holds what the renderer drew. The command exits with 1 when shadows, environment light or skin scattering were requested and did not run. Pass `--allow-missing` to accept that.

Choose **Left iris** or **Right iris** to follow the corresponding eye pivot as the head moves. `iris` keeps the original crop near the left eye. For a neutral portrait with both eye joints, record both sides under the same lamp and measure them separately. The second exposure looks up at the key so the upper lid need not hide the edge of the reflection.

```sh
node scripts/studio.mjs out/head.glb --capture out/eyes --light portrait \
  --shots iris.L:0:0:0:1.18:7,iris.R:0:0:0:1.18:7 --width 632 --height 458 \
  --photo 128 --bounce 32 --linear --stage off
node scripts/studio.mjs out/head.glb --capture out/key --light portrait \
  --shots iris.L:17:-12:0:1.18:7,iris.R:17:-12:0:1.18:7 --width 632 --height 458 \
  --photo 384 --bounce 0 --linear --stage off --cornea-key
python3 scripts/check_catchlight.py out/head.glb out/eyes out/key --side L
python3 scripts/check_catchlight.py out/head.glb out/eyes out/key --side R
```

The measurements use the linear buffers, the posed globe and the lid on that side. The two bands run towards the nose and the temple, so their order on screen reverses between eyes. Check each side’s failures even if the other eye passes.

For a still or film at the live viewer’s sampling density, add `--live-sampling` to a capture. For example, use this with a head exported by `people portrait`.

```sh
node scripts/studio.mjs out/head.glb --capture out/turn --light window --live-sampling \
  --width 640 --height 608 --shots head:0:0:0,head:90:0:2 --film 24
```

The browser fits a 1280 × 1216 canvas into each 640 × 608 PNG. Thin strands get more samples before the picture shrinks. Like the live viewer, the command doubles each dimension up to about 3.6 million canvas pixels, then reduces the factor toward one. Larger windows stay at their requested size. This costs more GPU time. The option works with the studio and cinematic presets. Parity captures always draw at the output dimensions.

Check `viewport` in `capture.json` for the saved PNG size and each shot’s `result.sampling` for the canvas width, height and mode. By default captures use `output`. The option selects `live`. Both draw three times at the requested pose before taking the picture (`settle`). Playback draws once per animation frame. A photograph reports zero settling draws. Its working canvas includes one spare column and two extra rows. The finished exposure and the PNG use the requested dimensions. Use the same camera and light when comparing views.

To compare brightness between two live views, record the studio’s automatic exposure after each PNG. Use a new directory for each take.

```sh
node scripts/studio.mjs out/head.glb --capture out/meter --record-gain --light window \
  --width 620 --height 775 --shots face,orbit --live-sampling
```

In `capture.json`, each `shots[].exposureMeter` gives the adapted `gain` and the `globalMultiplier` applied to `result.executed.exposure` (gain limited to 1/16 through 16). The histogram gives more weight to the centre. `histogramWeight` is the weight of nonblack samples, `averageLuma` is the trimmed geometric mean of linear luminance and `ev100` is log₂(8 × averageLuma). Keep view order and settling draws the same. The meter adapts over successive draws. When `localExposure` is requested, the renderer can also adjust different parts of the image separately. The global multiplier alone cannot reproduce the displayed colour.

Use `--record-gain` with a studio capture or film, without `--photo` or `--forward`. It reads the 16-byte FrankenThreeD buffer labelled `f3d-auto-exposure-state` in the capture page. The read adds a GPU wait after saving each frame. If the buffer is absent, ambiguous or unreadable, or the histogram is empty, the command fails. Without this option the capture skips the observer and the extra read. Run `node scripts/test_record_gain.mjs` for the local checks.

To compare output and live sampling across four haircuts, use a fresh folder on a machine with the studio prerequisites, GPU timing, FFmpeg and the Python packages for the hair study. This records 16 films and 1,536 PNGs. Allow several GB for the originals.

```sh
python3 -B scripts/test_hair_sampling.py
python3 -B scripts/study_hair_sampling.py out/sampling --people target/release/people --jobs 2
python3 -B scripts/study_hair_sampling.py out/sampling --verify
node scripts/test_hair_sampling.mjs out/sampling out/sampling-review
```

Open `out/sampling/index.html` to compare synchronized frames, inspect individual PNGs and watch the encoded films. The fixed holds show how much the image changes when the head and camera stop. The plot uses the mean absolute change in 8-bit luma over pixels shared by both frames. The turn and pullback also include motion. A paused interactive window may keep accumulating samples long after the three draws used for each capture.

The study draws a second pair at 1920 × 1824 to estimate a reference and locate the scalp in the picture. `--hide-scalp-hair` removes the scalp strands after framing a fitted head. The skin tint, brows and lashes stay in place. This diagnostic needs a live capture with the original materials and the usual brow and lash treatment. `hiddenScalpStrands` records the number removed. The resulting mask includes some shadows. See `report.json` for the inputs and thresholds, and each subject’s `measurements.json` for the camera, lights, GPU times and per-frame results. The check fails on missing data or changed inputs. It does not grade appearance.

The [exporter](../crates/franken-people/src/portrait/hair.rs) writes scalp strands first, then the recorded number of five-step brow hairs and finally six-step lashes. A moving face has its own brow and lash mesh. The live view reads this order so short hairs at the temple keep their scalp widths. It uses length and distance from the eyes only on meshes without that record.

A thin brow hair or lash can disappear between pixels and flash back when the camera moves. The [live view](../web/fine_hair.mjs) computes a pixel’s width at each step along a hair. Studio and cinematic draw one sample per pixel before temporal filtering. The viewer averages coverage across one pixel in the direction of the ribbon’s width. Four vertices across each step mark where overlap starts, reaches its maximum and falls back to zero. A narrow hair fades at the edges and stays translucent in the middle. The two edges catch different light. The two inner vertices interpolate their normals to preserve the mean squared tilt across the strip, weighted by opacity, before the shader normalizes them.

Parity and `--forward` draw four staggered samples and use a flat strip at least 1.25 pixels wide. In both cases the integral of opacity across the ribbon equals the hair’s true width. The camera measures the head at the true widths before drawing the first frame.

In `capture.json`, `fineHair.samples` counts raster samples per pixel in one draw. `fineHair.pixel` is the width of a pixel at the eyes and `fineHair.width` is the largest width of the coverage filter along those hairs (one pixel or 1.25 pixels, depending on the raster samples). Both are in metres. Version 0 draws the original widths up close and reports zero for the minimum. Version 1 updates the widths as the camera and head move. Use `--true-hair` for a live comparison at the original widths. Photographs always use them.

FrankenThreeD stops spreading light in skin as soon as a mesh that changes shape is see-through. So the brows and lashes of a moving face are split into 48 groups that move alike, and each group follows the face with one matrix. In a full blink, which moves lashes by up to 14 mm, 99 percent of the hairs stay within 0.31 mm of their place and the worst one is 1.2 mm off. Hairs that follow more than one joint keep their true width and their dots. Hair on the scalp keeps its true width and still shows some grain. The live view draws every strand from both sides with the same normals, because the renderer turns a normal round on the back of a triangle, which left a black rim along the outline of the head. Photographs light hair by a model of their own and did not have it.

`node scripts/check_fine_hair.mjs` measures darkness and flicker at 0.5, 2 and 8 m on single- and four-sample targets. A control applies the four-sample rule on a single-sample target and must show a periodic swing. The test samples 64 offsets across a pixel to find periodic changes in a row of parallel hairs, then checks the coverage after zooming, moving the head and returning. On a taper from 2.2 pixels down to a point, it compares the opacity with the exact overlap at 1/64-pixel intervals and checks integrated opacity and mean square tilt. It also checks that a short fringe near the eye stays on the scalp, that splitting the meshes preserves the initial camera bounds and that the lashes follow the turning lids. The lid test identifies each step by its vertex colour and checks both edges up close and the centre of each widened strip farther away.

`executed` also holds the shadow casters, the exposure and the GPU time of the last frame in milliseconds. Photographs have no GPU time. `node scripts/check_receipts.mjs PERSON.glb` tests this record with planted faults.

A body in motion carries shape corrections. With more than about 14 of them it exceeds
FrankenThreeD's component limit for one mesh. The studio then submits consecutive ranges
of its triangles as separate draws with the same joints and shape track.
The file stays intact. For each range, add `surfaceDraws[].firstTriangle` in the
capture to the local face number to recover the original zero-based face.
The corner order and barycentric coordinates stay the same. Check that both
draws deform and cast shadows, and compare the entire moving surface against
an independent load of the [material-site study](sites.md) file.

```sh
node scripts/check_surface.mjs out/sites/four_weights.glb
node scripts/studio.mjs out/sites/four_weights.glb --capture out/inspect-hand \
  --clay --stage on --shots hand.L:30:6:1:0.9:18 --width 704 --height 620 \
  --light window --photo 64 --bounce 16
```

A whole body stands on a studio floor that curves up into a wall all round. The camera looks through the near side. At each pose the camera fits its far plane to the deepest visible point on the curved wall, with 2% to spare. This keeps bends in the wall out of the strip reserved for sky. A close view still excludes distant parts of the stage outside the frame. The backdrop receives shadows and casts none, and it follows the path of a walk. Pass `--stage off` for the plain background that head studies use. For live views and captures, `--staging none` turns off staged shadows even with the floor in view. Photographs use their own shadow passes. See [the moving anatomy overlay](limbs.md) for a comparison.

### Photographs

`--photo 512` takes a still by adding light. The studio draws that many ordinary FrankenThreeD frames, each with one lamp and its shadow map at a different point of a softbox, a window, the sun or the sky, and averages them before the tone curve. Shadows soften with distance as they do under a lamp of that size, light fades in folds and under the chin, hair comes out clean and the lens blurs what is out of focus. The finished picture is sharpened in brightness alone, as a camera does ([references](references.md#tone-and-exposure)).

```bash
node scripts/studio.mjs out/check/adult.glb --photo 512 --light softbox --capture out/stills --shots body:20,face:15,hand:15
```

By default the lens opening is 7 mm wide and focus follows the surface in the middle of the view. Use `--aperture-mm 2.4` for a deeper field when studying a lid or fingernail. This sets the diameter of the opening, independent of `--camera` and the exposure. To keep one plane sharp through a turn, use `--focus-m 0.69` for a distance of 0.69 m from the lens along the viewing axis. Both controls work with `--photo` on stills and films.

Read `shots[].result.optical.sharp` in `capture.json` for the focus distance in metres. With fixed focus, `optical.subjectM` gives the distance the studio still uses for skin, hair and reflected light. The aim point remains in `optical.focus`. The studio records the **radius** of the opening in metres as `photograph.lensRadiusM` (0.0012 for a diameter of 2.4 mm).

Expect about 8 seconds for 512 frames of 640 by 900 pixels on an Apple M5 Ultra. Take 4096 for a close view of an eye, where fewer frames leave the sky as a ring of dots in the pupil. `--photo` works with `--light daylight`, `window`, `softbox`, `portrait`, `headshot`, `rim` or `overcast` and needs the studio preset. `headshot` is a tall softbox 30 degrees to one side of the face and 40 above, a low fill and a rim strip, before a dark backdrop. Each light is exposed so that lit light skin comes out about a stop above middle grey. The tone curve steepens the tones about middle grey by a power of 1.35, half on each channel and half on brightness alone, adds a tenth to saturation, darkens the deepest shadows as film does and ends in the Khronos PBR Neutral shoulder. The [references](references.md#tone-and-exposure) give the sources. Photographs are white balanced as a photographer does it with a grey card at the face: the mixture of light that falls on a card facing the camera comes out white, and lamps of other colours keep their differences from it. The live view uses the same white balance, and in the studio its lamps and sky follow the photograph's exposure. It has no stage for the photograph's tone curve and ends in Khronos PBR Neutral, the nearest curve FrankenThreeD offers. Each light is then scaled so that a face's shade and middle tones come out within 2 L* of the photograph. Live highlights are lower and live skin greyer. `--turn 180` walks the lamps around to light a back.

Use `--turn-rate 24` to move the lamps 24 degrees per second around the vertical axis from the angle in `--turn`. Use `--turn-rate=-24` to reverse direction. With `--photo`, the direct light follows the same instants in the shutter as the camera and subject. The sky stays fixed. Reflected light and white balance use the lamps at mid-exposure. Each shot in `capture.json` records these positions in `result.lights` and the motion in `result.photograph`. For example, keep a camera fixed on the nose while the key travels from left to right.

```sh
node scripts/studio.mjs out/check/adult.glb --photo 128 --bounce 32 --film 24 --shutter 180 \
  --light window --turn=-24 --turn-rate 24 --shots nose:18:-8:0,nose:18:-8:2 --capture out/nose-light
```

In `result.taken`, `frames` counts the direct samples of each lamp and then the sky. `shadowPitchM` gives the smallest and largest texel width in metres across each source, measured in a plane through the target facing each sample. An unused source has no range. `draws` counts renderer calls, including separate skin and hair passes. `gpuSpanMs` is the time on the GPU clock between markers before clearing and after presenting, including any waits for the CPU. It is absent on devices without timestamps. `seconds` is the elapsed time on the host.

To compare two haircuts on the same head, use [`--match-head`](portrait.md#compare-two-haircuts-on-one-head) with the first portrait capture. Use head stills at time zero or a head film recorded with `--shutter 0`. It keeps the near and far clipping planes, light target, light radius, lens opening and focus distance fixed even when the hair tips move.

Each lamp sample covers a small patch of the light. The studio approximates its reflection by widening the highlight for that patch. On skin it applies the same rule to the product of the roughness factor and the green channel of the oil map. A temporary texture per material serves all the samples of a lamp. The source map stays intact. This cuts streaks along the jaw at low sample counts. Fine reflections still need a long exposure. `node scripts/check_exposure.mjs` compares mapped and uniform surfaces under two lamps and checks that the studio restores the material after an interrupted exposure.

Skin, floor and walls also light each other. The studio traces one reflection. Each extra frame uses one lamp where a ray landed, in the colour of that surface. Only the matte part counts. A few hundred reflections would show as dots on a glossy surface. On skin the studio averages the reflected light over about 3 cm, or a twentieth of the picture if that is less, keeping the surface colour in place. In a head study a dim glow from below stands in for the absent floor.

A still budgets twice the `--photo` count for reflections. A film budgets half that count per picture. Set the budget explicitly with `--bounce 256` or omit the pass with `--bounce 0`. The studio tries at least twelve paths per requested reflection. It searches more densely for close views and for wide views with few samples. The latter search aims for a candidate per 7 mm square on a disc around the subject, up to 4,096 paths before the ordinary per-frame budget takes over. The studio chooses lamps according to how much they light what the camera sees. A shadow map limits how wide each lamp can shine. Keeping a soft edge and conserving the cone's power at that limit prevents a single reflection from drawing a sharp line across a nearby surface.

A retained lamp represents a patch of the reflecting surface. Light stops growing as a point approaches within half the patch width. When only some lamps are drawn, one bright ray can win a place almost every time. Its patch could then be much smaller than the spacing of the lamps. Give it a radius of at least half the average spacing, capped at the distance over which the studio spreads this light. The fit and the draw use the same radius.

Read `shots[].result.taken.reflected` in `capture.json`. The counts `rays`, `landed` and `frames` give paths tried, hits used as candidates and lamps actually drawn. The last count can differ from the requested budget. The `lost` fraction estimates the power removed when a nearby lamp would overlight a surface. Compare several sample counts at fixed exposure when checking a fold or the gap behind an ear.

In a textured portrait, a single lamp on a lid could dominate the white of the eye for a frame. For the globe, tear film and inner corner the studio starts at the eye and traces light back to its source. Every seventh vertex samples directions over the visible side of the surface. A ray that hits a surface facing the lamp can bring light back if nothing blocks the path. The calculation uses the middle of the shutter interval. It spreads the arriving light in surface coordinates before applying the iris pattern and vessel colour. Lids and lashes can still hide that light as the shutter moves. The sharp reflection of the lamp on the cornea comes from the direct pass.

The `eyeLight` entry under `reflected` records how many sites received samples, how many of those lay on the wet margins (`rimSites`), the paths per site and the number of extra draws. For example, `--bounce 20` gives 96 paths per site. `clippedChannels` counts colour channels above the texture range before encoding. Compare that count and the linear frames under the same lamp when changing the sampling. Clay, flat-iris and direct-only views skip this calculation.

Light spreads inside skin before it comes out again, red the farthest, so the edge of a shadow is soft and red and pores hardly show outside the shine. The studio draws every frame a second time with black skin, which leaves only the shine. The difference is the light from inside, and the studio spreads that over the visible skin without moving the skin's own colours. It follows [Burley's profile](https://doi.org/10.1145/2775280.2792555). Half of the red light comes out within 0.8 mm, half of the green within 0.36 mm. All skin tones use the same spreading distances. A sample outside the picture is skipped. If a sample falls on a different material such as a lash or the white of an eye, the filter uses the diffuse light and colour at the centre of the patch for that sample. This approximates the continuation of the skin under the occluder. It keeps the occluder’s colour out and prevents the visible side alone from brightening a narrow strip along the edge. The shine stays in place.

Hair is lit strand by strand. For every lamp the studio draws two more frames, one that says which way each strand runs and one that says how much light reaches it, and [adds the light](../web/fibre.mjs) that a strand of glass with tilted scales sends to the camera. The [sources](references.md#light-on-hair) are listed. The light that reaches a strand is measured by its shadow alone, whichever way the strand is turned, so a lock that swings keeps the right light.

Thin parts such as ears let some light through. The shadow map of each lamp gives the depth that its light has crossed. The measure ends at the outermost surface, so bone and air inside do not count. Red light fades to 1/e in 1.8 mm.

`python3 scripts/skin_light.py` finds these distances again by walking photons through one even layer of skin. It uses [absorption and scattering measured in living skin](https://pmc.ncbi.nlm.nih.gov/articles/PMC2754563) for red. The amount of blood behind the green and blue values is an estimate. Of the light that falls on a 3 mm ear, 12 percent of red and 0.8 percent of green come out behind.

`node scripts/check_exposure.mjs` compares the light in such pictures with geometry on the real GPU: open ground under a lamp and under the sky, the width of a shadow's edge at three heights, the blur of a sliding edge, and the bottom of a slot. For reflected light it compares the ground in front of a pink wall and the inside of a matte ball with their form factors, checks that this light is even inside the ball, and checks that a black room stays the same. For hair it adds up all the light that one strand gives back, and looks for the white streak on a mat of black hair that runs one way and then the other. On skin it compares the light under the edge of a sharp shadow with the profile, checks that painted colours stay where they are, that a patch ending under an occluder receives the same diffuse light at the edge as a patch that continues at that brightness, that a wall seen through from behind changes nothing, and that 64 lamps on skin come closer to 2,048 lamps than on dry ground.

`--camera auto` finishes a photograph as a [lens and a sensor](../web/camera.mjs) do, before the tone curve. A real camera scatters some light over the whole picture, blurs a little, loses light towards the corners and records noise that grows with the light. The numbers are those of a full-frame camera with its long side along the height of the picture, so a small picture shows less blur and less noise than a large one. `auto` sets the sensitivity that suits the light: ISO 100 under lamps and sun, 200 under an overcast sky, 800 at a window. `--camera 3200` sets it by hand. Every picture of a film gets its own noise, and the same picture always gets the same. `camera` in `capture.json` holds the focal length, f-number, blur, scattered share and noise.

At 900 by 1100 pixels and ISO 800 the finish is subtle: flat backgrounds get a grain of about one level in 255 and the darkest hair gets about two levels lighter. At ISO 6400 the grain is nearly three levels. It hides no faults, but leave it out when you look for them. `--linear` always saves the light from before the lens. How the scattered light spreads, and how much weaker red and blue are recorded, are choices. The [other numbers](references.md#lens-and-sensor) have sources.

`node scripts/check_camera.mjs` compares the finish with formulas on the real GPU: the light that a black disc on white receives, a slanted edge against the stated resolution, the light in the corners, and the mean and variance of the noise at eight levels in three colours. It checks that no light is lost, that noise repeats for the same seed and is shared with no neighbour, colour or other picture, and that a photograph without `--camera` stays the same.

### Film

`--film 24` saves a clip as numbered frames at 24 per second, plus `film.mp4` if ffmpeg is installed. Give the camera one shot to follow a view to the end of the clip, or several with rising times to move from one to the next.

```bash
people animate "28y man 178cm 78kg" --detail person --motion walk --seconds 3 -o out/check/walk.glb
node scripts/studio.mjs out/check/walk.glb --photo 256 --film 24 --shutter 180 --light softbox \
  --capture out/walk --shots body:35:4:0,body:15:2:3
```

With `--photo` the person and the camera move while the shutter is open, 180 degrees or half a frame by default, so fast hands and feet blur as they do on film. The lamps keep their distance from the person. With 96 frames per picture faint copies of the person remained in the shadow on the wall. 256 is a good start for a whole body. The same command gives the same frames, and `capture.json` records the time and digest of each with the ffmpeg command. The run fails if the video does not hold every frame. Without `--photo`, `--film` records the live renderer.

If the GPU device is lost during a `--photo` film, the studio records the failed frame and error in `device-loss-N.json`. It opens a fresh browser, checks the input files and renders the **preceding** frame again. Its PNG must match byte for byte before the studio retries the lost frame. The repeat stays out of the film. Check `film.recoveries` in `capture.json` for these interruptions. A loss on the first image, another loss during the retry or a fourth interruption stops the take. Live rendering uses history across frames and always stops on device loss.

While the camera moves closer, whatever both views show stays in the picture.

### The same take after every change

```bash
python3 scripts/take.py target/release/people out/takes/new --beside out/takes/old
python3 scripts/test_take.py out/takes/new
```

For a numbered photographic film, check the PNGs and the encoded timeline together. Give the expected frame rate and duration independently. Use even dimensions so that encoding preserves the frame. Each optional rectangle is `name=x,y,width,height` in pixels from the top left.

```sh
python3 -B scripts/check_film.py out/turn --fps 24 --seconds 10 --region eyes=97,178,210,82
node scripts/check_velocity.mjs
```

The reader checks each time, shutter interval, pass report and PNG hash and decodes the video in order. Consecutive duplicate pictures fail in either stream. For a deliberate hold use `--static`, which instead requires less than one 8-bit level RMS change between successive PNGs over the frame and in each requested region. Run `python3 -B scripts/test_film.py` for the controls.

The JSON gives elapsed seconds and colour change per frame. To help find flicker, it compares each interior picture with the mean of its two neighbours. `fixed_y8` measures that residual in 8-bit luma levels at the same pixels. `residual_y8` follows the local contrast in 8 by 8 blocks up to seven pixels per axis per frame. `block_y8` averages each block before measuring the error. A region includes blocks whose centres lie in it. Check `endpoints_y8` for disagreement between the two neighbours and inspect the indicated frames. Occlusion, acceleration and changing light can all give large residuals. The block offsets estimate motion from the pictures. The separate velocity test reads the live renderer's motion texture for a skinned patch rotating about an elbow and compares the displacement with the projected rotation in pixels.

[`take.py`](../scripts/take.py) films the same ten seconds with any version of the program: a woman turns her head to the camera, moves her weight, walks three steps, and shows her face and a hand. Each picture sums 64 frames as a still does, which took 13 minutes on a busy M-series Mac. `--photo 0` films with the live renderer in about two minutes, but with stripes in the hair and blotches in the shadows, so judge only motion by it. `beside.mp4` shows the earlier take on the left. The run fails when a part is missing, a frame is dropped or repeated, shadows, room light or skin scattering did not run, a foot slides, or the same program gives other pictures than before. The script only finds such faults. Whether the person looks right is for you to see. The report also names what the program cannot do yet. [`test_take.py`](../scripts/test_take.py) plants these faults in the report and pictures of a take.

## WebAssembly

```bash
cargo build --locked --release --target wasm32-unknown-unknown -p fp-wasm
wasm-bindgen --target nodejs --out-dir out/js target/wasm32-unknown-unknown/release/fp_wasm.wasm
node - <<'JS'
const { Model } = require("./out/js/fp_wasm.js")
const body = new Model("3.5y girl 37.5lb normal height")
try {
    console.log(JSON.parse(body.inspect()).person)
    console.log(body.animate("wave", 2.5, 24).length)
} finally {
    body.free()
}
JS
```

Use the matching wasm-bindgen CLI. For browser modules substitute `--target web` and initialize the generated module. The database stays out of the Wasm dependency graph. Load the separate atlas explicitly if the application needs it. The packs are original work. See [how they are built](../assets/README.md).

### Reuse local model and anatomy bytes

The following Node example reads a saved person and the separate atlas. In a browser, use `Uint8Array` views over the local buffers. Check the advertised sizes **before** passing bytes into Wasm. The generated bindings copy the input into linear memory before Rust can check its length.

```js
const { readFileSync } = require("node:fs")
const { Model, Anatomy, capabilities } = require("./out/js/fp_wasm.js")
const options = JSON.parse(capabilities())
const saved = readFileSync("seated.json")
const bytes = readFileSync("assets/anatomy.fpsolid")
if (saved.byteLength > options.limits.input_bytes ||
    bytes.byteLength !== options.anatomy.bytes) throw new Error("Unexpected input size")
let body, atlas
try {
    body = Model.from_json(saved)
    atlas = new Anatomy(bytes)
    for (const pose of ["stand", "squat"]) {
        const glb = atlas.glb(body, JSON.stringify({ search: ["femur"], pose }))
        console.log(pose, glb.byteLength)
    }
} finally {
    atlas?.free()
    body?.free()
}
```

`Model.from_json` accepts a UTF-8 JSON document. For a text description use `new Model(description)`. A single `Anatomy` verifies and holds the compressed pack across poses and people, decoding the requested meshes per call. The one-shot `body.anatomy(bytes, query)` still works.

Compare the Node module with the native CLI using a new output directory and the path to Khronos glTF Validator.

```bash
node scripts/web_check.cjs out/js/fp_wasm.js "$GLTF_VALIDATOR" \
    --native target/release/people out/wasm-compare
```

For two adults and two children this checks the document identity, fit fields and exact triangle indices. It allows one micrometre for binary32 bind positions and height span, 1e-10 m difference in the height residual and 1e-6 kg in the mass residual. The comparison files record the versions, basis, hashes, measured differences and limits. These checks cover the fitted surface. They do not establish anatomical accuracy or motion quality.

### Replay a saved pose

Use the `seated.json` from the [quick start](../README.md#quick-start). The constructor fits the saved request and applies its appearance. Pass the pose separately when asking for joints or a GLB. Calling `body.pose("seated")` would use the preset and lose the right elbow edit.

```bash
node - <<'JS'
const { readFileSync } = require("node:fs")
const { Model } = require("./out/js/fp_wasm.js")
let body
try {
    const saved = readFileSync("seated.json", "utf8")
    body = new Model(saved)
    const { pose: savedPose } = JSON.parse(saved)
    if (!savedPose) throw new Error("Expected a pose in seated.json")
    const pose = JSON.stringify(savedPose)
    console.log(JSON.parse(body.joints(pose)).landmarks.length)
    console.log(body.pose(pose).length)
} catch (error) {
    console.error(error)
    process.exitCode = 1
} finally {
    body?.free()
}
JS
```

This prints the joint count and the GLB size in bytes. Compare decoded positions when checking the two writers. Floating-point differences can change the file size.

### Check identity and storage

To compare the release program with those Node bindings, give the [identity check](../scripts/check_identity.cjs) a **new** database path.

```bash
node scripts/check_identity.cjs target/release/people out/js/fp_wasm.js out/replay/people.db
```

The check sends the same synthetic JSON through a file, standard input and WebAssembly. It computes the expected height near age two with integer arithmetic and checks the ID again after replay. It stores one reference request and alters a separate copy to test rejection. The adjacent `identity-*` directory contains the exact inputs and a `report.json` with hashes, per-call exits, durations and before and after database digests. The [typed tests](../crates/fp-core/tests/identity.rs) cover values that a text parser could round before the check sees them.
