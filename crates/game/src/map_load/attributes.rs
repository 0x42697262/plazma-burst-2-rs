//! The object `b` the loader fills from an element's attributes, keyed
//! `"#" + name` (frame2.js:10724–10736, 11674–11681), and the JavaScript
//! operations the loader applies to its values.
use crate::map_load::LoadError;
use crate::map_load::level::MapText;
use crate::map_xml::XmlElement;
use crate::script_text::{parse_float, parse_int, starts_with_unit};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

/// Prefix of every key of `b`, `$IHTe`.
///
/// Original: `$IHTe` in `$ееААT`, game/scripts/frame2.js:10729–10729
const KEY_PREFIX: &str = "#";

/// The attributes of one element.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Attributes(Vec<(String, MapText)>);

impl Attributes {
    /// `b={}; for(… of element.attributes()) b["#"+name]=value`.
    ///
    /// # Errors
    /// [`LoadError::Thrown`] where `attributes` is not a function.
    pub fn of(element: &XmlElement, line: u32) -> Result<Self, LoadError> {
        let pairs = element.attributes().map_err(|_| LoadError::Thrown(line))?;
        let mut entries: Vec<(String, MapText)> = Vec::new();
        for (name, value) in pairs {
            let key = format!("{KEY_PREFIX}{name}");
            let value = MapText::from_attribute(Some(value));
            match entries.iter_mut().find(|(known, _)| *known == key) {
                Some((_, slot)) => *slot = value,
                None => entries.push((key, value)),
            }
        }
        Ok(Self(entries))
    }

    /// `b["#"+name]`.
    #[must_use]
    pub fn get(&self, name: &str) -> MapText {
        let key = format!("{KEY_PREFIX}{name}");
        self.0
            .iter()
            .find(|(known, _)| *known == key)
            .map(|(_, value)| value.clone())
            .unwrap_or_default()
    }

    /// `b["#"+name]=value`.
    pub fn set(&mut self, name: &str, value: MapText) {
        let key = format!("{KEY_PREFIX}{name}");
        match self.0.iter_mut().find(|(known, _)| *known == key) {
            Some((_, slot)) => *slot = value,
            None => self.0.push((key, value)),
        }
    }

    /// `parseFloat(b["#"+name])`.
    #[must_use]
    pub fn float(&self, name: &str) -> f64 {
        self.get(name).parse_float()
    }

    /// `parseInt(b["#"+name])`.
    #[must_use]
    pub fn int(&self, name: &str) -> f64 {
        self.get(name).parse_int()
    }

    /// `b["#"+name]==text`, which for a string is `===`.
    #[must_use]
    pub fn is(&self, name: &str, text: &str) -> bool {
        self.get(name).is(text)
    }

    /// `b["#"+name]!==undefined`.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.get(name) != MapText::Undefined
    }

    /// `b[key]!=="-1"&&b[key]!==""&&b[key]!==undefined`, the test of an
    /// attachment; the loose `!=` form of the water (11099) gives the same
    /// result for every value an element holds.
    #[must_use]
    pub fn names_parent(&self, name: &str) -> bool {
        let value = self.get(name);
        !value.is("-1") && !value.is("") && value != MapText::Undefined
    }
}

impl MapText {
    /// `parseFloat(value)`: `undefined` and a function's source are NaN.
    #[must_use]
    pub fn parse_float(&self) -> f64 {
        match self {
            Self::Text(text) => parse_float(text),
            Self::Undefined | Self::Method => f64::NAN,
        }
    }

    /// `parseInt(value)`: `undefined` and a function's source are NaN.
    #[must_use]
    pub fn parse_int(&self) -> f64 {
        match self {
            Self::Text(text) => parse_int(text),
            Self::Undefined | Self::Method => f64::NAN,
        }
    }

    /// `value===text` (and `value==text`): only a string can equal one.
    #[must_use]
    pub fn is(&self, text: &str) -> bool {
        match self {
            Self::Text(own) => own == text,
            Self::Undefined | Self::Method => false,
        }
    }

    /// `value.charAt(0)===character`.
    ///
    /// # Errors
    /// [`LoadError::Thrown`] at `line` where the value has no `charAt`.
    pub fn starts_with(&self, character: char, line: u32) -> Result<bool, LoadError> {
        match self {
            Self::Text(text) => Ok(starts_with_unit(text, character)),
            Self::Undefined | Self::Method => Err(LoadError::Thrown(line)),
        }
    }
}
