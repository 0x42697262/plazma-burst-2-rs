# Reference traces (`.pb2trace`)

A trace is an observation of a pinned reference run, not a simulation save. The headless test
reads a frozen fixture offline. Only an explicit reference capture may create a new baseline.

## Header

- Schema version, reference build, browser version and capture method.
- Test scene identifier and content hash, settings, starting world and prior timing state.
- Tick count, time units, field list and stable entity identifiers for the covered scenario.

## Per tick

| Used by | Data |
|---|---|
| Simulation | Elapsed time, player input and random values in observed order |
| Comparator only | Derived time factors, draw count and origin order, expected state for the declared fields |

Record the state after each complete tick. Never use expected fields to advance the simulation.
Preserve floating-point bit patterns, including signed zero. Reject missing fields, mismatched
scene hashes, incomplete records and unsupported versions.

See [archive replay](README.md#replay-committed-archives) for the acceptance test.

## Campaign observation, schema 1

A .pb2trace is one compact UTF-8 JSON object followed by LF. Header fields
are schema, build, browser, scene, mapHash (lowercase SHA-256 of UTF-8 map
data), initial, count and ticks. The adjacent manifest identifies UI actions,
blocked URLs without parameters, errors and completion. The local player is
mens[MP_myid] on c0a. The prior timing state is in initial. Its draw list
is empty because collection starts at this boundary.

Each ticks entry has input and expected objects. Input contains elapsed
milliseconds, cumulative virtual budget in milliseconds since the previous
sample, held key names and ordered draws. Expected contains counter, rate
(1, 2, 3 for 20, 30, 60 Hz), lite, vehicle, grounded, values, drawCount and
ordered origins (script:line:column). Initial uses the expected layout.
Each floating point value and draw uses 16 lowercase big-endian hex digits
for its binary64 bits. Values are GSPEED, GSPEED2, WSPEED, x, y, tox, toy,
sit, then ax, ay, atox, atoy for each of toe, leg1, leg2, arm1, arm2, body,
head_start and head_end in that order. No expected row may advance replay.

This projection omits other actors, constraints outside the player, timers
and particle state. It is insufficient for a complete world restart.

## Authored map observation, schema 2

Authored captures add `start` and `ticks[].expected.world` to the schema 1
envelope. The Node repeat reader accepts both versions and refuses unknown
versions. The campaign harness remains a schema 1 reader.

- `start.startup` preserves every observed draw from page initialization
  through the initial boundary in order, with `bits` and `site`.
  `start.drawCounter` equals its length. Each subsequent tick adds the
  length of `input.draws`. Keep the corresponding `expected.origins`.
- `start.world` and subsequent worlds include the game counter, numeric
  and boolean own enumerable player and ledge fields keyed by HTML5 name,
  slot-ordered atom and constraint arrays, atom hash cells and the sparse
  owner activity table. Numeric scalars in these fields are binary64 hex
  words in big-endian order. Missing slot values use the string `absent`.
- The clock array contains prior and current timer samples, elapsed time,
  GSPEED, GSPEED2, WSPEED and the time scale from frame2.js:5535–5551.
  Grid origin, cell side, column-major cell lists, counters and the vehicle
  count are JSON numbers. Preserve wall insertion order within each cell.
- HTML5 creates type 6 ledge objects at clear corners even with no vehicle
  tags (frame2.js:11503–11534, MainTimeline.as:13040–13066). Preserve these
  and reject unexpected vehicle kinds in authored scenes.

The initial snapshot follows the first observed dispatch for entry scenes.
It is not a pre-dispatch map parse. Nested player objects and non-enumerable
properties have not been audited for tick dependencies. A successful repeat
proves equality of recorded fields only.

### Before the first dispatch

`start.loaded` captures counter zero at the first statement of the tick
handler (frame2.js:38280). The observer sets a one-shot debugger breakpoint
after menu initialization, reads the same fields, removes the breakpoint
and resumes. The game sources are unchanged. The loader call is at
frame18.js:1109. The first physics update can occur in that same frame.

`loaded.drawCounter` splits the ordered startup array at that point.
`start.world` is the later boundary at which the input sequence begins.
On an entry recording its counter must be one for a first-tick comparison.
The repeat reader checks cumulative draw counts and consecutive dispatches.

For entry captures, `start.firstInput` gives elapsed milliseconds and
the two sampled screen pointer words for dispatch one. Subsequent
`input.pointer` records the same pair (frame2.js:38332–38333).
`world.pointer` contains those samples followed by camera translations
and zoom. Only sampled pointer coordinates are inputs to replay.

Authored input sequences begin at the first dispatch. For sequences that
need ground contact, `neutralTicks` counts the subsequent no-key ticks
through the first grounded sample. `count` includes these ticks. The
requested key sequence follows them. No expected row seeds a later tick.

## Frozen schema 2 archives

Each authored map and input sequence has one .pb2 file. The six ASCII
bytes PB2B02 precede exactly six blocks, ordered 20, 30, 60 Hz with
full before lite at each rate. A block is a big-endian unsigned 32-bit
byte length followed by that many bytes. Each outer payload is one
zlib stream containing exactly three blocks.

1. Raw authored XML bytes, checked against mapHash by the packer and
   against the embedded repository map at replay.
2. An object containing firstInput, startup and inputs. These are the
   original start.firstInput, start.startup and ordered ticks[].input.
3. The original observation object with those three paths removed.
   The remaining ticks contain expected observations only.

The last two blocks use compact UTF-8 JSON with one binary extension.
Each quoted 16-digit lowercase hexadecimal word, including its quotes,
becomes byte FF followed by eight big-endian bytes. FF cannot occur
in UTF-8. Read all eight bytes before interpreting another marker.
No float conversion or arithmetic occurs during packing. The reader
in crates/sim/src/level/frozen.rs bounds each inflated record to 8 MiB,
restores the words and joins inputs to observations by ordinal.
Schema 1 remains a JSON-only campaign format. The binary reader refuses
other archive versions. See tools/oracle/freeze.ts for the writer.

## Replay field coverage

The [37 named exceptions](../../crates/sim/tests/fixtures/frozen-field-exclusions.list) are out of scope
for simulation equality. Eighteen display properties occur on both player
and ledge objects. The remaining field is player.auth_id, an online
identifier. Preserve them in schema 2 so rendering and account data stay
distinguishable from simulation fields. The comparator checks the exact
set at each boundary and fails on unexpected names. Print it with
`cargo test -p pb2_sim --lib --all-features lists_out_of_scope_fields -- --nocapture`.

The pointer scene supplies raw mouse coordinates after its first two
input ticks. Its expected pointer remains the filtered sample. Hard falls
add a damage type and a sound time to the player. The comparator checks
the latter against dispatch time plus the loaded timer origin. Particle
and pain draws retain their script line and column. A particle's branch
draw determines whether the next two random values are required.

## Precise coverage sidecars

Every whole-game capture enables V8 precise coverage with detailed blocks
and call counts before navigation. After startup the recorder discards
the initial counters, then records setup, map entry and the requested
ticks without modifying game bytes. The raw coverage.json.gz contains
only first-party scripts and stays in the local capture directory.

The freezer maps offsets in UTF-16 code units to inventory probes. It
requires a detailed tick range and matches the owning function by start
offset. For a block the smallest containing V8 range supplies the count,
including zero. Nested functions do not inherit a caller's counts.
Input sites additionally require the specific key transition in the trace.
This prevents attributing a shared handler body to every alias. Counts
show enclosing block executions. They cannot establish a particular
data value or distinguish expressions for which V8 shares a single block.

Each .coverage.gz file beside a .pb2 file contains gzip-compressed JSON
with schema 1, build, scene name, the archive SHA-256, the SHA-256 of
inventory/sources.json and counts keyed by stable row ID. Each vector
contains 20 full, 20 lite, 30 full, 30 lite, 60 full and 60 lite counts,
in archive order. Missing IDs have no observed execution. These sidecars document execution of the original browser build.

For the slow scene only, each tick's world object includes `shift`.
Its numeric fields are active (0 or 1), ability (1 in the authored
scene) and energy (a JSON number decoded with round-trip precision).
The boolean latch records the shared Z, Page Up and Page Down debounce.
Compare energy by its binary64 bits at every dispatch. World clock slots
3 and 4 carry world and local speed respectively.

For a quick tap, input.keys contains the press and optional input.released
lists keys released before that same dispatch. Apply presses, then releases,
then sample the pending jump once. The tap scene presses D and W and releases
W before the ninth controlled tick.
