//! The original's own XML reader `read_xml` and map unpacking, translated
//! for the text the map loader feeds them. The reader is not an XML parser:
//! it reads `<name key="value" …/>` elements by a small state machine, and
//! every element is a plain object whose own keys are the tag name, a
//! `name` method, an `attributes` method and then the attributes as they
//! were read.
pub mod unpack;

use alloc::string::String;
use alloc::vec::Vec;

/// Key of the tag name in an element object. The original keys it by the
/// name its build gives the property `tag_key`; the mapping's names table
/// reads that name as `tag_key`, so a sample compares equal.
///
/// # Quirk
///
/// Only an element with an attribute of the same name could tell the two
/// keys apart: the attribute replaces the tag name. No map of the game has
/// one, and no code of the loader reads a key it does not name itself.
pub const TAG_KEY: &str = "tag_key";

/// Key of the element's name method, the value of `name_key`.
pub const NAME_KEY: &str = "name";

/// Key of the element's attribute list method.
pub const ATTRIBUTES_KEY: &str = "attributes";

/// A property value of an element object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlValue {
    /// A string: the tag name or an attribute's text.
    Text(String),
    /// The element's `name` method, which returns its tag name.
    NameMethod,
    /// The element's `attributes` method.
    AttributesMethod,
}

/// One element object, its own properties in insertion order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    /// The tag name the `name` method returns; the closure keeps it even
    /// when an attribute overwrites the property.
    tag_name: String,
    /// Own properties in insertion order; a key written again keeps its
    /// place.
    properties: Vec<(String, XmlValue)>,
}

/// Failures of the reader and of calls on its elements, which the map
/// loader's `try` catches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XmlError {
    /// An empty tag name with no `>` after it: the original sets the
    /// position to `-1 + 1` and reads the text again from the start,
    /// forever. Its `throw new Error()` never runs, because the end of a
    /// tag name is `Infinity`, never -1, when nothing ends it.
    NeverEnds,
    /// An attribute replaced the `name` or `attributes` method, so calling
    /// it throws a `TypeError`.
    NotAFunction,
}

impl XmlElement {
    fn new(tag_name: String) -> Self {
        Self {
            properties: Vec::from([
                (String::from(TAG_KEY), XmlValue::Text(tag_name.clone())),
                (String::from(NAME_KEY), XmlValue::NameMethod),
                (String::from(ATTRIBUTES_KEY), XmlValue::AttributesMethod),
            ]),
            tag_name,
        }
    }

    /// `element[key] = value` on the element object.
    fn set(&mut self, key: String, value: String) {
        let found = self.properties.iter_mut().find(|(name, _)| *name == key);
        match found {
            Some((_, slot)) => *slot = XmlValue::Text(value),
            None => self.properties.push((key, XmlValue::Text(value))),
        }
    }

    fn property(&self, key: &str) -> Option<&XmlValue> {
        self.properties
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value)
    }

    /// `element[name_key]()`.
    ///
    /// # Errors
    /// [`XmlError::NotAFunction`] when an attribute replaced the method.
    pub fn name(&self) -> Result<&str, XmlError> {
        match self.property(NAME_KEY) {
            Some(XmlValue::NameMethod) => Ok(&self.tag_name),
            Some(XmlValue::Text(_) | XmlValue::AttributesMethod) | None => {
                Err(XmlError::NotAFunction)
            }
        }
    }

    /// `element.attributes()`: one `(key, value)` pair per own enumerable
    /// property in `for-in` order, which lists integer keys first in
    /// ascending order, then the other keys in insertion order. The
    /// methods appear as values too, as in the original.
    ///
    /// # Errors
    /// [`XmlError::NotAFunction`] when an attribute replaced the method.
    pub fn attributes(&self) -> Result<Vec<(&str, &XmlValue)>, XmlError> {
        match self.property(ATTRIBUTES_KEY) {
            Some(XmlValue::AttributesMethod) => {}
            Some(XmlValue::Text(_) | XmlValue::NameMethod) | None => {
                return Err(XmlError::NotAFunction);
            }
        }
        let mut indexed: Vec<(u32, &str, &XmlValue)> = self
            .properties
            .iter()
            .filter_map(|(key, value)| array_index(key).map(|index| (index, key.as_str(), value)))
            .collect();
        indexed.sort_by_key(|(index, _, _)| *index);
        let mut listed: Vec<(&str, &XmlValue)> = indexed
            .into_iter()
            .map(|(_, key, value)| (key, value))
            .collect();
        listed.extend(
            self.properties
                .iter()
                .filter(|(key, _)| array_index(key).is_none())
                .map(|(key, value)| (key.as_str(), value)),
        );
        Ok(listed)
    }
}

