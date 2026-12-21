# Which body should each solver use?

> Historical design review. The [current plan](COMPREHENSIVE_PLAN_FOR_THE_DESIGN_OF_FRANKENPEOPLE.md) supersedes its asset choices and qualification results. All geometry now starts in original Sculta constructions.

Use one fitted rest body and bind its derived representations explicitly (C009).
A change to leg length moves the skin and its joint frames together (C003).
Recompute the bind transforms before generating a motion, a contact site or a garment export.
Preserve local segment offsets, units, time and solver state with the mechanical representation.

## What the two requests establish

The textile fitter has leg controls in its free variables.
Two wearers with identical age, sex, mass and stature give it identical observations even if one asks for longer legs.
A length observation, such as knee height, could distinguish them.
An explicit shape prior can serve an artist while measured evidence is absent (C001).
The child request requires a numerical height policy for the measurement reader (C002).
Record whether the value was supplied or inferred.

## Three tests of the representation

1. **Can one skin stand in for every contact?** The textile helper caps the wrists and ankles (C005).
   This rules out deriving fingertip pressure from that proxy alone.
   A middle-link bearing even has a different Jacobian from a fingertip contact (C007).
2. **Does an accepted pose imply a feasible motion?** The textile validator accepts both signs of a 170° knee rotation (C004).
   Add explicit joint policies and qualify dynamics separately.
   The digit solver also reads pad history (C006). A pose-only replay loses that information.
3. **Can a load threshold certify injury?** Full compression can take a layered pad outside its mathematical domain (C008).
   An undefined force cannot label an injury. Preserve loss of validity and require separate response evidence.

## Decision and limits

Adopt the mapped approach for the first release. Reopen it if round-trip poses or held-out contact observations diverge.
A future unified volumetric model may replace components when it reproduces those measurements and supplies the missing tissue evidence.
No incompatible factual findings survived independent source review.
The nine audited records concern source semantics, asset structure and a conditional design choice.
They establish no runtime performance, physical accuracy, medical prediction or cross-model consensus.
The exact evidence, checked alternatives and corrected statements are in MOR_CASE.md and MOR_CLAIMS.jsonl.
