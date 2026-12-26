//! Actions that set level-wide values: gravity, the bullets' life, the
//! zoom, the frame rate, the casual mode and automatic revival.
use crate::site::Site;
use crate::trigger::target::{Side, parse_number, read};
use crate::trigger::{Action, Game, Stop};

/// `default_fps`, a getter of `globalThis` that always returns 30: the
/// frame rate a value of 0 asks for.
const DEFAULT_FPS: f64 = 30.0;

/// Case 5: gravity becomes A.
pub(crate) fn set_gravity(game: &mut Game, action: Action) -> Result<(), Stop> {
    let gravity = parse_number(game.level, action, Side::First, Site::SetGravity)?;
    game.state.gravity = gravity;
    Ok(())
}

/// Case 75: bullets fired from now on live A ticks, `maxbulletlife`; A
/// is converted and written back, and the global reads it back.
pub(crate) fn set_bullet_life(game: &mut Game, action: Action) -> Result<(), Stop> {
    parse_number(game.level, action, Side::First, Site::SetBulletLife1)?;
    let life = read(game.level, action, Side::First, Site::SetBulletLife2)?
        .to_held_number(Site::SetBulletLife2)?;
    game.state.maxbulletlife = life;
    Ok(())
}

/// The percent of case 51's value.
const PERCENT: f64 = 100.0;

/// The zoom case 51 gives a value that is no number.
const NORMAL_ZOOM: f64 = 1.0;

/// The smallest and largest zoom case 51 gives.
const ZOOM_LIMITS: (f64, f64) = (0.01, 15.0);

/// Case 51: the view's zoom `game_scale` becomes A percent, 1 for a
/// value that is no number, at least 0.01 and at most 15. The global is
/// written at each step, as the original does.
pub(crate) fn set_zoom(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetZoom)?;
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
#[expect(clippy::if_not_else, reason = "Keep the original test order")]
pub(crate) fn set_frame_rate(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetFrameRate)?;
    if first.parse_float() != 0.0 {
        game.state.frame_rate.mp_fps = first.parse_float();
    } else {
        game.state.frame_rate.mp_fps = DEFAULT_FPS;
    }
    Ok(())
}

/// Case 500: the frame rate becomes `Number` (the runner's `parseFloat`)
/// of variable A, the value the runner read before the `switch`, or the
/// default for 0.
pub(crate) fn set_frame_rate_by_variable(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) -> Result<(), Stop> {
    let value =
        crate::trigger::variables::variable_of(game, &targets.0, Site::SetFrameRateByVariable)?;
    let rate = value.parse_float(&game.state.level_variables.arrays);
    #[expect(
        clippy::if_not_else,
        reason = "Keep the original test and its branches in order"
    )]
    if rate != 0.0 {
        let rate =
            crate::trigger::variables::variable_of(game, &targets.0, Site::SetFrameRateByVariable)?
                .parse_float(&game.state.level_variables.arrays);
        game.state.frame_rate.mp_fps = rate;
    } else {
        game.state.frame_rate.mp_fps = DEFAULT_FPS;
    }
    Ok(())
}

/// Case 40: the casual and strict modes are on for A equal to 1, off
/// otherwise. `i7` is a local of the case.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn set_casual_mode(game: &mut Game, action: Action) -> Result<(), Stop> {
    let mode = read(game.level, action, Side::First, Site::SetCasualMode)?.parse_integer();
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
#[expect(clippy::needless_bool_assign, reason = "Keep the original branches")]
pub(crate) fn set_auto_revive(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetAutoRevive)?;
    if first.loosely_equals_text("true") || first.loosely_equals_text("1") {
        game.state.auto_revive = true;
    } else {
        game.state.auto_revive = false;
    }
    Ok(())
}

/// The percent case 368's variable gives the zoom in.
const ZOOM_PERCENT: f64 = 100.0;

