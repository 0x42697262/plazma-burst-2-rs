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

The tools name the lines of the game they sample and compare (the scopes'
roots, blocks and callees in physics-scope.ts, the loader's checkpoints in
load-map.ts, the line lists and random call sites in replay-values.ts and
player-draws.ts) by stable names that `mapping/<build>/places.json` and
`roots.json` resolve (`tools/mapping/places.ts` `place`), so a new build of
the game changes the mapping, not the tools.

For an offline install add `--from "$PB2_GAME"` to fetch_game. Only the
559 pinned files are copied. A pre-existing game must verify. The Flash
timeline is checked before linking. Outputs must be new directories.
Cloudflare gives every download of `index.html` and
`flash_export/just_sounds_and_bitmaps.html` a challenge script with a ray id
and time of its own; fetch_game puts back the ones `build.json` keeps
(`challenges`), and the page must then match its pinned hash.
`sh tools/setup.sh` runs all of the setup above.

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
The game's own counter `$e1lOco[2]` (main.js:100,114–131) increments
after ENTER_FRAME. It measures frame times for a performance report:
once it and the render count (main.js:850–856) pass 210, the game sends
the report and sets the counter to null (main.js:122–135); nothing else
reads it, so the real game plays on. The observer's tick count,
`Math.random.dispatches()` (sample.ts), is that counter while it exists
and then continues from the game's dispatch log `$оОOрpp`, which keeps
`[t2, dt]` of every dispatch for one second (main.js:105–110). Reject a
missing or skipped count, and a read more than a second after the last.
Never extend or reset the counter. The only method wrapped is Math.random, except while recording or replaying a `.pb2ml` file (below). The
wrapper calls the original once, keeps its result and immediate stack frame,
and returns the unchanged value. A bounded queue lives on the wrapper.
No game functions or global bindings are installed by the observer.

The matrix sends key transitions through CDP. Scene names describe intended
inputs. Check physical outcomes before counting coverage. The trace holds
a projection of the world and cannot initialize all actors in Rust. Keep
real-map observations in target. See [recording formats](formats.md).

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

## Static campaign inventory

The frozen recordings of the removed fitted simulation and their
coverage sidecars are in [inventory/recordings](../../inventory/recordings/README.md);
`tools/inventory/check.ts` checks the sidecars.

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

### Playing a campaign level

`PB2_CAMPAIGN_PLAY=1` plays the level instead of reading the inventory:

```sh
PB2_CAMPAIGN_PLAY=1 node tools/oracle/whole.ts "$PWD/target/c2a-first" 20 full 180 entry c2a
PB2_CAMPAIGN_PLAY=1 node tools/oracle/whole.ts "$PWD/target/c2a-second" 20 full 180 entry c2a "$PWD/target/c2a-first/entry.pb2trace"
```

The ticks use the authored-map clock: whole dispatch budgets, each
followed by a compositor frame. Before this the campaign trace went
through the real-time c0a path, with 1 to 6 ms budgets and no
`beginFrame`. Chrome runs with begin-frame control for every map, so
no animation callback ran, the timer that catches up a late loop had
been put off to 1000 ms (main.js:1262–1288), and the counter never moved:
"Clock stalled". A campaign boundary holds only the counter, pointer,
draw count and clock (boundary.ts `inspectCampaign`); campaign levels
hold every vehicle kind, which the test-map boundary refuses. Two
runs of c2a, 180 ticks at 20 FPS, wrote byte-identical traces
(target/campaign-play-repeat). Past the game's 210-tick
counter the count continues from the dispatch log: two runs of c2a, 400
ticks, wrote byte-identical traces whose first 180 ticks equal the
earlier 180-tick ones (target/c2a-long-first, target/c2a-long-second).
A campaign trace may hold up to 36000 ticks.

### Sampling the trigger runner

The sampler sets breakpoints in any game script. A root outside
frame2.js is named `<script>:<line>` (physics-scope.ts `sampleKey`); the
trigger runner `exec_trigger` is `actions.js:47`. `PB2_SCOPE=trigger`
samples it alone, `PB2_SCOPE=whole` with the game loop. Its samples hold
the globals of every function it calls, the properties the game loop's
callees name (the whole frame's loader reads them), the clock and the
draws taken during the call. A scan marks every tick that calls the
runner, so each one is sampled. V8 lists at most 1000 break locations
for one function: the runner's two returns are found line by line.

```sh
PB2_SCOPE=trigger PB2_PLAYER_SCENES="c41a c40a" PB2_CAMPAIGN_TICKS=60 \
  sh tools/oracle/player-capture.sh "$PWD/target/campaign-trigger4" 20 full
PB2_SCOPE=whole PB2_PLAYER_SCENES=c2a PB2_CAMPAIGN_TICKS=24 \
  sh tools/oracle/player-capture.sh "$PWD/target/campaign-whole2" 20 full
```

Chrome runs in UTC, or in the IANA zone `PB2_TIME_ZONE` names (browser.ts
`timeZone`, given to Chrome as `TZ`); each sample records the zone the page
reports (`timeZone`, from `Intl.DateTimeFormat().resolvedOptions()`), which
the trigger runner's replay gives the game as its local time zone. The
zones map was captured with `PB2_TIME_ZONE=America/Havana`.

At rest for 180 ticks, only c31a, c34a, c37a, c40a and c41a call the
runner (target/campaign-survey).

A trigger that loads the next map (case 50) restarts the level within its
tick, after which the stage is on `loading` and the tick counter, which
lives in play, cannot be read: `PB2_END_AT_LEAVE=1` ends the scene at that
tick, keeping its samples and marking the trace `leftPlay` with fewer ticks
than asked (`check-recording.ts` accepts that).

A tick may hold NaN: the trace records any number's bits and refuses only
a value that is no number. The game loop catches what its `try` body
throws (frame2.js:42075–42079) and the dispatch counts as any other; an
exception that leaves a task is a page error, which fails a capture
unless `PB2_PAGE_ERRORS=record` (the manifest lists them in `pageErrors`).
`PB2_EXCEPTIONS=1` pauses at every exception of the scene's ticks, caught
or not, and lists each with its innermost call frames in
`exceptions.json`. One runner sample of c41a takes about
two minutes; a capture that passes its hour is stopped. A whole-frame
sample of c41a closed Chrome (target/campaign-whole).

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
recorded, and player-capture.sh starts a fresh browser, up to ten times, without using
an attempt. The manifest records the anchor, or the mismatching one. This
retries the starting condition only. A capture that started from the pinned
anchor is never retried to change its result.

Waiting for main.js with virtual time paused does not work: the loader needs
virtual time to advance. Stepping until a dispatch lands exactly on its
deadline does not either: the deadline fraction drifts with rounding and never
reaches a whole millisecond.


### Replaying a recording

`tools/oracle/replay-recording.ts` replays a `.pb2ml` replay recording
(format versions 1 to 3: a player's frames with the V8 random seed, every clock
read and random call from page load, the received messages and the console
commands). `recording.ts` reads and writes the format;
`recording-check.ts` lists why a recording is refused, plans its frames and
compares them; [inventory/recordings/pb2ml](../../inventory/recordings/pb2ml/README.md)
says what to put there and how to run it. `pb2ml-play.ts` does one run:
`record` makes a recording with a scripted input (`pb2ml-scripts.ts`),
`replay` replays one.

**What a recording stores per frame.** The recorder runs from a stage
ENTER_FRAME listener it adds once the game has loaded. The tick
(`onEnterFrame`) is added to the stage only when a level starts
(frame2.js:1022–1050 through flash.js:3571), so in every dispatch
(main.js:96–100) the recorder samples *before* the tick: frame N holds the
state after the previous dispatch's tick, and the stream chunk of frame N
the reads from the previous listener call to this one. For the local
character it stores, after that tick: `act_movex` and `act_movey` as left,
right, up and down (A, D, W or Space, S), `act_fire` (left button) and the
character's `key_fall` (X); the aim `tarx − x`, `tary − y` rounded to
whole pixels; and the gun in hand by model name. It stores no mouse
position, wheel, focus, right button, Z, PageUp, PageDown, C, E, V, Q,
Alt or Ctrl (`RECORDER_ADDITIONS` in recording-check.ts).

**How each is replayed** (replay-drive.ts), before the dispatch whose tick
frame N+1 shows: CDP key events for the movement keys and X, a left button
press or release at the pointer, and a pointer move to the stage point
`(position + aim) × game_scale + game.x` (frame2.js:33879; main.js
1340–1366 and 1297–1331 turn the page position into `mouseX`). A weapon
key 0–9 is pressed before the dispatch that samples frame N when its gun
is not the one in hand (frame2.js:27558–27584 switch at once). The
comparison covers position, velocity, state, health, body control,
crouch, aim, the local keys and the gun model.

**Clock and random sequence.** replay-page.ts adds the same listener and
splits each chunk into the rest of the previous dispatch (A), the reads
between dispatches (B) and the start of this dispatch (C), by whether a
read's stack holds the dispatch call main.js:100. A is served read by
read from the recording; B gets a clock that makes exactly one dispatch
per replayed frame; C gets the chunk's last recorded clock value and is
checked against the chunk's end; the random count is checked at every
listener call. `Math.random` returns the seed's sequence from a pool
drawn at page load, at the recorded count.

**Any menu path.** The replay reaches the level by the oracle's own menus
(campaign: Campaign, the level button, the difficulty; a test map: Custom
map with its id) and starts comparing at the recording's first level
frame. replay-recording.ts first runs a probe to that frame, which
counts the random values the level start draws after the last click and
reads the clock there; the replay then moves the random sequence at the
last click to the recording's count minus that number and shifts virtual
time onto the recording's clock. The difficulty and the game save
(`localStorage` `plazma_burst2`: equipment, ability, skins, progress) are
not in a recording: `--difficulty` and `--save fresh|<file.json>` give
them, and the replay stops naming them when they are missing.

Results (target/pb2ml-v4), each recording made by `pb2ml-play.ts record`
through a detour menu path (`--path detour`: other clicks, 9.1 s later,
31 more random values) and replayed through the standard one:

| Recording | Map, frames | Result |
|---|---|---|
| walk (standard path) | corridor, 60 | all frames match |
| aim and fire | fire, 90 | match to frame 82; frame 83 x off by 1/8 px |
| pistol pick-up, weapon keys 1 and 2, fire, G | grenade, 100 | all frames match |
| X while standing and walking | limp, 70 | match to frame 7; frame 8 vertical velocity |
| Z, PageUp, PageDown | slow, 60 | match to frame 5; frame 6 (Z at frame 4 is not stored) |
| C held while walking | kinetic, 60 | all frames match |
| walk, pause with P for 20 frames holding D, walk on | corridor, 70 | all frames match, the paused frames' stream included |
| walk, jump, aim, fire through Campaign, level 2, Normal | c1a, 150 | match to frame 146; frame 148 stream (a random call where the recording read the clock) |

**Pauses, settings, restarts.** The recorder counts every dispatch and
writes its stream chunk whether the level runs or not; it writes no FRAME
while `system_non_stop` is false. A gap with no restart chunk is therefore
a pause whose stream is whole: the replay serves and checks it, and
presses `--pause-key` (P by default, frame2.js:27360–27380) before the
dispatch of the gap's first frame and again before the first frame after
it, holding through the pause the keys of the first frame after it (they
show what the paused ticks read). The pause key is not recorded; Escape (26230–26250), a lost focus
(28120–28140) and the HUD menu button (GameScene.js:185–205) pause too.
Console settings are refused unless `--settings-inert` states that every
feature reading them was off: the recorder app applies a setting only
through the frame hooks, overrides, ticks and start of its feature, which
it registers only for features on at load, and its kernel reads settings
only to print them, for its own hotkeys and for its pager; the file does
not say which features were on. A recording whose first frame's stream
holds reads was opened between dispatches by a command, in the middle of
a level, and is refused. `--from-restart` starts at the last level
restart instead.

Players' recordings (inventory/recordings/pb2ml, 30 FPS LOW, Normal and a
fresh save assumed):

