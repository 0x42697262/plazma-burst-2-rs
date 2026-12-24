//! The NaN bits V8 keeps in an array of doubles where the trigger runner
//! stores into one: the atom arrays `ax`, `ay`, `lax`, `lay`, `atox`
//! and `atoy`.
//!
//! A script cannot tell NaNs apart, but the samples read every number's
//! bits. An array that holds only numbers, some of them not small
//! integers, keeps its elements as doubles (`PACKED_DOUBLE_ELEMENTS`).
//! V8's runtime writes a NaN it stores there as the canonical
//! `7ff8000000000000` (`FixedDoubleArray::set`,
//! src/objects/fixed-primitive-array-inl.h:187–193); the store handler of
//! a keyed store site whose inline cache holds the array's map writes it
//! silenced (`StoreFixedDoubleArrayElement`,
//! src/codegen/code-stub-assembler.cc:4387–4405: `Float64SilenceNaN`,
//! `x-0` on x64), which keeps a quiet NaN's bits. A site's first store
//! misses its empty cache and runs in the runtime, then the cache holds
//! the map (tools/oracle/nan-stores.ts: `doubleArrayFirstRunOfSite` reads
//! back canonical, `doubleArray`, a store of the generic handler, keeps
//! the bits). Case 30 of the nans test map moves a character to a region
//! whose middle is `Infinity+-Infinity/2`, NaN: the first atom the store
//! of actions.js:1020 moves reads back canonical, the next seven keep
//! `fff8000000000000` (target/custom-trigger26).
//!
//! The cache is the page's: a site that stored in an earlier tick keeps
//! the bits of its first NaN (the second teleport of the `nan_moves` test
//! map, target/frame-whole-nan-sounds). The game loop's stores into these
//! arrays run every tick from the level's first, so a NaN that reaches
//! them, from a NaN position, keeps its bits (`nan_moves`); where a NaN
//! enters an array of small integers (the atom hash keys,
//! [`crate::atom_hash::AtomHash::held_key`]) or adds a property (an atom's
//! new interpolation sample, [`crate::interpolation`]), V8's runtime
//! writes the canonical NaN.
//!
//! # Not modeled
//! - An array that is not of doubles when the store runs: the atom
//!   arrays are made empty (`[]`, frame2.js:4537) and hold small
//!   integers until their first fraction; a store into such an array
//!   changes its kind in the runtime, and a site that cached the old map
//!   misses again. The model takes every atom array as an array of
//!   doubles from the level's first tick on.
//! - The first action of the page, which runs before the runner has its
//!   feedback vector: V8's generic store takes it and keeps the bits.
use alloc::collections::BTreeSet;

/// The NaN V8's runtime writes into an array of doubles.
///
/// Original: V8 `FixedDoubleArray::set`, src/objects/fixed-primitive-array-inl.h:187–193
const CANONICAL_NAN: u64 = 0x7FF8_0000_0000_0000;

/// The bit that makes a NaN quiet; `Float64SilenceNaN` sets it.
///
/// Original: V8 `Float64SilenceNaN`, src/compiler/backend/x64/code-generator-x64.cc:3311–3314
const QUIET_BIT: u64 = 0x0008_0000_0000_0000;

/// The keyed store sites of the trigger runner, by line of
/// game/scripts/actions.js, that stored into an array of doubles. Not an
/// original global: V8 keeps each site's inline cache in the runner's
/// feedback vector for the whole page, so a level start does not empty
/// it. The samples record no cache: a replay gives each sample the
/// caches the samples before it in the same capture left, as a capture
/// samples every call of the runner in its page.
///
/// Original: V8 `KeyedStoreIC::Store` and `IC::SetCache`, src/ic/ic.cc
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ElementStoreSites {
    /// The sites that stored once.
    stored: BTreeSet<u32>,
}

impl ElementStoreSites {
    /// `list[index]=value` by the keyed store at `site` into an array of
    /// doubles, `element` being the slot: a NaN is written canonical
    /// where the site has not stored before, silenced where it has.
    pub fn store(&mut self, site: u32, element: &mut f64, value: f64) {
        let is_first = self.stored.insert(site);
        *element = held(value, is_first);
    }
}

/// The number an array of doubles holds after a store of `value`, by the
/// runtime on a site's first store, else by its handler.
fn held(value: f64, is_first: bool) -> f64 {
    if !value.is_nan() {
        return value;
    }
    if is_first {
        return f64::from_bits(CANONICAL_NAN);
    }
    f64::from_bits(value.to_bits() | QUIET_BIT)
}
