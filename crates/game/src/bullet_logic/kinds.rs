//! The projectile classes `cclass`, globals declared once at
//! frame2.js:4779–4786 and never written again.

/// Class 0 (`$0НА0o`): a plain bullet, which ricochets off a wall it
/// grazes.
///
/// Original: `$0НА0o`, game/scripts/frame2.js:4779–4779
pub(crate) const BULLET: f64 = 0.0;

/// Class 1 (`$МA1ре`): a rocket, which speeds up and explodes.
///
/// Original: `$МA1ре`, game/scripts/frame2.js:4780–4780
pub(crate) const ROCKET: f64 = 1.0;

/// Class 2 (`$OeесA`): a rail, which moves many steps a tick.
///
/// Original: `$OeесA`, game/scripts/frame2.js:4781–4781
pub(crate) const RAIL: f64 = 2.0;

/// Class 3 (`$O1есo`): the sword's swing ([`crate::fire`] makes it),
/// which turns grenades back.
///
/// Original: `$O1есo`, game/scripts/frame2.js:4782–4782
pub(crate) const SWORD: f64 = 3.0;

/// Class 4 (`$АМeеM`): a launched grenade riding an atom.
///
/// Original: `$АМeеM`, game/scripts/frame2.js:4783–4783
pub(crate) const LAUNCHED_GRENADE: f64 = 4.0;

/// Class 5 (`$МО1еH`): a plasma ball, which explodes.
///
/// Original: `$МО1еH`, game/scripts/frame2.js:4784–4784
pub(crate) const PLASMA: f64 = 5.0;

/// Class 6 (`$НТIТo`): a hand grenade riding an atom.
///
/// Original: `$НТIТo`, game/scripts/frame2.js:4785–4785
pub(crate) const HAND_GRENADE: f64 = 6.0;
