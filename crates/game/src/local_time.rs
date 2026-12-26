//! The page's local time zone: what `new Date(year, month, day)` reads to
//! turn a local date into a time since 1970. It is an input of the
//! simulation, as the clock and the draws are: the host supplies it
//! ([`crate::contact::State::local_time_zone`]), UTC where it supplies
//! none.
//!
//! A zone is the offset from UTC before its first change, then each change
//! with the UTC time it takes effect and the offset after it, as the IANA
//! time zone database lists them.
use alloc::vec::Vec;

/// One change of a zone's offset.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoneChange {
    /// The UTC time of the change, in milliseconds since 1970.
    pub at: f64,
    /// The offset from UTC after the change, in milliseconds (east is
    /// positive).
    pub offset: f64,
}

/// A local time zone: its offset from UTC at any time.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LocalTimeZone {
    /// The offset before the first change, in milliseconds (east is
    /// positive); 0 is UTC.
    pub first_offset: f64,
    /// The changes, in the order of their times.
    pub changes: Vec<ZoneChange>,
}

impl LocalTimeZone {
    /// A zone whose offset never changes.
    #[must_use]
    pub fn fixed(offset: f64) -> Self {
        Self {
            first_offset: offset,
            changes: Vec::new(),
        }
    }

    /// `LocalTZA(local, false)`: the offset of the local time `local`
    /// (milliseconds since 1970 as if the zone were UTC). A local time a
    /// change skips, or one it repeats, takes the offset from before the
    /// change: a change from offset `before` to `after` at UTC time `at`
    /// moves to `after` the local times from `at + max(before, after)`.
    ///
    /// Original: ECMA-262 `LocalTZA` with `isUTC` false (the offset before
    /// the transition for a skipped or repeated time), which V8 asks ICU
    /// for with `UCAL_TZ_LOCAL_FORMER`
    #[must_use]
    pub fn local_offset(&self, local: f64) -> f64 {
        let mut offset = self.first_offset;
        for change in &self.changes {
            let starts = change.at + crate::contact::js_max(offset, change.offset);
            if local < starts {
                break;
            }
            offset = change.offset;
        }
        offset
    }

    /// `UTC(local)`: the time of a local time, `local - LocalTZA(local,
    /// false)`; NaN stays NaN.
    ///
    /// Original: ECMA-262 `UTC`
    #[must_use]
    pub fn to_utc(&self, local: f64) -> f64 {
        if !local.is_finite() {
            return f64::NAN;
        }
        local - self.local_offset(local)
    }
}
