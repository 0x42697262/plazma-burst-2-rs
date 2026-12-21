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
