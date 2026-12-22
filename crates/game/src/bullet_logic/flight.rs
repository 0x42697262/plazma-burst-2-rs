//! The properties `bullet_logic` adds to a projectile object as it flies;
//! a new projectile (`new_bullet`, frame2.js:31432) has none of them.
use crate::script_value::ScriptValue;

/// Properties of a projectile that `bullet_logic` and its callees write.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Flight {
    /// Horizontal position before the last step, `lx` (`$oIОMeТ`):
    /// `undefined` until the first step sets it (frame2.js:28736).
    pub lx: ScriptValue,
    /// Vertical position before the last step, `ly` (`$1рМоОМ`).
    pub ly: ScriptValue,
    /// Slot in `shnades` of the shield this grenade made, `childsh`
    /// (`$loАМM`): `undefined` until the shield is made (frame2.js:28896).
    pub childsh: ScriptValue,
    /// Horizontal position the shield grenade stays at, `stuckx`
    /// (`$рeТo0М`): set when it opens (frame2.js:28883) or by the network
    /// (23344), before any read (28850).
    pub stuckx: f64,
    /// Vertical position the shield grenade stays at, `stucky`
    /// (`$ОНо1сO`), as [`Flight::stuckx`].
    pub stucky: f64,
    /// `base.scaleX` and `base.scaleY` of the open shield grenade's clip
    /// (frame2.js:28826); display only.
    pub base_scale: f64,
    /// `base.$НеTIeО.alpha`, the alpha of the shield's outer ring (Flash
    /// `base.ounr`), written at frame2.js:28843 and 28881 and read back at
    /// 28845.
    pub outer_ring_alpha: f64,
    /// `base.$ОMpTTO.alpha`, the alpha of the shield's inner ring (Flash
    /// `base.innr`), frame2.js:28845 and 28882; display only.
    pub inner_ring_alpha: f64,
}
