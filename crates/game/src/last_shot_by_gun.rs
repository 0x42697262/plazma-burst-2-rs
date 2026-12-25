//! The `lastshotbygun` property of a character: what hurt it last.
//!
//! Most writes store a number: a gun index or one of the causes declared
//! (swords -11, acid -14, a wall -15, nothing -16, a fall -17). An
//! explosion stores its `source`: the text naming what exploded, such as
//! `"barrel"`, or the number `thisis` of the projectile that exploded.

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

impl From<&'static str> for LastShotByGun {
    /// The text an explosion's `source` names, such as `"barrel"`.
    fn from(text: &'static str) -> Self {
        Self::Text(text)
    }
}

impl From<f64> for LastShotByGun {
    /// A gun index or a cause, such as a projectile's `thisis` passed as
    /// an explosion's `source`.
    fn from(number: f64) -> Self {
        Self::Number(number)
    }
}

impl Default for LastShotByGun {
    fn default() -> Self {
        Self::Number(0.0)
    }
}
