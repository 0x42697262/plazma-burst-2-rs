# Contributing

This is a private repository shared with trusted contributors. Never publish a build, and never
commit game files, captures or recordings (see [What never to commit](#what-never-to-commit)).

## 1. Set up once

```sh
sh tools/setup.sh
. ~/.cache/pb2rs/env.sh
```

`tools/setup.sh` checks each tool and installs what it can without root: the Rust toolchain of
`rust-toolchain.toml` with `wasm32-wasip1`, the npm packages, the pinned game (`tools/fetch_game`,
or a copy of another checkout's `game/` given as `PB2_GAME`), the Flash 1.59 decompile (with
Java 21 it runs JPEXS FFDec itself, or set `FLASH_SCRIPTS`), Chrome for Testing 156.0.8078.4
headless shell (`PB2_CHROMIUM`), wasmtime 51.0.0 and the loopback TLS certificate of the oracle.
Downloads go to `~/.cache/pb2rs` (about 400 MB). What needs you (Node 26, rustup, system
packages) is listed at the end with the command to run. It ends with a smoke check: the replays
of `crates/game/tests/replay.rs` and one oracle capture of `maps/test/floor.xml`. Run it again at
any time; it only does what is missing. The first run takes about 30 minutes, most of it the
Rust build.

**Windows:** use WSL2 with Ubuntu, keep the checkout in the Linux file system (`~/`, not
`/mnt/c`) and run the same commands there. The oracle needs Linux x86_64; native Windows can
build and run `cargo test` only.

## 2. The method in short

The rules that bind are in [AGENTS.md](AGENTS.md), [docs/style.md](docs/style.md) and
[docs/principles.md](docs/principles.md). The core:

- **The obfuscated HTML5 code in `game/scripts/` is the only source of truth.** `flash/` helps
  name and understand it. Docs are not a specification.
- **Translate statement by statement.** One original function becomes one Rust function with the
  same statement order, every branch and every call, including code that looks dead.
- **Cite every line, in the mapping.** The Rust names nothing of the original (no obfuscated
  name, no script, no line): `mapping/v1769098419/rust/<file>.json` says which original lines
  each Rust item translates (see [mapping/README.md](mapping/README.md)).
  `node tools/inventory/gaps.ts` fails on any line of a translated function that no citation
  covers, unless the item's `incomplete` list declares it; its doc comment then says in words,
  under `# Incomplete`, what is left out.
- **Never fit.** No value, branch or order is chosen to make a replay pass. A mismatch means the
  translation or the evidence is wrong: find which.
- **Replay against the oracle.** Chrome runs the original game and records the inputs and outputs
  of a function; the Rust replay must match them bit for bit.
- The style rules CI enforces: no single-letter names, no `//` comments (doc comments only), no
  `as` casts, no panics, no value `if` inside an expression, absolute `crate::` paths, every
  number in a named constant.

## 3. Pick a function

- [docs/progress.md](docs/progress.md) shows the milestones and what each still needs.
- `node tools/inventory/first-functions.ts` lists small untranslated functions, best first:
  those whose callees are done, that translated code already calls, and that run in a game tick.
  `--script frame2.js`, `--lines 30` and `--count 15` narrow it.
- Say which function you take before you start, so two people do not translate the same one.

## 4. Translate one function, end to end

The worked example is `math_abs` (`frame2.js:5443–5448`): see `crates/game/src/physics.rs`,
`crates/game/tests/replay.rs` (`replay_math_abs`) and `checklist/status/frame2.js/5443-0.json`.

1. Read the original with names: `node tools/naming/show.ts 5443`. Names come from
   `names/map.jsonl` ([docs/names.md](docs/names.md) lists them with where each lives in Rust).
2. Put the Rust function in the module of the thing it works on. A new module gets a
   `pub mod <name>;` in `crates/game/src/lib.rs`; `node tools/inventory/split.ts --write` sorts it.
3. Translate it statement by statement, with a doc comment that says what it does, and cite it:
   `node tools/mapping/check.ts cite crates/game/src/physics.rs math_abs "`$сTpНО`, game/scripts/frame2.js:5443–5448"`.
   A name the map lacks goes in `names/manual/<kind>/<Rust name>.json` with its evidence (copy a
   file there); then `node tools/naming/propose.ts --write`.
4. Test it: a unit test in `crates/game/tests/<module>.rs` for each branch, and a replay of the
   oracle's samples (section 5). A replay passes as skipped where no fixture or capture holds
   its samples: its reader asks `evidence::is_missing` and its "no samples" assertion reads
   `assert!(count > 0 || evidence::skipped(), …)` (`tools/oracle/evidence.test.ts` checks it).
5. Record the evidence:
   `node tools/inventory/status.ts frame2.js:5443 translated=crates/game/src/physics.rs::math_abs`,
   and once the replay passes, `function_checked="replay_math_abs (22 snapshots)"`.
6. Regenerate the generated files: `sh tools/regenerate.sh`.
7. Run the fast gate `sh tools/check.sh` (section 6) and commit (section 7).

## 5. Capture evidence

The oracle is described in [tools/oracle/README.md](tools/oracle/README.md); the test maps and
their scenes in [maps/test/README.md](maps/test/README.md). In short:

- A capture samples a function's globals and arguments at entry and exit while Chrome plays a
  test map or a campaign level, for example
  `sh tools/oracle/player-capture.sh "$PWD/target/scenes-player" 20 full`.
- `tools/oracle/replay-values.ts <frame2.js line>` turns the samples of a line into JSON for the
  Rust replay; the capture folders it reads for each line are listed there.
- Captures stay under `target/`. Check `df -h .` before a batch: they are large.
- A small, committed fixture under `crates/game/tests/fixtures/` keeps a replay running in CI;
  see its [README](crates/game/tests/fixtures/README.md).

## 6. Run the checks

```sh
. ~/.cache/pb2rs/env.sh
sh tools/check.sh   # before each commit
sh tools/ci.sh      # at the end of a session
```

`tools/check.sh` is the fast gate: formatting, `cargo xtask lint`, clippy and the tests (replays
included) of the Cargo packages changed since `HEAD` and of the packages that depend on them,
the Node tests whose files or imports changed (`tools/check/changed.ts` picks them), and the
checks that the generated files are current. A change that touches no crate takes seconds; one
in `crates/game` runs its replays.

`tools/ci.sh` is the full gate. It checks formatting, clippy, the style lints (`cargo xtask lint`), the Node tests, the split
layout, the names map, the generated pages, the checklist and the gap check, then runs the tests
natively (with `cargo nextest` when it is installed: the test binaries run side by side, 8.7
minutes instead of 13 here) and on WASI. Without `game/`, `flash/` or local captures it skips
what needs them and lists the skipped replays at the end; the committed fixtures always run.
The GitHub workflow (`.github/workflows/verify.yml`) runs it on every push, without the game.
Run it, and the ignored replays of what you changed, before the last commit of a session.

Wait on a long run itself: run it in the foreground under `timeout`, or `wait` on its process id.
Never poll with `sleep` loops. Run at most two oracle captures at once (four side by side closed
Chrome on a 30 GB host, [tools/oracle/README.md](tools/oracle/README.md)).

## 7. Commit

- One logical change per commit, with a plain message and no co-author lines. Regenerate the
  generated files in the same commit, and run `sh tools/check.sh` first.
- Evidence and names live in one file per function or name (`checklist/status/`,
  `names/manual/`), so parallel work rarely conflicts. On a conflict in a generated file
  (`checklist/functions.tsv`, `docs/progress.md`, `docs/names.md`, `names/map.jsonl`,
  `names/proposals.jsonl`), take either side and run `sh tools/regenerate.sh`.
- `tools/oracle/replay-values.ts` and `tools/oracle/physics-scope.ts` are still shared: keep
  edits there small and rebase often.

## What never to commit

`game/`, `flash/` (the game's media are committed only as `assets/`, built by
`node tools/assets/convert.ts --write`), `node_modules/`, anything under `target/` (captures, certificates, browsers),
recordings (`.pb2ml`), players' maps, settings and credentials. `.gitignore` covers most of them;
check `git status` before each commit.
