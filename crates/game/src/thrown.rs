//! Exceptions of the original that a `catch` of the original handles.
//!
//! A translated function returns `None` where the original throws or where
//! its translation ends, and `?` carries that `None` up unchanged. Where
//! the original's exception is known, the throw site records it in
//! [`crate::contact::State::exception`] ([`throw`]) before it returns
//! `None`; a `catch` of the original, such as the one of the game loop,
//! takes it ([`catch`]) and runs its handler. A `None` with no exception
//! recorded stays a stop.
use crate::contact::State;
use crate::site::Site;

/// Where the original threw: the place of the statement, whose script and
/// line the mapping gives ([`Site::script`], [`Site::line`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exception {
    /// The place.
    pub site: Site,
}

/// Record that the original throws at `site` and return `None`, which the
/// callers carry up to the `catch`.
pub(crate) fn throw<Value>(state: &mut State, site: Site) -> Option<Value> {
    state.exception = Some(Exception { site });
    None
}

/// The exception a `catch` gets, if the `None` it got is one: taken, so
/// that a later `None` is not taken for it.
pub fn catch(state: &mut State) -> Option<Exception> {
    state.exception.take()
}
