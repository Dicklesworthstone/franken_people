# Comparing two appearance revisions

Run [the fixed study](../scripts/study_appearance.py) with the **same studio, lights, private comparison set and scoring code** for each model revision. Examine the pictures and the failure log before reading the five largest gaps. A lower distance means more similar distributions of local contrast. A blurred cheek can score better while looking worse. No score or diagnostic render can grant photographic acceptance.

## Run the study

Use Python 3.11 or later with NumPy and Pillow including LittleCMS, a working [FrankenThreeD studio](build.md), two matching `people` executables and a CPU build of Blender with Cycles and the glTF importer. NumPy supplies the geometry and filter calculations. Pillow handles PNG checks, colour profiles, resampling and the contact sheets. Blender runs separately with factory settings and auto-execution disabled. The viewer draws the acceptance images. The offline pass reads the exported models and capture receipts for diagnosis only.

Use absolute paths for the two executables. Obtain each from the named revision and retain its build log. The runner records the executable digest and checks the actual GLB basis and portrait digests against both compiled Sculta packs in Git. Two revisions can have identical packs and different code. In that case the build log is especially important. Keep the runner and viewer on the same revision for both runs. Choose fresh output directories.

```sh
python3 -B scripts/test_appearance.py -v
python3 -B scripts/study_appearance.py 5811a1b out/before \
  --people "$BEFORE" --references "$REFERENCES" --blender "$BLENDER" --jobs 2
python3 -B scripts/study_appearance.py "$AFTER_REV" out/after \
  --people "$AFTER" --references "$REFERENCES" --blender "$BLENDER" --jobs 2 \
  --against out/before
```

`REFERENCES` points to a private directory outside this checkout. The fixed set is identified by the SHA-256 of its manifest, `c21aec523d3f160184a3d719b1dcf9e4bd863944ec03e9d4001950de04fb7741`. Keep each original with its source, author, licence, camera and lighting record, file digest, crop and orientation in that manifest. The set contains one comparison per region. The images differ in camera, lighting, pose and subject. They cannot establish a population distribution. Only derived numbers leave the comparison process. Do not add the originals or reference crops to Git, project assets, face fitting, material generation or the studio. If the set is unavailable, use `--capture-only` to inspect synthetic images and leave the comparison unverified.

A replay verifies the original receipts, assets and images and writes its own record. To repeat scoring without another render, give it the saved offline pass as well.

```sh
python3 -B scripts/study_appearance.py 5811a1b out/review \
  --saved out/before --references "$REFERENCES" --offline out/before/offline
```

## What stays fixed

Six synthetic adults each have a fixed immutable request ID. The subjects sharing a palette differ in age and shape. The palette names describe procedural material settings only. The [capture recipe](../scripts/appearance_capture.py) fixes the descriptions, poses and cameras.

| Subject | Years | cm | kg | Face | Palette |
| --- | ---: | ---: | ---: | ---: | --- |
| w26 | 26 | 165 | 60 | 0 | warm |
| m34 | 34 | 180 | 84 | 14 | deep |
| w32 | 32 | 171 | 68 | 7 | light |
| m28 | 28 | 180 | 78 | 37 | brown |
| w46 | 46 | 160 | 65 | 14 | brown |
| m49 | 49 | 175 | 76 | 7 | warm |

Each subject supplies three GLBs. The standing inspection surface is matte grey. The head supplies the face, eye, mouth and ear. A separate detailed pose raises the left arm 44° for the hand and foot studies. The body row measures **only the exterior outline**, with the interior filled in. The other six rows use colour. Review their scores separately.

The study supplies a pose file for each export. It holds the thumb at the original 10° on both sides and leaves thumb lift and opposition at zero. Changing the CLI standing preset therefore cannot move the hand between revisions. Replays check the actual pose in the export receipt against the same controls.

| View | Azimuth | Elevation | Vertical field | Roll | Scale |
| --- | ---: | ---: | ---: | ---: | ---: |
| Body | 0° | 0° | 26° | 0° | 1 |
| Face | 20° | 0° | 13° | 0° | 1.34 |
| Eye | 5° | 0° | 7° | 0° | 1.18 |
| Mouth | 10° | 0° | 9° | 0° | 1.18 |
| Ear | 85° | 0° | 10° | 0° | 1 |
| Left hand | 85° | 5° | 17° | −52° | 0.92 |
| Foot | 44° | 48° | 21° | 0° | 1.05 |

