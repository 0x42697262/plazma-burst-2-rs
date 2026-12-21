# Working on this repository

## Method

- The obfuscated HTML5 code in `game/scripts/` is the only source of truth. The Flash
  decompile in `flash/` helps name and understand it. Docs are not a specification.
- Translate, never fit. Each original function becomes one Rust function with the same
  statement order, every branch and every call, including code that looks dead. Mark
  dead code in the [checklist](checklist/README.md) as `dead_candidate`; never drop it.
- Rust contains no obfuscated identifier. Names come from `names/map.jsonl`; see
  [docs/names.md](docs/names.md) for the mapping. A function's doc comment cites
  `Original: <obfuscated name>, game/scripts/<file>:<start>–<end>`.
- Recordings, fuzzing and function-level checks are evidence. The checklist is the
  definition of done.

## Names

- `node tools/naming/propose.ts --write` regenerates `names/proposals.jsonl` and
  `names/map.jsonl` from `game/` and `flash/` by structural alignment: functions pair by
  statement shapes, identifiers pair inside statements of equal shape. Rows are accepted
  automatically only with at least two agreeing votes and an 80% share.
- Add names the alignment cannot give (HTML5-only code, single-letter Flash names, split
  votes) to `names/manual.jsonl`, each with evidence: the lines that show what it is.
  Leave a name out rather than guess. Locals are named in the Rust function itself.
- `node tools/naming/document.ts --write` regenerates `docs/names.md`;
  `node tools/inventory/checklist.ts --write` copies function names into the checklist.
- `node tools/naming/show.ts <frame2.js line>` prints one original function with the
  name of each obfuscated identifier under its line, for reading while translating.
  It writes nothing.

## Rules

- Follow [engineering principles](docs/principles.md) and [code style](docs/style.md).
  Use doc comments, absolute Rust module paths and descriptive names. Avoid value
  `if` inside expressions, magic values, `as` casts and panics. Keep features behind
  flags and simulation deterministic. Never execute received code or use `eval`.
- Cite the original file and line range in doc comments for ported functions
  and constants. Use the HTML5 source to verify behavior and Flash as a naming
  reference. Record source coverage and replay results as evidence for the
  [function checklist](checklist/README.md).
- The observer still reads its identifiers from
  [tools/oracle/names.json](tools/oracle/names.json); it agrees with `names/map.jsonl`
  except for older readable aliases (`lite`, `rate`). The source snapshot and generated
  function checklist are documented in [checklist/README.md](checklist/README.md).
- Read local `game/` and `flash/` without editing them. Serve the exact original
  bytes during observations. Check `df -h .` before a capture batch. Keep game
  sources, browser binaries, `target/`, settings, credentials and real-map
  traces out of commits. Never print secrets.
- Use TypeScript run by Node with package imports, descriptive identifiers,
  explicit branches, bounded outbound calls and `node --test`.
- Commit only when asked. Make one commit per logical change with a plain
  message and no co-author trailers. Leave remotes alone unless instructed.
- Run `sh tools/ci.sh` for workspace verification and the checklist comparison.
  With the pinned source trees available, `node tools/inventory/generate.ts`
  checks the inventory snapshot against source. Use
  `cargo doc --workspace --document-private-items --open` for crate documentation.
