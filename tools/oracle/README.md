# Chrome reference observer

Run from the workspace root with Node 26.7.0, npm, OpenSSL and Chrome for
Testing headless shell 156.0.8078.4 on Linux x86_64. Set PB2_CHROMIUM to
the absolute shell executable path. Set FLASH_SCRIPTS to the Flash 1.59
scripts directory. The TLS certificate is only for the loopback server.

```sh
npm ci --ignore-scripts
mkdir -p target
tools/fetch_game --flash "$FLASH_SCRIPTS"
node tools/oracle/names.ts
tools/fetch_campaign --check
openssl req -x509 -newkey rsa:2048 -nodes -subj /CN=localhost -days 2 \
  -keyout target/localhost.key -out target/localhost.crt
node --test tools/oracle/test.ts
df -h .
node tools/oracle/whole.ts target/first 20 full 24 fall
node tools/oracle/matrix.ts target/phase-a
node tools/oracle/matrix.ts target/repeat-a
node tools/oracle/compare.ts target/phase-a target/repeat-a > target/comparison.json
```

For an offline install add `--from "$PB2_GAME"` to fetch_game. Only the
559 pinned files are copied. A pre-existing game must verify. The Flash
timeline is checked before linking. Outputs must be new directories.

## What the full page measures

The server checks every file before serving the same bytes over local HTTPS.
External requests and sockets are blocked. A missing resource fails the
capture except for the optional CDN challenge and error-report endpoints
listed in the manifest. Service workers are disabled. The campaign cache
is already in the original. Verify all 42 cached values against the campaign files and manifest before sampling.

The observer uses an 800 by 600 viewport and CDP mouse events to enter a
local name, choose settings, then level 1 on Normal. Startup uses real time.
After capsule exit, fall starts immediately and the other movement sequences
wait for contact. The entry probe starts in the capsule. CDP virtual time
then advances in small budgets. Record measured milliseconds separately.
The game's own counter (main.js:100,114–131) increments after ENTER_FRAME
and expires after roughly 210 ticks. Reject a missing or skipped counter.
Never extend the counter. The only method wrapped is Math.random. The
wrapper calls the original once, keeps its result and immediate stack frame,
and returns the unchanged value. A bounded queue lives on the wrapper.
No game functions or global bindings are installed by the observer.

The matrix sends key transitions through CDP. Scene names describe intended
inputs. Check physical outcomes before counting coverage. The trace holds
a projection of the world and cannot initialize all actors in Rust. Keep
real-map observations in target. See [recording formats](formats.md).

## Replay committed archives

The 27 whole-game archives cover 20, 30 and 60 Hz in full and lite
physics. The earlier pinch clock schedule is a separate regression. The
archive tests need Rust and the committed files. The WASI command also
needs Wasmtime on PATH and the wasm32-wasip1 Rust target.

```sh
cargo test --locked -p pb2_sim --lib --all-features level::frozen
CARGO_TARGET_WASM32_WASIP1_RUNNER=wasmtime \
  cargo test --locked -p pb2_sim --lib --all-features --target wasm32-wasip1 level::frozen
```

The floor replay flips one expected bit in memory and verifies the first
differing tick and field. See the [fixture index](../../crates/sim/tests/fixtures/README.md).

## Repeat checks

The comparison command checks both 30-file matrices, including the map
digest, rate and quality, key schedule, consecutive counters, field count,
finite state, draw counts and draw coordinates in the pinned frame2.js.
It compares file hashes, elapsed intervals and ordered draw streams. A
different script or indirect random call needs a reviewed origin rule.

Set PB2_CAPTURE to the absolute path of either matrix. Run these from the
workspace root with Wasmtime available.

```sh
export PB2_CAPTURE="$PWD/target/phase-a"
cargo test -p pb2_sim --all-features --lib campaign_clocks -- --ignored --nocapture
CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime --dir=$PB2_CAPTURE::/data --env=PB2_CAPTURE=/data" \
  cargo test -p pb2_sim --all-features --lib --target wasm32-wasip1 campaign_clocks -- --ignored --nocapture
```

These tests seed the three clock values once, compare each tick and print
the first draw origin absent from the modeled audio branches. Substitute
`campaign_draw_coverage` for `campaign_clocks` to stop with an error at the
first unsupported origin. A successful timing test leaves movement unverified.

## Authored map repeats

After setup, use fresh output folders and the same map and input sequence.

```sh
node tools/oracle/whole.ts target/first-floor 60 full 8 entry floor
node tools/oracle/whole.ts target/second-floor 60 full 8 entry floor target/first-floor/entry.pb2trace
```

These runs pause Chrome virtual time before navigation. The observer drives
compositor frames explicitly because main.js:178–188,1260–1295 uses both
animation callbacks and timers. Menu budgets wait for pending fetches until
difficulty selection. Gameplay budgets use the selected period rounded up
to whole milliseconds. The trace records measured elapsed time separately.

