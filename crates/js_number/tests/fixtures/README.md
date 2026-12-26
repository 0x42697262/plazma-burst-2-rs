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

node-pow-parse.txt was recorded with Node 26 (V8 14.6.202.34), not the
pinned browser. After the schema line, `pow` rows give base, exponent and
`Math.pow(base, exponent)`, and `parse` rows give an input and
`parseInt(value)`, each as hexadecimal binary64 words. These operations appear
at game/scripts/frame2.js:24811,24862 and 24477. The inputs cover the speed
factors used with 0.95, ECMAScript special cases and the exponent notation
boundaries of `Number.prototype.toString`.

browser-pow.txt was recorded in Chrome for Testing 156.0.8078.4 on Linux x86_64
from a blank page with `Math.pow(base, exponent)`, in the schema of the `pow`
rows above. It holds a grid of special bases and exponents, random powers,
results near overflow and underflow, and 400 powers where fdlibm's `pow`
(the `libm` crate) differs from the browser by one bit. Node 26 gives the same
bits for all of them and for 400,000 more inputs. The power appears at
game/scripts/frame2.js:23595 (`morph_with_time_scale`), 24811 and 24862.

node-asin-acos.txt was recorded with Node 26 (V8 14.6.202.34): `asin` and
`acos` rows give an input and `Math.asin(value)` or `Math.acos(value)` as
hexadecimal binary64 words. The inputs are signed zeros, the branch bounds of
fdlibm's `__ieee754_asin` and `__ieee754_acos` (one half, 2^-26, 2^-57, one and
its neighbors), subnormals, infinities, NaN, 600 xorshift draws in [-1, 1),
200 just below one and 200 below 2^-20. Trigger actions 204 and 205 call them.
Node's V8 computes them with fdlibm; the pinned browser does not (below).

browser-asin-acos.txt was recorded in Chrome for Testing 156.0.8078.4 on Linux
x86_64 by `tools/oracle/browser-arcs.ts`, for the inputs of node-asin-acos.txt,
in the same schema, from a blank page whose functions ran 20,000 times first;
called cold on a new page the out-of-domain rows give the same NaN. Out of
[-1, 1] it gives `7ff8000000000000` (a NaN input comes back as it came,
browser-math.txt) where Node gives
`7ff4000000000000`, and 78 finite results differ from Node's by one unit in
the last place: every finite result is the correctly rounded one (checked
against an 80-digit `decimal` evaluation in Python), which glibc 2.44's
`asin` misses on 2 of them. `pb2_js_number::js_asin` and `js_acos` match all
rows (`arc_functions_match_browser_bits`).

browser-math.txt was recorded in Chrome for Testing 156.0.8078.4 on Linux
x86_64 by `tools/oracle/browser-math.ts`: rows `<function> <input> [<second
input>] <result>` in hexadecimal binary64 words for `Math.sin`, `cos`,
`asin`, `acos`, `atan2`, `sqrt`, `floor`, `ceil`, `round`, `abs`, `sign`,
`min`, `max`, `pow`, `value | 0`, `parseInt` and `parseFloat` of a number,
each called in code V8 compiled with TurboFan (forced through natives
syntax, without concurrent compilation, so the tier does not depend on
timing). The inputs are signed zeros, infinities, the NaNs `7ff8…` and
`fff8…`, subnormals, the bounds of each port's branches, the ranges the game
passes (angles, degrees, positions, distances, speed factors) and xorshift
draws, about 2,000 per function. The same tool at `--scale 10` (246,634
rows) gives the same bits in the interpreter as in TurboFan; Maglev differs
only in `Math.min` and `Math.max` of a NaN, which give `ffffffffffffffff`
there. A signaling NaN (`7ff4…`) comes back quiet or not depending on the
tier, so none is recorded. The sine, cosine and arc tangent are correctly
rounded, except that the sine of a tiny angle is `x - x * 2^-54` with the
product rounded and `atan2` of a nonzero value that rounds to zero against a
finite one is `+0`.

browser-pow-special.txt holds 90 powers recorded the same way with
`--pairs`: random powers whose results fall in the overflow and underflow
cases of the routine (`exponent * ln(base)` above 512 or below -708), kept
where fusing one of its three products there or not changes the result,
30 for each product. The browser fuses the overflow case's and rounds both
underflow products before adding.
