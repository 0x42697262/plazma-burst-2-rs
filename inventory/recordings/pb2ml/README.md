# Replay recordings (`.pb2ml`)

Put players' `.pb2ml` replay recordings (format version 5, or 2 to 4) here, one
file each. They are not committed: `.gitignore` leaves out every `*.pb2ml` of
this folder, because a recording is a person's play.

## What a recording must be

The oracle replays a recording only when all of these hold; otherwise it
prints every reason and stops:

- It is a replay recording: it has the REPLAY chunk with the V8 random
  seed, the first 20 random values, and the stream of clock reads and
  random calls from page load (not cut at its start, no lost entries).
- It was recorded on the game build the oracle pins,
  `tools/oracle/build.json` (`v1769098419`).
- It is the stock game: no hooks, no mods, and no console command run
  while recording except the recorder's own (`movelog`), `help` and `pos`.
  Console settings changed from their defaults are accepted when every
  feature that reads them was off: version 3 files say so (the REPLAY
  chunk's setting owners and features), version 2 files need
  `--settings-inert`.
- It is singleplayer (a received message cannot be replayed yet), with a
  local character, no level restart (`--from-restart` starts at the last
  one), and its end event. Version 3: pauses and FPS or physics changes
  made in the game's menus replay from the recorded events, and the
  pointer must not be locked. Version 2: one FPS and physics quality
  throughout, and a pause is replayed with `--pause-key P` (the default)
  or `--pause-key Escape`: press the same key when recording.
- Its map is a campaign level (`c0a` to `c41a`) or a test map of
  `maps/test/`.
- It starts with the level: the replay compares from the recording's
  first frame, so the state there must be the level's start. Arm the
  recorder before entering the level (`movelog start --replay --keep`);
  a recording started in the middle of a level diverges at frame 0.

## Making a recording that replays

A version 3 or later recording holds the game save, difficulty, settings,
window and every input event, so the replay needs no flags; a version 5
recording replays exactly from page load (`tools/oracle/replay-load.ts`).
Record it this way:

1. Start the app (or reload the game page) so the page has played no
   level yet: the game's frame-time averages (frame2.js:5535–5550) carry
   over from every level played before in the same page, and the START
   chunk does not hold them, so a replay from START diverges on the first
   tick (tools/oracle/README.md, "Version 3"). A replay from page load
   computes them itself, levels played before the recording included.
2. In the main menu, open the console and run `movelog start --replay`
   (the recorder waits for the level start). Close the console.
3. Choose the level and the difficulty, and play. Pausing, the Esc menu
   and the FPS and physics settings are fine; console commands other
   than `movelog`, `help` and `pos` are not.
4. Do not lock the pointer (the `LOCK_CURSOR` setting off): a headless
   page cannot lock it.
5. Finish or leave the level; the recording ends when the level does.
   Keep the window size the same while playing.

Features whose settings are listed in the file must be off, except the
recorder's own: the replay prints the settings whose feature was off and
refuses the others.

## Version 2

A version 2 recording does not hold the difficulty or the game save, so
the replay asks for them: `--difficulty impossible|hard|normal|easy` and
`--save fresh` (a new profile with the campaign progress the level needs)
or `--save <file.json>` with the text of the recording browser's
`localStorage` item `plazma_burst2`. The menus the player went through do
not matter: the replay reaches the level by its own path and lines up the
random sequence and the clock at the level's start.

## Replaying one

With the oracle set up as in [tools/oracle/README.md](../../../tools/oracle/README.md)
(`PB2_CHROMIUM`, `FLASH_SCRIPTS`, the local certificate), from the
repository root, into a new absolute directory:

```sh
node tools/oracle/replay-recording.ts inventory/recordings/pb2ml/<file>.pb2ml "$PWD/target/recorded-play/<name>"
```

(add `--difficulty normal --save fresh` for a version 2 file).

It runs probes to the level's first frame (`<directory>/probe1` …), then
the replay, prints the result and writes `<directory>/replay/replay.json`:
whether the first 20 random values matched the seed, how many frames
matched, and the first divergent frame, slot and field, the first read the
stream did not have, or the dispatch that went wrong. Exit status 0 means every
frame matched.

Add `--samples` to sample the whole frame during the replay as well
(`<directory>/scan`, then `<directory>/samples`). Under
`target/recorded-play/`, `cargo test -p pb2_game --all-features --test
replay_on_enter_frame` then checks the translated game on those frames.

## As an input script

`tools/oracle/input-script-capture.sh` plays a recording (version 2 to 4)
as an input script: the oracle starts the level its own deterministic way
and gives the recorded input at the same level frames, then samples every
tick for `replay_input_scripts`. See tools/oracle/README.md, "Recordings
as input scripts". Version 4 files are read; their task markers are kept
as `task` entries with their fields and the PAGE chunk is read.
`tools/oracle/replay-load.ts` replays a version 4 or 5 file from page load
by its task markers. A version 4 file stops where the recorded page got an
answer from outside the game's folder (the login answer of a page with the
`login` cookie). A version 5 file (the recorder's fresh session with only
the save) replays exactly: 2026-12-24_03-12-08_c7a matches every stream
entry and all 3,033 frames, through the level's end (tools/oracle/README.md,
"Version 5").

