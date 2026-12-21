# Physics samples

The initial floor pilot covers one tick of the authored floor map at 60 Hz, full
quality, scene entry. It uses the HTML5 build pinned in tools/oracle/build.json.
The two files are gzip-compressed Node V8 serialization streams. Each contains a
map keyed by the declaration line in frame2.js. Join pairs by ordinal within the
same function. The tick index starts at zero. Number records hold the low and high
32-bit words of a binary64 value. References address the graph's objects array.

The type profile counts captured argument and global paths at entry and exit,
plus return values. Array indices are pooled under []. Local variables within a
function, nested boundary calls, and branch attribution to individual calls are
pending. These samples are partial and carry no checklist pass.

Regenerate the profile and scan report from the repository root with
`node tools/oracle/physics-report.ts target/physics-scan crates/game/tests/fixtures target`.

The coverage report combines the pilot sample counts with V8 discovery across
27 authored scenes at 20, 30 and 60 Hz in full and lite modes. The scan columns
count inventory branch sites observed during at least one tick or still unseen.
An unseen site has no reachability verdict. A zero total means the inventory
lists no branches for that declaration. For example, limit contains two tests
in the source and has no branch rows in the inventory.

## Player samples

`player-floor-20-full/` keeps only the `turn_bone` group (frame2.js:17783) of
the floor scene at 20 Hz, full quality, captured with `PB2_SCOPE=player` by
`sh tools/oracle/player-capture.sh "$PWD/target/player-values"`. The full
captures of all player scenes stay in `target/player-values/`.
