//! The actions that tell the match a level variable's value (the map's
//! `var_sync` mark, `allow_var_sync`), and the explosion and the
//! teleport a trigger makes in a region.
use crate::atom::slot;
use crate::contact::{Event, Subject, js_max};
use crate::level_variables::{VariableValue, read_variable};
use crate::script_text::utf16_length;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Stop};
use crate::vehicle_kinds::blast::{explosion_sound, physics_explosion};
use pb2_js_number::js_floor;

/// The longest name and value text a variable may have to be sent.
const SYNC_LIMIT: usize = 2048;

/// The places of one of cases 223 to 227.
#[derive(Debug, Clone, Copy)]
struct SyncSites {
    /// Target A is read and taken as the variable's name.
    read: Site,
    /// The name is too long.
    long_name: Site,
    /// The variable's value is read.
    value: Site,
    /// The value is too long.
    long_value: Site,
    /// The value is sent in a match.
    array: Site,
    /// The map lacks the `var_sync` mark.
    unmarked: Site,
}

/// The kind of value each case sends, after its label and its places:
/// `"r"`, `"d"`, `position_horizontal`, `"n"` and `"l"`.
const SYNC_KINDS: [(u32, SyncSites, &str); 5] = [
    (
        223,
        SyncSites {
            read: Site::SyncKinds1,
            long_name: Site::SyncKinds2,
            value: Site::SyncKinds3,
            long_value: Site::SyncKinds4,
            array: Site::SyncKinds5,
            unmarked: Site::SyncKinds6,
        },
        "r",
    ),
    (
        224,
        SyncSites {
            read: Site::SyncKinds7,
            long_name: Site::SyncKinds8,
            value: Site::SyncKinds9,
            long_value: Site::SyncKinds10,
            array: Site::SyncKinds11,
            unmarked: Site::SyncKinds12,
        },
        "d",
    ),
    (
        225,
        SyncSites {
            read: Site::SyncKinds13,
            long_name: Site::SyncKinds14,
            value: Site::SyncKinds15,
            long_value: Site::SyncKinds16,
            array: Site::SyncKinds17,
            unmarked: Site::SyncKinds18,
        },
        "x",
    ),
    (
        226,
        SyncSites {
            read: Site::SyncKinds19,
            long_name: Site::SyncKinds20,
            value: Site::SyncKinds21,
            long_value: Site::SyncKinds22,
            array: Site::SyncKinds23,
            unmarked: Site::SyncKinds24,
        },
        "n",
    ),
    (
        227,
        SyncSites {
            read: Site::SyncKinds25,
            long_name: Site::SyncKinds26,
            value: Site::SyncKinds27,
            long_value: Site::SyncKinds28,
            array: Site::SyncKinds29,
            unmarked: Site::SyncKinds30,
        },
        "l",
    ),
];

/// The source an explosion of a trigger names, `level_source`.
const LEVEL_SOURCE: &str = "level";

/// The no one an explosion of a trigger is set off by.
const NOBODY: f64 = -1.0;

/// The size, push and damage of a trigger's explosion per unit of its
/// strength A: `Math.abs(A*5)`, `A*0.6`, `Math.max(0,A*10)`.
const BLAST_PER_STRENGTH: (f64, f64, f64) = (5.0, 0.6, 10.0);

/// Cases 223 to 227: the match is told variable A's value as the kind of
/// value of the case; a name or value of more than 2048 characters
/// throws, and so does a map without the `var_sync` mark. Only in a
/// match is the value sent ([`TriggerEvent::SyncVariable`]); an array or a
/// plain object, whose encoding in the message the event does not hold,
/// stops there.
pub(crate) fn sync_variable(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let Some((_, sites, kind)) = SYNC_KINDS
        .iter()
        .copied()
        .find(|(label, _, _)| *label == case)
    else {
        return Err(Stop::Untranslated(Site::Case223));
    };
    let target = read(game.level, action, Side::First, sites.read)?;
    let name = target.to_text().ok_or(Stop::Untranslated(sites.read))?;
    if utf16_length(&name) > SYNC_LIMIT {
        return Err(Stop::Thrown(sites.long_name));
    }
    let value =
        read_variable(&game.state.level_variables, &name).ok_or(Stop::Untranslated(sites.value))?;
    if utf16_length(&value.to_text(&game.state.level_variables.arrays)) > SYNC_LIMIT {
        return Err(Stop::Thrown(sites.long_value));
    }
    if game.level.allow_var_sync {
        if game.state.mp_mode {
            if matches!(
                value,
                VariableValue::Array(_) | VariableValue::Object(_) | VariableValue::Inherited(_)
            ) {
                return Err(Stop::Untranslated(sites.array));
            }
            game.events.push(Event::Trigger(TriggerEvent::SyncVariable(
                kind, name, value,
            )));
        }
    } else {
        return Err(Stop::Thrown(sites.unmarked));
    }
    Ok(())
}

/// `x+w/2` and `y+h/2` of region `value`, which throws at `line` where it
/// does not exist.
fn region_middle(game: &Game, value: &TargetValue, line: Site) -> Result<(f64, f64), Stop> {
    let place = value
        .slot()
        .and_then(|at| game.world.regions.get(at))
        .ok_or(Stop::Thrown(line))?;
    Ok((
        place.position_horizontal + place.width / 2.0,
        place.position_vertical + place.height / 2.0,
    ))
}

