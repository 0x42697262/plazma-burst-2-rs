//! The properties `bullet_logic` adds to a projectile object as it flies;
//! a new projectile (`new_bullet`) has none of them.
use crate::script_value::ScriptValue;

/// Properties of a projectile that `bullet_logic` and its callees write.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Flight {
    /// Horizontal position before the last step, `lx`: `undefined`
    /// until the first step sets it.
    pub lx: ScriptValue,
    /// Vertical position before the last step, `ly`.
    pub ly: ScriptValue,
    /// Slot in `shnades` of the shield this grenade made, `childsh`:
    /// `undefined` until the shield is made.
    pub childsh: ScriptValue,
    /// Horizontal position the shield grenade stays at, `stuckx`: `None`
    /// for `undefined` until it opens, then the network's state moves it.
    pub stuckx: Option<f64>,
    /// Vertical position the shield grenade stays at, `stucky`, as
    /// [`Flight::stuckx`].
    pub stucky: Option<f64>,
    /// `base.scaleX` and `base.scaleY` of the open shield grenade's
    /// clip; display only.
    pub base_scale: f64,
    /// `base.shield_outer.alpha`, the alpha of the shield's outer ring
    /// (Flash `base.ounr`), written and read back at 28845.
    pub outer_ring_alpha: f64,
    /// `base.shield_inner.alpha`, the alpha of the shield's inner ring
    /// (Flash `base.innr`); display only.
    pub inner_ring_alpha: f64,
}
