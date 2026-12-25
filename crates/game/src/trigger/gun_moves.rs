//! Actions that move a gun: out of its holder's hands into a region, or
//! into another weapon slot of its holder. A gun that does not exist
//! throws where its first property is read.
use crate::atom::{element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::contact::Subject;
use crate::gun_pickup::{NOBODY, set_picken_by};
use crate::trigger::target::{Side, TargetValue, parse_integer};
use crate::trigger::{Action, Game, Stop};
use crate::weapon_bar::update_weps;

/// How far each atom of a gun case 15 places lies from its middle.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:594–594
const ATOM_SPREAD: f64 = 10.0;

/// `mcc=guns[v]`: the global `mcc` takes the gun, `undefined` where it
/// does not exist.
pub(crate) fn hold_in_mcc(game: &mut Game, value: &TargetValue) {
    game.state.mcc = value
        .slot()
        .filter(|at| game.world.guns.get(*at).is_some())
        .map(Subject::Gun);
}

/// `atom_list[atom]=value` of a gun atom by the keyed store at `line`
/// ([`crate::double_elements::ElementStoreSites`]); an atom id that is
/// not an array index names a property the arrays do not model, and
/// stops at `line`.
fn put_atom(
    stores: &mut crate::double_elements::ElementStoreSites,
    list: &mut [f64],
    atom: Option<f64>,
    value: f64,
    line: u32,
) -> Result<(), Stop> {
    let at = atom.and_then(slot).ok_or(Stop::Untranslated(line))?;
    let element = list.get_mut(at).ok_or(Stop::Untranslated(line))?;
    stores.store(line, element, value);
    Ok(())
}

/// `atom_list[atom]`; `undefined` stops at `line`, where no array of
/// doubles holds it.
fn atom_at(list: &[f64], atom: Option<f64>, line: u32) -> Result<f64, Stop> {
    atom.and_then(|index| element(list, index))
        .ok_or(Stop::Untranslated(line))
}

/// Which atom of a gun case 15 places, and on which side of the middle.
#[derive(Debug, Clone, Copy)]
enum GunAtom {
    /// `b_p1`, 10 to the left.
    Front,
    /// `b_p2`, 10 to the right.
    Rear,
}

/// One atom of gun `at` that case 15 places: still, awake, 10 to its
/// side of the gun's position, and with no motion since the last step.
/// `lines` are the lines of the first statement, the wake-up and the
/// first position.
fn place_atom(
    game: &mut Game,
    at: usize,
    side: GunAtom,
    (first_line, wake_line, place_line): (u32, u32, u32),
) -> Result<(), Stop> {
    let gun = game.world.guns.get(at).ok_or(Stop::Thrown(first_line))?;
    let atom = match side {
        GunAtom::Front => gun.b_p1,
        GunAtom::Rear => gun.b_p2,
    };
    let stores = &mut game.state.element_store_sites;
    let atoms = &mut game.world.atoms;
    put_atom(stores, &mut atoms.atox, atom, 0.0, first_line)?;
    put_atom(stores, &mut atoms.atoy, atom, 0.0, first_line + 1)?;
    let woken = atom.ok_or(Stop::Untranslated(wake_line))?;
    wake_up_atom(game.world, woken, SleepTimer::Reset).ok_or(Stop::Untranslated(wake_line))?;
    let gun = game.world.guns.get(at).ok_or(Stop::Thrown(place_line))?;
    let horizontal = match side {
        GunAtom::Front => gun.position_horizontal - ATOM_SPREAD,
        GunAtom::Rear => gun.position_horizontal + ATOM_SPREAD,
    };
    let vertical = gun.position_vertical;
    let stores = &mut game.state.element_store_sites;
    let atoms = &mut game.world.atoms;
    put_atom(stores, &mut atoms.ax, atom, horizontal, place_line)?;
    put_atom(stores, &mut atoms.ay, atom, vertical, place_line + 1)?;
    let moved = atom_at(&atoms.ax, atom, place_line + 3)?;
    put_atom(stores, &mut atoms.lax, atom, moved, place_line + 3)?;
    let moved = atom_at(&atoms.ay, atom, place_line + 4)?;
    put_atom(stores, &mut atoms.lay, atom, moved, place_line + 4)?;
    Ok(())
}

/// Case 15: gun A is let go by its holder, who no longer has it in hand
/// where it had, and lies still in the middle of region B, its two atoms
/// 10 to each side. The gun goes to the global `mcc`.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:573–611
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn move_to_region(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 574)?;
    let second = parse_integer(game.level, action, Side::Second, 575)?;
    hold_in_mcc(game, &first);
    let at = first.slot().ok_or(Stop::Thrown(578))?;
    let holder = game.world.guns.get(at).ok_or(Stop::Thrown(578))?.picken_by;
    if holder != NOBODY {
        let character = slot(holder)
            .and_then(|index| game.world.mens.get_mut(index))
            .ok_or(Stop::Thrown(580))?;
        if character.curwea == first.to_number() {
            character.curwea = NOBODY;
        }
        set_picken_by(game.state, game.world, game.events, at, NOBODY)
            .ok_or(Stop::Untranslated(583))?;
    }
    let place = second
        .slot()
        .and_then(|index| game.world.regions.get(index))
        .ok_or(Stop::Thrown(585))?;
    let middle = (
        place.position_horizontal + place.width / 2.0,
        place.position_vertical + place.height / 2.0,
    );
    let gun = game.world.guns.get_mut(at).ok_or(Stop::Thrown(585))?;
    gun.position_horizontal = middle.0;
    gun.position_vertical = middle.1;
    place_atom(game, at, GunAtom::Front, (588, 592, 594))?;
    place_atom(game, at, GunAtom::Rear, (600, 604, 606))?;
    Ok(())
}

