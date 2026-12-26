//! Actions that put a game value into a level variable, or a variable
//! into a game value: the match and light physics switches, the killer's
//! login and name, the trigger's projectile power, the energy, the bots'
//! skill, the custom images' counts, the zoom, the fire key and the map
//! id.
use crate::level_variables::{VariableValue, write_variable};
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue};
use crate::trigger::variables::{name_of, set_first, variable_at};
use crate::trigger::{Action, Game, Stop};
use alloc::string::String;

/// What cases 182 and 183 store with no killer, as cases 157 and 158 do
/// with no speaker.
const NOBODY_LOGIN: &str = ".nobody";

/// What case 183 stores with no killer.
const NOBODY_NAME: &str = "Empty";

/// The case that stores the killer's login; 183 stores its name.
const KILLER_LOGIN_CASE: u32 = 182;

/// Case 369 gives the zoom in percent.
const PERCENT: f64 = 100.0;

/// What case 397 stores while the fire key is held.
const FIRE_HELD_TEXT: &str = "1";

/// What case 397 stores while it is not.
const FIRE_FREE_TEXT: &str = "0";

/// `flag ? 1 : 0`.
fn flag_number(flag: bool) -> VariableValue {
    let number = if flag {
        1.0
    } else {
        0.0
    };
    VariableValue::Number(number)
}

/// Case 138: variable A takes 1 in a match (`MP_mode`), else 0.
pub(crate) fn set_in_match(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = flag_number(game.state.mp_mode);
    set_first(game, action, value, Site::SetInMatch)
}

/// Case 140: variable A takes 1 with light physics on
/// ([`crate::physics::get_lite_phys`]), else 0.
pub(crate) fn set_light_physics(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = flag_number(crate::physics::get_lite_phys(game.state.lite_phys));
    set_first(game, action, value, Site::SetLightPhysics)
}

/// Cases 182 and 183: variable A takes the login `login_name` (182) or
/// the name `nick` (183) of the trigger's killer `trigger_player_killer`
/// where it is 0 or more, else `.nobody` (182) or `Empty` (183). A killer
/// that does not exist throws.
pub(crate) fn set_killer_name(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let is_login = case == KILLER_LOGIN_CASE;
    let line = if is_login {
        Site::SetKillerName1
    } else {
        Site::SetKillerName2
    };
    let killer = game.state.trigger_player_killer;
    let text = if killer >= 0.0 {
        killer_text(game, killer, is_login, line)?
    } else {
        nobody_text(is_login)
    };
    set_first(game, action, VariableValue::Text(text), line)
}

/// The killer's login or name; a killer that does not exist throws at
/// `line`.
fn killer_text(game: &Game, killer: f64, is_login: bool, line: Site) -> Result<String, Stop> {
    let at = crate::atom::slot(killer)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(line))?;
    let record = game
        .level
        .characters
        .get(at)
        .ok_or(Stop::Untranslated(line))?;
    let text = if is_login {
        record.login_name.clone()
    } else {
        record.nickname.clone()
    };
    Ok(text)
}

/// What cases 182 and 183 store with no killer.
fn nobody_text(is_login: bool) -> String {
    let text = if is_login {
        NOBODY_LOGIN
    } else {
        NOBODY_NAME
    };
    String::from(text)
}

/// Case 235: variable A takes `trigger_projectile_power`.
pub(crate) fn set_projectile_power(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.trigger_projectile_power);
    set_first(game, action, value, Site::SetProjectilePower)
}

/// Case 236: variable A takes away `trigger_projectile_power`
/// (`-=`, a number from any value).
pub(crate) fn subtract_projectile_power(game: &mut Game, action: Action) -> Result<(), Stop> {
    let current = variable_at(game, action, Side::First, Site::SubtractProjectilePower)?;
    let difference =
        current.to_number(&game.state.level_variables.arrays) - game.state.trigger_projectile_power;
    set_first(
        game,
        action,
        VariableValue::Number(difference),
        Site::SubtractProjectilePower,
    )
}

/// Case 263: variable A takes `energy`.
pub(crate) fn read_energy(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.energy);
    set_first(game, action, value, Site::ReadEnergy)
}

/// Case 264: `energy` becomes `parseFloat` of variable A.
pub(crate) fn set_energy(game: &mut Game, action: Action) -> Result<(), Stop> {
    let energy = variable_at(game, action, Side::First, Site::SetEnergy)?
        .parse_float(&game.state.level_variables.arrays);
    game.state.energy = energy;
    Ok(())
}

/// Case 265: `energy_max` becomes `parseFloat` of variable A.
pub(crate) fn set_energy_max(game: &mut Game, action: Action) -> Result<(), Stop> {
    let most = variable_at(game, action, Side::First, Site::SetEnergyMax)?
        .parse_float(&game.state.level_variables.arrays);
    game.state.energy_max = most;
    Ok(())
}

/// `get_ai_difficulty()`: 1 for easy bots, 2 for normal ones, 3 for
/// professional ones (`PRO_BOTS`, easy or not).
fn get_ai_difficulty(state: &crate::contact::State) -> f64 {
    if state.easy_mode && !state.pro_bots {
        return EASY_DIFFICULTY;
    }
    if !state.easy_mode && !state.pro_bots {
        return NORMAL_DIFFICULTY;
    }
    PROFESSIONAL_DIFFICULTY
}

/// The skill of easy bots.
const EASY_DIFFICULTY: f64 = 1.0;

/// The skill of normal bots.
const NORMAL_DIFFICULTY: f64 = 2.0;

/// The skill of professional bots.
const PROFESSIONAL_DIFFICULTY: f64 = 3.0;

/// Case 266: variable A takes the bots' skill ([`get_ai_difficulty`]).
pub(crate) fn read_bot_skill(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(get_ai_difficulty(game.state));
    set_first(game, action, value, Site::ReadBotSkill)
}

/// Case 277: variable A takes `images_ready_to_render`, the custom
/// images loaded.
pub(crate) fn read_images_ready(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.main_timeline.level_start.images_ready_to_render);
    set_first(game, action, value, Site::ReadImagesReady)
}

/// Case 278: variable A takes `custom_images_requested`.
pub(crate) fn read_images_requested(game: &mut Game, action: Action) -> Result<(), Stop> {
    let value = VariableValue::Number(game.level.custom_images_requested);
    set_first(game, action, value, Site::ReadImagesRequested)
}

/// `level_variables[A]=value`, A the value the runner read before the
/// `switch`.
fn set_target(
    game: &mut Game,
    first: &TargetValue,
    value: VariableValue,
    line: Site,
) -> Result<(), Stop> {
    let name = name_of(first, line)?;
    write_variable(game.state, line, name, value);
    Ok(())
}

/// Case 369: variable A takes the zoom `game_scale` in percent.
pub(crate) fn read_zoom_percent(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value = VariableValue::Number(game.state.game_scale * PERCENT);
    set_target(game, &targets.0, value, Site::ReadZoomPercent)
}

/// Case 397: variable A takes the text `1` while the fire key is held
/// (`is_fire_held`), else `0`.
pub(crate) fn read_fire_held(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let text = if game.state.is_fire_held {
        FIRE_HELD_TEXT
    } else {
        FIRE_FREE_TEXT
    };
    set_target(
        game,
        &targets.0,
        VariableValue::Text(String::from(text)),
        Site::ReadFireHeld,
    )
}

/// Case 436: variable A takes `map_id`.
pub(crate) fn read_map_id(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value = VariableValue::Text(game.state.map_id.clone());
    set_target(game, &targets.0, value, Site::ReadMapId)
}