| Recording | Result |
|---|---|
| 2026-12-23_11-32-39_c0a | refused: opened mid-level (23 reads in frame 0's chunk); replayed anyway, frame 0 x is −5008.9 px against the spawn's −5020 |
| 2026-12-23_11-38-31_c1a | refused: opened mid-level (1.6 M reads and 184,539 random calls before frame 0, the BFG in hand) |
| 2026-12-23_11-37-36_c1a | refused from frame 0 (opened mid-level); with `--from-restart`, frame 1445 (the retry) matches all 18 characters, frame 1447 stops: the player's tick reads no clock at the camera where a fresh start reads one (frame2.js:38644; the death camera of 38535–38549 with no target reads none), so a retry keeps state a fresh start does not have |

The aim, X and c1a divergences come from the whole-pixel aim: replaying
the same three recordings with the script's exact pointer matches every
frame (target/pb2ml-v4/rep-aimfire-detour-dbg1, rep-limp-dbg1,
rep-c1a-dbg1). A campaign level needs a save that has been played
(`plays` ≥ 1, frame2.js:3103–3112 reset any other save to the defaults)
and its level unlocked (`lvls_passed`); `--save fresh` writes those. G sets
`key_grenade` (frame2.js:27399), which nothing reads.

**Version 3.** A version 3 recording holds every input event the page got
(keys, pointer moves with exact coordinates, buttons, wheel, focus, view
sizes) in the stream, the game pointer every 60 frames, and a START chunk:
the game save, difficulty, the game's settings globals, the window and
canvas, the map text's SHA-256. pb2ml-play.ts `record` writes version 3.
The replay needs no `--difficulty` or `--save`: it opens the page at the
recorded window size with the recorded save in `localStorage`, reaches the
level with page events through the game's own menus (the difficulty from
START, else from the save's `LOW_HPS`, `easy_mode` and `pro_bots`,
frame2.js:2993–2995), gives the page the keys and pointer of the stream
before the level, checks the START state at the first level frame, and
then gives the page each frame's recorded events before its dispatch
(replay-page.ts `dispatch`), serving the reads recorded after each event to
its handlers. `--save fresh` uses the oracle's own profile and CDP menu
path instead, for recordings the oracle made. Console settings are
accepted when the REPLAY chunk's owners show their feature was off, or
when they are the recorder's own (`movelog_*`); FPS changes and pauses are
accepted because the recorded events make them.

Results (target/pb2ml-v5):

| Recording | Frames | Result |
|---|---|---|
| oracle, `inputs` script on c1a (aim, fire, E, right button, X, Z, C, V, walk, jump), `--save fresh` | 140 | all frames match; 172 input events given, 3 game pointer checks |
| oracle, `inputs` script on the grenade test map, `--save fresh` | 140 | all frames match; 172 input events given, 3 game pointer checks |
| player, 2026-12-23_13-43-45_c7a (30 FPS LOW, Normal from the save) | 2,511 | START matches (settings, window, canvas, pointer, map hash, random count); frame 1 vertical velocity 0.52 recorded, 0.25 replayed |
| player, 2026-12-23_13-42-03_c1a (FPS 30, 20, 60, 30; three pauses) | 2,588 | START matches; frame 1 vertical position −177 px recorded, −178 px replayed |
| player, 2026-12-23_15-52-24_c7a (fresh app, first level of the page) | 2,556 | START matches; frame 1 vertical velocity 0.08 recorded, 0.25 replayed |

The players' recordings diverge on the first tick because of state the
START chunk does not hold: the local physics step `$I00le` (GSPEED2), the
other bodies' `$ll1lА` (GSPEED) and `$cAATе` are running averages of the
frame time (frame2.js:5535–5550: `$MсОТ0` and `$lАТАH` hold the last two
`getTimer` reads) that are never reset at a level start. The first two
files were recorded after other levels in the same page (step 1.032 and
1.016 at frame 0). The third was the page's first level and still differs:
step 0.163 recorded, 0.615 replayed, because the level start runs the
average on ticks before the recorder's first frame, on clock reads that lie
before frame 0, which the replay does not serve. The oracle's own
recordings match only at the recording's precision (step 0.5 recorded,
0.405 or 0.585 replayed at frame 0). For an exact start the START chunk
needs `$I00le`, `$ll1lА`, `$cAATе`, `$MсОТ0` and `$lАТАH`, or the replay
must serve the stream from the last menu click on.

With the recorded save the replay reaches the level with page events
(CDP clicks stall on a menu the page opened with no name prompt). On that
path the page used to stop getting animation frames a few frames into the
level ("Frame 2: 0 dispatches in one interval", target/pb2ml-v5/rep-inputs-2):
`HeadlessExperimental.beginFrame` with `noDisplayUpdates` stops starting
main frames once the page draws new content (the main menu of a played
save: 10 animation frames asked for, 8 run, then none), and the game loop
runs in animation frames (main.js:1278–1295). The recorded-save path now
begins its frames with display updates (sample.ts `advance`,
`displayUpdates`); the `--save fresh` path is unchanged. Results
(target/pb2ml-v6): the oracle's `inputs` recording on the grenade test
map, replayed with its recorded save, matches all 140 frames; the one on
c1a matches frame 1 and diverges at frame 2 (vertical −1417/8 px recorded,
−1413/8 replayed), because this path reaches the level on another clock
history and the step average differs (START step 500 recorded, 585
replayed).

