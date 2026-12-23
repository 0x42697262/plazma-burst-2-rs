# Replay recordings (`.pb2ml`)

Put players' `.pb2ml` replay recordings (format version 2) here, one file
each. They are not committed: `.gitignore` leaves out every `*.pb2ml` of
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
  Console settings changed from their defaults are accepted with
  `--settings-inert` when every feature that reads them was off.
- It is singleplayer (a received message cannot be replayed yet), with a
  local character, one FPS and physics quality throughout, no level
  restart (`--from-restart` starts at the last one), and its end event.
  A pause is replayed with `--pause-key P` (the default) or
  `--pause-key Escape`: press the same key when recording.
- Its map is a campaign level (`c0a` to `c41a`) or a test map of
  `maps/test/`.
- It starts with the level: the replay compares from the recording's
  first frame, so the state there must be the level's start. Arm the
  recorder before entering the level (`movelog start --replay --keep`);
  a recording started in the middle of a level diverges at frame 0.

The recording does not hold the difficulty or the game save, so the
replay asks for them: `--difficulty impossible|hard|normal|easy` and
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
node tools/oracle/replay-recording.ts inventory/recordings/pb2ml/<file>.pb2ml "$PWD/target/recorded-play/<name>" --difficulty normal --save fresh
```

It runs a probe to the level's first frame (`<directory>/probe`), then
the replay, prints the result and writes `<directory>/replay/replay.json`:
whether the first 20 random values matched the seed, how many frames
matched, and the first divergent frame, slot and field, the first read the
stream did not have, or the dispatch that went wrong. Exit status 0 means every
frame matched.

Add `--samples` to sample the whole frame during the replay as well
(`<directory>/scan`, then `<directory>/samples`). Under
`target/recorded-play/`, `cargo test -p pb2_game --all-features --test
replay_on_enter_frame` then checks the translated game on those frames.
