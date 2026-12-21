/// Initial speed of all three clocks. Port of game/scripts/frame2.js:2439–2441.
pub(crate) const INITIAL: f64 = 0.5;
/// Default offline interval in milliseconds. Port of game/scripts/frame2.js:2452,5549–5551.
pub(crate) const INTERVAL: f64 = 1000.0 / 30.0;
/// Weight of the previous sample. Port of game/scripts/frame2.js:5549–5551.
pub(crate) const HISTORY: f64 = 3.0;
/// Combined sample weights. Port of game/scripts/frame2.js:5549–5551.
pub(crate) const TOTAL: f64 = 4.0;
/// Minimum world and local speed. Port of game/scripts/frame2.js:5622–5626.
pub(crate) const MINIMUM: f64 = 0.01;
/// Offline ceiling. Port of game/scripts/frame2.js:5614–5618.
pub(crate) const MAXIMUM: f64 = 2.0;