**Precision.** A frame matches when every recorded field equals the
replay's value converted to the recording's unit and rounded as the
recorder rounds it (recording-check.ts `sampleOf`, `divergenceAt`):
position to 1/8 px, velocity to 1/100 px per step, aim to whole pixels,
HP to whole percent, body control and crouch to 1/100 (and the START
step to 1/1000). A `.pb2ml` holds no exact game doubles, so "all frames match" is
exact to that rounding, never bit for bit. The clock values and random
values the replay serves are the recorded ones bit for bit.

### Replaying from page load

`tools/oracle/replay-load.ts` replays a version 3 recording from its
first stream entry instead of from its first level frame, so the menus,
the level's loading and its first ticks compute the frame-time averages
(frame2.js:5535–5550) themselves:

```sh
node tools/oracle/replay-load.ts inventory/recordings/pb2ml/<file>.pb2ml "$PWD/target/<new dir>"
```

load-page.ts serves every page read in order from page load and keeps
the page's timers and animation frames, which the driver runs on the
recorded clock; input events are given at their place in the stream;
fetches wait until nothing else can make the next read. It writes
`<dir>/replay.json`: the stop, the last reads with their sites
(`PB2_LOAD_TRACE=<n>` keeps more) and the held requests. Two facts it
needed:

- The page must be served under `/h5/`, as the game's site serves it:
  frame2.js:27723 adds 30 stage listeners (one random value each) only
  when the address holds `/h5/`, and the players' streams have those 30
  values.
- 103 recorded input events lie between two clock reads of one task
  (50 of them between main.js:381 and 830, one render). The page gives
  such an event where the stream has it, nested in the reading task, and
  counts them (`nestedInputs`).

Results (target/pb2ml-v6):

| Recording | Result |
|---|---|
| 2026-12-23_13-42-03_c1a | page load, library, menus, Campaign, difficulty: 21,199 of 78,207 entries before frame 0 (374 input events, 769 animation frames, 414 timers), then the first c1a load (the same map text as START, SHA-256 60e464df…) stops: the recording has 74 clock reads between the map loop's start (frame2.js:10694) and the first barrel's 20 random values, the replay 63, all frame2.js:10699, one per element 0–62 |
| 2026-12-23_13-43-45_c7a | same page: its first 595,073 entries are the c1a file's whole stream, so it stops at the same entry |
| 2026-12-23_15-52-24_c7a | stops at entry 22: after the library and main.js:1229 the replay builds the main menu at once (Menu.js:93, 31 random values), the recording runs a game loop dispatch (about 160 clock reads, the integrity scan of main.js:954–1033) first |

Neither stop can be placed from the stream: it holds the order of the
reads but not which task or code made them. For an exact replay from
page load the recorder has to add, for each task that reads: what started
it (an animation frame, a timer with its delay, a fetch or image that
arrived with its address, an event), as a stream entry before its first
read; the arrival of every fetch, image and sound; and the game save as
it was at page load (START holds it at the level start). Alternatively
it stores the five averages at START (`$I00le`, `$ll1lА`, `$cAATе`,
`$MсОТ0`, `$lАТАH`), which the replay would then have to set: the first
way keeps the replay from setting game state.

**Version 4.** A version 4 recording marks each task the page ran
(recording.ts `TaskEntry`) and holds the page's storage at load (PAGE).
replay-load.ts then runs the tasks in the recorded order (see its header):
each animation frame callback and timer by its handle (a timer whose
handle the replay's page does not have runs by its delay: the recorded
handles are 3 above the replay's, so three more timers were set before
them in the recorded page), each fetch answer, body, decoded sound and
image `load` by its path, held in the page until its marker, each
IndexedDB `success` and window `message` held at arrival, each sound's
`ended` by the served clock. A read while the next entry is another
task's marker stops it. The page is served under PAGE's path
(`/h5/versions/v1769098419/`) with PAGE's save.

Results (target/pb2ml-v7), 2026-12-23_18-24-15_c7a (fresh launch,
2,139 frames; 2026-12-23_18-23-21_c7a has the same page load):

| Run | Result |
|---|---|
| exact | entries 0–31 match (39 reads, 8 pointer moves, 2 of them nested in a reading script, `DOMContentLoaded` and `load` in place); stops at entry 32: the recorded page got the answer of `https://www.plazmaburst2.com/pb2/server.php` (headers, then a 5,892-byte text body), the replay's page asked nothing |
| `--past-outside` (diagnostic) | passes the two server.php markers and goes on to entry 280 (530 reads, 8 animation frames, 3 timers, 138 arrivals, 13 events): the recorded page fetches `flash_export/fanart_guns.png` there; the replay's page has no such fetch waiting, and one IndexedDB `success` more than the recording |

The game asks server.php only when the `login` cookie is set (flash.js:12–13,
frame1.js:208–233) and copies the answer into its save (frame1.js:296–345).
PAGE lists the `login` (8 bytes) and `password` (32 bytes) cookies by name
and size only, as they are secrets, and the stream holds no answer body. The
sprite sheets go through the localforage cache in IndexedDB
(spritesheets.js:2320–2417): a cached sheet whose hash matches loads from its
data URL, any other is decoded from the fetched picture and stored; the
recorded page's cache is not in the file and the replay's profile has none.
For an exact replay from page load the recorder still has to add:

