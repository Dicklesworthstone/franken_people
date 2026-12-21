# Model data and attribution

The repository license covers original software. The following data keeps its own terms.
The native executable embeds the four packs. Wasm callers supply the atlas separately.
Neither path needs Python, network access, a garment project or a cache of personal scans.

## Source register

| File | Source | Changes and use |
|---|---|---|
| `default.fpbasis` | [Anny 0.6.1](https://github.com/naver/anny#license) default data and [MPFB](https://github.com/makehumancommunity/mpfb2) assets, [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | Default triangulated topology, attached vertices, 72 shape and joint anchors, 12 paired local changes, named hierarchy, waist loop and nine sorted weights. Positions use signed ticks of 0.05 mm. Runtime evaluation is original Rust. |
| `features.fpstyle` | [MakeHuman system assets, CC0 selection](https://static.makehumancommunity.org/assets/assetpacks/makehuman_system_assets.html) | Six hair, brow and eyelash assets, triangulated for rendering. Retains source texture bytes. Remaps omitted helper anchors to nearby vertices with rest offsets per the [attachment format](https://github.com/makehumancommunity/mpfb2/blob/master/docs/entities/clothes/mhclo.md). |
| `palette.fpmasks` | MPFB base mesh and masks distributed with the same Anny release under `data/mpfb2/LICENSE.md` (CC0) | Six scalar channels at each retained vertex, sampled from lips, mouth, eyelids, ears, fingernails and face. The practice suit, palette and shading are applied by FrankenPeople. |
| `bodyparts3d.fpatlas` | [BodyParts3D 4.0, IS-A, 99% reduction archive](https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/README_e.html), [current archive terms](https://dbarchive.biosciencedbc.jp/update_histories/180) | Quantized at 1/32 mm, delta coded and compressed. Source normals discarded. Includes stable mesh identifiers and a group table. Fitted exports also transform coordinates, bind to a rig and add materials. |

**BodyParts3D, © The Database Center for Life Science licensed under CC Attribution 4.0 International**

[Source and data description](https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST/README_e.html) · [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)

Retain that credit, the source, the license and an indication of modifications with any derived atlas geometry. The OBJ header and GLB asset metadata carry it. Downstream converters can strip metadata. Include the credit with redistributions such as rendered views and Sculta studies too. The source organizations have not endorsed FrankenPeople. No other geometry in this package relies on a research-only body license. The Anny Python implementation is a build tool under its [own terms](https://github.com/naver/anny#license).

The atlas contains **2,234 mesh elements** with 4,209,773 vertices, 6,681,030 triangles and 2,905 groups. A group can overlap another. A split muscle, a complete bone and a vessel may each be one element. Counts are mesh counts. Seventeen source elements lack their own usable name and carry an inferred group label. Look for `group_label` in anatomy queries. The layer index is an engineering classification for selection.

Preserve the distinction between the native adult reference and **approximate registration**. The latter can put anatomy outside the skin or in the wrong compartment. The child transfer lacks pediatric anatomical evidence. The procedural knee additions in [the Sculta study](../studies/knee.sculta) are separate from all source elements.

## Rebuild into a new directory

An ordinary build uses the checked-in packs. To regenerate, use a fresh directory and the pinned sources. The reference conversion used Python 3.13 with Anny 0.6.1, NumPy 2.5.5 and PyTorch 2.16.0. The atlas conversion used NumPy 2.5.4 with zlib 1.2.12. A different compressor or JPEG decoder can change bytes. Examine a mismatch before admitting a replacement. The scripts create files exclusively.

```bash
dir=$(mktemp -d)
python3.13 -m venv "$dir/env"
py="$dir/env/bin/python"
"$py" -m pip install anny==0.6.1 numpy==2.5.5 torch==2.16.0
"$py" tools/build_basis.py "$dir/default.fpbasis" --cache "$dir/cache"
curl -fL https://files.makehumancommunity.org/asset_packs/makehuman_system_assets/makehuman_system_assets_cc0.zip -o "$dir/cc0.zip"
"$py" tools/build_features.py "$dir/cc0.zip" "$dir/features.fpstyle" --cache "$dir/cache" --vertex-map "$dir/map.json"
mpfb=$("$py" -c 'from pathlib import Path; import anny; print(Path(anny.__file__).parent/"data/mpfb2")')
node tools/build_palette.mjs "$mpfb" "$dir/map.json" "$dir/palette.fpmasks"

src=https://dbarchive.biosciencedbc.jp/data/bodyparts3d/LATEST
curl -fL "$src/isa_element_parts.txt" -o "$dir/isa_element_parts.txt"
curl -fL "$src/isa_BP3D_4.0_obj_99.zip" -o "$dir/isa_BP3D_4.0_obj_99.zip"
"$py" tools/build_atlas.py "$dir" "$dir/bodyparts3d.fpatlas"
(cd "$dir" && shasum -a 256 *.fp*)
```

The palette converter uses the `ffmpeg` command. The MakeHuman and BodyParts3D converters check the input file hashes before reading their archives. The Anny converter checks the installed version, topology and index domains. The canonical output hashes are also independent admission checks in Rust.

```text
b6a7eef32671eff89891a74225a92a8351c3e0c0349d968e336c6ae2c4771293  bodyparts3d.fpatlas
b9d54fd41b1b6f5faab18d7c4977cfc844e85a06d071db5e57628dd5feb83514  default.fpbasis
83717fc5def983b778498855f178f96709895fa3a3e219f3f668a6f2fd80c1b3  features.fpstyle
09e4f665140805b3e2a044adc84f0342bba3f3eef38ea6181bfaf2d8480cdffd  palette.fpmasks
```
