//! Atom integration: gravity, pushers, water, atom-atom collisions, world
//! contacts and sleep, followed by the constraint solver.
use crate::script_value::ScriptValue;
use alloc::vec::Vec;

/// Gun fields read by atom collisions.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Gun {
    /// Player index holding the gun, `-1` for none.
    pub picken_by: f64,
    /// Slot in use.
    pub io: bool,
    /// Vehicle weapon flag.
    pub forcars: bool,
}

/// Pusher regions by pusher index.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Pushers {
    /// Left edges.
    pub pushx: Vec<f64>,
    /// Top edges.
    pub pushy: Vec<f64>,
    /// Right edges.
    pub pushw: Vec<f64>,
    /// Bottom edges.
    pub pushh: Vec<f64>,
    /// Horizontal acceleration.
    pub pushtox: Vec<f64>,
    /// Vertical acceleration.
    pub pushtoy: Vec<f64>,
}

/// Water regions by water index.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Water {
    /// Left edges.
    pub wax: Vec<f64>,
    /// Top edges.
    pub way: Vec<f64>,
    /// Widths.
    pub waw: Vec<f64>,
    /// Heights.
    pub wah: Vec<f64>,
    /// Friction flags; read at `ainwater_shape`, which can be `-1`.
    pub wa_friction: Vec<ScriptValue>,
}
