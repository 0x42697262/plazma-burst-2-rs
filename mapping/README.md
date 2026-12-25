# Mapping to the original

The Rust sources name nothing of the original game: no obfuscated identifier, no script or
Flash file, no original line. What each Rust item translates lives here, per game build, so a
new build of the game changes this folder and not the code.

`mapping/<build>/` (the build of `tools/oracle/build.json`, now `v1769098419`):

| File | What it holds |
|---|---|
| `manifest.json` | The build, the SHA-256 of every game script and the Flash decompile the mapping was made against |
| `rust/<Rust file without .rs>.json` | Per documented item of that Rust file (`Type::method`, `Enum::Variant`, `NAME`, `""` for the file's `//!`): `original`, the game lines it translates (`file`, `lines`, and what they are in `description`, such as ``block in `$0Мpеol` ``); `flash`, its Flash name and place; `incomplete`, the lines its `# Incomplete` section leaves out; `notes`, its doc paragraphs as they read when they still cited the original |
| `names.json` | The readable name of every obfuscated identifier the sources mention, with where the name comes from (`names/map.jsonl`, `game/_strings.js` values, the Rust prose and items, the test harnesses, or a name given by hand) |
| `manual-names.json` | The names given by hand, each with the line of the game that declares or first uses the identifier |

Tools read it through `tools/mapping/mapping.ts`: `tools/inventory/gaps.ts`, `progress.ts`,
`first-functions.ts`, `tools/naming/document.ts` and the tuning check of `cargo xtask lint`.

- Cite a translation: `node tools/mapping/check.ts cite <file.rs> <item> "<what>, game/scripts/<file>:<start>–<end>"`.
- `node tools/mapping/check.ts` (run by `tools/check.sh` and `tools/ci.sh`) fails when a mapped
  item no longer has a doc comment in its file: rename or move its entry with the item.
- `node tools/mapping/migrate.ts` moved the `Original:` and `Flash:` doc lines and the
  references in the prose here, once; run again it changes nothing.
