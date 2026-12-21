use crate::bone::Transform;

/// Port of game/scripts/frame2.js:17785–17788.
pub(crate) const HALF: f64 = 0.5;
/// Port of game/scripts/frame2.js:17811.
pub(crate) const PRIOR_THRESHOLD: f64 = 0.2;
/// Port of game/scripts/frame2.js:17832–17833.
pub(crate) const HISTORY: f64 = 4.;
/// Port of game/scripts/frame2.js:17832–17833.
pub(crate) const BLEND: f64 = 0.2;
/// Port of game/scripts/frame2.js:20421–20442.
pub(crate) const ARM_INTERVAL: f64 = 30.;
/// Port of game/scripts/frame2.js:20426–20430.
pub(crate) const ARM_FOLDED: Transform = Transform::new(-14.6, 3.5, -63.3);
/// Port of game/scripts/frame2.js:20426–20442.
pub(crate) const ARM_BENT: Transform = Transform::new(-13.1, 7.5, -54.3);
/// Port of game/scripts/frame2.js:20436–20439.
pub(crate) const ARM_EXTENDED: Transform = Transform::new(-3.05, 13.7, 0.);
/// Port of game/scripts/frame2.js:20430.
pub(crate) const SHOULDER_FOLDED: f64 = 61.3;
/// Port of game/scripts/frame2.js:20430,20441.
pub(crate) const SHOULDER_BENT: f64 = 42.3;
/// Port of game/scripts/frame2.js:20479–20512.
pub(crate) const FIRST: f64 = 60.;
/// Port of game/scripts/frame2.js:20495.
pub(crate) const SECOND: f64 = 90.;
/// Port of game/scripts/frame2.js:20497,20512.
pub(crate) const INTERVAL: f64 = 30.;
/// Port of game/scripts/frame2.js:20497.
pub(crate) const BENT_PHASE: f64 = 2.;
/// Port of game/scripts/frame2.js:20512.
pub(crate) const OPEN_PHASE: f64 = 3.;
/// Port of game/scripts/frame2.js:20484–20486.
pub(crate) const FOOT_FOLDED: Transform = Transform::new(-8.35, 9.75, 3.4);
/// Port of game/scripts/frame2.js:20484–20486,20500–20502.
pub(crate) const FOOT_BENT: Transform = Transform::new(-7.9, 13.25, 14.);
/// Port of game/scripts/frame2.js:20500–20502,20515–20517.
pub(crate) const FOOT_OPEN: Transform = Transform::new(-6.9, 20.75, 6.8);
/// Port of game/scripts/frame2.js:20515–20517.
pub(crate) const FOOT_STRAIGHT: Transform = Transform::new(-4.35, 29.95, 0.);
/// Port of game/scripts/frame2.js:20446–20456.
pub(crate) const FORWARD: [Transform; 3] = [
    Transform::new(9.1, 7.85, 85.3),
    Transform::new(8.7, 6.75, 65.),
    Transform::new(5.35, 8.95, 40.4),
];
/// Port of game/scripts/frame2.js:20460–20474.
pub(crate) const REVERSED: [Transform; 3] = [
    Transform::new(-6.1, 2.4, -10.7),
    Transform::new(-5., 0.35, -3.2),
    Transform::new(-4.4, 6.25, -4.6),
];
/// Port of game/scripts/frame2.js:20519–20521.
pub(crate) const STRAIGHT: Transform = Transform::new(-0.3, 14.1, 6.3);
/// Port of game/scripts/frame2.js:20492,20508.
pub(crate) const FOLDED_ANGLE: f64 = -55.4;
/// Port of game/scripts/frame2.js:20508,20523.
pub(crate) const OPEN_ANGLE: f64 = -39.4;
/// Port of game/scripts/frame2.js:20523.
pub(crate) const STRAIGHT_ANGLE: f64 = 8.5;