Chrome starts with a fixed V8 seed for authored maps only. The observer
records actual results from the browser generator. Player initialization
draws at frame2.js:7317,7741–7743 (MainTimeline.as:9766,9878–9880).
A seed alone cannot establish repeatability. The second manifest compares
the initial projection and the trace after removing only draw values.
Counts, origins, inputs, timing and expected state still participate.
A mismatch fails the command. Authored runs use [schema 2](formats.md).

## Check the authored grid in Rust

Use a fresh capture directory. From the repository root run

```sh
export PB2_CAPTURE="$PWD/target/verified-b" PB2_MAPS="$PWD/maps/test"
mkdir "$PB2_CAPTURE"
for name in floor corridor wall ceiling edge corner
do
  node tools/oracle/whole.ts "$PB2_CAPTURE/$name" 60 full 8 entry "$name" || exit 1
done
cargo test -p pb2_sim --lib --all-features authored_grid -- --ignored
CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime --dir=$PB2_CAPTURE::/data --dir=$PB2_MAPS::/maps --env=PB2_CAPTURE=/data --env=PB2_MAPS=/maps" cargo test -p pb2_sim --lib --all-features --target wasm32-wasip1 authored_grid -- --ignored
```

The test compares counter-zero atom and constraint slots, saved spawn coordinates, grid dimensions, origin and the
ordered list of candidates at every grid cell. It does not step the player.

## Fall comparison

Use fresh directories for each capture.

```sh
export PB2_MAPS="$PWD/maps/test"
mkdir -p target/fall-b
for hz in 20 30 60
do
  for mode in full lite
  do
    export PB2_FALL="$PWD/target/fall-b/$hz-$mode"
    node tools/oracle/whole.ts "$PB2_FALL" "$hz" "$mode" 90 entry floor || exit 1
    cargo test -p pb2_sim --lib --all-features observed_fall -- --ignored || exit 1
    CARGO_TARGET_WASM32_WASIP1_RUNNER="wasmtime --dir=$PB2_MAPS::/maps --env=PB2_MAPS=/maps --dir=$PB2_FALL::/fall --env=PB2_FALL=/fall" cargo test -p pb2_sim --lib --all-features --target wasm32-wasip1 observed_fall -- --ignored || exit 1
  done
done
```

## Movement matrix

From the workspace root with the browser configured above, use a new
absolute directory under target. The replay also needs Wasmtime and the
wasm32-wasip1 Rust target. Use paths without spaces for the Cargo runner.

```sh
sh tools/oracle/matrix.sh capture "$PWD/target/matrix"
sh tools/oracle/matrix.sh replay "$PWD/target/matrix"
```

