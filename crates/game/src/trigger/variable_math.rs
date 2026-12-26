//! Actions that compute a level variable with `Math`: powers, sines and
//! cosines, their inverses, the angle of two variables and random
//! numbers up to a variable.
use crate::level_variables::VariableValue;
use crate::site::Site;
use crate::trigger::target::{Side, read};
use crate::trigger::variables::{set_first, variable_at};
use crate::trigger::{Action, Game, Stop};
use pb2_js_number::{js_acos, js_asin, js_atan2, js_cos, js_floor, js_pow, js_sin};

/// `parseFloat(level_variables[name])` for the target on `side`.
fn variable_number(game: &Game, action: Action, side: Side, line: Site) -> Result<f64, Stop> {
    let value = variable_at(game, action, side, line)?;
    Ok(value.parse_float(&game.state.level_variables.arrays))
}

/// Case 133: variable A takes `Math.pow` of `parseFloat` of variables A
/// and B.
pub(crate) fn power_by_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let base = variable_number(game, action, Side::First, Site::PowerByVariable)?;
    let exponent = variable_number(game, action, Side::Second, Site::PowerByVariable)?;
    let power = js_pow(base, exponent);
    set_first(
        game,
        action,
        VariableValue::Number(power),
        Site::PowerByVariable,
    )
}

/// Case 134: variable A takes `Math.pow` of `parseFloat` of variable A
/// and of B.
pub(crate) fn power_by_number(game: &mut Game, action: Action) -> Result<(), Stop> {
    let base = variable_number(game, action, Side::First, Site::PowerByNumber)?;
    let exponent = read(game.level, action, Side::Second, Site::PowerByNumber)?.parse_float();
    let power = js_pow(base, exponent);
    set_first(
        game,
        action,
        VariableValue::Number(power),
        Site::PowerByNumber,
    )
}

/// Which `Math` function of one argument cases 135, 136, 204 and 205
/// take.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wave {
    /// Case 135, `Math.sin`.
    Sine,
    /// Case 136, `Math.cos`.
    Cosine,
    /// Case 204, `Math.asin`.
    ArcSine,
    /// Case 205, `Math.acos`.
    ArcCosine,
}

/// Cases 135, 136, 204 and 205: variable A takes the sine, cosine, arc
/// sine or arc cosine of `parseFloat` of variable B.
pub(crate) fn set_wave(game: &mut Game, action: Action, wave: Wave) -> Result<(), Stop> {
    let line = match wave {
        Wave::Sine => Site::SetWave1,
        Wave::Cosine => Site::SetWave2,
        Wave::ArcSine => Site::SetWave3,
        Wave::ArcCosine => Site::SetWave4,
    };
    let argument = variable_number(game, action, Side::Second, line)?;
    let result = match wave {
        Wave::Sine => js_sin(argument),
        Wave::Cosine => js_cos(argument),
        Wave::ArcSine => js_asin(argument),
        Wave::ArcCosine => js_acos(argument),
    };
    set_first(game, action, VariableValue::Number(result), line)
}

/// Case 206: variable A takes `Math.atan2` of `parseFloat` of variables A
/// (vertical) and B (horizontal).
pub(crate) fn angle_of_variables(game: &mut Game, action: Action) -> Result<(), Stop> {
    let vertical = variable_number(game, action, Side::First, Site::AngleOfVariables)?;
    let horizontal = variable_number(game, action, Side::Second, Site::AngleOfVariables)?;
    let angle = js_atan2(vertical, horizontal);
    set_first(
        game,
        action,
        VariableValue::Number(angle),
        Site::AngleOfVariables,
    )
}

/// Case 327: variable A takes `Math.random()*parseFloat` of variable B,
/// the draw first.
pub(crate) fn random_by_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::RandomByVariable))?;
    let most = variable_number(game, action, Side::Second, Site::RandomByVariable)?;
    set_first(
        game,
        action,
        VariableValue::Number(draw * most),
        Site::RandomByVariable,
    )
}

/// Case 328: variable A takes
/// `Math.floor(Math.random()*(parseFloat(B)-1))` of variable B, the draw
/// first.
pub(crate) fn random_integer_by_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let draw = game
        .state
        .random()
        .ok_or(Stop::Untranslated(Site::RandomIntegerByVariable))?;
    let most = variable_number(game, action, Side::Second, Site::RandomIntegerByVariable)?;
    let value = js_floor(draw * (most - 1.0));
    set_first(
        game,
        action,
        VariableValue::Number(value),
        Site::RandomIntegerByVariable,
    )
}
