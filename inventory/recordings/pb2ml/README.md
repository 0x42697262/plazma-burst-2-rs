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
- It is the stock game: no hooks, no mods, no console setting changed
  from its default, and no console command run while recording except the
  recorder's own (`movelog`), `help` and `pos`.
- It is singleplayer (a received message cannot be replayed yet), with a
  local character, one FPS and physics quality throughout, no gap, no
  level restart, and its end event.
- Its map is a campaign level (`c0a` to `c41a`) or a test map of
  `maps/test/`.

## Replaying one

With the oracle set up as in [tools/oracle/README.md](../../../tools/oracle/README.md)
(`PB2_CHROMIUM`, `FLASH_SCRIPTS`, the local certificate), from the
repository root, into a new absolute directory:

```sh
node tools/oracle/replay-recording.ts inventory/recordings/pb2ml/<file>.pb2ml "$PWD/target/recorded-play/<name>"
```

It prints the result and writes `<directory>/replay/replay.json`: whether
the first 20 random values matched the seed, how many frames matched, and
the first divergent frame, slot and field, the first read the stream did
not have, or the tick that dispatched wrongly. Exit status 0 means every
frame matched.

Add `--samples` to sample the whole frame during the replay as well
(`<directory>/scan`, then `<directory>/samples`). Under
`target/recorded-play/`, `cargo test -p pb2_game --all-features --test
replay_on_enter_frame` then checks the translated game on those frames.