Both softbox and daylight use 512 × 512 pixels, a 3.5 mm aperture radius, no stage, no reflected pass and a budget of 32 samples. The studio apportions samples to the emitters with a minimum per source. The actual counts are 11 + 8 + 10 + 8 for softbox and 18 + 14 for daylight. The checker verifies each lamp, sky, exposure, requested and executed features, inputs and image bytes. It reconstructs the posed triangles from the GLB, intersects the centre ray to check focus, and checks camera position, framing target and lamp aim to 1 µm.

[Cycles](../scripts/appearance_pathtrace.py) imports the same file for both lamps and uses the recorded optics, panel geometry, sky colours and aperture at 96 samples per pixel, one bounce, seed 23 and no denoising. Its light units, AgX transform and material interpretation differ from the studio. The readback checks camera axes, focal length, aperture and panel energies to one part in a million or 10⁻⁶ absolute per direction component. Sampling noise can dominate the finest bands.

## Reading the output

* `softbox.png` and `daylight.png` show all 84 studio views. Each capture directory keeps its raw frames, options, shader and module hashes, active features and lights in `capture.json`. Command logs retain failures.
* `study.json` and `capture-run.json` carry the invocations, revisions, tolerances, checks, digests and exit status. A capture-only run supplies no score. `scores.json` contains measurements for each subject, light and region and the 42 paired light changes. `deltas.json` holds after minus before for all 84 matched views when requested. Comparison requires the same renderer modules, scripts, Python and library versions and reference fingerprints.
* `spread.csv` groups each measure by region, lamp and palette. It shows the measured and total counts, median, range and population standard deviation. Some cells have one subject. Missing widths remain missing. Both lights show the same people.
* `gaps.txt` ranks the five largest distinct regional gaps. For each region select the lamp and scale with the largest median sliced distance across the six subjects. The direction comes separately from the four projected lightness gradients on that same band. The text gives the sign of the contrast gap and the number of pictures contributing each inspection suggestion.

[Image measurements](../scripts/appearance_metrics.py) use fixed square patches resampled to 160 px. Spatial steps are 1, 2, 4 and 8 **patch pixels**. At each step take three-channel CIELAB derivatives horizontally and vertically and the deviation from the four-neighbour mean. For 32 fixed unit directions in these nine dimensions, sort the projections and average absolute differences of corresponding quantiles. This is the sliced Wasserstein-1 distance in Lab response units. Smaller means more similar distributions. It discards location. A separate report shows the strongest projection and the brightness change along each image axis and diagonal. Contrast is the standard deviation of the lightness residual.

The width measure is the median full width at half prominence of bounded bright peaks in horizontal and vertical profiles. A profile cut off at an edge supplies no width. Shadow colour measures median dark minus bright a* and b* across strong L* edges. Pigment boundaries and other features can contribute. The turn in radians follows the two sides of the exterior silhouette or the strongest continuous local edge in a close crop. The local edge is a proxy, especially around the iris or teeth. The repeat measure is the largest residual correlation at nonlocal horizontal and vertical lags.

The [NIST reference data](https://doi.org/10.18434/M38597) supply 100 averaged skin spectra. The checker integrates those spectra at 1 nm steps from 360 to 830 nm using the [CIE 1931 2° observer](https://www.cie.co.at/datatable/cie-1931-colour-matching-functions-2-degree-observer) and [D65](https://www.cie.co.at/datatable/cie-standard-illuminant-d65). Keep the original files under `nist.txt`, `CIE_xyz_1931_2deg.csv` and `CIE_std_illum_D65.csv` beside the private manifest. Their SHA-256 values are checked. For fixed skin windows report median lit sRGB converted to Lab, per-channel signed distance beyond the pooled 5th to 95th percentiles and ΔE76 to the pooled median. The comparison cannot recover reflectance from shaded pixels or identify a person's complexion.

The [inspection suggestions](../scripts/appearance_comparison.py) use the coarser two levels to reduce noise. Start with shape for outlines. Start with lighting when changing lamps shifts both renders more than either differs from the reference. Start with the renderer if the offline result is closer and the cross-renderer discrepancy exceeds its remaining gap. Otherwise inspect the shared surface, including local geometry. These are leads to check against the original images. None proves a cause.
