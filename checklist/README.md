# Function checklist

`functions.tsv` has one row per callable in the pinned `game/scripts/`
tree, including callbacks and bundled libraries. Lines are one-based and
the start column uses Acorn's zero-based UTF-16 offset within the line.
A blank `original_name` marks an anonymous function.

| Column | Meaning |
| --- | --- |
| `source_file`, `start_line`, `start_column`, `end_line` | Location in the original HTML5 source |
| `original_name` | Identifier at the declaration, assignment or method |
| `rust_name` | Rust name from `names/map.jsonl` (functions of `frame2.js`), empty when unnamed |
| `named` | Evidence for the reviewed mapping |
| `translated` | Rust function path when every source line is accounted for and its doc comment cites `Original: <original name>, <file>:<start>–<end>` |
| `reviewed` | Reference to the review of the full function |
| `function_checked` | Reference to a passing function-level differential check |
| `fuzz_checked` | Reference to a passing fuzz check and coverage showing execution |
| `dead_candidate` | Evidence that the function may be unreachable, pending review |

Blank cells mean the corresponding evidence has yet to be entered.
Store status evidence in one file per function,
`status/<script-relative file>/<start line>-<start column>.json`, holding
the filled columns only. Use a short description or evidence reference in
each populated cell. `node tools/inventory/status.ts frame2.js:5443
translated=<Rust path>` writes one (an empty value clears a column), and
`node tools/inventory/split.ts --write` puts every file in its canonical
form; CI checks both. One file per function keeps two people who work on
different functions from changing the same lines. The Rust name and
`named` come from `names/map.jsonl` unless the status file sets `named`;
see [AGENTS.md](../AGENTS.md#names).
V8 observation alone does not establish translation or fuzz coverage.

From the repository root, install dependencies with `npm ci --ignore-scripts`
and run the following commands.

```sh
node tools/inventory/generate.ts
mkdir -p target
node tools/inventory/checklist.ts > target/functions.tsv
cmp checklist/functions.tsv target/functions.tsv
node tools/inventory/check.ts
```

The first command needs the pinned `game/` and `flash/` trees. CI can compare
the TSV from the committed inventory snapshot when those trees are unavailable.
After a deliberate update, use `node tools/inventory/generate.ts --write`
to refresh that snapshot and `node tools/inventory/checklist.ts --write`
to refresh the TSV. Review both diffs together.

## Milestones and progress

`milestones.json` lists, per milestone, the checklist rows (`<script>:<start line>`) it needs
and any manual items. `node tools/inventory/progress.ts --write` turns it, this checklist and
the Rust `Original:` citations into [docs/progress.md](../docs/progress.md), and records the
game's script lengths in `script-lines.json` so the page can be checked without `game/`.
