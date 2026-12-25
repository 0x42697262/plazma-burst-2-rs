//! Actions that set level-wide values: gravity, the bullets' life, the
//! zoom, the frame rate, the casual mode and automatic revival.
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

/// Case 75: bullets fired from now on live A ticks, `maxbulletlife`; A
/// is converted and written back, and the global reads it back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1984–1987
pub(crate) fn set_bullet_life(game: &mut Game, action: Action) -> Result<(), Stop> {
    parse_number(game.level, action, Side::First, 1985)?;
    let life = read(game.level, action, Side::First, 1986)?.to_held_number(1986)?;
    game.state.maxbulletlife = life;
    Ok(())
}

/// The percent of case 51's value.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1434–1434
const PERCENT: f64 = 100.0;

/// The zoom case 51 gives a value that is no number.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1436–1436
const NORMAL_ZOOM: f64 = 1.0;

/// The smallest and largest zoom case 51 gives.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:1437–1440
const ZOOM_LIMITS: (f64, f64) = (0.01, 15.0);

/// Case 51: the view's zoom `game_scale` becomes A percent, 1 for a
/// value that is no number, at least 0.01 and at most 15. The global is
/// written at each step, as the original does.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1433–1441
pub(crate) fn set_zoom(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 1434)?;
    game.state.game_scale = first.parse_float() / PERCENT;
    if game.state.game_scale.is_nan() {
        game.state.game_scale = NORMAL_ZOOM;
    }
    if game.state.game_scale < ZOOM_LIMITS.0 {
        game.state.game_scale = ZOOM_LIMITS.0;
    }
    if game.state.game_scale > ZOOM_LIMITS.1 {
        game.state.game_scale = ZOOM_LIMITS.1;
    }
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

/// The percent case 368's variable gives the zoom in.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:4481–4481
const ZOOM_PERCENT: f64 = 100.0;

/// Case 368: where `$НpНoс(A)` is the local player (`==`), the zoom
/// `game_scale` becomes the variable B names, floored, over 100. A and B
/// are the values the runner read before the `switch`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4479–4482
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, both numbers"
)]
pub(crate) fn set_zoom_by_variable(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) -> Result<(), Stop> {
    let (first, second) = targets;
    if pb2_js_number::js_floor(first.to_number()) == game.state.mp_myid {
        let value = crate::trigger::variables::variable_of(game, second, 4481)?;
        game.state.game_scale =
            pb2_js_number::js_floor(value.to_number(&game.state.level_variables.arrays))
                / ZOOM_PERCENT;
    }
    Ok(())
}

/// Case 245: the camera is pulled to region `parseFloat(A)` with the
/// intensity `parseFloat(B)` (`lock_camera_region`,
/// `lock_camera_intensity`). The region is kept by reference; an index no
/// region has keeps `undefined`, at whose `x` the camera throws while the
/// intensity is above 0 ([`crate::camera::update_camera`]).
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3347–3352
pub(crate) fn lock_camera(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, 3349)?.parse_float();
    let region = crate::atom::slot(index).filter(|at| game.world.regions.get(*at).is_some());
    game.state.lock_camera_region = match region {
        Some(at) => crate::contact::CameraLock::Region(at),
        None => crate::contact::CameraLock::Undefined,
    };
    let intensity = read(game.level, action, Side::Second, 3350)?.parse_float();
    game.state.lock_camera_intensity = intensity;
    Ok(())
}

/// Case 246: the camera is let go: `lock_camera_region` `null`, its
/// intensity 0.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3353–3358
pub(crate) fn unlock_camera(game: &mut Game) {
    game.state.lock_camera_region = crate::contact::CameraLock::Null;
    game.state.lock_camera_intensity = UNLOCKED;
}

/// `lock_camera_intensity` of a camera let go.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:3356–3356
const UNLOCKED: f64 = 0.0;

/// Case 73: bots lead their aim by the projectile speed `pspeed`, which
/// becomes `parseFloat(A)`; A is converted and written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1976–1979
pub(crate) fn set_projectile_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let speed = parse_number(game.level, action, Side::First, 1977)?;
    game.state.pspeed = speed;
    Ok(())
}

/// The texts that turn the psi blades off in case 49: `"true"`, `"1"`
/// and `"yes"` (`$ОIlс`, `$еlеc`, `$pо1О`).
///
/// Original: `$ОIlс`, game/_strings.js
/// Original: `$еlеc`, game/_strings.js
/// Original: `$pо1О`, game/_strings.js
const PSI_OFF_TEXTS: [&str; 3] = ["true", "1", "yes"];

/// Case 49: `NO_PSI` (`no_psi`) is whether A equals `"true"`, `"1"` or
/// `"yes"` (`==`), then every character in play and alive changes gun
/// (`changed_gun`), which redraws its psi blades, the global `i7` the
/// loop index. A character that does not exist in the loop throws.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1401–1412
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_no_psi(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, 1402)?;
    let is_off = PSI_OFF_TEXTS
        .iter()
        .any(|text| first.loosely_equals_text(text));
    game.state.no_psi = is_off;
    game.state.i7 = 0.0;
    while game.state.i7 < game.state.playerstotal {
        let index = game.state.i7;
        let character = crate::atom::slot(index)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(1408))?;
        if character.io {
            if !character.dead {
                crate::weapon::changed_gun(game.state, game.world, game.events, index)
                    .ok_or(Stop::Untranslated(1410))?;
            }
        }
        game.state.i7 += 1.0;
    }
    Ok(())
}
