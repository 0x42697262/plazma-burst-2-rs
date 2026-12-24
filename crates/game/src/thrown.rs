//! Exceptions of the original that a `catch` of the original handles.
//!
//! A translated function returns `None` where the original throws or
//! where its translation ends, and `?` carries that `None` up unchanged.
//! Where the original's exception is known, the throw site records it in
//! [`crate::contact::State::exception`] ([`throw`]) before it returns
//! `None`; a `catch` of the original, such as the one of the game loop
//! (game/scripts/frame2.js:42075–42079), takes it ([`catch`]) and runs its
//! handler. A `None` with no exception recorded stays a stop.
use crate::contact::State;

/// The script of the game loop and the functions it calls.
pub(crate) const FRAME_SCRIPT: &str = "frame2.js";

/// Where the original threw: the script and the line of the statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exception {
    /// The script, under game/scripts/.
    pub script: &'static str,
    /// The line.
    pub line: u32,
}

/// Record that the original throws at `line` of `script` and return
/// `None`, which the callers carry up to the `catch`.
pub(crate) fn throw<Value>(state: &mut State, script: &'static str, line: u32) -> Option<Value> {
    state.exception = Some(Exception { script, line });
    None
}

/// The exception a `catch` gets, if the `None` it got is one: taken, so
/// that a later `None` is not taken for it.
pub fn catch(state: &mut State) -> Option<Exception> {
    state.exception.take()
}
