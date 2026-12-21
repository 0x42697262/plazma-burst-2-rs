/// Downward acceleration at default settings. Port of game/scripts/frame2.js:4685.
pub(crate) const GRAVITY: f64 = 0.5;
/// Resting feet overlap the top face. Port of game/scripts/frame2.js:24076.
pub(crate) const FLOOR_OVERLAP: f64 = 1.0;

/// Vertical distance from the feet to the query point. Port of game/scripts/frame2.js:36060.
#[cfg(feature = "wall-grid")]
pub(crate) const QUERY_HEIGHT: f64 = 40.0;
