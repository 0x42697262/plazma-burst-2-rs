//! Elements of original arrays that mix booleans, numbers and holes, such
//! as `aio` (`true`, `false`, `-1`, `2`) and `aactive` (`true`, `1000`,
//! holes), with the loose comparisons the original applies to them.
use crate::atom::slot;
use alloc::vec::Vec;

/// One element of a mixed array.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ScriptValue {
    /// A hole, a missing element or an explicit `undefined`.
    #[default]
    Undefined,
    /// `null`.
    Null,
    /// A boolean.
    Boolean(bool),
    /// A number.
    Number(f64),
}

impl ScriptValue {
    /// `value == number`: a boolean compares as 0 or 1, `undefined` and
    /// `null` equal no number.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn loosely_equals_number(self, number: f64) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Boolean(flag) => boolean_number(flag) == number,
            Self::Number(value) => value == number,
        }
    }

    /// `value == true` or `value == false`: both sides compare as numbers.
    #[must_use]
    pub fn loosely_equals_boolean(self, flag: bool) -> bool {
        self.loosely_equals_number(boolean_number(flag))
    }

    /// `value === true` or `value === false`.
    #[must_use]
    pub fn strictly_equals_boolean(self, flag: bool) -> bool {
        self == Self::Boolean(flag)
    }

    /// `value === number`.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub fn strictly_equals_number(self, number: f64) -> bool {
        matches!(self, Self::Number(value) if value == number)
    }

    /// Truthiness, as `if (value)` and `Boolean(value)` decide it.
    #[must_use]
    pub fn is_truthy(self) -> bool {
        match self {
            Self::Undefined | Self::Null => false,
            Self::Boolean(flag) => flag,
            Self::Number(value) => !(value == 0.0 || value.is_nan()),
        }
    }
}

/// `Number(flag)`.
fn boolean_number(flag: bool) -> f64 {
    if flag {
        1.0
    } else {
        0.0
    }
}

/// `list[key]`: `undefined` where the key names no element.
#[must_use]
pub fn read(list: &[ScriptValue], key: f64) -> ScriptValue {
    slot(key)
        .and_then(|index| list.get(index).copied())
        .unwrap_or(ScriptValue::Undefined)
}

/// `list[key]` where the key itself may be `undefined`, as in
/// `aactive[aof[index]]` with an index past the end of `aof`.
#[must_use]
pub fn read_optional(list: &[ScriptValue], key: Option<f64>) -> ScriptValue {
    key.map_or(ScriptValue::Undefined, |number| read(list, number))
}

/// `list[key] = value`, growing the array with holes as the original does.
/// `None` where the key names no element.
pub fn write(list: &mut Vec<ScriptValue>, key: f64, value: ScriptValue) -> Option<()> {
    let index = slot(key)?;
    if index >= list.len() {
        list.resize(index.checked_add(1)?, ScriptValue::Undefined);
    }
    *list.get_mut(index)? = value;
    Some(())
}
