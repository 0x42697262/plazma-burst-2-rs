# Source inventory snapshots

The Acorn parser records source locations and stable probe IDs. The JSONL
snapshots feed the [function checklist](../checklist/README.md) and the
[oracle's V8 coverage sidecars](../tools/oracle/formats.md#precise-coverage-sidecars).
`sources.json` pins the input script bytes. `reads.json` records source
reads for settings and input probes.

With Node dependencies and the pinned game and Flash trees installed, run
`node tools/inventory/generate.ts` to check the snapshots against source.
`node tools/inventory/check.ts` also checks archive digests and coverage
IDs. It checks pinned hashes and sidecars in checkouts without the game files.
