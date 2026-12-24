//! HTML5-only spatial hash of atom positions: a `Map` from cell key to
//! cell, the cells whose last atom left, and each atom's current key.
//! Cells are objects with identity in the original, so they live in an
//! arena and the map and the emptied list hold arena indices.
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// Multiplier of the cell row in a cell key.
///
/// Original: literal in `$Т0leo`, game/scripts/frame2.js:6916–6916
const ROW_STRIDE: f64 = 10000.0;

/// Default of the second parameter of `atom_hash_cell`: add no atom.
///
/// Original: `$О1Aе0=-1` in `$О1р0Т`, game/scripts/frame2.js:6924–6924
pub const NO_ATOM: f64 = -1.0;

/// One cell object.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct AtomHashCell {
    /// Atom indices, the original `atoms` property.
    pub atoms: Vec<f64>,
    /// Key the cell was created for.
    pub hash: f64,
    /// `fps_last` when the cell was last looked up.
    pub last_touched: f64,
}

/// A cell object returned by a lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellRef {
    /// `shared_empty_atom_hash_cell`, whose `delete` does nothing.
    SharedEmpty,
    /// A cell in [`AtomHash::cells`].
    Cell(usize),
}

/// The hash globals.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct AtomHash {
    /// Side of a cell in world units.
    pub atom_hash_cell_size: f64,
    /// Every cell object created, in creation order.
    pub cells: Vec<AtomHashCell>,
    /// `atom_hash_cells`: keys and cells in `Map` insertion order.
    pub atom_hash_cells: Vec<(f64, usize)>,
    /// `emptied_atom_hash_cells`.
    pub emptied_atom_hash_cells: Vec<usize>,
    /// Key per atom.
    pub atom_hash_keys: Vec<f64>,
    /// V8 keeps `atom_hash_keys` as an array of doubles, not of small
    /// integers ([`AtomHash::held_key`]). Not an original global: the
    /// array's elements kind, which decides the bits of a NaN stored there.
    pub keys_hold_doubles: bool,
    /// Atoms of `shared_empty_atom_hash_cell`; never filled.
    pub shared_empty_atom_hash_cell: Vec<f64>,
}

/// The NaN V8's runtime writes into an array of doubles.
///
/// Original: V8 `FixedDoubleArray::set`, src/objects/fixed-primitive-array-inl.h:187–193
const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

/// The smallest and largest small integer V8 keeps untagged with pointer
/// compression, 31 bits.
///
/// Original: V8 `kSmiMinValue`, `kSmiMaxValue`, include/v8-internal.h (31-bit Smis)
const SMALL_INTEGER_RANGE: (f64, f64) = (-1_073_741_824.0, 1_073_741_823.0);

/// Whether V8 holds `value` as a small integer: an integer in the 31-bit
/// range other than negative zero.
#[must_use]
#[expect(clippy::float_cmp, reason = "An integer equals its floor exactly")]
pub fn is_small_integer(value: f64) -> bool {
    let (lowest, highest) = SMALL_INTEGER_RANGE;
    value == pb2_js_number::js_floor(value)
        && value >= lowest
        && value <= highest
        && !(value == 0.0 && value.is_sign_negative())
}

/// `Map` key equality: NaN equals NaN and zero equals negative zero.
#[expect(clippy::float_cmp, reason = "SameValueZero compares exactly")]
fn same_value_zero(first: f64, second: f64) -> bool {
    first == second || (first.is_nan() && second.is_nan())
}

impl AtomHash {
    /// `atom_hash_cells.get(hash)`.
    #[must_use]
    pub fn get(&self, hash: f64) -> Option<usize> {
        self.atom_hash_cells
            .iter()
            .find(|(key, _)| same_value_zero(*key, hash))
            .map(|(_, cell)| *cell)
    }

    /// `atom_hash_cells.set(hash, cell)`; a negative zero key is stored as
    /// zero and an existing key keeps its place.
    fn set(&mut self, hash: f64, cell: usize) {
        let stored = hash + 0.0;
        if let Some(entry) = self
            .atom_hash_cells
            .iter_mut()
            .find(|(key, _)| same_value_zero(*key, stored))
        {
            entry.1 = cell;
            return;
        }
        self.atom_hash_cells.push((stored, cell));
    }

