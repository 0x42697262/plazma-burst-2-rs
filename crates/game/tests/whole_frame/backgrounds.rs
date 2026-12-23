//! The backgrounds of the whole frame: the columns `bgx`, `bgy`, `bgw`
//! and `bgh` that `load_map` fills (frame2.js:10815–10830) and `trace_bg`
//! reads (9146–9157), into [`Level::backgrounds`], and their count
//! `$о01lc` into [`Level::backgrounds_total`].
//!
//! [`Level::backgrounds`]: pb2_game::map_load::level::Level::backgrounds
//! [`Level::backgrounds_total`]: pb2_game::map_load::level::Level::backgrounds_total

use crate::whole_frame::Game;
use crate::whole_frame::values::{ReplayResult, hex, list, number};
use pb2_game::map_load::level::Background;
use serde_json::Value;

/// `$о01lc`: the number of backgrounds.
pub(crate) const BACKGROUNDS_TOTAL: &str = "$о01lc";

/// A background before the loader fills it.
fn empty() -> Background {
    Background {
        horizontal: 0.0,
        vertical: 0.0,
        width: 0.0,
        height: 0.0,
        cast: false,
    }
}

/// Whether a global is one of the columns.
fn is_column(key: &str) -> bool {
    column(&mut empty(), key).is_some()
}

/// The field of a background a column holds.
fn column<'target>(background: &'target mut Background, key: &str) -> Option<&'target mut f64> {
    match key {
        "bgx" => Some(&mut background.horizontal),
        "bgy" => Some(&mut background.vertical),
        "bgw" => Some(&mut background.width),
        "bgh" => Some(&mut background.height),
        _ => None,
    }
}

/// Load one recorded column; `false` for a global that is none.
pub(crate) fn load_column(game: &mut Game, key: &str, value: &Value) -> ReplayResult<bool> {
    if !is_column(key) {
        return Ok(false);
    }
    let numbers = list(value, number)?;
    let backgrounds = &mut game.level.backgrounds;
    if backgrounds.len() < numbers.len() {
        backgrounds.resize(numbers.len(), empty());
    }
    for (background, found) in backgrounds.iter_mut().zip(numbers) {
        if let Some(field) = column(background, key) {
            *field = found;
        }
    }
    Ok(true)
}

/// One column after the frame, `None` for a global that is none.
pub(crate) fn dump_column(game: &mut Game, key: &str) -> Option<Value> {
    if !is_column(key) {
        return None;
    }
    Some(Value::Array(
        game.level
            .backgrounds
            .iter_mut()
            .filter_map(|background| column(background, key).map(|field| hex(*field)))
            .collect(),
    ))
}
