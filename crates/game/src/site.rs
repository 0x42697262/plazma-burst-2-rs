//! The places of the original the translation names: where the original
//! throws or writes a value the types cannot hold, where a translation
//! ends, the store sites V8 keeps a cache for, and the first line of each
//! case of the trigger runner's `switch`. The Rust code names a place by a
//! stable [`Site`]; `mapping/<build>/sites.json` gives its script and line,
//! which the build script writes into [`Site::script`], [`Site::file`] and
//! [`Site::line`], so error reports and tests resolve a place through the
//! mapping and the sources hold no line of the original.
include!(concat!(env!("OUT_DIR"), "/sites.rs"));

impl core::fmt::Display for Site {
    /// `<file>:<line>`, the place as the mapping gives it, for error
    /// reports and test messages.
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(formatter, "{}:{}", self.file(), self.line())
    }
}
