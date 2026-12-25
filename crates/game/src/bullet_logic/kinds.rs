//! The projectile classes `cclass`, globals declared once and
//! never written again.

/// Class 0: a plain bullet, which ricochets off a wall it grazes.
pub(crate) const BULLET: f64 = 0.0;

/// Class 1: a rocket, which speeds up and explodes.
pub(crate) const ROCKET: f64 = 1.0;

/// Class 2: a rail, which moves many steps a tick.
pub(crate) const RAIL: f64 = 2.0;

/// Class 3: the sword's swing ([`crate::fire`] makes it), which
/// turns grenades back.
pub(crate) const SWORD: f64 = 3.0;

/// Class 4: a launched grenade riding an atom.
pub(crate) const LAUNCHED_GRENADE: f64 = 4.0;

/// Class 5: a plasma ball, which explodes.
pub(crate) const PLASMA: f64 = 5.0;

/// Class 6: a hand grenade riding an atom.
pub(crate) const HAND_GRENADE: f64 = 6.0;
