//! The block-scoped locals of one pass of `bullet_logic`'s inner loop
//! (the `for` over `i7`, frame2.js:28411–28440): each pass declares them
//! anew with `let` (28442, 28452–28454).
use crate::script_value::ScriptValue;

/// The `let` locals of one pass, and the projectile index `i`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pass {
    /// The projectile slot, the loop variable `i` of the outer loop
    /// (`var i`, frame2.js:28394).
    pub index: f64,
    /// `rx` (`let rx=undefined`, 28452): where the projectile hit,
    /// horizontal; `undefined` until a hit sets it.
    pub rx: ScriptValue,
    /// `ry` (`let ry=undefined`, 28453), vertical.
    pub ry: ScriptValue,
    /// `$сI0рp` (`let $сI0рp=-1`, 28454): the side of the wall or door
    /// the projectile hit, 0 to 3, `-2` when it started inside one, `-1`
    /// for none. The global `i6` of the same obfuscated name is only
    /// written at 28402, outside this `let`'s block.
    pub side: f64,
    /// `$AeеolО` (`let $AeеolО=null`, 28442) holds the wall hit closure
    /// (29365–29585) once a wall or door is hit; it runs at 30584–30588.
    /// The closure reads `rx`, `ry` and `$сI0рp` when it runs, so this
    /// only records that it was made.
    pub has_wall_hit: bool,
}

impl Pass {
    /// The locals as a pass declares them.
    pub(crate) fn new(index: f64) -> Self {
        Self {
            index,
            rx: ScriptValue::Undefined,
            ry: ScriptValue::Undefined,
            side: -1.0,
            has_wall_hit: false,
        }
    }
}