/// Case 368: where `to_int(A)` is the local player (`==`), the zoom
/// `game_scale` becomes the variable B names, floored, over 100. A and B
/// are the values the runner read before the `switch`.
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
        let value = crate::trigger::variables::variable_of(game, second, Site::SetZoomByVariable)?;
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
pub(crate) fn lock_camera(game: &mut Game, action: Action) -> Result<(), Stop> {
    let index = read(game.level, action, Side::First, Site::LockCamera1)?.parse_float();
    let region = crate::atom::slot(index).filter(|at| game.world.regions.get(*at).is_some());
    game.state.lock_camera_region = match region {
        Some(at) => crate::contact::CameraLock::Region(at),
        None => crate::contact::CameraLock::Undefined,
    };
    let intensity = read(game.level, action, Side::Second, Site::LockCamera2)?.parse_float();
    game.state.lock_camera_intensity = intensity;
    Ok(())
}

/// Case 246: the camera is let go: `lock_camera_region` `null`, its
/// intensity 0.
pub(crate) fn unlock_camera(game: &mut Game) {
    game.state.lock_camera_region = crate::contact::CameraLock::Null;
    game.state.lock_camera_intensity = UNLOCKED;
}

/// `lock_camera_intensity` of a camera let go.
const UNLOCKED: f64 = 0.0;

/// Case 73: bots lead their aim by the projectile speed `pspeed`, which
/// becomes `parseFloat(A)`; A is converted and written back.
pub(crate) fn set_projectile_speed(game: &mut Game, action: Action) -> Result<(), Stop> {
    let speed = parse_number(game.level, action, Side::First, Site::SetProjectileSpeed)?;
    game.state.pspeed = speed;
    Ok(())
}

/// The texts that turn the psi blades off in case 49: `"true"`, `"1"`
/// and `"yes"`.
const PSI_OFF_TEXTS: [&str; 3] = ["true", "1", "yes"];

/// Case 49: `NO_PSI` (`no_psi`) is whether A equals `"true"`, `"1"` or
/// `"yes"` (`==`), then every character in play and alive changes gun
/// (`changed_gun`), which redraws its psi blades, the global `i7` the
/// loop index. A character that does not exist in the loop throws.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_no_psi(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = read(game.level, action, Side::First, Site::SetNoPsi1)?;
    let is_off = PSI_OFF_TEXTS
        .iter()
        .any(|text| first.loosely_equals_text(text));
    game.state.no_psi = is_off;
    game.state.i7 = 0.0;
    while game.state.i7 < game.state.playerstotal {
        let index = game.state.i7;
        let character = crate::atom::slot(index)
            .and_then(|at| game.world.mens.get(at))
            .ok_or(Stop::Thrown(Site::SetNoPsi2))?;
        if character.io {
            if !character.dead {
                crate::weapon::changed_gun(game.state, game.world, game.events, index)
                    .ok_or(Stop::Untranslated(Site::SetNoPsi3))?;
            }
        }
        game.state.i7 += 1.0;
    }
    Ok(())
}

/// A level-wide number that cases 74 and 209 to 217 set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LevelNumber {
    /// `weapon_penetration_factor`, case 74.
    WeaponPenetration,
    /// `GLOBAL_REGEN_SPEED`, cases 209 and 210.
    RegenSpeed,
    /// `GLOBAL_REGEN_DELAY`, cases 211 and 212.
    RegenDelay,
    /// `GLOBAL_FALL_DAMAGE_MULT`, case 213.
    FallDamage,
    /// `GLOBAL_FALL_SENSITIVITY_MULT`, case 214.
    FallSensitivity,
    /// `BOOST_MULT`, case 215.
    BoostMult,
    /// `BOOST_HIGH_PHYSICS`, case 216.
    BoostHighPhysics,
    /// `BOOST_LOW_PHYSICS`, case 217.
    BoostLowPhysics,
}

/// The global a [`LevelNumber`] is.
fn level_number(state: &mut crate::contact::State, number: LevelNumber) -> &mut f64 {
    match number {
        LevelNumber::WeaponPenetration => &mut state.weapon_penetration_factor,
        LevelNumber::RegenSpeed => &mut state.global_regen_speed,
        LevelNumber::RegenDelay => &mut state.global_regen_delay,
        LevelNumber::FallDamage => &mut state.global_fall_damage_mult,
        LevelNumber::FallSensitivity => &mut state.global_fall_sensitivity_mult,
        LevelNumber::BoostMult => &mut state.boost_mult,
        LevelNumber::BoostHighPhysics => &mut state.boost_high_physics,
        LevelNumber::BoostLowPhysics => &mut state.boost_low_physics,
    }
}