/// Case 24: an explosion of strength A in the middle of region B, set off
/// by no one, with its sound where A is not below 0.
pub(crate) fn explode_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::ExplodeInRegion1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::ExplodeInRegion2)?;
    let center = region_middle(game, &second, Site::ExplodeInRegion3)?;
    let strength = first.to_number();
    let (size, push, damage) = BLAST_PER_STRENGTH;
    let blast = (
        (strength * size).abs(),
        strength * push,
        js_max(0.0, strength * damage),
    );
    physics_explosion(
        game.state,
        game.world,
        game.events,
        center,
        blast,
        NOBODY,
        LEVEL_SOURCE,
        game.clock.0,
    )
    .ok_or(Stop::Untranslated(Site::ExplodeInRegion3))?;
    if strength >= 0.0 {
        let (horizontal, vertical) = region_middle(game, &second, Site::ExplodeInRegion4)?;
        explosion_sound(game.state, game.world, game.events, horizontal, vertical)
            .ok_or(Stop::Untranslated(Site::ExplodeInRegion4))?;
    }
    Ok(())
}

/// Case 126: as case 24, of the strength `parseFloat` of variable A, the
/// runner's `var` local `power`; B is converted and written back.
pub(crate) fn explode_by_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let strength = crate::trigger::variables::variable_at(
        game,
        action,
        Side::First,
        Site::ExplodeByVariable1,
    )?
    .parse_float(&game.state.level_variables.arrays);
    let second = parse_integer(game.level, action, Side::Second, Site::ExplodeByVariable2)?;
    let center = region_middle(game, &second, Site::ExplodeByVariable3)?;
    let (size, push, damage) = BLAST_PER_STRENGTH;
    let blast = (
        (strength * size).abs(),
        strength * push,
        js_max(0.0, strength * damage),
    );
    physics_explosion(
        game.state,
        game.world,
        game.events,
        center,
        blast,
        NOBODY,
        LEVEL_SOURCE,
        game.clock.0,
    )
    .ok_or(Stop::Untranslated(Site::ExplodeByVariable3))?;
    if strength >= 0.0 {
        let (horizontal, vertical) = region_middle(game, &second, Site::ExplodeByVariable4)?;
        explosion_sound(game.state, game.world, game.events, horizontal, vertical)
            .ok_or(Stop::Untranslated(Site::ExplodeByVariable4))?;
    }
    Ok(())
}

/// `parseFloat` of a number: its text read back, the runner's `Number`.
fn number_text_float(value: f64) -> f64 {
    crate::script_text::parse_float(&crate::number_text::number_to_string(value))
}

/// Case 351: the character whose index variable A holds goes, if it is
/// in play and alive, to the middle of region `Math.floor(B)` with the
/// atoms it owns; the local player's view follows. The character goes to
/// the global `mcc`, the offset to the globals `u` and `v`
/// (`horizontal_contact`, `vertical_contact`), the loop index to `i4`. A
/// and B are the values the runner read before the `switch`; variable A
/// is read again at each use, the same value each time.
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, both numbers"
)]
pub(crate) fn move_to_region_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let name = first
        .to_text()
        .ok_or(Stop::Untranslated(Site::MoveToRegionByVariable1))?;
    let held: VariableValue = read_variable(&game.state.level_variables, &name)
        .ok_or(Stop::Untranslated(Site::MoveToRegionByVariable1))?;
    let index = js_floor(held.to_number(&game.state.level_variables.arrays));
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::MoveToRegionByVariable1))?;
    let character = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::MoveToRegionByVariable1))?;
    if character.io {
        game.state.mcc = Some(Subject::Character(at));
        let character = game
            .world
            .mens
            .get(at)
            .ok_or(Stop::Thrown(Site::MoveToRegionByVariable2))?;
        if character.hea > 0.0 {
            let place = slot(js_floor(second.to_number()))
                .and_then(|region| game.world.regions.get(region))
                .ok_or(Stop::Thrown(Site::MoveToRegionByVariable3))?;
            let middle = (
                place.position_horizontal + number_text_float(place.width) / 2.0,
                place.position_vertical + number_text_float(place.height) / 2.0,
            );
            game.state.horizontal_contact = middle.0 - character.position_horizontal;
            game.state.vertical_contact = middle.1 - character.position_vertical;
            let moved = game
                .world
                .mens
                .get_mut(at)
                .ok_or(Stop::Thrown(Site::MoveToRegionByVariable4))?;
            moved.position_horizontal = middle.0;
            moved.position_vertical = middle.1;
            if index == game.state.mp_myid {
                game.state.game_horizontal += game.state.horizontal_contact;
                game.state.game_vertical += game.state.vertical_contact;
            }
            move_owned_atoms(game, index)?;
        }
    }
    Ok(())
}

/// The atoms whose owner `aof` is `index` move by `u`, `v`, their last
/// places too; the loop index is the global `i4`.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
fn move_owned_atoms(game: &mut Game, index: f64) -> Result<(), Stop> {
    let (offset_horizontal, offset_vertical) =
        (game.state.horizontal_contact, game.state.vertical_contact);
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.atotal {
        let atom = slot(game.state.i4).ok_or(Stop::Untranslated(Site::MoveOwnedAtoms7))?;
        let stores = &mut game.state.element_store_sites;
        let atoms = &mut game.world.atoms;
        let owner = atoms
            .aof
            .get(atom)
            .copied()
            .ok_or(Stop::Untranslated(Site::MoveOwnedAtoms7))?;
        if owner == index {
            for (list, offset, line) in [
                (&mut atoms.ax, offset_horizontal, Site::MoveOwnedAtoms8),
                (&mut atoms.ay, offset_vertical, Site::MoveOwnedAtoms9),
                (&mut atoms.lax, offset_horizontal, Site::MoveOwnedAtoms10),
                (&mut atoms.lay, offset_vertical, Site::MoveOwnedAtoms11),
            ] {
                let element = list.get_mut(atom).ok_or(Stop::Untranslated(line))?;
                let moved = *element + offset;
                stores.store(line, element, moved);
            }
        }
        game.state.i4 += 1.0;
    }
    Ok(())
}
