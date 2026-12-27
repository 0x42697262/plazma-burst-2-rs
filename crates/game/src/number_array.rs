//! An array of numbers that a trigger action can store into at any number
//! key, as JavaScript's `array[key]=value` does: a key that is an array
//! index sets that element, past the last one leaving holes between, and
//! any other key (`NaN`, `-1`, `1.5`, `Infinity`, `4294967295`) sets a
//! property named by the key's text, which no element read finds.
//!
//! The elements up to the first hole are a [`Vec`], which the game's
//! readers use through [`core::ops::Deref`]; they read only below the
//! count of the things the array describes, which no store of a trigger
//! moves, so they never reach a hole.
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

/// Largest array index plus one, `2^32-1`.
///
/// Original: ECMA-262 array index, 2^32 - 1
const ARRAY_INDEX_LIMIT: f64 = 4_294_967_295.0;

/// What a number names as a property key of an array.
#[derive(Debug, Clone, PartialEq)]
pub enum ArrayKey {
    /// An element: an integer from 0 below `2^32-1`, `-0` naming 0.
    Index(u32),
    /// A property, by the key's text (`String(key)`).
    Property(String),
}

impl ArrayKey {
    /// The key a number names.
    #[must_use]
    #[expect(clippy::float_cmp, reason = "Only an exact integer is an index")]
    pub fn of(key: f64) -> Self {
        let whole = pb2_js_number::to_int32(key).cast_unsigned();
        let is_index = f64::from(whole) == key && key < ARRAY_INDEX_LIMIT;
        if is_index {
            return Self::Index(whole);
        }
        Self::Property(crate::number_text::number_to_string(key))
    }
}

/// The array: its elements, with holes, and its other properties.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NumberArray {
    /// The elements from 0 up to the first hole.
    elements: Vec<f64>,
    /// The elements past the first hole, by index.
    past_hole: BTreeMap<u32, f64>,
    /// The properties that are no index, in the order they were added.
    properties: Vec<(String, f64)>,
}

impl NumberArray {
    /// `array.length`: one past the last element.
    #[must_use]
    pub fn len(&self) -> usize {
        self.past_hole
            .keys()
            .next_back()
            .and_then(|last| usize::try_from(*last).ok())
            .map_or(self.elements.len(), |last| last.saturating_add(1))
    }

    /// The array has no element.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// `array[index]`; `None` for a hole or past the end, `undefined`.
    #[must_use]
    pub fn element(&self, index: usize) -> Option<f64> {
        if let Some(found) = self.elements.get(index) {
            return Some(*found);
        }
        let key = u32::try_from(index).ok()?;
        self.past_hole.get(&key).copied()
    }

    /// The indices below [`NumberArray::len`] that hold no element.
    #[must_use]
    pub fn holes(&self) -> Vec<usize> {
        (self.elements.len()..self.len())
            .filter(|index| self.element(*index).is_none())
            .collect()
    }

    /// The properties that are no index, in the order they were added.
    #[must_use]
    pub fn properties(&self) -> &[(String, f64)] {
        &self.properties
    }

    /// `array[key]=value` for a number key.
    pub fn store(&mut self, key: f64, value: f64) {
        match ArrayKey::of(key) {
            ArrayKey::Index(index) => self.store_element(index, value),
            ArrayKey::Property(name) => self.store_property(name, value),
        }
    }

    /// `array[name]=value` for a key that is no index.
    pub fn store_property(&mut self, name: String, value: f64) {
        if let Some(found) = self.properties.iter_mut().find(|(key, _)| *key == name) {
            found.1 = value;
            return;
        }
        self.properties.push((name, value));
    }

    /// `array[index]=value`: past the end the length grows, leaving holes.
    pub fn store_element(&mut self, index: u32, value: f64) {
        let Ok(at) = usize::try_from(index) else {
            return;
        };
        if let Some(found) = self.elements.get_mut(at) {
            *found = value;
            return;
        }
        if at == self.elements.len() {
            self.elements.push(value);
            self.close_holes();
            return;
        }
        self.past_hole.insert(index, value);
    }

    /// Move the elements past the first hole that now follow the others
    /// without a gap.
    fn close_holes(&mut self) {
        while let Some(next) = u32::try_from(self.elements.len())
            .ok()
            .and_then(|key| self.past_hole.remove(&key))
        {
            self.elements.push(next);
        }
    }

    /// `array.push(value)`: an element at [`NumberArray::len`].
    pub fn push(&mut self, value: f64) {
        if let Ok(index) = u32::try_from(self.len()) {
            self.store_element(index, value);
        }
    }

    /// `array.length=0`: every element goes; the other properties stay.
    pub fn clear(&mut self) {
        self.elements.clear();
        self.past_hole.clear();
    }
}

impl From<Vec<f64>> for NumberArray {
    fn from(elements: Vec<f64>) -> Self {
        Self {
            elements,
            ..Self::default()
        }
    }
}

impl core::ops::Deref for NumberArray {
    type Target = Vec<f64>;

    fn deref(&self) -> &Vec<f64> {
        &self.elements
    }
}

impl core::ops::DerefMut for NumberArray {
    fn deref_mut(&mut self) -> &mut Vec<f64> {
        &mut self.elements
    }
}
