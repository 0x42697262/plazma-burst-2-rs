/// Port of game/scripts/frame2.js:12411–12412.
pub(crate) const HEAD_ONLY: core::ops::RangeInclusive<u16> = 40..=48;
/// Port of game/scripts/frame2.js:12414–12415.
pub(crate) const SPECIAL_HEAD: u16 = 61;
/// Port of game/scripts/frame2.js:12415.
pub(crate) const SPECIAL_BODY: u16 = 3;
/// Port of game/scripts/frame2.js:7940.
pub(crate) const REVERSE_KNEE: u16 = 34;
/// Vertical toe atom offset. Port of game/scripts/frame2.js:7785.
pub(crate) const TOE: f64 = -31. - 3.;
/// Leg atom offset. Port of game/scripts/frame2.js:7789–7790.
pub(crate) const LEG: f64 = -3.;
/// Horizontal displacement on each side. Port of game/scripts/frame2.js:7789–7793.
pub(crate) const SPREAD: f64 = 5.;
/// Port of game/scripts/frame2.js:7792–7793.
pub(crate) const HAND: f64 = TOE - 23. + 30.;
/// Port of game/scripts/frame2.js:7802.
pub(crate) const HEAD_END: f64 = TOE - 25. - 4. - 9.;
/// Port of game/scripts/frame2.js:7927,8017.
pub(crate) const BACK: f64 = 2.;
/// Port of game/scripts/frame2.js:7987–7988.
pub(crate) const BODY_OFFSET: f64 = 1.5;
/// Port of game/scripts/frame2.js:8003–8004.
pub(crate) const SHOULDER: f64 = 23.5;
/// Port of game/scripts/frame2.js:8030–8031.
pub(crate) const HEAD: f64 = 29.;
/// Port of game/scripts/frame2.js:7923.
pub(crate) const HALF_TURN: f64 = 180.;
/// Spawn limb distances exceed the upper clamps. Port of game/scripts/frame2.js:7943–7959.
pub(crate) const LEG_EXTENSION: f64 = 120.;
/// Port of game/scripts/frame2.js:7956–7959.
pub(crate) const ARM_EXTENSION: f64 = 60.;
/// Port of game/scripts/frame2.js:7943–7946.
pub(crate) const LEG_LENGTH: f64 = 31.;
/// Port of game/scripts/frame2.js:7956–7959.
pub(crate) const ARM_LENGTH: f64 = 30.;
/// Port of game/scripts/frame2.js:7795.
pub(crate) const TORSO_LENGTH: f64 = 23.;
