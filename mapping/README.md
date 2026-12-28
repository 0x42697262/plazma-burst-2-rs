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
| `texts.json` | The source texts of the game's own functions a map can turn into text (`String(level_variables.toString)` gives the function the game puts in place of `Object.prototype.toString`), each with its file and lines; the build script of `pb2_game` writes each as a constant of `pb2_game::original_names` |
| `manual-names.json` | The names given by hand, each with the line of the game that declares or first uses the identifier |
| `places.json` | Each line of the game's scripts the oracle tools name (the breakpoints, block bounds and callees of `tools/oracle/physics-scope.ts`, the loader's checkpoints and callees of `load-map.ts`, the line lists and random call sites of `replay-values.ts`, the roots `function-samples.ts` records draws for), by a stable name; the sample roots are in `roots.json` |
| `sites.json` | Each place of the original the Rust code names by a stable `Site` (`pb2_game::site::Site`): its script (by its name in `scripts.json`), line, the Rust file that names it and what it is; and the first line of each case label of the trigger runner's `switch` (`cases`, the variants `Case<label>`) |

The build script of `pb2_game` (`crates/game/build/`) reads it too: where the text of an
identifier of the build is behavior, it writes that identifier from `names.json` into
`OUT_DIR` (`pb2_game::original_names`), so the binary keys an object as the original does
while the Rust sources name nothing of it. `crates/game/build/names.rs` lists them:

| Constant | Readable name | Why the text is behavior | Test |
|---|---|---|---|
| `TAG_KEY` | `tag_key` | The XML reader keys an element's tag name by it: an attribute of that name replaces the tag name, `attributes()` lists it first (the loader's `b` gets `"#"` and it), and an attribute named `tag_key` is one more attribute | `crates/game/tests/map_xml.rs`, `names_table.rs` (`the_generated_tag_key_is_the_tables_identifier`), `replay_map_xml` compares the captured keys as they are |

Checked and not behavior in the translated code (every `for in`, `hasOwnProperty`, `in`,
`Object.assign`, `toString`, `.stack`, `.message`, computed key and string that holds an
identifier of the game in the cited lines): the skin JSON's `alive_total` and
`dead_total` (written after its only `for in`, read only by name; `SkinProperties` keeps them
apart, `skin_keys_named_like_the_sums_stay_apart`), the voices table (quoted keys, `hasOwnProperty` before each read), the sprite sheets'
`recognized_parts` and the gun class scripts (keyed by string constants), the level variables
(a plain `{}` that gets only the map's keys), the stack tests (they look for `at <anonymous>:`
only) and the anti-tamper hashes (`var_change_cache` hashes values, not names). The error texts
that hold identifiers (`error.message` of a `TypeError`, `TrackNaNProperty`'s message) and the
source text of the reader's `attributes` method are not produced: the Rust stops
(`LoadError::Unrepresentable`) or hands the display only where the error was. A key bind's
name that `Object.prototype` gives would key the bind by the source text of a method, which
holds identifiers where the game replaced `toString`: the action stops
(`tests/trigger_variables.rs`, `key_names_of_the_object_prototype_stop`). The lists that
name properties by their identifier as text (the sight atoms, the character's appearance
parts, the tracked NaN properties, the getters `setGetterSetter` defines) only pick a
field of an object no map can add a key to, and the gun class scripts' text is compiled,
not read. Not translated: the settings' `eval` of a global's name and the error that names
it.

It writes the `Site` enum from `sites.json` and `scripts.json` too: a site's script, path and
line are `Site::script`, `Site::file` and `Site::line`, and `Display` gives `<file>:<line>`, which
the desktop app's "stopped at" line and the tests' messages show. `node tools/mapping/sites.ts`
(run by `node tools/mapping/check.ts`) fails where a site is named by no Rust file or a named
site is missing; `node tools/mapping/sites.ts add <Name> <script>:<line> <file.rs> "<what>"` adds
one and `node tools/mapping/sites.ts where <Name>` prints its place. A new build maps each site
name onto its new line; the Rust code does not change.

Tools read it through `tools/mapping/mapping.ts`: `tools/inventory/gaps.ts`, `progress.ts`,
`first-functions.ts`, `tools/naming/document.ts` and the tuning check of `cargo xtask lint`.

- Cite a translation: `node tools/mapping/check.ts cite <file.rs> <item> "<what>, game/scripts/<file>:<start>–<end>"`.
- `node tools/mapping/check.ts` (run by `tools/check.sh` and `tools/ci.sh`) fails when a mapped
  item no longer has a doc comment in its file: rename or move its entry with the item.
- `node tools/mapping/migrate.ts` moved the `Original:` and `Flash:` doc lines and the
  references in the prose here, once; run again it changes nothing.

## A new build of the game

`mapping/<build>/roots.json` names the sample roots the replays read (`effect`,
`exec_trigger`, `control_bot`, …); `tools/oracle/replay-values.ts` takes those names and finds
their lines here, and `scripts.json` gives the stable names the Rust code uses for the game's
scripts (`game`, `triggers`, `level_start`, …). `places.json` names every other line the
oracle tools use; they ask for it by name (`tools/mapping/places.ts` `place("update_death.after")`,
a number for `frame2.js`, `placeOf` gives `<script>:<line>` for another script), so their tables
hold no line. `node tools/mapping/places.ts` checks the table and `node tools/mapping/places.ts
name <script>:<line> …` proposes a name for a new line: the function declared there, else the
Rust item whose citation starts (or ends, `.end`) there, else `<item>.<k>`.

`node tools/mapping/new-build.ts <new game folder> <build name>` maps another build of the game
onto this one: it reads every top-level function of both with its signature (the `$` names, the
properties and the strings, which a minifier keeps; a string constant reads as its text), pairs
them by name, then by signature, and writes `mapping/<build name>/` with `manifest.json`,
`functions.json` (each pair, where the new function is and whether its body is the same, moved
or changed), `names.json` (the readable names carried over through the paired functions),
`roots.json` (each sample root in the new build) and `report.md` (what changed, what is gone,
what is new). It reads the new build where it is and copies none of it.

Run on the Sad Burst 2 builds (`game.sadburst/gamelogic`, build 20261030020533, and
`game.sadburst-erich5/gamelogic`, 20261108195354; minified, the global names kept) it pairs 334
of the 336 top-level functions of v1769098419 in each; it flags the trigger runner (the root
`exec_trigger`) and the lobby's `MPLobby` function as gone, and 217 and 205 bodies as changed.