    /// `atom_hash_cells.delete(hash)`.
    pub fn remove(&mut self, hash: f64) {
        self.atom_hash_cells
            .retain(|(key, _)| !same_value_zero(*key, hash));
    }

    /// Atoms of a cell.
    #[must_use]
    pub fn atoms(&self, cell: CellRef) -> Option<&[f64]> {
        match cell {
            CellRef::SharedEmpty => Some(&self.shared_empty_atom_hash_cell),
            CellRef::Cell(index) => self.cells.get(index).map(|found| found.atoms.as_slice()),
        }
    }

    /// The number `atom_hash_keys[atom]=key` leaves there. The array
    /// starts empty and takes integer keys, which V8 keeps as small
    /// integers; the first key that is not one makes its runtime turn the
    /// array into one of doubles, which writes a NaN as the canonical one
    /// (`smallIntegerArray` of tools/oracle/nan-stores.ts); then the
    /// store keeps a NaN's bits (target/frame-whole-nan-sounds, `nan_moves`).
    pub fn held_key(&mut self, key: f64) -> f64 {
        if self.keys_hold_doubles || is_small_integer(key) {
            return key;
        }
        self.keys_hold_doubles = true;
        if key.is_nan() {
            return f64::from_bits(CANONICAL_NAN);
        }
        key
    }

    /// Key of the cell containing a point: row times 10000 plus column.
    ///
    /// Original: `$Т0leo`, game/scripts/frame2.js:6912–6919
    #[must_use]
    #[expect(clippy::let_and_return, reason = "Keep the original local")]
    pub fn atom_hash_key(&self, horizontal: f64, vertical: f64) -> f64 {
        let column = js_floor(horizontal / self.atom_hash_cell_size);
        let row = js_floor(vertical / self.atom_hash_cell_size);
        let hash = row * ROW_STRIDE + column;
        hash
    }

    /// Look up a cell, touching it. A missing cell is created only when an
    /// atom is added; otherwise the shared empty cell is returned. `None`
    /// where the original would call `add` on the shared cell, which has
    /// none.
    ///
    /// Original: `$О1р0Т`, game/scripts/frame2.js:6924–6986
    pub fn atom_hash_cell(&mut self, hash: f64, atom: f64, fps_last: f64) -> Option<CellRef> {
        let cell;
        match self.get(hash) {
            None => {
                if atom >= 0.0 {
                    let index = self.cells.len();
                    self.cells.push(AtomHashCell {
                        atoms: Vec::new(),
                        hash,
                        last_touched: fps_last,
                    });
                    cell = CellRef::Cell(index);
                    self.set(hash, index);
                } else {
                    cell = CellRef::SharedEmpty;
                }
            }
            Some(index) => {
                cell = CellRef::Cell(index);
                self.cells.get_mut(index)?.last_touched = fps_last;
            }
        }
        if atom >= 0.0 {
            match cell {
                CellRef::SharedEmpty => return None,
                CellRef::Cell(index) => self.add(index, atom)?,
            }
        }
        Some(cell)
    }

    /// Append an atom to a cell.
    ///
    /// Original: `add`, game/scripts/frame2.js:6945–6948
    pub fn add(&mut self, cell: usize, atom: f64) -> Option<()> {
        self.cells.get_mut(cell)?.atoms.push(atom);
        Some(())
    }

    /// Remove the last occurrence of an atom from a cell; a cell left empty
    /// joins `emptied_atom_hash_cells`. The shared empty cell's `delete`
    /// does nothing.
    ///
    /// Original: `delete`, game/scripts/frame2.js:6950–6967
    /// Original: anonymous function, game/scripts/frame2.js:6922–6922
    #[expect(clippy::float_cmp, reason = "lastIndexOf compares strictly")]
    pub fn delete(&mut self, cell: CellRef, atom: f64) -> Option<()> {
        let CellRef::Cell(index) = cell else {
            return Some(());
        };
        let found = self.cells.get_mut(index)?;
        let position = found.atoms.iter().rposition(|entry| *entry == atom);
        if let Some(position) = position {
            found.atoms.remove(position);
            if found.atoms.is_empty() {
                self.emptied_atom_hash_cells.push(index);
            }
        }
        Some(())
    }
}
