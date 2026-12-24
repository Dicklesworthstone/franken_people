# Follow a point on the skin

A fixed point in space can be nearest the index finger in one frame and
the middle finger in the next. Use `probe` for that spatial question.
To stay with the same skin, acquire a site once with `people sites` and
replay its three weights on the same ordered triangle.

## Try it on a fingertip

From the project root, put `people` and `jq` on the path. Start with a fresh
`out/try-sites` directory. The first query uses the recorded adult starting
pose for the finger curl. Distances are in metres. The coordinate
frame is right handed, with +X to the person's left, −Y forward and +Z up.

```bash
pose="$PWD/crates/franken-people/tests/finger-curl-start.json"
mkdir -p out
mkdir out/try-sites && cd out/try-sites || exit 1
people sites --example adult --pose-file "$pose" \
  --json --sites - <<'JSON' >acquired.json
{
  "target": "person",
  "sites": [{
    "name": "tip",
    "address": {
      "kind": "capture",
      "point_m": [0.32149080, -0.11334211, 0.68824811],
      "uncertainty_m": 0.0001
    }
  }]
}
JSON
jq '.data.sites[0] | {name, capture, mapping: .trace.mapping}' acquired.json
jq '{target: "person", sites: [.data.sites[] |
    {name, address: {kind: "saved", site: .trace.site}}]}' acquired.json >saved.json
people sites --example adult --sites saved.json --motion walk --seconds 1 \
  --fps 8 --json >walk.json
jq '.data.sites[0].trace.samples[] | [.time_s, .source.point_m,
    .source.motion.material_m_s, .error.distance_m]' walk.json
```

The sample lands on the left index fingernail. Inspect `capture.distance_m`
and `capture.alternatives` before keeping a site. The search runs on the
first sample only. A radius *r* can change each of two distances by
*r*, so a triangle up to *2r* farther away can compete. The first triangle
in index order wins a numerical tie. A missing uncertainty stays unknown.
Even with no radius, ties remain visible. The radius describes the
observation. Two observations with the same fit, triangle and weights
share a material address even when their uncertainty differs.

The reverse lookup takes a complete published mapping, including the
original triangle and weights. Keep the same target and the same fit.

```bash
jq -e 'select(.data.sites[0].trace.mapping.coverage == "mapped") |
    {target: "person", sites: [.data.sites[0] |
    {name, address: {kind: "inverse", mapping: .trace.mapping}}]}' walk.json >inverse.json
people sites --example adult --preset stand --sites inverse.json --json >returned.json
jq -s -e '.[0].data.sites[0].trace.site == .[1].data.sites[0].trace.site' \
  acquired.json returned.json
```

Keep the full precision of the numbers. Rounding a saved weight or
substituting another mesh can invalidate the point even if the two patches
meet. A new fit needs a new acquisition. The command refuses inconsistent
records before returning a load or any part of the batch.

## Read the result

The CLI returns `frankenpeople.sites/1` in `data.schema`. Rust callers use
[`Body::site_report`](../crates/franken-people/src/site/request.rs).
The WebAssembly methods `Model.sites(pose, request)`
and `Model.animate_sites(input, duration_s, fps, request)` take a JSON
request string and return the same report as a JSON string.

* `trace.site` identifies the model version, basis digest, ordered topology
  digest, fitted person, primitive, triangle, vertex IDs and barycentric
  coordinates. Side and region come from the authored rest surface. An
  animation joint does not establish anatomical correspondence.
* `trace.mapping` gives the draw and coordinates on the requested target
  or an explicit reason for missing coverage. The map digest identifies
  the target and source. On a detailed person it also covers the portrait,
  cut edges and index streams. `other_owners` lists coincident child patches
  of a cut triangle. `neighbours` lists alternate source owners along an
  exact edge or at a vertex.
* `trace.samples` gives time, pose digest, source and projected triangles,
  point, oriented normal, tangents and the two principal stretches relative
  to the corresponding bind triangle. The pose digest identifies the actual
  sampled frame. Reacquiring a point on another platform can change the
  last bits. Use the saved address across platforms.
* `error` compares the two representations before GLB rounding. Distance
  is in metres and normal angle in radians. Each motion record includes
  the interval used for its velocity. Interior derivatives use the slopes
  on both sides weighted by the opposite interval. Endpoints use a single
  interval. A lone pose has no velocity or power estimate.
* `coverage` counts requested sites by region. A missing projection gives
  null projection and error, never a zero error.

| Target | Coverage |
| --- | --- |
| `collider` (default) | Posed inspection surface with its full influences |
| `full_weights` | Inspection GLB with all nine influence slots |
| `four_weights` | Surface GLB with four normalized influences |
| `person` | Retained body and nail patches of the joined export. A replaced head or unmapped collar has no correspondence. |
| `medium`, `light`, `clothing` | No published map. Source observations remain available. |

The Rust `Binding` keeps its owner until an explicit `change` records
a transfer or release. It rejects a changed fit or a backwards timestamp
without changing the active site. A spatial search cannot transfer history.

## Apply a load

Each entry under `sites` may include `loads`, indexed from sample zero.
For example, add this field to the saved tip before replaying the walk.

```json
{
  "loads": [{
    "sample": 2,
    "load": {
      "force_n": [3, -6, 4],
      "origin_m": [0.2, -0.1, 0.3],
      "offset": {
        "local_m": [0.002, -0.001, 0.004],
        "rate_m_s": [0, 0, 0.0002]
      },
      "query_weight_rates_s_inv": [-0.25, -0.5, 0.75]
    }
  }]
}
```

For a force **F**, each source vertex receives its weight times **F**.
The optional offset is expressed along the first edge, the normal crossed
with that tangent, and the oriented normal. Its rate uses those rotating
axes. The offset adds the free couple **r** × **F**. `moment_nm` includes
that couple and uses the supplied origin. `proxy_w` is the sum of vertex
power, couple power and the power from offset change. Sliding the query
changes its weights at rates that must sum to zero. `query_only_w` reports
that term separately. It contributes no work to a stationary surface.
Loads always refer to the source. They cannot certify contact on an
unsupported proxy or establish an injury outcome.

Supply 1 to 64 uniquely named sites, at most 8192 site samples in total,
and at most one load per site and sample in increasing order. The limit
on competing triangles is 16384 across the request.

## Check the exported bytes

Run the native study from the project root with Python and NumPy. The Node check also needs
the [Node WebAssembly bindings](build.md#webassembly). Each output directory must be new.

```bash
python3 -B scripts/study_sites.py target/release/people out/sites
python3 -B scripts/study_sites.py --verify out/sites
python3 -B -m unittest discover -s scripts -p test_sites.py
node scripts/check_site_binding.cjs out/js/fp_wasm.js out/sites out/sites-node
```

The study curls a finger, reaches, pinches and squats in 19 samples.
It decodes the saved GLBs, checks the [X, Z, −Y] conversion, and compares
the decoded and predicted patches separately from the discrepancy caused
by reducing influences. Inspect the unresolved list even when verification
succeeds. The crown is deliberately unmapped on the joined person. The
shoulder exercises influence reduction, and a second nearest-point query
after curling the finger is a deliberate failure control.
