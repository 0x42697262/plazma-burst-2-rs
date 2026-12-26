//! Actions on a character's own psi blade switch and on a barrel's
//! health.
use crate::barrel::{BarrelBlow, BarrelSync};
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::variable_of;
use crate::trigger::{Game, Stop};

/// The text the psi blade actions compare with.
const TRUE_TEXT: &str = "true";

/// Where a psi blade action reads its character.
#[derive(Debug, Clone, Copy)]
pub(crate) enum CharacterSource {
    /// `target_a` (case 458).
    Target,
    /// `level_variables[target_a]` (cases 459 and 549).
    Variable,
}

/// Cases 458, 459 and 549: the global `i7` becomes `to_int` of A (458)
/// or of variable A (459, 549); character `i7` never shows its psi
/// blade, `no_psi`, where B is strictly the text `true`; a character in
/// play and alive then changes gun (`changed_gun`), which redraws its
/// blade. A character that does not exist throws at the write.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn set_own_no_psi(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    source: CharacterSource,
    lines: (Site, Site),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let (write_line, change_line) = lines;
    let number = match source {
        CharacterSource::Target => first.to_number(),
        CharacterSource::Variable => {
            variable_of(game, first, write_line)?.to_number(&game.state.level_variables.arrays)
        }
    };
    game.state.i7 = pb2_js_number::js_floor(number);
    let index = game.state.i7;
    let is_off = matches!(second, TargetValue::Text(text) if text == TRUE_TEXT);
    let character = crate::atom::slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(write_line))?;
    character.no_psi = is_off;
    if character.io {
        if !character.dead {
            crate::weapon::changed_gun(game.state, game.world, game.events, index)
                .ok_or(Stop::Untranslated(change_line))?;
        }
    }
    Ok(())
}

/// Case 460: barrel A (the value itself as the key) gets `to_int` of
/// variable B as its health `hea`, then `hurt_barrel` runs on the barrel
/// B names, the variable's name, not its value: a name that is no barrel
/// throws where `hurt_barrel` reads its place. A barrel A that does not
/// exist throws at the write.
pub(crate) fn set_barrel_health(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
    lines: (Site, Site),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let (write_line, hurt_line) = lines;
    let health = pb2_js_number::js_floor(
        variable_of(game, second, write_line)?.to_number(&game.state.level_variables.arrays),
    );
    first
        .slot()
        .and_then(|at| game.world.barrels.get_mut(at))
        .ok_or(Stop::Thrown(write_line))?
        .hea = health;
    let hurt = second
        .slot()
        .filter(|at| game.world.barrels.get(*at).is_some())
        .and_then(crate::atom::index_value)
        .ok_or(Stop::Thrown(hurt_line))?;
    crate::barrel::hurt_barrel(
        game.state,
        game.world,
        game.events,
        hurt,
        BarrelSync::Quiet,
        BarrelBlow::Other,
        game.clock.0,
    )
    .ok_or(Stop::Untranslated(hurt_line))
}
