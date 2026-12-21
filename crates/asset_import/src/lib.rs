//! Convert local HTML5 sprite sheets into typed frames and decoded pixels.
//! Only PNG and JSON data decoders are used. The caller owns all file access.
#![forbid(unsafe_code)]
#![cfg(feature = "sprite-sheets")]

mod constants;
mod keys;
mod sheet;

pub use crate::sheet::{Atlas, Frame, ImportError, Part};
