//! Actions on a character's status effects `effects`: damage over time
//! added from a text, and every effect taken away.
use crate::contact::{EffectKind, StatusEffect};
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// The space case 538 takes out of B, the first one only.
const SPACE: &str = " ";

/// The separator of B's power and duration.
const SEPARATOR: &str = ",";

/// `mens[index].effects`; a character that does not exist throws at
/// `line`.
fn effects_of<'world>(
    game: &'world mut Game,
    index: f64,
    line: Site,
) -> Result<&'world mut Vec<StatusEffect>, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .map(|character| &mut character.effects)
        .ok_or(Stop::Thrown(line))
}

/// Case 282: the character that started the trigger
/// (`trigger_player_initiator`) loses every effect (`effects.length=0`).
pub(crate) fn clear_starter_effects(game: &mut Game) -> Result<(), Stop> {
    let starter = game.state.trigger_player_initiator;
    effects_of(game, starter, Site::ClearStarterEffects)?.clear();
    Ok(())
}

/// Case 539: character `Math.floor` of variable A loses every effect.
pub(crate) fn clear_effects(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let value = variable_of(game, &targets.0, Site::ClearEffects)?;
    let index = js_floor(value.to_number(&game.state.level_variables.arrays));
    effects_of(game, index, Site::ClearEffects)?.clear();
    Ok(())
}

/// `B.replace(" ", "").split(",")`: the text with its first space taken
/// out, split at commas.
fn parts_of(text: &str) -> Vec<String> {
    let spaced = text.replacen(SPACE, "", 1);
    spaced.split(SEPARATOR).map(String::from).collect()
}

/// Case 538: character `Math.floor` of variable A takes a damage over
/// time effect whose power and duration are `Number` (the runner's
/// `parseFloat`) of the two parts of B (`power,duration`), the value the
/// runner read before the `switch`; a part that is missing reads NaN. A
/// character that does not exist throws before B is read, and B that is
/// no text has no `replace` and throws.
pub(crate) fn add_damage_over_time(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let value = variable_of(game, first, Site::AddDamageOverTime)?;
    let index = js_floor(value.to_number(&game.state.level_variables.arrays));
    effects_of(game, index, Site::AddDamageOverTime)?;
    let TargetValue::Text(text) = second else {
        return Err(Stop::Thrown(Site::AddDamageOverTime));
    };
    let parts = parts_of(text);
    let number = |at: usize| {
        parts
            .get(at)
            .map_or(f64::NAN, |part| crate::script_text::parse_float(part))
    };
    let effect = StatusEffect {
        kind: EffectKind::Dot,
        power: crate::level_variables::VariableValue::Number(number(0)),
        duration: crate::level_variables::VariableValue::Number(number(1)),
    };
    effects_of(game, index, Site::AddDamageOverTime)?.push(effect);
    Ok(())
}
