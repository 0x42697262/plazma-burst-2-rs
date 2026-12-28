//! What a key names on one of the game's arrays (`mens`, `timers`,
//! `placeholder_players`, …): an element, the array's own `length`, a
//! property every array inherits from `Array.prototype` or
//! `Object.prototype`, or nothing (`undefined`). The game adds no
//! property to either prototype (it replaces `Object.prototype.toString`,
//! which every object already has).
use crate::level_variables::{ScriptArray, VariableValue};
use crate::trigger::target::TargetValue;
use alloc::string::String;

/// What an array holds under a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArrayKey {
    /// An element: the canonical text of an index below `2^32-1`.
    Index(usize),
    /// `length`, a number.
    Length,
    /// A property of `Array.prototype` or `Object.prototype`: a function,
    /// or the prototype itself for `__proto__`, an object either way.
    Inherited,
    /// No property: `undefined`.
    Missing,
}

/// The own property names of `Array.prototype` and `Object.prototype` in
/// the pinned browser (`Object.getOwnPropertyNames`), but `length`, which
/// [`ArrayKey::Length`] is.
///
/// Original: ECMA-262 `Array.prototype` and `Object.prototype`, Chrome 156
const INHERITED: [&str; 48] = [
    "constructor",
    "at",
    "concat",
    "copyWithin",
    "fill",
    "find",
    "findIndex",
    "findLast",
    "findLastIndex",
    "lastIndexOf",
    "pop",
    "push",
    "reverse",
    "shift",
    "unshift",
    "slice",
    "sort",
    "splice",
    "includes",
    "indexOf",
    "join",
    "keys",
    "entries",
    "values",
    "forEach",
    "filter",
    "flat",
    "flatMap",
    "map",
    "every",
    "some",
    "reduce",
    "reduceRight",
    "toReversed",
    "toSorted",
    "toSpliced",
    "with",
    "toLocaleString",
    "toString",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "valueOf",
    "__proto__",
];

/// The own `length` of an array.
const LENGTH: &str = "length";

/// What the property key `text` names on an array.
pub(crate) fn of_text(text: &str) -> ArrayKey {
    if let Some(at) = TargetValue::Text(String::from(text)).slot() {
        return ArrayKey::Index(at);
    }
    if text == LENGTH {
        return ArrayKey::Length;
    }
    if INHERITED.contains(&text) {
        return ArrayKey::Inherited;
    }
    ArrayKey::Missing
}

/// Whether every array has `name` from `Array.prototype` or
/// `Object.prototype`.
pub(crate) fn is_inherited(name: &str) -> bool {
    INHERITED.contains(&name)
}

/// What a level variable's value names as a key on an array: a number by
/// its index (any other number's text names nothing an array has), any
/// other value by its text.
pub(crate) fn of_value(value: &VariableValue, arrays: &[ScriptArray]) -> ArrayKey {
    match value {
        VariableValue::Number(number) => {
            crate::atom::slot(*number).map_or(ArrayKey::Missing, ArrayKey::Index)
        }
        VariableValue::Undefined
        | VariableValue::Text(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => of_text(&value.to_text(arrays)),
    }
}

/// What a target the runner read names as a key on an array; `None` for
/// a method, whose source text is not kept.
pub(crate) fn of_target(target: &TargetValue) -> Option<ArrayKey> {
    match target {
        TargetValue::Number(number) => {
            Some(crate::atom::slot(*number).map_or(ArrayKey::Missing, ArrayKey::Index))
        }
        TargetValue::Undefined | TargetValue::Text(_) => {
            target.to_text().map(|text| of_text(&text))
        }
        TargetValue::Method => None,
    }
}