/// The array index a property key is the canonical text of, which
/// `for-in` lists first: decimal digits without a leading zero, below
/// 2³² − 1.
fn array_index(key: &str) -> Option<u32> {
    let is_canonical = !key.is_empty()
        && key.bytes().all(|byte| byte.is_ascii_digit())
        && (key == "0" || !key.starts_with('0'));
    if !is_canonical {
        return None;
    }
    key.parse::<u32>().ok().filter(|index| *index != u32::MAX)
}

/// `str.indexOf(character, from)` over UTF-16 code units.
fn index_of(units: &[u16], character: u8, from: usize) -> Option<usize> {
    units
        .get(from..)?
        .iter()
        .position(|unit| *unit == u16::from(character))
        .map(|offset| offset + from)
}

/// A string made of UTF-16 code units; a lone surrogate, which only a
/// character outside the basic plane right after `=` or `/` leaves,
/// becomes U+FFFD.
fn text_of(units: &[u16]) -> String {
    String::from_utf16_lossy(units)
}

/// Read every element of `text`, then drop the first, as
/// `children.shift()` does: the loader wraps the map in `<r>…</r>`. The
/// reader walks UTF-16 code units, as `charAt` does.
///
/// # Errors
/// [`XmlError::NeverEnds`] where the original loops forever.
#[expect(
    clippy::unnecessary_semicolon,
    reason = "cargo xtask lint reads an if chain ending a block as a value"
)]
pub fn read_xml(text: &str) -> Result<Vec<XmlElement>, XmlError> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut children: Vec<XmlElement> = Vec::new();
    let mut is_current = false;
    let mut reads_key = true;
    let mut key: Vec<u16> = Vec::new();
    let mut value: Vec<u16> = Vec::new();
    let mut position = 0;
    while let Some(&character) = units.get(position) {
        if is_current {
            if reads_key && character == u16::from(b' ') {
            } else if reads_key && character == u16::from(b'/') {
                is_current = false;
                position += 1;
            } else if reads_key && character == u16::from(b'>') {
                is_current = false;
            } else if reads_key && character == u16::from(b'=') {
                position += 1;
                reads_key = false;
                value.clear();
            } else if character == u16::from(b'"') {
                if !reads_key {
                    if let Some(current) = children.last_mut() {
                        current.set(text_of(&key), text_of(&value));
                    }
                    reads_key = true;
                    key.clear();
                }
            } else if reads_key {
                key.push(character);
            } else {
                value.push(character);
            };
        } else if character == u16::from(b'<') {
            let ends = [
                index_of(&units, b' ', position),
                index_of(&units, b'>', position),
                index_of(&units, b'/', position),
            ];
            let tag_name_end = ends.iter().flatten().min().copied();
            let tag_name = match tag_name_end {
                Some(end) => units.get(position + 1..end),
                None => units.get(position + 1..),
            }
            .unwrap_or_default();
            if tag_name.is_empty() {
                let Some(close) = ends[1] else {
                    return Err(XmlError::NeverEnds);
                };
                position = close + 1;
                continue;
            }
            children.push(XmlElement::new(text_of(tag_name)));
            is_current = true;
            reads_key = true;
            position = tag_name_end.unwrap_or(units.len());
            continue;
        }
        position += 1;
    }
    if !children.is_empty() {
        children.remove(0);
    }
    Ok(children)
}