- the body of every answer from outside the game's folder that the game
  reads (server.php; its fields go into the save), and that the `login`
  cookie was not empty (the replay then gives the game a placeholder and the
  recorded answer; the cookie's value is not needed);
- the IndexedDB contents the game reads at page load: for each localforage
  key of the sprite-sheet cache, its `hash` and whether it holds a picture
  (the picture itself is the game's file drawn on a canvas);
- markers for the continuations it does not observe that the game's reads
  follow: `crypto.subtle.digest` (spritesheets.js:2350) resolves in a task
  of its own.

**Version 5.** The recorder runs the page in a fresh in-memory session
emptied before every page load (no cookies, IndexedDB, caches or service
workers) with only the save copied in (PAGE's session fields), and marks
digests, clipboard, `Blob` reads and peer connection steps. The replay's
browser context is new and empty, so it matches that page load with PAGE's
save alone. What the replay needed beyond version 4, each found at a stop:

- The document's own events are held at the window's first capture
  listener and given at their place: `DOMContentLoaded`, `hashchange` at
  their markers, the window's `load` at its view entry. The browser fires
  `load` once every image the document asked for has loaded, and the
  replay asks for them when the held answers they come from arrive, so on
  its own it fired `load` (main.js:1140–1144, which reads the clock at 918)
  at entry 11 instead of 150.
- IndexedDB: a transaction's `complete` is deferred like a request's
  `success`, each to a marker of its own type; a version change
  (`upgradeneeded`, the fresh database localforage opens) runs when the
  browser fires it, as its handler creates the stores inside the version
  change transaction, and the driver passes its marker once it ran.
- `crypto.subtle.digest` and the `Blob` readers are held like the body
  reads, released at their marker by the size the marker records; an
  image `load` is matched by its recorded natural size, as every `blob:`
  picture's path is `blob:`.
- The integrity scan (main.js:1061–1085) lists every enumerable non-native
  function its `for in` over the global object reaches, and a scan that
  reaches the list's end reads the clock once per entry (964–1029). The
  recorder replaced `requestAnimationFrame`, `setTimeout`, `setInterval`
  and `fetch` on the window by assignment, so its page listed four more
  functions; the replay's wrappers of those four are now enumerable (PAGE
  `observed` bits 0, 1, 2, 5), and from version 4 on sockets are blocked
  through the protocol instead of Playwright's socket route, whose two
  global functions the recorded page did not have. Without both the first
  scan that reached the end (entry 2441) read 2 clock values fewer, and
  with the socket route kept, more.
- The report the game posts to its site at a level's 210th tick
  (main.js:120–135, libs/errors.js:120–131, `/h5/index.php`) is recorded
  under the site's origin; the route answers it with the recorded
  `Content-Length` of bytes, as no game code reads the body.
- An `ended` listener removed by an earlier listener of the same event is
  not called (the browser's rule; audio.js:228–247 disposes a channel whose
  `SOUND_COMPLETE` callback has no parameters, `length === 0`, and
  frame2.js:3705–3713 would then throw), and a callback the replay calls
  itself reports what it throws through `reportError`, as the browser does.
  No callback of the replay may run as an anonymous frame: the game reloads
  when a stack holds `at <anonymous>:` (libs/tools.js:117–146).
- Levels played before the recorder was armed are in the stream from page
  load; their listener calls (505 here) are not compared, and a slot is not
  compared in the frame its player-left event is written in.
- The reads after the last sample (the STREAM chunk after the last FRAME)
  are served too, so the replay goes through the last tick.

Result (target/pb2ml-v8/run18), 2026-12-24_03-12-08_c7a (fresh session,
first page load, 3,033 frames at 30 FPS LOW, the c7a level finished):
every stream entry matches from page load, 430,712 entries (441,485 page
reads, 6,698 input events, 20,061 animation frames, 420 timeouts, 1,319
arrivals, 1,257 events), through a first level played before the
recording (and its performance report) to the end of the recording; all
3,033 frames match at the recording's precision; `level_end_force` is
"complete" from frame 3023 on (the level's end), and the next read, the
clock after the last tick's dispatch (main.js:102), is past the
recording's end. The run takes 6 minutes.

**The whole frame of every tick.** replay-load.ts writes `replay.pb2trace`:
per recorded frame `t`, the reads the game loop made in the dispatch
after frame `t`'s listener call (tick `t`), every read served while
onEnterFrame (frame2.js:38276–42104) was on the stack: the draws with
their sites (as input-script.ts writes them), and the `Date.now` and
`performance.now` reads with their sites, in order. With
`PB2_SCOPE=whole PB2_SNAPSHOTS=1` it samples the whole frame of every
tick (or of `PB2_SAMPLE_RANGE`) into `<dir>/samples/<first>-<end>`,
`PB2_SEGMENT` ticks (100) a segment, each with the trace and a manifest
that says it is complete when the replay matched every frame of it; each
pause reads its tick from the page. `replay_input_scripts`
(`PB2_INPUT_SCRIPT_ROOT=<root>`) reads them as the input-script
captures, and replays each tick with the recorded clock reads in order:
the player's clock moves while a tick runs, so each read takes the next
value and the number of reads is compared, as is each
`performance.now` read of the trigger runner's profile.

```sh
PB2_SCOPE=whole PB2_SNAPSHOTS=1 PB2_SIDE_EFFECT_CHECK=0 PB2_SAMPLE_RANGE=0-800 \
  node --max-old-space-size=8000 tools/oracle/replay-load.ts inventory/recordings/pb2ml/<file>.pb2ml "$PWD/target/<new dir>"
PB2_INPUT_SCRIPT_ROOT=target/<root> cargo test -p pb2_game --all-features --test replay_on_enter_frame replay_input_scripts -- --ignored --nocapture
```

Result (target/pb2ml-v8/c7a-samples: four runs, ticks 0–800, 800–1600,
1600–2400 and 2400–3033, about 20 minutes each side by side, 1.4 GB;
every run matched all 3,033 frames): all 3,033 ticks match bit for bit
in crates/game, every global, draw and clock read, through the level's
completion (case 7 at tick 3022), its fade and the level's end at tick
3032, where `handle_respawn_and_level_end` stops the game and the frame
change to `campaign` builds the campaign screen
(`HUD.CreateCampaignScreen` and its `$HI1еoI`,
screens/Campaign.js:165–537 and 543–1075: the score, `xx`, `str`, `i4`,
the darkness, the modes and the fire button). The samples record neither
`stage.props.__previousFrame` and `____previousFrameLabel` (the harness
takes the recorded frame and its label, which every frame change leaves
there, flash.js:3550–3551) nor which HUD clips have a parent: a clip
`HUD.$сОplp` lists (GameScene.js:869–906) is checked as removed with
its children where the sample shows it removed, and the stage's child
count takes the recorded value in that tick. What the runs found:

- Translation errors: the clock was read once and passed down where the
  original reads it later or more often. physics, player_logic, hurt
  (16873), make_dying (16689), heal_gun_applied (5396, 7891),
  apply_lowered_hp (2233, 2250), the explosions and barrels, and the
  vehicles' wrecks read `getTimer()` where the original does; `say`'s
  read (6813) was missing, and apply_wave_damage_to_player_atom's first
  try (31114–31115); the barrel loop passed the frame's time stamp as
  the clock. The trigger runner keeps its profile `$АТII1` (actions.js:3–4,
  133, 6462–6468), read from `performance.now`, which the caller supplies
  as it supplies the draws.
- Harness gaps in the whole-frame loader: `curA` and `curB` (the gun the
  hero takes at a level's first frame), the water names, the action
  loops' indexes and the heroes' inventories were not loaded; the health
  box's trailing `x` property appears at its first write; a region's
  button restarts on `$OcОAp` (37847–37858) and a clip whose frame
  changes forgets its occlusion radius (spritesheets.js:435–455); a sound
  played on a channel slot stops a door's channel still in it (3652–3653,
  3728–3729).
- Two sampler runs stopped while all four ran side by side on the 30 GB
  host. The first run of ticks 0–800
  (`target/pb2ml-v8/c7a-samples-failed-p0.log`) stopped in segment
  400–500, 782 s in: Chrome closed while the sampler handled a pause
  (function-samples.ts `paused`, "Target page, context or browser has
  been closed"). The first run of ticks 2400–3033
  (`target/pb2ml-v8/c7a-samples/p3.log`) wrote segment 2500–2600 at
  05:17:28, then waited 9 minutes in a `Debugger.setBreakpointByUrl` of
  `watchFunctions` (function-samples.ts:142) for segment 2600–2700, until
  its browser closed at 05:26:36. Neither repeats: the reruns (`p0b`,
  `p3b`) sampled both places, and one run alone of ticks 2500–2700
  (target/pb2ml-v8/segment-2600, 7 minutes, about 5 GB for Chrome and
  Node together) crossed the segment change at 356 s and wrote samples
  equal to `p3b`'s but for the sampler's host clock (`returned.clock`);
  `replay_input_scripts` matches its 200 ticks. The cause is not found:
  no crash report was left and the kernel log is not readable here. Run
  one range at a time, or two side by side, and rerun a range that stops
  this way.

### The window's own path

`replay_input_scripts` loads every tick from its sample, so it checks
`onEnterFrame` but not what the page does between ticks. The desktop
window runs the page around the game (`pb2_game::page`: the save's
settings, the two animation frame callbacks and the catch-up timer of
main.js:80–189 and 1261–1295, the pointer of 1297–1372, the key and mouse
handlers of 1386–1549, the drawing's interpolation moment of 370–857, the
cursor of frame2.js:3857–3933). `the_page_replays_a_recording`
(crates/game/tests/page_replay.rs) drives that code with a version 5
recording's raw tasks from page load: `tools/oracle/page-tasks.ts` lists
each animation frame callback, timer and input event with the `Date.now()`
values the page read during it, and the frame in which each recorded tick
ran. The game is loaded from the first tick's sample only; from then on
every tick runs on the state the page path left, with the recorded draws,
and is compared with its sample.

```sh
PB2_PAGE_RECORDING=inventory/recordings/pb2ml/2026-12-24_03-12-08_c7a.pb2ml \
  cargo test -p pb2_game --all-features --test page_replay -- --ignored --nocapture
```

`PB2_PAGE_SAMPLES` names the samples (target/pb2ml-v8/c7a-samples) and
`PB2_PAGE_LAST_TICK` stops early. The reader reads one segment at a time,
its samples' entries before their exits, in a 3 GB Node heap
(`crates/game/tests/sample_reader`); the whole run takes about 30 minutes.

Result, 2026-12-24_03-12-08_c7a (30 FPS, LOW physics, unlimited refresh
rate, from its save): 20,061 animation frames from page load, 753 input
events and the level badge's timeout through the page's handlers; the
page ticks in exactly the recorded frames (no difference in 10,031 tick
callbacks, menus included), every recorded tick's frame handler reads the
recorded clock values, and all 3,033 ticks match their samples bit for
bit, with `PB2_PAGE_SLOT_ORDER=7,0`. Without it 8 ticks after a Q press
differ: Q goes back through the weapon slots chosen last, a list the page
keeps from its first level on and no sample holds; this page's first
level saw the key 7 and no Q, and with the list `[7, 0]` those ticks match.
The redraw's places of a character's clips are checked
(`whole_frame/display.rs` `place_parts`), and a climb onto a ledge
moves them by the offset of its place (`ShiftCharacterClips`,
frame2.js:40361–40384), which the check applies in its order: without
it 11 ticks differed by that offset.
The page's own state found missing on the way: the cursor clip's position,
which the stage's first frame listener and every drawing set from the
mouse (the tooltip reads it), and the region buttons' animation, which
the test carries from the harness's display model.

### Keys between ticks

The key scenes of `maps/test/README.md` (`menu`, `quicksave`, `tab`) press
keys whose handlers run between ticks: the trace notes the clock when keys
go down or up (`keyClocks`), and two switches of `whole.ts` note what the
page does between ticks. `PB2_BADGE_TIMER=1` notes the clock where the
level start sets the level badge's timer (`start.loaded.badgeTimerClock`,
frame2.js:10597); `PB2_TIMER_RUNS=1` notes, for each run of the timers of the
quick save, the quick load and the level badge and of the song fade interval
of `custom_song_play` (with its closure's song number `id`, which tells its
intervals apart), the clock and the dispatch count when its body starts
(`timerRuns`): under virtual time a timer may run
past its due time (a 0 ms timer set by a key ran after the next frame; the
badge's timer, due at a frame's clock, ran after the following frame when a
key came before it). The breakpoints of these notes resume themselves; the
sampler leaves them alone (`foreignBreakpoints` of boundary.ts). The
dispatch count of `sample.ts` counts the dispatches of a pause too (the
game's own counter counts only while `system_non_stop`).
`PB2_QUICKSAVE_ORDER=1` writes `quicksave-order.json`: where the objects of
`mens` and `guns`, `globalThis`, `stage`, `game` and `myCursor` are in the
last quick save's Map, the order the load writes them back
(target/quicksave-order-gun: `globalThis` 0, `stage` 11, `game` 222, the
player 680, the pistol 1751 of 8729). `PB2_WHOLE_ROOTS=<root>,…` makes
`replay-values.ts on_enter_frame whole` read only those roots.

### Recordings as input scripts

Before version 5 an exact replay of a player's recording was blocked
(above), so `tools/oracle/input-script.ts` uses a recording as an input
script instead: the oracle starts the recorded level its own deterministic way
(the pinned seed `captureSeed`, virtual time from navigation, a pinned boot
anchor; Campaign, the level button and the difficulty through its own
menus, with the save, difficulty and window of START, or for version 2 a
fresh save with the level unlocked, Normal and the recorded FPS and
physics), then gives the recording's input at the same level frame numbers:
version 3 and 4 the recorded input events of each frame, version 2 the
keys, button, X, weapon key and aim of each written frame (the aim at the
recorded offset from the oracle's own character). Its run does not retrace
the player's: the reference is the oracle's own run. A boot that opens a
played save runs at the save's frame rate and anchors elsewhere: at 30 FPS
the deadline bits `427a3185c690efb7` (7 of 8 boots). It stops at the local
character's death, the level's end (`level_end_force` "complete"), the
recording's end or `--ticks` (3000).

```sh
sh tools/oracle/input-script-capture.sh inventory/recordings/pb2ml/<file>.pb2ml "$PWD/target/input-script/<name>" 100
cargo test -p pb2_game --all-features --test replay_on_enter_frame replay_input_scripts -- --ignored --nocapture
```

The script plays the recording twice (`runs/first`, `runs/second`) and
compares the traces byte for byte, then samples the whole frame on every
tick, 100 ticks per browser (`samples/<first>-<end>`), each run checked
tick by tick against `runs/first` (`--reference`): the dispatch's draws,
clock, label and local character. Samples are read without debug-evaluate's
side effect check (`PB2_SIDE_EFFECT_CHECK=0`, 0.2 s instead of 20 s a
sample of c7a); `sample-values.ts` asks each object only for the listed keys
it has (150 s to 20 s with the check). A segment of 100 samples of a
campaign level is about 38 MB compressed and leaves 2.5 GB live in the
reader, which reads its entries before its exits.
`replay_input_scripts` streams `replay-values.ts 38276 input-script`
and prints per recording the ticks that match and the first difference of
each path.

Results (target/input-script, December 23):

| Recording | Oracle run | Rust, ticks matching | First differences left |
|---|---|---|---|
| 2026-12-23_15-52-24_c7a (v3) | 476 ticks, death | 476 of 476 | none |
| 2026-12-23_13-43-45_c7a (v3) | 393 ticks, death | 393 of 393 | none |
| 2026-12-23_13-42-03_c1a (v3) | 835 ticks, death | 835 of 835 | none (tick 834 differed in `smod` and `smod2` until the harness followed the local player's death shake, frame2.js:35216–35220, which moves `game` before a later character's death line is placed, `Event::ShakeView` in crates/game) |
| 2026-12-23_18-24-15_c7a (v4) | 383 ticks, death | 383 of 383 | none |
| 2026-12-23_11-38-31_c1a (v2) | 286 ticks, death | 286 of 286 | none |
| 2026-12-23_11-32-39_c0a (v2) | 931 ticks, death | 931 of 931 | none |

Numbers are compared bit for bit, NaNs included: `Number(undefined)` is
V8's `fff6fffffff6ffff` in this browser (tools/oracle/nan-bits.ts). V8's
runtime writes a NaN it stores into a field kept as a double, or into an
array of doubles, as the canonical `7ff8000000000000`, while its store
handlers keep the bits: tools/oracle/nan-stores.ts cites the V8 sources
and measures each store the game makes; crates/game models it for the
level variables (`level_variables.rs`) and for the trigger runner's
stores into the atom arrays (`double_elements.rs`: a site's first store
writes the canonical NaN, its next keep the bits). The characters' fields
keep the bits even at a site's first store, and a sound at a NaN place
throws in the audio player (`positioned_sound.rs`); the nans test map
shows each (maps/test/README.md). A door's
channel shares its transform with a `vol3d` slot; replay-values.ts gives the
whole-frame samples that slot (`door_sound_slots`) from the sample's object
identities, and the level variables that hold one array
(`level_variable_aliases`).

Every run died before the level's end. Both unsampled runs of each
recording were byte-identical; one sampled segment (c1a 11-38, ticks
200–286) differed from its reference at tick 210, the dispatch 10 ms later
(the game's performance report, main.js:120–133, goes out at tick 210),
and matched on a second run. V8 coverage of `player_logic`
(frame2.js:33269–37846) over all captures: 1,161 of 2,392 lines before,
1,464 with the six runs (1,312 in the six alone); `physics` 291 → 293 of
330, `phys_hit` 281 → 311 of 341, `collision` 171 → 175 of 197.

**The keys of an input script through the page.** A recording made with
`pb2ml-play.ts record` from a scripted input reaches its level through the
campaign menus (not as a custom map), so the chat's commands run:
`--save-json '{"lvls_passed":42}'` adds to the save the levels passed, and
the script `cheats` types `god`, `give all`, `skin 5`, `skin enemies 3` and
`grow`, each sent with Enter. `tools/oracle/script-keys.ts <file.pb2ml>`
prints the key events the input script gives before each tick, and
`the_page_replays_the_keys_of_an_input_script` (crates/game/tests/page_replay.rs)
runs them through the page's key handlers between the ticks of the
script's samples (target/logic-cheats: 169 of 169 ticks):

```sh
node tools/oracle/pb2ml-play.ts record "$PWD/target/logic-cheats/rec" c1a 30 full 170 cheats --save-json '{"lvls_passed":42}'
sh tools/oracle/input-script-capture.sh "$PWD/target/logic-cheats/rec/recording.pb2ml" "$PWD/target/logic-cheats/script" 100
cargo test -p pb2_game --test page_replay the_page_replays_the_keys_of_an_input_script -- --ignored
```

To inspect existing batches without starting Chrome, run
`node tools/oracle/differences.ts "$PWD/target/pair/first" "$PWD/target/pair/second"`.
The command compares matching relative paths and raw bytes. For a mismatch
it prints the first differing field with one-based ticks. A missing file or
a whitespace-only change also fails. This standalone comparison accepts
subsets. The full repeat script separately requires six pairs per archive.


### Joined to a local private lobby server

`tools/oracle/lobby.ts` starts a local private lobby server (the command in
`PB2_LOBBY_COMMAND`, run from its own checkout with `--config` and `--data`
inside the output directory), maps the game's lobby host
`vvvv.plazmaburst2.com` to 127.0.0.1 with a Chrome host rule, so the
game's files and addresses stay as served, and plays the steps it is given
under virtual time: clicks, the campaign nickname, the login parameters
(`loaderInfo.parameters` `l` and `p`, given after the start screens as a
player's page has them), typing, waits and screenshots. Every websocket
frame sent and received goes to `frames.jsonl`.

```sh
PB2_LOBBY_COMMAND="node <lobby checkout>/src/server/index.ts" node tools/oracle/lobby.ts "$PWD/target/mp-explore3" \
  shot:start 370,280 name 300,320 login 105,362 wait:3000 292,474 wait:2000 \
  600,246 390,330 selectall text:krow-sniper 276,478 wait:3000 shot:joined
```

That run (target/mp-explore3) logs in (the lobby answers `ok` with the
profile), opens the match browser, creates a match with map rotation off
on the map `krow-sniper` from the server's map folder, receives its map in
`MAP_CHUNK`s and the first sync, and plays in it (`currentLabel`
`gaming`, 124 frames). The first `shot:` must come before the first click:
without a drawn frame Chrome closes the page at the first mouse event.

`PB2_LOBBY_TICKS=<count>` then waits for the match's first dispatch and
records that many ticks, each sampled whole with `PB2_SCOPE=whole` and
`PB2_SAMPLE_RANGE` (one run: the samples need no window plan). The frame's
samples record their own draws (function-samples.ts `drawRecorded`): in a
match the trace's tick also holds the draws of the network's handlers and
the timers' listener that run before it, such as the search for a respawn
point in the answer of the server's respawn queue. The whole scope records
the statics of the multiplayer class the frame reads as
`multiplayer.match_details` and `multiplayer.pending_connection`.

```sh
PB2_LOBBY_TICKS=60 PB2_SCOPE=whole PB2_SAMPLE_RANGE=0-120 PB2_SIDE_EFFECT_CHECK=0 \
  PB2_LOBBY_COMMAND="node <lobby checkout>/src/server/index.ts" node tools/oracle/lobby.ts "$PWD/target/mp-whole3" \
  shot:start 370,280 name 300,320 login 105,362 wait:3000 292,474 wait:2000 \
  600,246 390,330 selectall text:krow-sniper tap:276,478
```

target/mp-whole3: the local player joins dead, the death screen darkens,
the frame asks the server's respawn queue (`v2`), the answer's handler
respawns the player, and `replay_on_enter_frame` replays all 60 ticks bit
for bit: the lag display and scoreboard, the anti-tamper checks of the
protected values, the vehicles' health fix and the respawn request.

The server of target/mp-whole3 ran on the wall clock while the page ran
on virtual time, which stands still while the sampler holds it: the
game's connection code on the server compares the client's elapsed time
with its own (libs/flash.js:1133–1172) and disconnected the client at
tick 12 ("Server and client time mismatch"). Since then, when
`PB2_LOBBY_COMMAND` starts `node`, lobby.ts gives it
`--import tools/oracle/lobby-clock-preload.ts` and an IPC channel: the
server's `Date`, `performance.now` and timers, in its own realm and in the
`vm` context the game's server code runs in, follow a clock
(lobby-clock.ts) that lobby.ts sets to the page's `Date.now()` before the
page loads and after every grant of virtual time (sample.ts
`afterAdvance`), running the server's timers due on the way one task at a
time. When lobby.ts closes the channel the clock follows the wall clock
again from where it stands, so the server's shutdown runs.
`PB2_LOBBY_CLOCK=wall` keeps the old behavior. `PB2_LOBBY_SCENE` picks
the keys of input.ts `held` (`lobby_walk`: D from tick 20, a jump at 100,
A from 130 to 200). The sampler keeps 200 samples a capture (a reservoir
past that, whose samples the replays skip as incomplete), so a whole
capture records at most 200 ticks.

```sh
PB2_LOBBY_TICKS=200 PB2_LOBBY_SCENE=lobby_walk PB2_SCOPE=whole PB2_SAMPLE_RANGE=0-300 PB2_SIDE_EFFECT_CHECK=0 \
  PB2_LOBBY_COMMAND="node <lobby checkout>/src/server/index.ts" node tools/oracle/lobby.ts "$PWD/target/mp-clock3" \
  shot:start 370,280 name 300,320 login 105,362 wait:3000 292,474 wait:2000 \
  600,246 390,330 selectall text:krow-sniper tap:276,478
```

target/mp-clock3: connected for all 200 ticks (no time mismatch, the
server's sync and ping messages throughout); `replay_on_enter_frame`
replays all 200 ticks bit for bit (the player respawned at tick 12,
walking and jumping). The whole scope also records
the lobby connection's ping (`multiplayer.lobby_connection.ping`), which
the respawn queue's answer reads. `replay_respawn_queue_answer`
(crates/game/tests/replay_on_enter_frame.rs) replays the respawn: from
the globals the frame left at the last tick the player is dead, the
answer `k` runs its handler and the timer of its search in the stage's
timer listener with the search's draws of the trace (the network's
handler draws in libs/flash.js too, untranslated), and the next frame's
entry matches but for what the page's drawing and the untranslated sync
handler write.

Two clients in one match: `PB2_LOBBY_SECOND="<step> …"` starts a second
client (its own browser context, nickname `Second`) before the first's
steps, at the first page's virtual time, and from then on gives it every
grant of virtual time right after the first page's (sample.ts
`afterAdvance`), so both pages and the server keep one clock. It plays its
steps first, so it creates the match; the first then joins from the match
browser (the match's row at 370,187) and records from its first dispatch.
Its websocket frames go to `frames-second.jsonl`; only the first page is
sampled.

```sh
PB2_LOBBY_TICKS=200 PB2_LOBBY_SCENE=lobby_walk PB2_SCOPE=whole PB2_SAMPLE_RANGE=0-300 PB2_SIDE_EFFECT_CHECK=0 \
  PB2_LOBBY_SECOND="shot:b-start 370,280 name 300,320 login 105,362 wait:3000 292,474 wait:2000 600,246 390,330 selectall text:krow-sniper tap:276,478 wait:3000 shot:b-joined" \
  PB2_LOBBY_COMMAND="node <lobby checkout>/src/server/index.ts" node tools/oracle/lobby.ts "$PWD/target/mp-two5" \
  shot:start 370,280 name 300,320 login 105,362 wait:3000 shot:a-list tap:370,187
```

target/mp-two5: Second creates the match on `krow-sniper`, Observer joins
it and records 200 ticks with both players in the match (every state the
server sends carries both); the whole scope also records the weapon slots
`_slot0`–`_slot9` the sent state's properties read.
`replay_two_clients_network` replays the time between its ticks.

A duel: `PB2_LOBBY_DUEL="b20,b45"` makes the second client (`b`) or the
first (`a`) fire at the other at those recorded ticks: from the first
recorded tick each client that has a shot aims at the other's body on
every grant (its page position from `mens`, the game layer and the
canvas, main.js:1309–1310 inverted), takes its rocket launcher's slot at
tick 5 and holds the left button for 4 ticks at each shot; `duel.jsonl`
records what each client holds at its shots. A client with no shot gets
no input. The first page logs every key, button and pointer event its
window gets, in the capture phase before the game's handlers (the game
replaces the global `addEventListener` with the stage's, flash.js:3571, so
the window's own is called): the key, `pageX` and `pageY` as the page got
them, the window's inner size, whether the log panel shows and whether
the stage's mouse down and up listeners hold the game's handlers. After
each grant the log goes to `page-inputs.jsonl` with the page's dispatch
count when its events were sent (`Math.random.dispatches()`); the page
handles them before its next dispatch, and the replay of the time
between its ticks runs them there. An event the window does not get (a
pointer move outside it) is not logged. The same log takes the `ended`
event of every sound the page starts once the log is installed (`type:
"ended"`): the sound's name in `library_sounds`, the `ended` listeners
the page's code held on its source (the sound's own, and a channel's
`SOUND_COMPLETE` listener), whether the page had stopped it, and the
page's dispatch count at the event, its own `counter`. A sound's end runs
on the browser's audio clock, not the page's virtual time, so only the
log tells when it came; the replay runs the beep channel's end
(`pb2_game::hurt_feedback::end_beep`) there.

```sh
PB2_LOBBY_DUEL=b20,b45,b70,b95,b120,b145,b170 PB2_LOBBY_TICKS=200 PB2_LOBBY_SCENE=entry PB2_SCOPE=whole PB2_SAMPLE_RANGE=0-300 PB2_SIDE_EFFECT_CHECK=0 \
  PB2_LOBBY_SECOND="shot:b-start 370,280 name 300,320 login 105,362 wait:3000 292,474 wait:2000 600,246 390,330 selectall text:orinslc-nyove-rocket tap:276,478 wait:3000 shot:b-joined" \
  PB2_LOBBY_COMMAND="node <lobby checkout>/src/server/index.ts" node tools/oracle/lobby.ts "$PWD/target/mp-duel5" \
  shot:start 370,280 name 300,320 login 105,362 wait:3000 shot:a-list tap:370,187
```

target/mp-duel5: on `orinslc-nyove-rocket` Second fires two rockets
(ticks 22 and 173, its launcher reloading between), which explode near
it and kill it at 173; Observer receives the projectiles made and
removed, the damage reports, Second's changed weapon properties and its
death. `replay_duel_network` replays its intervals, the first sync (tick
1) and the death (173) included.

target/mp-duel12 (`PB2_LOBBY_DUEL=a20,b45,a70,b95,a120,b145,a170`, the
same steps): Observer aims at Second every tick and fires its
defibrillator at 20, 70, 120 and 170 (it holds no rocket launcher); the
events its page got are in `page-inputs.jsonl`.
`replay_duel_both_network` replays its intervals with them; Observer's
projectile message of its shots is sent through its connection.

target/mp-duel13: the test map `duel` (`PB2_LOBBY_MAPS` with a folder
holding a link to `maps/test/duel.xml`, `text:duel` in the create steps,
`PB2_LOBBY_DUEL=a50,b75,a150,b175`): each spawn brings both players a
rocket launcher; Observer's rocket of tick 51 explodes and Observer
sends its removal and its damage report; Second's rockets reach it and
kill it near tick 180, after which its death beep's sound ends (logged
with the other sounds' ends in `page-inputs.jsonl`).
`replay_duel_rockets_network` replays its intervals. It replaces
target/mp-duel11, the same duel captured before the log took the
sounds' ends.

`PB2_LOBBY_LOG=1` writes `page-inputs.jsonl` (with the sounds' ends)
without a duel. `PB2_LOBBY_SECOND_CHAT="<tick>:<text>"` makes the second
client chat: Enter at that tick, one key per character two ticks later,
Enter two ticks after that.

target/mp-round3: the test map `round_barrels` (a folder
`target/lobby-maps-round` linking `maps/test/round_barrels.xml`,
`text:round_barrels` and the co-op button 363,274 in the second client's
create steps, `PB2_LOBBY_LOG=1`, `PB2_LOBBY_SECOND_CHAT="30:-endround"`,
`PB2_LOBBY_TICKS=330`, `PB2_SCOPE=whole`, `PB2_SAMPLE_RANGE=130-329`).
The owner's `-endround` moves the server's co-op state to 1, then 2 near
tick 213: the client starts a new round, which makes the start barrels
(two elements of `barrels` share one clip), and the map's timer runs
case 461 twice. The samples record the match details whole
(`multiplayer.match_details.whole`), the barrels' identity
(`barrel_objects`) and the co-op timer with the locals of its update
(`hud.coop_timer`). `replay_round_network` replays its intervals.

target/mp-beep2: the test map `acid_floor` (a folder
`target/lobby-maps-acid` linking `maps/test/acid_floor.xml`,
`text:acid_floor` in the create steps, `PB2_LOBBY_LOG=1`,
`PB2_LOBBY_TICKS=330`, `PB2_SAMPLE_RANGE=130-329`): Observer stands in a
damaging water; under half health the low health beep plays from near
tick 210 and each end of its sound runs `handle_hp_beep`, which plays it
again. `replay_low_health_beep_network` replays its intervals. It
replaces target/mp-beep1, captured before the samples recorded the sound
library's loading.

`PB2_LOBBY_FAIL="<path>,…"` fails the first page's request of each game
file whose path ends with a `<path>` (`failed.json` lists them): a sound
failed so never gets its data, and every `play` of it gives no channel,
as a sound still loading does.

`PB2_LOBBY_DELAY="<path>:<tick>,…"` holds the first page's request of
each game file whose path ends with `<path>` until `tick` recorded ticks
have passed (`delayed.json` lists each request and its release tick) and
advances virtual time with policy `"advance"` (`advanceDuringFetches` in
trace.ts) so pending fetches do not stall the clock: the sound stays
pending in `sounds.library` until after `tick`, then arrives and decodes
mid-match.

target/mp-late-sound3: a 45-tick match on `duel` with
`PB2_LOBBY_DELAY=/audio_overrides/am_wind.ogg:15` (`PB2_LOBBY_LOG=1`,
`PB2_SAMPLE_RANGE=0-44`): `am_wind` stays pending in ticks 0–16, the
request is released at tick 15, and it decodes between ticks 16 and 17.
`replay_late_sound_network` replays its intervals.

target/mp-beep-failed1: mp-beep2's steps with
`PB2_LOBBY_FAIL=/sounds/hp_warn.mp3`: `hp_warn` is pending in every
sample (`sounds.library`); the warning starts at tick 207, the beep's
`play` gives no channel, so no end comes and the beep never plays again
(31 sounds' ends logged against mp-beep2's 148).
`replay_low_health_beep_pending_network` replays its intervals (197, 0
differ, 0 stops).

Every whole-frame sample records the sound library's loading
(`sounds.library`: whether the sound list is read and the sounds whose
data is not decoded yet), which the replays give the game as an input
(`SoundLibrary`); an interval between two ticks takes the next tick's,
the decodings of the interval given at its start.

target/mp-use1: the test map `use_region` (a folder
`target/lobby-maps-use` linking `maps/test/use_region.xml`,
`text:use_region` in the create steps, `PB2_LOBBY_LOG=1`,
`PB2_LOBBY_TICKS=200`, `PB2_SAMPLE_RANGE=0-199`): both players stand in
a region that runs its trigger as they enter it, so each client queues
`RELIABLE_EXEC_TRIGGER` for its next state, and Observer gets Second's
relayed. `replay_use_region_network` replays its intervals.

target/mp-bots1: the test map `match_bots` (a folder
`target/lobby-maps-bots` linking `maps/test/match_bots.xml`,
`text:match_bots` in the create steps, `PB2_LOBBY_LOG=1`,
`PB2_LOBBY_TICKS=200`, `PB2_SAMPLE_RANGE=0-199`): two bots near the
players; each client sends the state of the bots it owns
(`RELIABLE_AI_STATE_SYNC`, from each character's `stop_voice`) and gets
the other's relayed. The samples record each character's time of its
last sent state, the closure local of its `stop_voice`
(`characters.voice_stop_time`), and the replays read `@sync_owner`.
`replay_bots_network` replays its intervals.

target/mp-tdm2: a team deathmatch on the test map `duel` (the TEAM
DEATHMATCH button 486,274 in the second client's create steps,
`PB2_LOBBY_DUEL=a50,b75,a150,b175`, `PB2_LOBBY_TICKS=420`,
`PB2_SAMPLE_RANGE=380-419`, a run of a few minutes): Second kills
Observer near tick 185, and as Observer respawns the server raises the
blue team's score (`team_scores.13`, tick 404), which remakes the HUD's
co-op timer and team buttons (`HUD.make_coop_timer`). The samples record
the buttons, the widest caption and whether they show
(`hud.team_buttons`). `replay_team_deathmatch_network` replays its
intervals; the buttons' caption widths are computed (`pb2_text`).

`text-measure.ts <output.json>` measures texts in the pinned browser's
canvas (`measureText`: the width and the four `actualBoundingBox`
fields) in the page's web fonts, every alignment: the HUD's team
captions and texts of each kind; `crates/text/tests/fixtures/
chrome-measures.json` is its output, which `pb2_text` matches to the
bit (558 measures).

A third client: `PB2_LOBBY_THIRD="<step> …"` plays its steps after the
second's (nickname `Third`, its frames in `frames-third.jsonl`) and gets
every grant after the second; `PB2_LOBBY_THIRD_CLICK="<tick>:<x>,<y>"`
moves its pointer there at that recorded tick, presses four ticks later
and lets go the tick after.

target/mp-spec-join3: the test map `duel` (Second creates it, Observer
joins it), Third logs in and opens the match browser
(`shot:c-start 370,280 name 300,320 login 105,362 wait:3000 shot:c-list`)
and clicks the first row's spectate button at tick 40
(`PB2_LOBBY_THIRD_CLICK=40:741,186`, `PB2_LOBBY_TICKS=200`,
`PB2_SAMPLE_RANGE=0-199`, `PB2_LOBBY_LOG=1`): between ticks 46 and 47
Observer receives Third's first state in slot 8, past the players, and
makes its stand-in player (`placeholder_players`), which the states that
follow give its ping, skill, reputation and time; the respawn search's
16 ms runs (ticks 14–36), the four guns timers after the respawn and the
level badge's page timer (dispatch 117) run between ticks.
`replay_spectator_join_network` replays all 198 intervals (0 differ, 0
skipped). It replaces target/mp-spec-join2, which skipped the intervals
with a game timer due and stopped before the badge.

The game's own timers between ticks: the whole scope records
`timeouts.calls` (function-samples.ts `timerCalls`): for each entry of
the timer lists `timeouts` and `pause_timeouts`, the place its function
is written (`[[FunctionLocation]]`, named by `mapping/<build>/places.json`
`timeout.*`) and, for a run of the respawn point search, the closure
variables of the queue's answer (read through `[[Scopes]]`). The replays
load the list typed and run its due entries; a sample without it (older
captures) skips an interval with an entry due.

The page's timers between ticks: lobby.ts sets a breakpoint whose
condition logs the run of each page timer it knows
(`pageTimerPlaces`, now the level badge's, `page_timer.award_level_badge`)
into `page-inputs.jsonl` (`type: "timer"`, the call, the dispatch count)
and never pauses; the manifest lists them (`page_timers`). The replays
run the logged timer at its dispatch; a capture that logs none leaves out
the badge's writes where it gave the badge.

The whole scope also records `cursor.lines`, each cursor line's own data
`visible`, `alpha`, `scaleX` and `scaleY` (`["absent"]`, `["accessor"]`),
and a sound source's `resource_name`, which a gun's `sou` holds.

target/mp-spec1: Observer joins Second's match as a spectator (the
spectate button 741,186 in its own steps); `replay_spectator_network`
replays its intervals (118, 0 differ).

Own maps: `PB2_LOBBY_MAPS=<folder>` makes the server play the `<id>.xml`
maps of that folder. The server reads its maps from `data/maps` of the
checkout its code lives in and has no option for it, so lobby.ts runs it
from `<output>/root`: a link to each entry of the checkout but `data`,
a new folder that holds only `maps` (links to the given maps; no
credentials or other local data), with node keeping the links' paths
(`--preserve-symlinks`); the root goes once the server ended, since the
capture's readers walk the output folder. target/mp-maps1 played `maps/test/floor.xml`
this way (`text:floor` in the create steps); the checkout's own
`data/maps` is not touched.

### Screenshots for the desktop app's drawing

`PB2_SCREENSHOT=1 node tools/oracle/whole.ts "$PWD/target/screens/<map>" 20 full 24 entry <map>`
plays a test map (or a campaign level, `c24a`) for 61 dispatches
(`PB2_SCREENSHOT_DISPATCHES=<n>`: n; where the `game` layer still moves then,
the tests draw it between its two samples at the moment `render.json` holds) and writes
`original.png` (the window at 800 by 600, the stage at scale 1 from row 100),
`elapsed.txt` and `layer.json`: the `game` layer's `x`, `y` and `scaleX`
after the frame with its two interpolation samples, read without running
game code, and `lightmap.png`, the light map `shadowbmp` shows, where the
map made one. The desktop app's screenshot tests draw the stage at that place
(`apps/desktop/src/desktop/game/tests.rs`). They run one animation frame per
dispatch, each after the time `elapsed.txt` gives (the game's `fps_delta`
at it): the first dispatch comes 10 ms after the level start in these
captures, and the game's speeds average that time over the next ticks, so
a falling gun lands elsewhere with another first step. The capture also writes `draws.json`: the `Math.random()` values the
page drew from the click that plays the map to each dispatch's end, with
the line that drew each; a screenshot test with the file gives the
game's queue those values from the level's start on (its page
declarations take the app's own first), so bots, pain and deaths play as
in the oracle (`the_character_states_match_the_oracle_screenshot`).
`the_page_starts_a_screenshot_map_as_the_oracle_did`
(crates/game/tests/page_replay.rs) runs the same page start and ticks
against the whole frame of every tick of the character states map; it
found three globals the page start left at 0: the hit regions
(`body_hit` 3 and its kin, frame2.js:4792–4800), `dying_after` (30, 4044)
and the saved setting `ragdoll_collide` (true, 2978). `node tools/oracle/image-decode.ts
<image> …` prints how far the pinned Chrome's decoding of an image is from
`ffmpeg`'s, the app's decoder: the tolerance of a comparison comes from it.
The capture also writes the game canvas itself (`canvas.png`, 1600 by 800).
Three tools measure the steps between a file and the window apart:
`node tools/oracle/sheet-drawable.ts target/screens/sheets assets/<sheet>.png …`
writes the drawable Chrome makes of a sprite sheet (the picture at half its
size), `node tools/oracle/fraction-draw.ts target/screens/sheets/decorations.png
target/screens/fraction` draws it a fraction of a pixel off the grid as the
frames are drawn, and `node tools/oracle/canvas-scale.ts target/screens/<map>`
shows the app's own game canvas (`app-canvas.png`, written by the screenshot
tests) the way the page shows its canvas and writes Chrome's window of it
(`canvas-scaled.png`). The app's drawables and fractional drawings match them
to 1 (`the_sheet_drawables_match_the_browsers`,
`the_fractional_draws_match_the_browsers`, which found that Chrome's bilinear
filter weighs a fraction in sixteenths, rounded down), and the app's window
of its canvas matches Chrome's to 1. `node tools/oracle/path-draw.ts
target/screens/paths` draws a character's health bar as the page does (the
frame's precached canvas, the clipped gradient fill under five transforms at
three shares); the app's path drawing matches it to 1
(`the_health_bars_match_the_browsers`). `node tools/oracle/color-matrix.ts
target/screens/color-matrix.json` writes what the page's SVG color matrix
filter makes of opaque and translucent pixels under seven matrices
(`the_color_matrices_match_the_browsers`). The capture also writes
`render.json`: `lastTickEnd`, `renderLead` and `Date.now()` after the
screenshot, from which the drawing took its moment.

**Input during a screenshot.** `PB2_SCREENSHOT_INPUT=<script.json>`
sends an input script before the dispatches it names
(`tools/oracle/screenshot-input.ts`): steps `{ "before": <dispatch>,
"events": [...] }`, each event a pointer move (`{ "move": [x, y] }` in
page pixels), a button pressed or released (`{ "press": "left" }`,
`{ "release": "left" }`) or a key (`{ "keyDown": "D" }`, `{ "keyUp": "D" }`),
sent after the dispatch before it and before that dispatch's frame. A
capturing listener of the window (added through
`EventTarget.prototype.addEventListener`: the page replaces the global
`addEventListener`, `KeyboardEvent` and `MouseEvent`) records every
`keydown`, `keyup`, `mousedown`, `mouseup` and `pointermove` the page
gets in `inputs.json`, with the dispatches before it and its time after
that dispatch's end (a pointer move reaches the page with the next frame,
50 ms later at 20 FPS; a button at once). The screenshot tests give each
recorded event to the page's handler before the frame of the dispatch
after it, the clock moved by that time. `tools/oracle/screens/fire_shots.json`
moves the pointer right of the player at dispatch 40 and holds the left
button from dispatch 50; the fire maps played with it
(`target/screens-input/fire_shots`, `rl_shots`, `plasma_shots`,
`shotgun_shots`, `gl_shots`) show bullets, rockets, plasma, shotgun pellets
and grenades in flight at dispatch 61:
`the_projectiles_in_flight_match_the_oracle_screenshots`.

### Hosted connections and the team-chat label

`target/mp-p2p2`: a 45-tick `duel` match with Second hosting and
`PB2_LOBBY_SECOND_CHAT=10:hello`. The match's starting counter is 19:
`lobby.ts` waits for the peer to connect before it starts sampling. The
lobby socket carries the chat (received at tick 15), the peer the game
state. `peer-frames.jsonl` records each WebRTC packet with the index in
`connections`. A bare acknowledgement on the lobby connection needs no
reply: it stays at receipt rather than moving to the next chat reply.
`replay_hosted_match_network` compares all 44 intervals, both outboxes
included. The log of ended sounds starts before the menus so it includes
`main_song` (dispatch 47); `mp-p2p1` lacked that event.

`target/mp-team-chat4`: a `page_values` match with
`PB2_LOBBY_SCENE=team_chat`, `PB2_LOBBY_LOG=1`, 45 ticks requested, 44
sampled. The whole scope now takes the input-open flag, chat destination,
input text and both chat-key settings. The T key opens the box at tick 24
and Enter closes it at 33; case 463 writes 2 on ticks 24–32 and 0 outside.
`replay_team_chat_network` compares 43 intervals. `mp-team-chat2` had no
keyboard dispatch counters and `mp-team-chat3` lacked the open flag.

Run both captures' ticks with `PB2_WHOLE_ROOTS=target/mp-team-chat4,target/mp-p2p2`
and the `replay_on_enter_frame` test (89 ticks); run the intervals with
`--ignored` and the two network tests above.
