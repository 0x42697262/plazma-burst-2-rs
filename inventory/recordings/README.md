# Frozen browser recordings

27 recordings from the complete HTML5 v1769098419 game in Chrome for
Testing 156.0.8078.4, each with six settings (20, 30 and 60 Hz, full and
lite) on a map under `maps/test/`. The coverage sidecar of each
(`*.coverage.gz`) records the source ranges V8 executed;
`tools/inventory/check.ts` checks every sidecar against its archive and
the pinned sources. The archive layout is in the
[archive format](../../tools/oracle/formats.md#frozen-schema-2-archives).
The fitted simulation that replayed them was removed; the translated game
is checked against the captures of `tools/oracle` instead.
