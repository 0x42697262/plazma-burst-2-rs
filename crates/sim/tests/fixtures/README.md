# Frozen browser regressions

`whole/` holds 27 recordings from the complete HTML5 v1769098419 game
in Chrome for Testing 156.0.8078.4. Each archive contains six settings
(20, 30 and 60 Hz, full and lite). The maps are under `maps/test/`.
The tests compare the supported projection at each dispatch. The
coverage sidecar records executed source ranges from V8.

`previous-clock/` holds the earlier pinch recording and its sidecar.
It exercises a different startup clock schedule in the Rust replay.

See the [oracle README](../../../../tools/oracle/README.md#replay-committed-archives)
for the replay commands and the [archive format](../../../../tools/oracle/formats.md#frozen-schema-2-archives)
for the wire layout. The [field list](frozen-field-exclusions.list)
records presentation and account fields excluded from value comparison.
