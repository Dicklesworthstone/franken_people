# MOR Case

> Historical decision record. The [current design](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md) replaces the original sourcing and qualification decisions. Reproduce current geometry from the [Sculta recipes](assets/README.md).

## Decision Contract

Which representation should be authoritative for fitting, animating and coupling a person in the first working release of FrankenPeople?
The owner asked for a new agent-operated Rust project in this directory.
The first decision must yield usable bodies today and allow later qualification against measurements.
The costliest mistakes are a silent anatomical or safety claim, independent bodies for each consumer, and selecting a representation that loses contact or motion data.
File formats and preview methods are reversible. Stable IDs, units and reference frames are expensive to change.

## Project Identity and Non-Negotiables

Parameterize adults and children of both sexes, with age, stature, mass, fat and proportion controls.
Use safe Rust, Asupersync, FrankenSQLite, FrankenThreeD and existing simulation and cloth work where applicable.
The scope spans external geometry through internal structures. Clinical certification is outside the first engineering decision.

## Deployment and Use Context

A local CLI and library used by agents, with 3D artifacts and eventual instrument, clothing, kitchen, vehicle and dance scenes.

## Evidence Index

Paths are relative to this new checkout. Revisions identify neighbouring repositories at intake.

- E001 OWNER_FACT. Project request on 2026-12-20, including 34 y, male, 71 in, 185 lb, 12 percent fat, long legs and 42 months, girl, 37.5 lb, normal height.
- E002 ARTIFACT. ../franken_textiles at 0d59d23517e514e0786c17c54927f451b5643658, crates/ftx-body/src/{model,fit,data,kinematics,drape,lib}.rs and tools/body-model/PIN.md.
- E003 EXECUTION. shasum -a 256 on the default cached anny-0.6.1-default.ftxbody produced 8f0bb151ba19975437147d239b7ff237642a7fa63659a6fac49fa23c299a0915.
- E004 ARTIFACT. ../frankensim at d43dc76bf652a81dfe1cee9a5ff84656b3aa629b, crates/fs-biomech/src, tools/{finger_contact,cello_performer}.rs and crates/fs-kitchen.
- E005 ARTIFACT. ../franken_threed at bbb5ab771c575a3768bf9c10ec17d38e1ca85699, Cargo.toml and crates/{f3d-core,f3d-math,f3d-runtime}.
- E006 ARTIFACT. ../sculta at bdf85539a2b458ba50e2acd92ec8a15d3bbc048b, SKILL.md and target/release/sculta eval --help.
- E007 UNKNOWN. Calibration, anatomical correspondence, real-world injury response and acceptable performance have no project measurements at intake.
- E008 EXECUTION. Reading the 24-byte preamble and JSON header of E003 as documented in E002 data.rs gives 13,718 vertices, 27,420 faces, 163 bones, nine influence slots and 256 local changes. Both measure-upperleg-height-incr and measure-lowerleg-height-incr exist.
- E009 EXECUTION. git ls-tree -r --name-only at E004 returned no files under crates/fs-kitchen. The kitchen application is apps/kitchen-lab and its engine-kitchen/src/lib.rs.
- E010 EXTERNAL_SOURCE. WHO Child Growth Standards height-for-age 2–5 years, girls, M at month 42 is 99.0448 cm. https://cdn.who.int/media/docs/default-source/child-growth/child-growth-standards/indicators/length-height-for-age/hfa_girls_2_5_zscores.pdf

## Directly Observed Facts

The new directory began empty. The textile model exposes shape and pose interfaces. The simulation crate exposes airway, digit, pulp and respiration modules.

## Executions and Reproductions

E003 matched the size-specific hash in E002. Sculta reports 0.4.8-dev. No FrankenPeople binary existed at intake.

## Owner Facts, Values, and Authorities

E001 puts anatomical realism, physically limited poses, fast generation and use by agents at the center. The owner specified the license by reference.

## Known Limitations and Negative Evidence

A table of motion or damage validation results was not supplied. Inputs do not include a scan or tissue measurements.

## Assumptions Requiring Validation

Compatibility between rigs, boundaries, units and the availability of external model data must each be checked.

## Pivotal Unknowns

What can be derived from a fitted mesh? Which local mechanics can be reused and how far do they constrain the representation?

## Source Access

Inspect local sources read-only. Keep model data outside Git. Preserve peers' changes.
