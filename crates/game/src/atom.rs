//! Atom arrays and the objects that own atoms.
use crate::contact::Player;
use alloc::vec::Vec;
use pb2_js_number::to_int32;

/// Parallel per-atom arrays, indexed by atom.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Atoms {
    /// Horizontal positions.
    pub ax: Vec<f64>,
    /// Vertical positions.
    pub ay: Vec<f64>,
    /// Horizontal speeds.
    pub atox: Vec<f64>,
    /// Vertical speeds.
    pub atoy: Vec<f64>,
    /// Radii.
    pub arad: Vec<f64>,
    /// Round atoms roll instead of sliding.
    pub around: Vec<bool>,
    /// Materials selecting the impact response.
    pub amat: Vec<f64>,
    /// Collision flags. The original array can be shorter than the atom count,
    /// so a missing slot reads as `undefined`.
    pub acollided: Vec<Option<f64>>,
    /// Owner indices: a player, or an owner base plus a barrel, vehicle or projectile.
    pub aof: Vec<f64>,
    /// Previous horizontal positions.
    pub lax: Vec<f64>,
    /// Previous vertical positions.
    pub lay: Vec<f64>,
}

/// Barrel fields accessed by atom contact.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Barrel {
    /// Health.
    pub hea: f64,
}

/// Vehicle fields accessed by atom contact.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Vehicle {
    /// Health.
    pub hea: f64,
}

/// Projectile fields accessed by atom contact.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Projectile {
    /// Display frame that identifies the projectile kind.
    pub current_frame: f64,
    /// Ticks lived.
    pub life: f64,
    /// Lifetime limit.
    pub maxbulletlife: f64,
}

/// Atoms and the objects that own them.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct World {
    /// Atom arrays.
    pub atoms: Atoms,
    /// Characters by player index.
    pub mens: Vec<Player>,
    /// Barrels by barrel index.
    pub barrels: Vec<Barrel>,
    /// Vehicles by vehicle index.
    pub vehicles: Vec<Vehicle>,
    /// Projectile slots; empty slots hold `null` in the original.
    pub puls: Vec<Option<Projectile>>,
}

/// Array slot named by a number, or `None` where the original property
/// lookup would not address an array element.
#[must_use]
#[expect(
    clippy::float_cmp,
    reason = "Only an exact integer names an array element"
)]
pub fn slot(value: f64) -> Option<usize> {
    let whole = u32::try_from(to_int32(value)).ok()?;
    if f64::from(whole) == value {
        return usize::try_from(whole).ok();
    }
    None
}

/// Number value of an array index, as the original loop variables hold it.
#[must_use]
pub fn index_value(index: usize) -> Option<f64> {
    u32::try_from(index).ok().map(f64::from)
}
