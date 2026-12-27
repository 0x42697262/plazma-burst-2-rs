//! The two targets of a trigger action, `actions_target_a[position]` and
//! `actions_target_b[position]`: what the loader left there (a number or
//! a text from `decode_uid`) and the conversions the actions apply
//! before they use them, which they write back.
use crate::atom::slot;
use crate::map_load::level::{ActionTarget, Level, MapText};
use crate::number_text::number_to_string;
use crate::region::UseTarget;
use crate::script_text::{parse_float, parse_int_decimal};
use crate::script_value::string_to_number;
use crate::site::Site;
use crate::trigger::{Action, Stop};
use alloc::string::String;

/// One action target as a JavaScript value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TargetValue {
    /// `undefined`: a hole, or an attribute the map did not give and
    /// `decode_uid` never read.
    Undefined,
    /// A number.
    Number(f64),
    /// A text.
    Text(String),
    /// A method of the map element, copied by the loader. No map gives
    /// one to an action: the loader reads each target at a key
    /// `#actions_<i>_targetA` or `_targetB` of its attribute object, whose
    /// only methods are at `#name` and `#attributes`, and every later
    /// write stores a number or a text (the proof is in the mapping).
    Method,
}

impl TargetValue {
    /// The value an element of `actions_target_a` or `actions_target_b`
    /// holds; `None` for a hole.
    pub(crate) fn of(target: Option<&ActionTarget>) -> Self {
        match target {
            Some(ActionTarget::Decoded(UseTarget::Index(number))) => Self::Number(*number),
            Some(
                ActionTarget::Decoded(UseTarget::Name(text))
                | ActionTarget::Text(MapText::Text(text)),
            ) => Self::Text(text.clone()),
            Some(ActionTarget::Text(MapText::Method)) => Self::Method,
            None | Some(ActionTarget::Text(MapText::Undefined)) => Self::Undefined,
        }
    }

    /// The element to store back.
    fn into_target(self) -> ActionTarget {
        match self {
            Self::Undefined => ActionTarget::Text(MapText::Undefined),
            Self::Number(number) => ActionTarget::Decoded(UseTarget::Index(number)),
            Self::Text(text) => ActionTarget::Decoded(UseTarget::Name(text)),
            Self::Method => ActionTarget::Text(MapText::Method),
        }
    }

    /// `parse_integer(v)`: a text becomes `parseInt(v,10)`
    /// ([`parse_int_decimal`]: `0x10` reads as 0), or 0 where that is NaN;
    /// any other value is returned as it is.
    pub(crate) fn parse_integer(self) -> Self {
        match self {
            Self::Text(text) => {
                let number = parse_int_decimal(&text);
                if number.is_nan() {
                    return Self::Number(0.0);
                }
                Self::Number(number)
            }
            Self::Undefined | Self::Number(_) | Self::Method => self,
        }
    }

    /// `parseFloat(v)`: the value as text, then its leading number.
    pub(crate) fn parse_float(&self) -> f64 {
        match self {
            Self::Undefined | Self::Method => f64::NAN,
            Self::Number(number) => parse_float(&number_to_string(*number)),
            Self::Text(text) => parse_float(text),
        }
    }

    /// The number arithmetic on the value reads, `Number(v)`: `undefined`
    /// is the pinned V8's NaN [`crate::script_value::UNDEFINED_NUMBER`], a
    /// method's source text reads as NaN.
    pub(crate) fn to_number(&self) -> f64 {
        match self {
            Self::Undefined => crate::script_value::UNDEFINED_NUMBER,
            Self::Method => f64::NAN,
            Self::Number(number) => *number,
            Self::Text(text) => string_to_number(text),
        }
    }

    /// The array element `list[v]` names: a number that is an index, or
    /// the canonical text of one; `None` where the lookup reads
    /// `undefined`.
    pub(crate) fn slot(&self) -> Option<usize> {
        match self {
            Self::Undefined | Self::Method => None,
            Self::Number(number) => slot(*number),
            Self::Text(text) => {
                let number = string_to_number(text);
                if number_to_string(number) == *text {
                    return slot(number);
                }
                None
            }
        }
    }

