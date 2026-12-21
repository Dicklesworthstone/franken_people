# The knee as a test of the shared model

The [source program](knee.sculta) is a local anatomical section in [Sculta](https://github.com/wrong-nebula/sculta). This view uses the leg length of `people inspect --example adult`.

![Four Sculta views of a left knee with the femur, tibia, fibula, patella, sectioned muscles, menisci and supporting bands](../docs/images/knee.png)

**BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International**. [Source](https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/README_e.html) and [license](https://creativecommons.org/licenses/by/4.0/). The study selects the largest connected component, quantizes, translates, scales, sections, colors and optionally reflects the underlying meshes. Newly drawn soft tissue structures are illustrations.

## Run

```bash
python3 scripts/knee_study.py --people target/release/people \
    --sculta /dp/sculta/target/release/sculta --example adult --out out/knee
```

Use an unused directory. Pass `--subject "26y woman 165cm 60kg"` for another leg length. The helper calls native `people` to fit the person and export each source element, then runs the native Sculta evaluator in strict scene mode on both sides. Each directory contains the raw reference OBJs, the study inputs, both final DSL programs, two quad-view images, GLBs, a JSON geometry report per side, input hashes, part counts and credit. Keep CREDIT.txt with any downstream export.

## What to inspect

- The neutral anatomical frame has +X pointing left, −Y forward and +Z up. In the left front view the small lateral bone should appear at the viewer's right. The patella rides in front. The tibia carries the larger medial plateau.
- Source bones are FJ3259, FJ3282, FJ3260 and FJ3275. The anterior muscles are rectus femoris and the medial and lateral vasti. Posteriorly look for the long head of biceps femoris, semitendinosus and both gastrocnemius heads. See [the selection](../scripts/knee_study.py).
- The knee section uses a local origin at `[76,-80,368]` mm in the reference. The uniform scale is the ratio of fitted to reference hip–knee plus knee–ankle distances. The pivot is 14 mm above the section origin. Right-side geometry is a reflection of the left. The shape and tissue composition of a particular individual remain unknown.
- Medial and lateral menisci, crossed cruciates, collateral bands, quadriceps tendon and patellar ligament are hand-authored from the [knee references](../docs/references.md). The bands approximate paths. Attachment surfaces, cartilage geometry, wrap, prestrain and contact mechanics remain unqualified. The fixed cut planes can mask interpenetration. The sections do not animate.

## Integrity checks

A strict run with the adult example and one with the preschool example each produced 19 parts per side. Each part passed positive area and signed volume, winding, one component, zero boundary and non-manifold edges, finite vertices, zero degenerate faces, mirrored bounds and positive laterality checks where applicable. The principal-component step records input and output triangle counts, refuses to silently skip large components and keeps the full inputs. This was necessary because the raw medial gastrocnemius imported into Sculta as three components. Mirroring by negative X scale avoids retaining both limbs in one part.

A clean report establishes mesh integrity for local inspection. It does not establish non-intersection, pediatric shape, ligament mechanics or the suitability of a knee for an impact simulation.