/// Where a case reads the number it sets: `parseFloat(A)`, written back
/// to A (case 74) or not (209, 211, 213 to 217), or `parseFloat` of the
/// variable A names (210 and 212).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NumberSource {
    /// `A=parseFloat(A)`, then the global takes A.
    TargetWrittenBack,
    /// `parseFloat(A)`.
    Target,
    /// `parseFloat(level_variables[A])`.
    Variable,
}

/// Cases 74 and 209 to 217: a level-wide number ([`LevelNumber`]) becomes
/// `parseFloat` of target A or of the variable A names
/// ([`NumberSource`]).
pub(crate) fn set_level_number(
    game: &mut Game,
    action: Action,
    number: LevelNumber,
    source: NumberSource,
) -> Result<(), Stop> {
    let line = level_number_line(number, source);
    let value = match source {
        NumberSource::TargetWrittenBack => parse_number(game.level, action, Side::First, line)?,
        NumberSource::Target => read(game.level, action, Side::First, line)?.parse_float(),
        NumberSource::Variable => {
            let value = crate::trigger::variables::variable_at(game, action, Side::First, line)?;
            value.parse_float(&game.state.level_variables.arrays)
        }
    };
    *level_number(game.state, number) = value;
    Ok(())
}

/// The line of the case that sets `number` from `source`.
fn level_number_line(number: LevelNumber, source: NumberSource) -> Site {
    match (number, source) {
        (LevelNumber::WeaponPenetration, _) => Site::LevelNumberLine1,
        (LevelNumber::RegenSpeed, NumberSource::Variable) => Site::LevelNumberLine2,
        (LevelNumber::RegenSpeed, _) => Site::LevelNumberLine3,
        (LevelNumber::RegenDelay, NumberSource::Variable) => Site::LevelNumberLine4,
        (LevelNumber::RegenDelay, _) => Site::LevelNumberLine5,
        (LevelNumber::FallDamage, _) => Site::LevelNumberLine6,
        (LevelNumber::FallSensitivity, _) => Site::LevelNumberLine7,
        (LevelNumber::BoostMult, _) => Site::LevelNumberLine8,
        (LevelNumber::BoostHighPhysics, _) => Site::LevelNumberLine9,
        (LevelNumber::BoostLowPhysics, _) => Site::LevelNumberLine10,
    }
}

/// Cases 190 and 191: the frag messages are shown, `SHOW_FRAG_MESSAGES`
/// true (190) or false (191).
pub(crate) fn show_frag_messages(game: &mut Game, case: u32) {
    game.level.show_frag_messages = case == SHOW_FRAGS_CASE;
}

/// The case that shows the frag messages; 191 hides them.
const SHOW_FRAGS_CASE: u32 = 190;

/// The zoom a value of case 370 is a hundredth of.
const VARIABLE_ZOOM_PERCENT: f64 = 100.0;

/// Case 370: where the character variable A names, floored, is the local
/// player (`==` with `mp_myid`), the zoom `game_scale` becomes
/// `Math.floor` of variable B over 100. A and B are the values the runner
/// read before the `switch`.
#[expect(clippy::float_cmp, reason = "The original compares with ==")]
pub(crate) fn set_zoom_percent_for(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let index = pb2_js_number::js_floor(
        crate::trigger::variables::variable_of(game, first, Site::SetZoomPercentFor1)?
            .to_number(arrays),
    );
    if index == game.state.mp_myid {
        let arrays = &game.state.level_variables.arrays;
        let percent = pb2_js_number::js_floor(
            crate::trigger::variables::variable_of(game, second, Site::SetZoomPercentFor2)?
                .to_number(arrays),
        );
        game.state.game_scale = percent / VARIABLE_ZOOM_PERCENT;
    }
    Ok(())
}

