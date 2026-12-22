//! The `lastshotbygun` property of a character: what hurt it last.
//!
//! Most writes store a number: a gun index or one of the causes declared
//! at frame2.js:4788–4794 (swords -11, acid -14, a wall -15, nothing -16,
//! a fall -17). An explosion stores its `source` (31250), the text naming
//! what exploded, such as `"barrel"` (17614).

/// The `lastshotbygun` property: a number or a text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LastShotByGun {
    /// A gun index or a cause.
    Number(f64),
    /// The text an explosion's `source` names.
    Text(&'static str),
}

impl LastShotByGun {
    /// `lastshotbygun == number`: a text converts with
    /// [`crate::script_value::string_to_number`] first, so `"barrel"`
    /// equals no number.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn loosely_equals_number(self, number: f64) -> bool {
        match self {
            Self::Number(value) => value == number,
            Self::Text(text) => crate::script_value::string_to_number(text) == number,
        }
    }
}

impl Default for LastShotByGun {
    fn default() -> Self {
        Self::Number(0.0)
    }
}