/// Case 78: gun A takes weapon slot B. A holder lets go of it first and
/// takes it back after, with the gun it had in hand, and the local
/// player's weapon bar is drawn again. The gun goes to the global `mcc`;
/// `$IМIHА` and `$HcOpМ` are locals of the case.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:2018–2050
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn set_slot(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, 2019)?;
    let second = parse_integer(game.level, action, Side::Second, 2020)?;
    hold_in_mcc(game, &first);
    let at = first.slot().ok_or(Stop::Thrown(2024))?;
    let gun = game.world.guns.get(at).ok_or(Stop::Thrown(2024))?;
    let is_same_slot = matches!(second, TargetValue::Number(number) if number == gun.wep);
    if !is_same_slot {
        let mut held = NOBODY;
        let mut holder = NOBODY;
        let gun = game.world.guns.get(at).ok_or(Stop::Thrown(2029))?;
        if !gun.forcars {
            if gun.picken_by != NOBODY {
                let picken_by = gun.picken_by;
                held = slot(picken_by)
                    .and_then(|index| game.world.mens.get(index))
                    .ok_or(Stop::Thrown(2032))?
                    .curwea;
                holder = picken_by;
                set_picken_by(game.state, game.world, game.events, at, NOBODY)
                    .ok_or(Stop::Untranslated(2035))?;
            }
        }
        let slot_number = second.to_held_number(2038)?;
        game.world.guns.get_mut(at).ok_or(Stop::Thrown(2038))?.wep = slot_number;
        if holder != NOBODY {
            set_picken_by(game.state, game.world, game.events, at, holder)
                .ok_or(Stop::Untranslated(2042))?;
            slot(holder)
                .and_then(|index| game.world.mens.get_mut(index))
                .ok_or(Stop::Thrown(2044))?
                .curwea = held;
            if holder == game.state.mp_myid {
                update_weps(game.state, game.world, game.events).ok_or(Stop::Untranslated(2047))?;
            }
        }
    }
    Ok(())
}

/// What one of cases 60 and 519 reads and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropSource {
    /// Case 60: character `$eАеА0(A)`, held in a `let` of the case.
    Target,
    /// Case 519: the character variable A names, floored, held in the
    /// global `i3` (`$0ОoHс`).
    Variable,
}

/// The grenade kinds a held grenade item counts down when the local
/// player drops it: frag, portal and shield (`nadekind` 1 to 3).
///
/// Original: literals in `$pАTIТ`, game/scripts/actions.js:1636–1646
const GRENADE_KINDS: (f64, f64, f64) = (1.0, 2.0, 3.0);

/// `wep` of a grenade item.
///
/// Original: literal in `$pАTIТ`, game/scripts/actions.js:1634–1634
const GRENADE_ITEM: f64 = -2.0;

