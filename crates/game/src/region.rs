//! Map regions, the triggers and timers they start, as `PlayerLogic`
//! reads and writes them.
use crate::atom::slot;
use crate::script_value::string_to_number;
use alloc::string::String;

/// The `use_target` property of a region: a trigger or timer index.
///
/// The map loader stores the text of the map when it starts with `#`, and
/// otherwise `parseInt` of it (frame2.js:11201–11204); after loading,
/// `$cIсA1` (frame2.js:12715) replaces a known `#` name with its index and
/// an integer text with the integer, and leaves any other text a string.
#[derive(Debug, Clone, PartialEq)]
pub enum UseTarget {
    /// A number: an index, `-1` for none, or NaN.
    Index(f64),
    /// Text left unresolved. Such text is never the canonical text of an
    /// array index, because `$cIсA1` converts those, so it names no
    /// element of `triggers` or `timers`.
    Name(String),
}

impl Default for UseTarget {
    fn default() -> Self {
        Self::Index(-1.0)
    }
}

impl UseTarget {
    /// `use_target != -1`: text converts with [`string_to_number`] first.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn is_set(&self) -> bool {
        match self {
            Self::Index(index) => *index != -1.0,
            Self::Name(name) => string_to_number(name) != -1.0,
        }
    }

    /// `ondeath !== -1`: text is never strictly equal to a number.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares strictly")]
    pub fn is_not_strictly_minus_one(&self) -> bool {
        match self {
            Self::Index(index) => *index != -1.0,
            Self::Name(_) => true,
        }
    }

    /// The array slot `list[use_target]` reads; `None` where it reads
    /// `undefined`.
    #[must_use]
    pub fn slot(&self) -> Option<usize> {
        match self {
            Self::Index(index) => slot(*index),
            Self::Name(_) => None,
        }
    }
}

/// One map region, an element of `regions`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Region {
    /// Left edge, the property `x`.
    pub position_horizontal: f64,
    /// Top edge, the property `y`.
    pub position_vertical: f64,
    /// Width, the property `w`.
    pub width: f64,
    /// Height, the property `h`.
    pub height: f64,
    /// Activation rule, `parseInt` of the map value (frame2.js:11206),
    /// remapped at 11232–11246.
    pub use_on: f64,
    /// Trigger or timer the region starts.
    pub use_target: UseTarget,
    /// Play the switch sound when used; `true` or `false` (frame2.js:11208,
    /// 11247).
    pub play_sound: bool,
    /// Start a timer instead of a trigger; the boolean
    /// `b["#uses_timer"]==="true"||==="1"` (frame2.js:11193), Flash
    /// `uses_timer` (MainTimeline.as:12757).
    pub uses_timer: bool,
    /// `mc !== undefined`: the region has a button clip, set for the use
    /// rules 1, 9 and 10 (frame2.js:11210–11228).
    pub has_button: bool,
}

/// Fields of an element of `triggers` that regions read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trigger {
    /// Enabled; a boolean (frame2.js:11268, 11272).
    pub enabledd: bool,
    /// Calls left, `-1` for no limit.
    pub maxcalls: f64,
}

impl Trigger {
    /// `enabledd&&(maxcalls>0||maxcalls==-1)`, as frame2.js:33776, 33787
    /// and 33825 test it.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn is_callable(&self) -> bool {
        self.enabledd && (self.maxcalls > 0.0 || self.maxcalls == -1.0)
    }
}

/// Fields of an element of `timers` that regions and the timer loop of
/// the game loop (frame2.js:41075–41108) read and write.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Timer {
    /// Running; a boolean (frame2.js:11299–11303).
    pub enabledd: bool,
    /// Calls left, `maxcalls`; `-1` for no limit.
    pub maxcalls: f64,
    /// Ticks counted since the last call, `ticknew`.
    pub ticknew: f64,
    /// Ticks between two calls, `ddelay` (Flash name).
    pub ddelay: f64,
    /// Trigger run at each call, `actions_target`; `-1` for none.
    pub actions_target: UseTarget,
}
