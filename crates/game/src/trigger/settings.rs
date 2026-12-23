//! Actions that set level-wide values: gravity, the frame rate, the
//! casual mode and automatic revival.
use crate::trigger::target::{Side, parse_number, read};
use crate::trigger::{Action, Game, Stop};

/// `$М0AНс`, a getter of `globalThis` that always returns 30: the frame
/// rate a value of 0 asks for.
///
/// Original: anonymous getter, game/scripts/frame2.js:2443–2451
const DEFAULT_FPS: f64 = 30.0;

/// Case 5: gravity becomes A.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:193–198
pub(crate) fn set_gravity(game: &mut Game, action: Action) -> Result<(), Stop> {
    let gravity = parse_number(game.level, action, Side::First, 194)?;
    game.state.gravity = gravity;
    Ok(())
}

/// Case 39: the match frame rate becomes A, or 30 for 0.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1268–1277
#[expect(clippy::if_not_else, reason = "Keep the original test order")]
pub(crate) fn set_frame_rate(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 1272)?;
    if first.parse_float() != 0.0 {
        game.state.frame_rate.mp_fps = first.parse_float();
    } else {
        game.state.frame_rate.mp_fps = DEFAULT_FPS;
    }
    Ok(())
}

/// Case 40: the casual and strict modes are on for A equal to 1, off
/// otherwise. `i7` is a local of the case.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1278–1292
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn set_casual_mode(game: &mut Game, action: Action) -> Result<(), Stop> {
    let mode = read(game.level, action, Side::First, 1280)?.parse_integer();
    if mode.to_number() == 1.0 {
        game.state.casual_mode = true;
        game.state.strict_mode = true;
    } else {
        game.state.casual_mode = false;
        game.state.strict_mode = false;
    }
    Ok(())
}

/// Case 45: automatic revival is on for A equal to `"true"` or `"1"`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1338–1343
#[expect(clippy::needless_bool_assign, reason = "Keep the original branches")]
pub(crate) fn set_auto_revive(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 1339)?;
    if first.loosely_equals_text("true") || first.loosely_equals_text("1") {
        game.state.auto_revive = true;
    } else {
        game.state.auto_revive = false;
    }
    Ok(())
}
