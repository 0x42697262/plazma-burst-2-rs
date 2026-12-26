//! Actions on the danger the local player is in: whether an enemy hunts
//! it or stands near, and a damage over time effect on the character that
//! started the trigger.
use crate::contact::{EffectKind, StatusEffect};
use crate::level_variables::{VariableValue, write_variable};
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, read};
use crate::trigger::variables::name_of;
use crate::trigger::{Action, Game, Stop};

/// `hunt` of a character that hunts nobody.
const HUNTS_NOBODY: f64 = -1.0;

/// The distance within which an enemy makes the local player near one.
const NEAR_ENEMY: f64 = 400.0;

/// What case 280 stores: hunted, an enemy near or hunting before, and
/// neither.
const DANGER: (f64, f64, f64) = (1.0, 0.5, 0.0);

/// `mens[index]`, which throws at `line` where it does not exist.
fn character(game: &Game, index: f64, line: Site) -> Result<crate::contact::Player, Stop> {
    crate::atom::slot(index)
        .and_then(|at| game.world.mens.get(at))
        .cloned()
        .ok_or(Stop::Thrown(line))
}

/// Case 280: variable A takes 1 where an enemy in play, alive and not
/// dying hunts the local player, else 0.5 where the local player hunts
/// someone or such an enemy is within 400 of it, else 0. The loop over
/// the characters, by the global `i`, stops after the first hunter; the
/// two flags are the case's `let` locals. A is read from the trigger
/// again.
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and comparisons"
)]
pub(crate) fn read_danger(game: &mut Game, action: Action) -> Result<(), Stop> {
    let mut is_near = false;
    let mut is_hunted = false;
    let local = character(game, game.state.mp_myid, Site::ReadDanger1)?;
    if local.hunt != HUNTS_NOBODY {
        is_near = true;
    }
    game.state.loop_index = 0.0;
    while game.state.loop_index < game.state.playerstotal && !is_hunted {
        let other = character(game, game.state.loop_index, Site::ReadDanger2)?;
        if other.io {
            if !other.dead {
                if !other.dying {
                    let local = character(game, game.state.mp_myid, Site::ReadDanger2)?;
                    if other.team != local.team {
                        if other.hunt == game.state.mp_myid {
                            is_hunted = true;
                        }
                        if !is_near {
                            let distance = crate::physics::dist2_d(
                                other.position_horizontal,
                                other.position_vertical,
                                local.position_horizontal,
                                local.position_vertical,
                            );
                            if distance < NEAR_ENEMY {
                                is_near = true;
                            }
                        }
                    }
                }
            }
        }
        game.state.loop_index += 1.0;
    }
    let (hunted, near, safe) = DANGER;
    let first = read(game.level, action, Side::First, Site::ReadDanger3)?;
    let name = name_of(&first, Site::ReadDanger3)?;
    if is_hunted || is_near {
        let value = if is_hunted {
            hunted
        } else {
            near
        };
        write_variable(
            game.state,
            Site::ReadDanger3,
            name,
            VariableValue::Number(value),
        );
    } else {
        write_variable(
            game.state,
            Site::ReadDanger4,
            name,
            VariableValue::Number(safe),
        );
    }
    Ok(())
}

/// A target as the value a status effect holds; a method stops at
/// `line`.
fn effect_value(target: TargetValue, line: Site) -> Result<VariableValue, Stop> {
    match target {
        TargetValue::Undefined => Ok(VariableValue::Undefined),
        TargetValue::Number(number) => Ok(VariableValue::Number(number)),
        TargetValue::Text(text) => Ok(VariableValue::Text(text)),
        TargetValue::Method => Err(Stop::Untranslated(line)),
    }
}

/// Case 281: the character that started the trigger
/// (`trigger_player_initiator`) takes a damage over time effect of power
/// A and duration B, the targets read from the trigger again as they are
/// (a text stays a text until arithmetic reads it). A starter that does
/// not exist throws before the targets are read.
pub(crate) fn add_starter_damage_over_time(game: &mut Game, action: Action) -> Result<(), Stop> {
    let starter = game.state.trigger_player_initiator;
    character(game, starter, Site::AddStarterDamageOverTime)?;
    let power = effect_value(
        read(
            game.level,
            action,
            Side::First,
            Site::AddStarterDamageOverTime,
        )?,
        Site::AddStarterDamageOverTime,
    )?;
    let duration = effect_value(
        read(
            game.level,
            action,
            Side::Second,
            Site::AddStarterDamageOverTime,
        )?,
        Site::AddStarterDamageOverTime,
    )?;
    crate::atom::slot(starter)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(Site::AddStarterDamageOverTime))?
        .effects
        .push(StatusEffect {
            kind: EffectKind::Dot,
            power,
            duration,
        });
    Ok(())
}
