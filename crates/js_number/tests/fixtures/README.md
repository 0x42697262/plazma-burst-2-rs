# Browser number observations

Captured before the Rust implementation using an offline blank page in Chrome
for Testing 156.0.8078.4 on Linux x86_64. The page applied `Math.round(value)`
and `~~value` directly to each input. These operations appear in build
v1769098419 at game/scripts/frame2.js:20291–20292 and 11446,11453.

After the schema line each row gives input bits, rounded bits and signed decimal
integer output. The first two columns came from DataView.setFloat64 followed
by getBigUint64 in big-endian order, formatted as 16 hexadecimal digits.
Adjacent rows pair each value with its negation. They include both zeros,
subnormals, the closest representable neighbors of one half, signed and
unsigned 32-bit boundaries, values beyond safe integer precision, infinities
and quiet NaNs. NaN bit observations apply only to the recorded inputs.

geometry.txt is a second capture with the same browser, input set and
schema line. Each row contains three hexadecimal binary64 words for the
input, `Math.floor(value)` and `Math.sqrt(value)`. These operations appear at
game/scripts/frame2.js:6914–6915 and 11453. The observed negative-domain
square roots have the negative quiet NaN pattern on this browser and CPU.
