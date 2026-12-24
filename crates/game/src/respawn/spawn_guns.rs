//! `$MрМсН0` (frame2.js:14886–15016): the guns of the map setting
//! `dm_slots_on_spawn`. For each slot the player does not hold yet, up to
//! `dm_max_guns_on_spawn`, a lying gun of that weapon is brought to the
//! point, preferably one no living player stands near, and the player
//! picks it up.
use crate::atom::{ElementKey, World, index_value, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::contact::{Events, State};
use crate::map_load::level::Level;
use alloc::vec::Vec;
use pb2_js_number::js_floor;

/// `picken_by` of a gun no one holds.
///
/// Original: literal in `$MрМсН0`, game/scripts/frame2.js:14898–14898
const NOT_HELD: f64 = -1.0;

/// Milliseconds a dropped gun of the slot keeps the slot taken.
///
/// Original: literal in `$MрМсН0`, game/scripts/frame2.js:14923–14923
const DROP_WAIT: f64 = 1000.0;

/// Distance along each axis within which a living player makes a gun
/// a worse choice.
///
/// Original: literals in `$MрМсН0`, game/scripts/frame2.js:14948–14949
const NEAR_PLAYER: f64 = 200.0;

/// Height above the point at which the gun is placed, and the offsets of
/// its front and rear atoms.
///
/// Original: literals in `$MрМсН0`, game/scripts/frame2.js:14982–14993
const GUN_PLACE: (f64, f64) = (50.0, 10.0);

/// Bring guns of the slots of `dm_slots_on_spawn` to `point`, and give
/// them to character `holder` when there is one. `clock` is
/// `getTimer()`.
///
/// Original: `$MрМсН0`, game/scripts/frame2.js:14886–15016
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn spawn_guns(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    point: (f64, f64),
    holder: Option<f64>,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if level.dm_slots_on_spawn.is_empty() {
        return Some(());
    }
    let mut held = 0.0;
    if let Some(holder) = holder {
        let mut index = 0.0;
        while index < state.gunstotal {
            let picken_by = world.guns.get(slot(index)?)?.picken_by;
            if picken_by != NOT_HELD {
                let is_holder = slot(picken_by)
                    .is_some_and(|found| found < world.mens.len() && Some(found) == slot(holder));
                if is_holder {
                    held += 1.0;
                }
            }
            index += 1.0;
        }
    }
    let mut slot_index = 0;
    while slot_index < level.dm_slots_on_spawn.len() && held < level.dm_max_guns_on_spawn {
        let weapon = *level.dm_slots_on_spawn.get(slot_index)?;
        slot_index += 1;
        if let Some(holder) = holder {
            if is_slot_taken(state, world, weapon, holder, clock)? {
                continue;
            }
        }
        let candidates = candidates(state, world, weapon)?;
        if !candidates.is_empty() {
            let length = index_value(candidates.len())?;
            let chosen = *candidates.get(slot(js_floor(state.random()? * length))?)?;
            place_gun(world, chosen, point)?;
            held += 1.0;
            crate::gun_pickup::finish_reload(state, world, events, chosen)?;
            if let Some(holder) = holder {
                let idd = world.mens.get(slot(holder)?)?.idd;
                crate::gun_pickup::pick_up_gun(
                    state,
                    world,
                    events,
                    (chosen, idd),
                    (false, false),
                    clock,
                )?;
            }
        }
    }
    Some(())
}

/// Whether the holder holds a gun of `weapon` already, or dropped one a
/// second ago.
///
/// Original: block in `$MрМсН0`, game/scripts/frame2.js:14906–14933
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and strict comparisons"
)]
fn is_slot_taken(
    state: &State,
    world: &World,
    weapon: f64,
    holder: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<bool> {
    let mut is_taken = false;
    let idd = world.mens.get(slot(holder)?)?.idd;
    let mut index = 0.0;
    while index < state.gunstotal {
        let lying = world.guns.get(slot(index)?)?;
        if lying.wep == weapon {
            if lying.picken_by == idd {
                is_taken = true;
                break;
            }
        }
        index += 1.0;
    }
    if !is_taken {
        for dropped in &state.temp_ignore_gun_pick {
            if world.guns.get(dropped.gun)?.wep == weapon {
                if clock() < dropped.timer + DROP_WAIT {
                    is_taken = true;
                    break;
                }
            }
        }
    }
    Some(is_taken)
}

/// The lying guns of `weapon` no living player stands near, or every
/// lying gun of `weapon` when there is none. The test uses the global
/// `ok`.
///
/// Original: block in `$MрМсН0`, game/scripts/frame2.js:14935–14967
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and strict comparisons"
)]
fn candidates(state: &mut State, world: &World, weapon: f64) -> Option<Vec<f64>> {
    let mut found = Vec::new();
    let mut index = 0.0;
    while index < state.gunstotal {
        let lying = world.guns.get(slot(index)?)?;
        if lying.wep == weapon {
            if lying.picken_by == NOT_HELD {
                state.ok = true;
                let mut player = 0.0;
                while player < state.playerstotal {
                    let near = world.mens.get(slot(player)?)?;
                    if near.io {
                        if near.isplayer {
                            if near.hea > 0.0 {
                                if (near.position_horizontal - lying.position_horizontal).abs()
                                    < NEAR_PLAYER
                                {
                                    if (near.position_vertical - lying.position_vertical).abs()
                                        < NEAR_PLAYER
                                    {
                                        state.ok = false;
                                        break;
                                    }
                                }
                            }
                        }
                    }
                    player += 1.0;
                }
                if state.ok {
                    found.push(index);
                }
            }
        }
        index += 1.0;
    }
    if found.is_empty() {
        let mut index = 0.0;
        while index < state.gunstotal {
            let lying = world.guns.get(slot(index)?)?;
            if lying.wep == weapon {
                if lying.picken_by == NOT_HELD {
                    found.push(index);
                }
            }
            index += 1.0;
        }
    }
    Some(found)
}

/// Gun `index` is placed above the point with its two atoms at rest and
/// awake on either side of it.
///
/// Original: block in `$MрМсН0`, game/scripts/frame2.js:14971–14996
fn place_gun(world: &mut World, index: f64, (horizontal, vertical): (f64, f64)) -> Option<()> {
    let (height, offset) = GUN_PLACE;
    let gun = world.guns.get_mut(slot(index)?)?;
    gun.position_horizontal = horizontal;
    gun.position_vertical = vertical - height;
    let (front, rear) = (gun.b_p1, gun.b_p2);
    let (gun_horizontal, gun_vertical) = (gun.position_horizontal, gun.position_vertical);
    rest_atom(world, front, (gun_horizontal - offset, gun_vertical))?;
    rest_atom(world, rear, (gun_horizontal + offset, gun_vertical))
}

/// `atox[atom]=0; atoy[atom]=0; WakeUpAtom(atom);` and the atom with its
/// last position at `position`.
///
/// Original: block in `$MрМсН0`, game/scripts/frame2.js:14985–14991
fn rest_atom(
    world: &mut World,
    atom: impl ElementKey,
    (horizontal, vertical): (f64, f64),
) -> Option<()> {
    let index = slot(atom)?;
    *world.atoms.atox.get_mut(index)? = 0.0;
    *world.atoms.atoy.get_mut(index)? = 0.0;
    wake_up_atom(world, atom, SleepTimer::Reset)?;
    let atoms = &mut world.atoms;
    *atoms.lax.get_mut(index)? = horizontal;
    *atoms.ax.get_mut(index)? = horizontal;
    *atoms.lay.get_mut(index)? = vertical;
    *atoms.ay.get_mut(index)? = vertical;
    Some(())
}
