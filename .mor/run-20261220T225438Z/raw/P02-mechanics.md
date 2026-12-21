RESULT_STATUS: MATERIAL_INCREMENT

## What I checked

P02-mechanics, B6 analogical transfer, run 20261220T225438Z. I traced E004 with `git -C ../frankensim show d43dc76bf652a81dfe1cee9a5ff84656b3aa629b:<path>` against E001 and E007. All observations concern source at that revision. No runtime checks. `git ls-tree -r --name-only` there returned no files under `crates/fs-kitchen`.

## Candidate claims

**P02-M1 · observation · short contact**

E004 `crates/fs-biomech/src/digit.rs:1–14,111–136,206–266` defines an SI three-link digit linearized around a grip. `Digit::new` accepts a 21-value card, six pose values and thumb/side flags. `advance` takes two distal force components. `pad` consumes indentation and incremental slip, retaining relaxation and shear in the caller’s eight-value state. Even at identical indentation, changing state[6] changes the compression expression. A pose snapshot alone omits this input. For replay, check whether an adapter retains state or reconstructs it from command history. Jacobian and inertia are held fixed during the interaction. Large movements remain untested.

**P02-M2 · observation · contact location**

E004 `tools/cello_performer.rs:6–11,37–74,90–135` imports a separate local module. FGR2 supplies `Finger.middle` offsets from the proximal interphalangeal joint. FGR1 selects distal contact. `tools/finger_contact.rs:21–55,88–108` changes both reach and Jacobian for the middle bearing. A fingertip-only interface loses that distinction. Recheck against the actual consumer before assuming this tool’s planar relative angles map to `Digit::new` link elevations.

**P02-M3 · observation · impact boundary**

E004 `crates/fs-biomech/src/pulp.rs:31–62,89–102,137–181` labels fingertip thicknesses estimates. `Layered::force` propagates `None` at full stack compression. `Relaxing::force` uses a floored denominator instead. Neither result encodes tissue failure. Preserve model identity and invalid results. Injury inference would require a separately validated outcome model and measurements missing in E007.

**P02-M4 · design_option · first release**

Given E001 and P02-M1 through P02-M3, attach a contact frame and local offset to a stable posed segment ID. Keep solver history per digit and expose signed loads with units, time and model identity. Assume a mapped hand rig. Test the middle bearing under rigid hand transforms using E004 `tools/cello_performer.rs:199–229`. Promote for this fixture only if inverse mapping retains its <1e−10 m closure, >10 mm tip clearance and rejection of 69 mm reach. Reject the adapter on any mismatch or unsupported segment. This tests geometric transfer only. E007 leaves adult and child calibration open.