Each command visits 27 scenes at each rate and physics setting.
Capture stops on the first failure and preserves existing results.
Replay checks the schema, game and browser versions, scene, map bytes,
settings and tick counts before running each movement test on native
and WASI. The expected total is 324 passes. The Rust comparator checks the
[recorded projection](formats.md#authored-map-observation-schema-2).

Capture runs full and lite in parallel for one rate at a time. Each
setting has its own log. Failed browser attempts are retained with a
.failed-N suffix, with at most three attempts per scene. At 60 Hz the
corridor jump uses 120 inputs after settling. The performance counter
in game/scripts/main.js:114–131,850–855 disappears after both sample
counts exceed 210. Rebound uses a separate airborne start.

After checking the logs and replaying the new directory, pack the
[offline format](formats.md#frozen-schema-2-archives).

```sh
node tools/oracle/freeze.ts "$PWD/target/matrix" "$PWD/target/candidate"
diff -qr crates/sim/tests/fixtures/whole target/candidate
```

The packer requires a new destination. Review changed recordings and
their raw Chrome observations before replacing a checked-in archive.

## Static campaign inventory

With the same verified game, Flash scripts, local certificate and Chrome
setup, run from the repository root. Use a new destination for each run.

```sh
sh tools/oracle/campaign.sh "$PWD/target/campaign-static"
cargo run -p pb2_map_format --features campaign --bin campaign_inventory -- "$PWD/target/campaign-static" >target/inventory.md
cmp maps/campaign/inventory.md target/inventory.md
```

The observer supplies the unchanged packed bytes via the offline custom
map request. At dispatch zero it reads the loaded wall grid, spawn and
wall arrays, and passes the expanded map left by LoadMap to the game's
own XML reader. The inventory tool checks every tag in order. Omit the
directory argument to generate the table without starting Chrome.
Keep observations under target. This checks the loader, excluding story
selection, difficulty overrides and progression.

### Resume a coverage capture

`sh tools/oracle/matrix.sh resume "$PWD/target/matrix"` checks completed
captures before skipping them. Run it after the previous process exits.
The capture directory must exist. Failed attempts stay in separate
directories for inspection. The profiler must start before navigation
so functions compiled during startup retain V8 block information.
Compare every candidate .pb2 with the committed archive before accepting
the paired .coverage.gz. A different loaded clock can change the first
elapsed input, all later factors and even the draw sequence. Preserve
both captures and inspect the first difference before changing the harness.

For the keyboard subset, append `controls` to capture, resume or replay.
Freeze that subset by appending `aliases limp slow kinetic tap` to the freezer
command. These five scenes run 72 input ticks after settling. The aliases
sequence releases each key before the next press. The limp sequence
includes rightward input during the second hold. The kinetic scene has no
external target. The slow sequence toggles twice and then uses Page Up
and Page Down with movement between them.

### Startup repeatability

The final menu click temporarily switches to unrestricted virtual time. The authored
map POST runs through a local Playwright route on the host clock. Subscribe
to request completion before the click and wait for that specific response
before granting the first gameplay budget. Restore the network-aware
policy for authored gameplay only after that click and response finish.
Leaving unrestricted advancement enabled during play produced a 35 ms
elapsed interval for a 34 ms CDP budget on different ticks across runs.
The extra millisecond was present before beginFrame. Explicit compositor
timestamps alone did not remove it. Keep the original game bytes and
elapsed values intact.

With the prerequisites above, use a fresh absolute directory on a volume
with space. The following command runs each of the four previously drifting
settings twice. It stops on any capture failure, schema error or byte
difference and preserves both attempts for inspection.

```sh
scratch=$(mktemp -d)
sh tools/oracle/repeat.sh "$scratch/repeat"
```

This compares independent runs to each other. Also compare them with the
archived raw captures when available. Identical runs alone cannot detect
a consistent change in startup timing.

### Boot anchor

The game keeps its next logic dispatch time in `logicDeadline` (main.js:62).
The first loop call anchors it at `t - 1000` (main.js:145–146) and every
dispatch adds the rate interval to that epoch-sized double (148–149). The
anchor and the rounding of every addition stay in the value, so two boots that
anchor at different virtual times dispatch at different points of a later
1 ms poll even when every earlier budget is equal. Host load during page start
moves the first loop call. The December 20 clock differences came from this:
with ten busy processes the same tick took 13, 16 or 6 ms after identical
history, the page clock never overshot a budget, and the grid differed from
the first sample after start-up onward.

After start-up the observer reads the clock and the deadline. A boot that
differs from the pinned anchor (clock 1800000006400, deadline bits
`427a3185c690906a`, both in sample.ts) ends with status 75 before anything is
recorded, and matrix.sh starts a fresh browser, up to ten times, without using
an attempt. The manifest records the anchor, or the mismatching one. This
retries the starting condition only. A capture that started from the pinned
anchor is never retried to change its result.

Waiting for main.js with virtual time paused does not work: the loader needs
virtual time to advance. Stepping until a dispatch lands exactly on its
deadline does not either: the deadline fraction drifts with rounding and never
reaches a whole millisecond.

### Full repeatability run

Use `sh tools/oracle/repeat-matrix.sh "$PWD/target/pair"` with a fresh
directory. This takes two independent captures of every scene at each
rate and quality. Strict mode sets one attempt. The script checks the
file lists, expected count and raw trace bytes and preserves failures.
The virtual budget watchdog allows 120 seconds for network startup and 60 seconds for later budgets. It reports
the policy and requested budget. It does not change virtual elapsed time.

The controls subset also includes tap (press and release before dispatch),
blade (hold primary during the fall, then release), and clock (one 250 ms
budget followed later by 1 ms polls during slow motion). Freeze those
three with the same scene and map names.

The December 20 strict comparison covered 150 original and tap pairs,
six blade pairs and six clock pairs in separate batches. Of those, 157
matched byte for byte. First differences were the initial elapsed value
in 30 full corner, elapsed at tick 59 in both 30 lite kinetic and 30 full
floor, elapsed at tick 118 in 60 full ceiling, and accumulated poll budget
at tick 76 in 60 lite clock. Tick numbers start at one. The clock archive
uses the first batch. Keep both outputs when investigating differences and
never replace an individual failed run.

With the boot anchor, the later December 20 strict run in target/anchored-repeat
matched 162 of 162 pairs (27 scenes, 20/30/60 Hz, full and lite) with one boot
restart in 324 captures. Six clock captures under ten busy processes, needing
zero to four boot restarts each, were byte-identical to an idle capture. The
anchored pass equals the pass before the anchor in every scene except clock.
Twenty-six committed archives came from the policy before the network-aware
scheduling change, so they no longer matched fresh captures; they were
replaced by the anchored pass.

To inspect existing batches without starting Chrome, run
`node tools/oracle/differences.ts "$PWD/target/pair/first" "$PWD/target/pair/second"`.
The command compares matching relative paths and raw bytes. For a mismatch
it prints the first differing field with one-based ticks. A missing file or
a whitespace-only change also fails. This standalone comparison accepts
subsets. The full repeat script separately requires six pairs per archive.

The revised startup policy changes some first elapsed values. Preserve
earlier schedules as regression cases. The previous pinch-entry archive and
its paired coverage file live in crates/sim/tests/fixtures/previous-clock.
Both archives replay in the simulation tests. Only the whole directory
provides inventory evidence. To pack the updated pinch from a complete
first pass into a new directory, run the following command.

```sh
node tools/oracle/freeze.ts "$PWD/target/pair/first" "$PWD/target/packed-pinch" pinch
```
