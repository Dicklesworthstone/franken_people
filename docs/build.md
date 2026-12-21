# Building and verifying FrankenPeople

## Inputs

The runtime consumes only checked-in data packs. The optional [builders](../assets/README.md) can reproduce these from original sources without another project's cache. The native store requires no system SQLite installation. No asset download runs at build time.

Use the nightly in [rust-toolchain.toml](../rust-toolchain.toml), Cargo resolver 3 and the committed lockfile. Workspace code forbids unsafe Rust. This lint is a statement about our own crates. It makes no guarantee about third-party transitive dependencies. Path dependencies are outside Cargo's checksum pinning. The first implementation used the following source trees. Record the actual trees for later runs.

| Library | Sibling path | Git tree at the initial review |
|---|---|---|
| FrankenThreeD math | `../franken_threed/crates/f3d-math` | `b5319606d33855fc8998c53177b55f15d740f6c3` |
| FrankenThreeD core | `../franken_threed/crates/f3d-core` | `3f0b61dd91fe9ae775b02d2156f3b49218a5455f` |
| FrankenSim biomechanics | `../frankensim/crates/fs-biomech` | `bf739b4588cea3689a48fd5b75f3b6506200d7d5` |

A usable layout at initial review had FrankenThreeD `b05dfea92ebcfd0920a04bfef9703ae02a9b8ee3` and FrankenSim `5174d64017e6a62d4c613d5db89ea85bab3c3a74`. Those were local commits and neither was on GitHub on 2026-12-20. Keep their workspace manifests.

The workspace tests, Clippy with warnings denied, the release build and the Wasm build were also run against these public revisions. Use them to reproduce a build from GitHub alone.

| Repository | Public commit | Git trees |
|---|---|---|
| [FrankenThreeD](https://github.com/Dicklesworthstone/franken_threed) | `48a9e48c0d648da6a9b9cafa359ff938bfb678fb` | `f3d-math` `f781ee59d27e58b831b1f2a0795dfd23b43c4c2a`, `f3d-core` `a308f68ac25eaeab3c02894f12e1619c44cc2ede` |
| [FrankenSim](https://github.com/Dicklesworthstone/frankensim) | `6a5cb443dd503592e322c95e40697cf0634c5a4e` | `fs-biomech` `bf739b4588cea3689a48fd5b75f3b6506200d7d5`, the same as above |

`cargo fmt --all` reads every workspace member of both siblings, so it needs full checkouts. A sparse checkout is enough to build the command line tool.

Sculta `bdf85539a2b458ba50e2acd92ec8a15d3bbc048b` was used independently for the [knee study](../studies/README.md).

The command line uses clap for bounded arguments, Asupersync 0.7.0 for the current-thread runtime and request context, FrankenSQLite 0.6.0 for explicit local storage, and tempfile for same-directory publication without replacement. The synchronous model uses serde and serde_json with round-trip float parsing, sha2 for identity and asset integrity, miniz_oxide for bounded atlas inflation, and png for procedural material textures. The glTF test reader is a dev dependency. The browser binding uses wasm-bindgen 0.2.128.

## Native checks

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
target/release/people anatomy --example adult --layer bone,disc,tooth --overlay -o out/body.glb
node scripts/check_registration.mjs out/body.glb
```

Do not combine counts from different checkouts or treat an imported skin, a render, numerical verification or external validation as interchangeable.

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

Use the matching wasm-bindgen CLI. For browser modules substitute `--target web` and initialize the generated module. The database stays out of the Wasm dependency graph. Load the separate atlas explicitly if the application needs it. Only use the data packs with their [credits and provenance](../assets/README.md).