    /// `v==text` against a text: a number compares as a number with the
    /// text's number, a text compares as text.
    #[expect(clippy::float_cmp, reason = "The original compares exactly")]
    pub(crate) fn loosely_equals_text(&self, text: &str) -> bool {
        match self {
            Self::Undefined | Self::Method => false,
            Self::Number(number) => *number == string_to_number(text),
            Self::Text(own) => own == text,
        }
    }

    /// The number a numeric property receives; `undefined`, a text or a
    /// method, which such a property cannot hold, is
    /// [`Stop::Untranslated`] at `line`.
    pub(crate) fn to_held_number(&self, line: Site) -> Result<f64, Stop> {
        match self {
            Self::Number(number) => Ok(*number),
            Self::Undefined | Self::Text(_) | Self::Method => Err(Stop::Untranslated(line)),
        }
    }

    /// `v+""`; `None` for a method, whose source text is not kept.
    pub(crate) fn to_text(&self) -> Option<String> {
        match self {
            Self::Undefined => Some(String::from("undefined")),
            Self::Number(number) => Some(number_to_string(*number)),
            Self::Text(text) => Some(text.clone()),
            Self::Method => None,
        }
    }

    /// The value as the target of a trigger or timer call.
    pub(crate) fn to_use_target(&self) -> Option<UseTarget> {
        match self {
            Self::Undefined => Some(UseTarget::Index(f64::NAN)),
            Self::Number(number) => Some(UseTarget::Index(*number)),
            Self::Text(text) => Some(UseTarget::Name(text.clone())),
            Self::Method => None,
        }
    }
}

/// Which of an action's two targets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    /// `actions_target_a`.
    First,
    /// `actions_target_b`.
    Second,
}

/// `triggers[a].actions_target_x[position]`.
///
/// # Errors
/// [`Stop::Thrown`] at `line` where `triggers[a]` does not exist.
pub(crate) fn read(
    level: &Level,
    action: Action,
    side: Side,
    line: Site,
) -> Result<TargetValue, Stop> {
    let trigger = level
        .triggers
        .get(action.trigger)
        .ok_or(Stop::Thrown(line))?;
    let list = match side {
        Side::First => &trigger.actions_target_a,
        Side::Second => &trigger.actions_target_b,
    };
    Ok(TargetValue::of(list.get(action.position)))
}

/// `triggers[a].actions_target_x[position]=value`.
///
/// # Errors
/// [`Stop::Thrown`] at `line` where `triggers[a]` does not exist.
pub(crate) fn write(
    level: &mut Level,
    action: Action,
    side: Side,
    value: TargetValue,
    line: Site,
) -> Result<(), Stop> {
    let trigger = level
        .triggers
        .get_mut(action.trigger)
        .ok_or(Stop::Thrown(line))?;
    let list = match side {
        Side::First => &mut trigger.actions_target_a,
        Side::Second => &mut trigger.actions_target_b,
    };
    crate::projectile::put(
        list,
        action.position,
        ActionTarget::Text(MapText::Undefined),
        value.into_target(),
    )
    .ok_or(Stop::Thrown(line))
}

/// `triggers[a].actions_target_x[position]=parse_integer(triggers[a].actions_target_x[position])`,
/// then the value.
///
/// # Errors
/// As [`read`].
pub(crate) fn parse_integer(
    level: &mut Level,
    action: Action,
    side: Side,
    line: Site,
) -> Result<TargetValue, Stop> {
    let value = read(level, action, side, line)?.parse_integer();
    write(level, action, side, value.clone(), line)?;
    Ok(value)
}

/// `triggers[a].actions_target_x[position]=parseFloat(triggers[a].actions_target_x[position])`,
/// then the value.
///
/// # Errors
/// As [`read`].
pub(crate) fn parse_number(
    level: &mut Level,
    action: Action,
    side: Side,
    line: Site,
) -> Result<f64, Stop> {
    let value = read(level, action, side, line)?.parse_float();
    write(level, action, side, TargetValue::Number(value), line)?;
    Ok(value)
}
