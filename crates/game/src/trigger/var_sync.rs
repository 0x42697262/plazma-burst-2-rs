//! The actions that tell the match a level variable's value (the map's
//! `var_sync` mark, `allow_var_sync`), and the explosion and the
//! teleport a trigger makes in a region.
use crate::atom::slot;
use crate::contact::{Event, Subject, js_max};
use crate::level_variables::{VariableValue, read_variable};
use crate::script_text::utf16_length;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Stop};
use crate::vehicle_kinds::blast::{explosion_sound, physics_explosion};
use pb2_js_number::js_floor;

/// The longest name and value text a variable may have to be sent.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:3109–3111
const SYNC_LIMIT: usize = 2048;

/// The kind of value each case sends, after its label and its first line:
/// `$MITp`, `$oloе`, `$eТоM`, `$рpe0` and `$0cрО`.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:3107–3191
const SYNC_KINDS: [(u32, u32, &str); 5] = [
    (223, 3107, "r"),
    (224, 3124, "d"),
    (225, 3141, "x"),
    (226, 3158, "n"),
    (227, 3175, "l"),
];

/// The source an explosion of a trigger names, `$AMec`.
///
/// Original: `$AMec`, game/scripts/actions.js:707–707
const LEVEL_SOURCE: &str = "level";

/// The no one an explosion of a trigger is set off by.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:706–706
const NOBODY: f64 = -1.0;

/// The size, push and damage of a trigger's explosion per unit of its
/// strength A: `Math.abs(A*5)`, `A*0.6`, `Math.max(0,A*10)`.
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:704–706
const BLAST_PER_STRENGTH: (f64, f64, f64) = (5.0, 0.6, 10.0);

/// Cases 223 to 227: the match is told variable A's value as the kind of
/// value of the case; a name or value of more than 2048 characters
/// throws, and so does a map without the `var_sync` mark. Only in a
/// match is the value sent ([`TriggerEvent::SyncVariable`]); an array,
/// whose encoding in the message the event does not hold, stops there.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:3107–3191
pub(crate) fn sync_variable(game: &mut Game, action: Action, case: u32) -> Result<(), Stop> {
    let (_, first_line, kind) = SYNC_KINDS
        .iter()
        .copied()
        .find(|(label, _, _)| *label == case)
        .ok_or(Stop::Untranslated(0))?;
    let target = read(game.level, action, Side::First, first_line + 2)?;
    let name = target.to_text().ok_or(Stop::Untranslated(first_line + 2))?;
    if utf16_length(&name) > SYNC_LIMIT {
        return Err(Stop::Thrown(first_line + 3));
    }
    let value = read_variable(&game.state.level_variables, &name)
        .ok_or(Stop::Untranslated(first_line + 4))?;
    if utf16_length(&value.to_text(&game.state.level_variables.arrays)) > SYNC_LIMIT {
        return Err(Stop::Thrown(first_line + 5));
    }
    if game.level.allow_var_sync {
        if game.state.mp_mode {
            if matches!(value, VariableValue::Array(_)) {
                return Err(Stop::Untranslated(first_line + 10));
            }
            game.events.push(Event::Trigger(TriggerEvent::SyncVariable(
                kind, name, value,
            )));
        }
    } else {
        return Err(Stop::Thrown(first_line + 14));
    }
    Ok(())
}

/// `x+w/2` and `y+h/2` of region `value`, which throws at `line` where it
/// does not exist.
fn region_middle(game: &Game, value: &TargetValue, line: u32) -> Result<(f64, f64), Stop> {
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:697–714
pub(crate) fn explode_in_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 698)?;
    let second = parse_integer(game.level, action, Side::Second, 699)?;
    let center = region_middle(game, &second, 702)?;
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
    .ok_or(Stop::Untranslated(702))?;
    if strength >= 0.0 {
        let (horizontal, vertical) = region_middle(game, &second, 711)?;
        explosion_sound(game.state, game.world, game.events, horizontal, vertical)
            .ok_or(Stop::Untranslated(711))?;
    }
    Ok(())
}

/// Case 126: as case 24, of the strength `parseFloat` of variable A, the
/// runner's `var` local `$МecHM`; B is converted and written back.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2431–2448
pub(crate) fn explode_by_variable(game: &mut Game, action: Action) -> Result<(), Stop> {
    let strength = crate::trigger::variables::variable_at(game, action, Side::First, 2432)?
        .parse_float(&game.state.level_variables.arrays);
    let second = parse_integer(game.level, action, Side::Second, 2433)?;
    let center = region_middle(game, &second, 2436)?;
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
    .ok_or(Stop::Untranslated(2436))?;
    if strength >= 0.0 {
        let (horizontal, vertical) = region_middle(game, &second, 2445)?;
        explosion_sound(game.state, game.world, game.events, horizontal, vertical)
            .ok_or(Stop::Untranslated(2445))?;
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
///
/// Original: `$pАTIТ`, game/scripts/actions.js:4379–4400
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, both numbers"
)]
pub(crate) fn move_to_region_by_variable(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let name = first.to_text().ok_or(Stop::Untranslated(4380))?;
    let held: VariableValue =
        read_variable(&game.state.level_variables, &name).ok_or(Stop::Untranslated(4380))?;
    let index = js_floor(held.to_number(&game.state.level_variables.arrays));
    let at = slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(4380))?;
    let character = game.world.mens.get(at).ok_or(Stop::Thrown(4380))?;
    if character.io {
        game.state.mcc = Some(Subject::Character(at));
        let character = game.world.mens.get(at).ok_or(Stop::Thrown(4382))?;
        if character.hea > 0.0 {
            let place = slot(js_floor(second.to_number()))
                .and_then(|region| game.world.regions.get(region))
                .ok_or(Stop::Thrown(4383))?;
            let middle = (
                place.position_horizontal + number_text_float(place.width) / 2.0,
                place.position_vertical + number_text_float(place.height) / 2.0,
            );
            game.state.horizontal_contact = middle.0 - character.position_horizontal;
            game.state.vertical_contact = middle.1 - character.position_vertical;
            let moved = game.world.mens.get_mut(at).ok_or(Stop::Thrown(4385))?;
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
/// places too (actions.js:4391–4397); the loop index is the global `i4`.
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
fn move_owned_atoms(game: &mut Game, index: f64) -> Result<(), Stop> {
    let (offset_horizontal, offset_vertical) =
        (game.state.horizontal_contact, game.state.vertical_contact);
    game.state.i4 = 0.0;
    while game.state.i4 < game.state.atotal {
        let atom = slot(game.state.i4).ok_or(Stop::Untranslated(4392))?;
        let stores = &mut game.state.element_store_sites;
        let atoms = &mut game.world.atoms;
        let owner = atoms
            .aof
            .get(atom)
            .copied()
            .ok_or(Stop::Untranslated(4392))?;
        if owner == index {
            for (list, offset, line) in [
                (&mut atoms.ax, offset_horizontal, 4393),
                (&mut atoms.ay, offset_vertical, 4394),
                (&mut atoms.lax, offset_horizontal, 4395),
                (&mut atoms.lay, offset_vertical, 4396),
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
