# Knee sections

The [study driver](../scripts/knee_study.py) builds the original [lower limb](../tools/sculpt/lower.py) twice, once per side. It submits the same expressions used by the runtime atlas plus [section and material functions](knee.sculta) to the separate Sculta process. There is no input mesh.

```bash
export SCULTA=/path/to/sculta/target/release/sculta
python3 scripts/knee_study.py out/left --side L
python3 scripts/knee_study.py out/right --side R
(cd out/left && "$SCULTA" eval --strict --no-fs --scene --json --out joint.glb - <joint.sculta)
node scripts/studio.mjs out/left/joint.glb --capture out/left-views --shots body:16:6:0:1.22,body:145:4:0:1.22
```

The script writes the expanded pipe program, component OBJ and JSON receipt into a new directory. Expect 22 closed solids per side in a 231 mm slab, including the distal femur, patella, tibial plateau, proximal fibula, collateral and cruciate ligaments, menisci, articular pads and sections of the flexors and extensor apparatus. The quadriceps tendon approaches the patella from above. The patellar ligament continues toward the anterior tibia. Inspect the condyles and posterior horns from behind.

For the complete lengths on a fitted rig use `people anatomy --example adult --search knee --motion squat -o knee.glb`. The cut study stays in the author's rest coordinates. Section planes and different materials make structures easier to inspect. The placement is schematic. Attachment accuracy, clearance between solids, tracking of the patella and strain under load remain unverified. See the [reference discussion](../docs/references.md).
