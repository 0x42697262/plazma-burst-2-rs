//! The array `barrels`, whose elements are objects that two elements can
//! share: a new round of a match reuses the clip of the barrel before for
//! a start barrel of a model no class names, and the action that copies a
//! barrel to a region reuses its last clip the same way, so a write
//! through one element is seen through the other. Each element names an
//! object of [`Slots`] or holds `null`; the barrels' world part
//! ([`crate::atom::Barrel`]) and the loader's part
//! ([`crate::map_load::level::BarrelRecord`]) are two such arrays kept in
//! step.
use alloc::vec::Vec;

/// An array of objects that its elements can share.
#[derive(Debug, Clone, PartialEq)]
pub struct Slots<Item> {
    /// The objects, in the order they were made.
    objects: Vec<Item>,
    /// Each element's object, `None` for `null` (or a hole).
    slots: Vec<Option<usize>>,
}

impl<Item> Default for Slots<Item> {
    fn default() -> Self {
        Self {
            objects: Vec::new(),
            slots: Vec::new(),
        }
    }
}

impl<Item> From<Vec<Item>> for Slots<Item> {
    /// Each element its own object.
    fn from(items: Vec<Item>) -> Self {
        let slots = (0..items.len()).map(Some).collect();
        Self {
            objects: items,
            slots,
        }
    }
}

impl<Item> FromIterator<Item> for Slots<Item> {
    /// Each element its own object.
    fn from_iter<Items: IntoIterator<Item = Item>>(items: Items) -> Self {
        Self::from(items.into_iter().collect::<Vec<Item>>())
    }
}

impl<Item> Slots<Item> {
    /// The object element `slot` holds.
    #[must_use]
    pub fn get(&self, slot: usize) -> Option<&Item> {
        let object = (*self.slots.get(slot)?)?;
        self.objects.get(object)
    }

    /// The object element `slot` holds, to write.
    pub fn get_mut(&mut self, slot: usize) -> Option<&mut Item> {
        let object = (*self.slots.get(slot)?)?;
        self.objects.get_mut(object)
    }

    /// The array's `length`.
    #[must_use]
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    /// Whether the array is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// `length=0`.
    pub fn clear(&mut self) {
        self.objects.clear();
        self.slots.clear();
    }

    /// `array[slot]=item`, a new object; elements before it that do not
    /// exist hold `null`.
    pub fn put(&mut self, slot: usize, item: Item) {
        let object = self.objects.len();
        self.objects.push(item);
        self.point(slot, Some(object));
    }

    /// A new object that no element holds yet (a clip made and not yet
    /// put in the array); returns its number.
    pub fn make(&mut self, item: Item) -> usize {
        self.objects.push(item);
        self.objects.len() - 1
    }

    /// Object `object`, held or not.
    pub fn object_mut(&mut self, object: usize) -> Option<&mut Item> {
        self.objects.get_mut(object)
    }

    /// The object element `slot` holds.
    #[must_use]
    pub fn object_of(&self, slot: usize) -> Option<usize> {
        *self.slots.get(slot)?
    }

    /// `array[slot]=object`: element `slot` holds object `object`. `None`
    /// where no object has that number.
    pub fn share_object(&mut self, slot: usize, object: usize) -> Option<()> {
        self.objects.get(object)?;
        self.point(slot, Some(object));
        Some(())
    }

    /// `array[slot]=array[from]`: element `slot` holds the object element
    /// `from` holds. `None` where `from` holds none.
    pub fn share(&mut self, slot: usize, from: usize) -> Option<()> {
        let object = (*self.slots.get(from)?)?;
        self.point(slot, Some(object));
        Some(())
    }

    /// `array[slot]=null`.
    pub fn set_null(&mut self, slot: usize) {
        self.point(slot, None);
    }

    /// The first element that holds the object element `slot` holds, which
    /// names the object; `None` for `null`.
    #[must_use]
    pub fn first_holder(&self, slot: usize) -> Option<usize> {
        let object = (*self.slots.get(slot)?)?;
        self.slots.iter().position(|found| *found == Some(object))
    }

    /// The elements in order, `None` for `null`.
    pub fn iter(&self) -> impl Iterator<Item = Option<&Item>> {
        self.slots
            .iter()
            .map(|object| object.and_then(|found| self.objects.get(found)))
    }

    /// The objects as one slice where each element holds its own object,
    /// in order, and none is `null`: the array as a plain list.
    pub fn as_unshared_mut(&mut self) -> Option<&mut [Item]> {
        let is_plain = self.slots.len() == self.objects.len()
            && self
                .slots
                .iter()
                .enumerate()
                .all(|(position, object)| *object == Some(position));
        if !is_plain {
            return None;
        }
        Some(&mut self.objects)
    }

    /// Element `slot` names `object`, the array growing to it.
    fn point(&mut self, slot: usize, object: Option<usize>) {
        if self.slots.len() <= slot {
            self.slots.resize(slot + 1, None);
        }
        if let Some(kept) = self.slots.get_mut(slot) {
            *kept = object;
        }
    }
}