/// The bounds of the zoom case 222 sets.
const ZOOM_BOUNDS: (f64, f64) = (0.01, 15.0);

/// The zoom case 222 sets where B is no number.
const DEFAULT_ZOOM: f64 = 1.0;

/// Case 222: where A, converted by `parse_integer`, is strictly the local
/// player `mp_myid`, the zoom `game_scale` becomes `parseFloat(B)/100`,
/// 1 for NaN, kept from 0.01 to 15. Both targets are converted (B by
/// `parseFloat`) and written back.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn set_zoom_for(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first =
        crate::trigger::target::parse_integer(game.level, action, Side::First, Site::SetZoomFor1)?;
    let second = parse_number(game.level, action, Side::Second, Site::SetZoomFor2)?;
    let is_local = matches!(
        first,
        crate::trigger::target::TargetValue::Number(index) if index == game.state.mp_myid
    );
    if is_local {
        let (lowest, highest) = ZOOM_BOUNDS;
        game.state.game_scale =
            pb2_js_number::parse_float_of_number(second) / VARIABLE_ZOOM_PERCENT;
        if game.state.game_scale.is_nan() {
            game.state.game_scale = DEFAULT_ZOOM;
        }
        if game.state.game_scale < lowest {
            game.state.game_scale = lowest;
        }
        if game.state.game_scale > highest {
            game.state.game_scale = highest;
        }
    }
    Ok(())
}

/// Cases 291 and 292: `FREEZE_OFFSCREEN_ENTITIES` becomes false (291) or
/// true (292).
pub(crate) fn set_freeze_offscreen(game: &mut Game, case: u32) {
    game.state.freeze_offscreen_entities = case == FREEZE_CASE;
}

/// The case that freezes the entities off the screen; 291 lets them run.
const FREEZE_CASE: u32 = 292;

/// Case 479: `fall_impact_height` becomes `Number(A)` (the runner's
/// `parseFloat`); A is the value the runner read before the `switch`.
pub(crate) fn set_fall_impact_height(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) {
    game.state.fall_impact_height = targets.0.parse_float();
}

/// The highest skill of easy bots; up to [`NORMAL_SKILL`] bots are
/// neither easy nor professional, above it professional.
const EASY_SKILL: f64 = 1.0;

/// The highest skill of bots that are neither easy nor professional.
const NORMAL_SKILL: f64 = 2.0;

/// `set_ai_difficulty(skill)`: `EASY_MODE` and `PRO_BOTS` by the skill,
/// 1 or less easy, 2 or less normal, above professional; NaN, which
/// compares as neither, professional.
fn set_ai_difficulty(state: &mut crate::contact::State, skill: f64) {
    if skill <= EASY_SKILL {
        state.easy_mode = true;
        state.pro_bots = false;
    } else if skill <= NORMAL_SKILL {
        state.easy_mode = false;
        state.pro_bots = false;
    } else {
        state.easy_mode = false;
        state.pro_bots = true;
    }
}

/// Case 174: the bots' skill becomes `parse_integer(A)`, the runner's
/// `var` local `diff` ([`set_ai_difficulty`]); A is converted and not
/// written back.
pub(crate) fn set_bot_skill(game: &mut Game, action: Action) -> Result<(), Stop> {
    let diff = read(game.level, action, Side::First, Site::SetBotSkill)?
        .parse_integer()
        .to_number();
    set_ai_difficulty(game.state, diff);
    Ok(())
}

/// The text case 453 compares B with.
const TRUE_TEXT: &str = "true";

/// Case 453: `global_collision` becomes whether B, the value the runner
/// read before the `switch`, loosely equals the text `true`: a text by
/// its characters; a number never does, as `"true"` reads as NaN; nor
/// do `undefined` and a method, whose source text is not `true`.
pub(crate) fn set_global_collision(
    game: &mut Game,
    targets: &(
        crate::trigger::target::TargetValue,
        crate::trigger::target::TargetValue,
    ),
) {
    let (_, second) = targets;
    game.state.global_collision =
        matches!(second, crate::trigger::target::TargetValue::Text(text) if text == TRUE_TEXT);
}