/// Cases 60 and 519: a character drops every gun: its `curwea` becomes
/// -1 and it changes gun, then each gun it holds (`picken_by`, `===` in
/// 60 and `==` in 519, the same for the numbers both are) is let go
/// through the `picken_by` setter, the global `i2` the loop index; a
/// grenade item the local player holds first counts its kind down, where
/// any are left. The plain object a thrown grenade leaves has no
/// `picken_by` and is skipped. A character that does not exist throws
/// where its `curwea` is written.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:1615–1655
/// Original: `$pАTIТ`, game/scripts/actions.js:5855–5896
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn drop_all_guns(
    game: &mut Game,
    action: Action,
    targets: &(TargetValue, TargetValue),
    source: DropSource,
) -> Result<(), Stop> {
    let (index, lines) = match source {
        DropSource::Target => {
            let first = parse_integer(game.level, action, Side::First, 1617)?;
            (first.to_number(), (1624, 1629, 1650))
        }
        DropSource::Variable => {
            let arrays = &game.state.level_variables.arrays;
            let value = crate::trigger::variables::variable_of(game, &targets.0, 5856)?;
            let index = pb2_js_number::js_floor(value.to_number(arrays));
            game.state.i3 = index;
            (index, (5858, 5863, 5892))
        }
    };
    let (write_line, test_line, let_go_line) = lines;
    slot(index)
        .and_then(|at| game.world.mens.get_mut(at))
        .ok_or(Stop::Thrown(write_line))?
        .curwea = -1.0;
    crate::weapon::changed_gun(game.state, game.world, game.events, index)
        .ok_or(Stop::Untranslated(write_line + 1))?;
    game.state.i2 = 0.0;
    while game.state.i2 < game.state.gunstotal {
        let at = slot(game.state.i2).ok_or(Stop::Thrown(test_line))?;
        let gun = game.world.guns.get(at).ok_or(Stop::Thrown(test_line))?;
        let is_held = gun.plain_object.is_none() && gun.picken_by == index;
        if is_held {
            if gun.picken_by == game.state.mp_myid {
                if gun.wep == GRENADE_ITEM {
                    let kind = gun.clip.nadekind;
                    let (frag, portal, shield) = GRENADE_KINDS;
                    if kind == frag {
                        if game.state.grenades_total > 0.0 {
                            game.state.grenades_total -= 1.0;
                        }
                    }
                    if kind == portal {
                        if game.state.grenades_port_total > 0.0 {
                            game.state.grenades_port_total -= 1.0;
                        }
                    }
                    if kind == shield {
                        if game.state.grenades_sh_total > 0.0 {
                            game.state.grenades_sh_total -= 1.0;
                        }
                    }
                }
            }
            set_picken_by(game.state, game.world, game.events, at, NOBODY)
                .ok_or(Stop::Untranslated(let_go_line))?;
        }
        game.state.i2 += 1.0;
    }
    Ok(())
}

/// Case 553: where gun `Math.floor(B)` is held by the character variable
/// A names, floored, it is let go through the `picken_by` setter, and the
/// character's `curwea` becomes -1 where it was that gun. A and B are the
/// values the runner read before the `switch`, A written back floored. A
/// gun that does not exist throws at its `picken_by`, a character that
/// does not exist at its `curwea`; the plain object a thrown grenade
/// leaves is held by nobody.
///
/// Original: `$pАTIТ`, game/scripts/actions.js:6197–6207
#[expect(
    clippy::float_cmp,
    reason = "The original compares the numbers with =="
)]
pub(crate) fn let_go_of_gun(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let arrays = &game.state.level_variables.arrays;
    let value = crate::trigger::variables::variable_of(game, first, 6198)?;
    let holder = pb2_js_number::js_floor(value.to_number(arrays));
    let gun_index = pb2_js_number::js_floor(second.to_number());
    let at = slot(gun_index)
        .filter(|at| game.world.guns.get(*at).is_some())
        .ok_or(Stop::Thrown(6199))?;
    let gun = game.world.guns.get(at).ok_or(Stop::Thrown(6199))?;
    let is_held = gun.plain_object.is_none() && gun.picken_by == holder;
    if is_held {
        set_picken_by(game.state, game.world, game.events, at, NOBODY)
            .ok_or(Stop::Untranslated(6201))?;
        let character = slot(holder)
            .and_then(|found| game.world.mens.get_mut(found))
            .ok_or(Stop::Thrown(6202))?;
        if character.curwea == gun_index {
            character.curwea = -1.0;
        }
    }
    Ok(())
}
