# One human form across the suite

FrankenPeople constructs every person in Sculta, including hands, head and internal structures. Multiple projects may render, dress and apply forces to the same subject. Only FrankenPeople resolves measurements and anatomy. Its default surface contains no garment. No consumer may supply a second human mesh, material library, joint array, texture, inferred limb length or substitute rig as a dependency of the provider.

## Adoption order

1. Build the original source-only construction and shared fitted skeleton (G01, A04, A05, A06 and A07). Record the model revision, geometry digest, subject identity, fit residuals, stable surface addresses and bind pose. Reject an older draft with an unrecognized topology. Refitting a subject invalidates downstream geometry bindings.
2. Freeze the interaction protocol under F01 (`fp-9zu`). A client requests a subject and a pose or action. It receives metres, seconds, kilograms, right-handed body coordinates (+X anatomical left, −Y forward and +Z up), named contacts and a mapping into the client's frame. A response includes material points, relative velocity, normal, time, impulses and uncertainty. Exactly one solver integrates each degree of freedom. A missing field is explicit.
3. F09 (`fp-vu7`) publishes replay fixtures and versions. Run the consumer trials below on a separate route. Preserve the previous consumer version for rollback. Compare observable outcomes against physical references and report old and new behavior separately. Legacy renderings cannot qualify an original Sculta construction.
4. Bring those trials and independent qualification to F10 (`fp-6ga`). Decide readiness per capability and supported population. The final consumer switch follows provider approval. Do not wait for a production cutover to start a comparison or count ticket creation as a completed cutover.

## Downstream Beads

Run `br show ID --json` in the named checkout. These are links between projects, so the local dependency graphs can advance independently.

| Checkout | Entry and follow-up issues | Handoff to prove |
|---|---|---|
| [FrankenTextiles](https://github.com/Dicklesworthstone/franken_textiles) | `ftx-e6y8` → `ftx-ll9o`, `ftx-3s66` → `ftx-stcd` | Consume the same wearer surface, section measurements, contact compliance and velocities. Draft and drape optional clothing there. Return separate garment geometry, per-panel identifiers, seams and material-space coordinates. Verify body identity before dressing, after arm lift and after undressing. |
| [FrankenSim](https://github.com/Dicklesworthstone/frankensim) | `frankensim-dj4cg`, `frankensim-a6ie9`, `frankensim-lpify`, `frankensim-3ltku`, `frankensim-uji1w`, `frankensim-w6rs0` | Compose above the shared mechanics crates. Test cooks and web playback, keyboard and bow contacts, coordinated breath and lips, and seated occupants. A pressure trace does not qualify injury prediction. |
| [FrankenThreeD](https://github.com/Dicklesworthstone/franken_threed) | `f3d-01-upstream-pin-and-census-5ywl` | Draw the exported subject with its bind matrices, morphs, skin influences, materials and animation intact. Compare poses numerically and show active GPU features in raw video. Keep the renderer independent of human parameter fitting. |
| [FrankenRobotics](https://github.com/Dicklesworthstone/franken_robotics) | `frob-iomqf` → `frob-f3ca9` | Replace copied kitchen staff construction and human hand contacts. Test occlusion, contact ownership and tool release while leaving robot kinematics in the robotics project. |

If an earlier consumer fixture uses an imported character, retain only its independent behavioral assertions for migration. Never copy its geometry, weights or textures into FrankenPeople. No consumer is authorized by this table to retire a live implementation.
