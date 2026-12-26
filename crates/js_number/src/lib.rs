//! Pure binary64 operations for matching browser numeric behavior.
//! Uses core and libm for deterministic arithmetic without a script runtime.
#![no_std]
#![forbid(unsafe_code)]
#[cfg(feature = "number-semantics")]
mod angle;

#[cfg(feature = "number-semantics")]
mod arc;

#[cfg(feature = "number-semantics")]
mod constants;

#[cfg(feature = "number-semantics")]
mod number;

#[cfg(feature = "number-semantics")]
mod pow;

#[cfg(feature = "number-semantics")]
mod reduce;

#[cfg(feature = "number-semantics")]
pub use crate::number::{
    js_acos, js_asin, js_atan2, js_ceil, js_cos, js_floor, js_max, js_min, js_pow, js_round,
    js_sign, js_sin, js_sqrt, parse_float_of_number, parse_int_of_number, to_int32,
};
