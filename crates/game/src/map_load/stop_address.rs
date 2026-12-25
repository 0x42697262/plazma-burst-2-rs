//! `LoadMap`'s local stop address `stop_address` and the empty function
//! `note` it calls beside it. The loader sets the address to a number
//! before each step and appends notes as text; the `catch` puts it into
//! the error text ([`crate::map_load::finish::compose_last_error`]).
//! JavaScript's `+=` on a number and a string makes a string, so the
//! address is a number or text.
use crate::map_load::LoadError;
use crate::map_load::level::MapText;
use crate::number_text::number_to_string;
use crate::site::Site;
use alloc::format;
use alloc::string::String;

/// The value of `stop_address`.
#[derive(Debug, Clone, PartialEq)]
pub enum StopAddress {
    /// A number, as `stop_address=1004` leaves it.
    Number(f64),
    /// Text, as the declaration and every `+=` leave it.
    Text(String),
}

/// `var stop_address="0";`: the string `"0"`.
pub(crate) const INITIAL: &str = "0";

impl Default for StopAddress {
    fn default() -> Self {
        Self::Text(String::from(INITIAL))
    }
}

impl StopAddress {
    /// The address as `String(stop_address)`, which the `catch`
    /// concatenates.
    #[must_use]
    pub fn to_text(&self) -> String {
        match self {
            Self::Number(number) => number_to_string(*number),
            Self::Text(text) => text.clone(),
        }
    }
}

/// `stop_address=<value>`.
pub(crate) fn set(address: &mut StopAddress, value: f64) {
    *address = StopAddress::Number(value);
}

/// `stop_address+=<text>`: the address becomes text.
pub(crate) fn append(address: &mut StopAddress, text: &str) {
    let mut joined = address.to_text();
    joined.push_str(text);
    *address = StopAddress::Text(joined);
}

/// `note(s)`: declared in `LoadMap` with an empty body and called with a
/// step's name (`"L-map 1"` and on) beside the stop address.
pub(crate) fn note(_step: &str) {}

/// `stop_address+=<prefix>+<attribute>`: an attribute's text,
/// `"undefined"` where the element lacks it.
///
/// # Errors
/// [`LoadError::Unrepresentable`] at `line` where the attribute is one of
/// the element's methods: `+` then writes the method's source text, which
/// this crate does not hold.
pub(crate) fn append_attribute(
    address: &mut StopAddress,
    prefix: &str,
    value: &MapText,
    line: Site,
) -> Result<(), LoadError> {
    let text = match value {
        MapText::Text(text) => text.clone(),
        MapText::Undefined => String::from(UNDEFINED),
        MapText::Method => return Err(LoadError::Unrepresentable(line)),
    };
    append(address, &format!("{prefix}{text}"));
    Ok(())
}

/// `String(undefined)`.
const UNDEFINED: &str = "undefined";
