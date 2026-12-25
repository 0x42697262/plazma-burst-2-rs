//! What happens to one gun: a character picks it up, its clip follows its
//! atoms, it finishes reloading, and it is removed.
use crate::atom::{World, element, slot};
use crate::atom_life::dispose_atom;
use crate::contact::{Event, Events, FIRST_REDUCED_MODE, Sound, State};
use crate::gun_frame::{READY_FRAME, end_reached, goto_and_stop};
use crate::integration::Gun;
use crate::interpolation::{Point, interpolated_atom_position};
use crate::script_value::{ScriptValue, write};
use crate::weapon::{calc_wep_priority, changed_gun};
use core::f64::consts::PI;
use pb2_js_number::js_atan2;

/// `wep` of a grenade.
///
/// Original: literal in `$cTоpeо`, game/scripts/frame2.js:15032–15032
pub(crate) const GRENADE_WEAPON: f64 = -2.0;

/// The `nadekind` of frag, portal and shield grenades.
///
/// Original: literals in `$cTоpeо`, game/scripts/frame2.js:15048–15056
pub(crate) const GRENADE_KINDS: (f64, f64, f64) = (1.0, 2.0, 3.0);

/// Grenades of a kind the local player can carry.
///
/// Original: literal in `$cTоpeо`, game/scripts/frame2.js:15049–15049
const MOST_GRENADES: f64 = 6.0;

/// `$ММ.$ОeрoT`, the match state while it plays.
///
/// Original: `$ММ.$ОeрoT`, game/scripts/libs/flash.js:41–41
const PLAYING_GAMESTATE: f64 = 0.0;

/// `$ММ.$оорoсH`, which the pickup tests for truth.
///
/// Original: `$ММ.$оорoсH`, game/scripts/libs/flash.js:42–42
const SECOND_GAMESTATE: f64 = 1.0;

/// Milliseconds a gun the local player dropped is not picked up again.
///
/// Original: literal in `$pНОoM`, game/scripts/frame2.js:2212–2212
const IGNORE_PICK_TIME: f64 = 1000.0;

/// `char` of a character whose first chosen gun is `curA`, and of one
/// whose second is `curB`.
///
/// Original: literals in `$cTоpeо`, game/scripts/frame2.js:15107–15107
const CHOSEN_GUN_CHARACTERS: (f64, f64) = (1.0, 3.0);

/// The weapon slots the HUD shows, from `0` to `9`.
///
/// Original: literals in `$cTоpeо`, game/scripts/frame2.js:15118–15119
const WEAPON_SLOTS: (f64, f64) = (0.0, 9.0);

/// Frame of a weapon slot icon of a gun not taken in hand.
///
/// Original: literal in `$cTоpeо`, game/scripts/frame2.js:15120–15120
const NEW_GUN_SLOT_FRAME: f64 = 2.0;

/// Degrees in half a turn, and the quarter turn the clip rotation is
/// shifted by.
///
/// Original: literals in `$еАеО1`, game/scripts/frame2.js:9069–9069
const DEGREES: (f64, f64) = (180.0, 90.0);

fn gun(world: &World, index: f64) -> Option<&Gun> {
    world.guns.get(slot(index)?)
}

fn gun_mut(world: &mut World, index: f64) -> Option<&mut Gun> {
    world.guns.get_mut(slot(index)?)
}

/// Whether the local player may pick gun `gun` up: not within a second
/// of dropping it. An entry older than that is removed. `clock` is
/// `getTimer()`, called once when an entry is found.
///
/// Original: `$pНОoM`, game/scripts/frame2.js:2207–2220
/// Flash: `IgnoreGunPickTempCanI`, `flash/pb2_re34_fla/MainTimeline.as:6926`
pub fn ignore_gun_pick_temp_can_i(
    state: &mut State,
    gun: usize,
    clock: &mut impl FnMut() -> f64,
) -> bool {
    let mut entry = 0;
    while entry < state.temp_ignore_gun_pick.len() {
        let Some(found) = state.temp_ignore_gun_pick.get(entry).copied() else {
            break;
        };
        if found.gun == gun {
            if clock() < found.timer + IGNORE_PICK_TIME {
                return false;
            }
            state.temp_ignore_gun_pick.remove(entry);
            break;
        }
        entry += 1;
    }
    true
}

/// Character `holder` picks gun `gun` up, unless it is a player in a
/// multiplayer match that does not play, already holds a gun of that
/// weapon slot, is the local player holding the grab key, carries six
/// grenades of that kind, or dropped it a second ago. `forced` skips the
/// last test; `with_sound` plays the pickup sound for the local player. A
/// bot takes the gun in hand when it ranks higher than the one it holds;
/// the local player when the setting `auto_pick_new_weps` holds or it is
/// the gun chosen in the menu. `clock` is `getTimer()`.
///
/// Original: `$cTоpeо`, game/scripts/frame2.js:15018–15125
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons, nested tests and statement order"
)]
pub fn pick_up_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    (index, holder): (f64, f64),
    (forced, with_sound): (bool, bool),
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let gun_slot = slot(index)?;
    let holder_slot = slot(holder)?;
    state.ok = true;
    if state.mp_mode {
        if state.mp_gamestate != PLAYING_GAMESTATE {
            if world.mens.get(holder_slot)?.isplayer || SECOND_GAMESTATE != 0.0 {
                state.ok = false;
            }
        }
    }
    let weapon = gun(world, index)?.wep;
    if weapon != GRENADE_WEAPON {
        let mut other = 0.0;
        while other < state.gunstotal && state.ok {
            let candidate = gun(world, other)?;
            if candidate.io {
                if index != other {
                    if !candidate.forcars {
                        if candidate.picken_by == holder && candidate.wep == weapon {
                            state.ok = false;
                        }
                    }
                }
            }
            other += 1.0;
        }
    }
    if holder == state.mp_myid && state.key_grab {
        state.ok = false;
    }
    let (frag, portal, shield) = GRENADE_KINDS;
    let kind = gun(world, index)?.clip.nadekind;
    if holder == state.mp_myid {
        if weapon == GRENADE_WEAPON {
            if kind == frag {
                if state.grenades_total >= MOST_GRENADES {
                    state.ok = false;
                }
            }
            if kind == portal {
                if state.grenades_port_total >= MOST_GRENADES {
                    state.ok = false;
                }
            }
            if kind == shield {
                if state.grenades_sh_total >= MOST_GRENADES {
                    state.ok = false;
                }
            }
        }
    }
    if !state.ok {
        return Some(());
    }
    let may_pick =
        holder != state.mp_myid || forced || ignore_gun_pick_temp_can_i(state, gun_slot, clock);
    if !may_pick {
        return Some(());
    }
    if weapon == GRENADE_WEAPON {
        if holder == state.mp_myid {
            if kind == frag {
                state.grenades_total += 1.0;
                crate::weapon_bar::update_weps(state, world, events)?;
            }
            if kind == portal {
                state.grenades_port_total += 1.0;
                crate::weapon_bar::update_weps(state, world, events)?;
            }
            if kind == shield {
                state.grenades_sh_total += 1.0;
                crate::weapon_bar::update_weps(state, world, events)?;
            }
        }
    }
    if holder == state.mp_myid {
        if !state.firstframe {
            if with_sound {
                let picked = gun(world, index)?;
                crate::positioned_sound::play_sound(
                    state,
                    events,
                    Sound::WeaPickup,
                    picked.position_horizontal,
                    picked.position_vertical,
                )?;
            }
        }
    }
    set_picken_by(state, world, events, gun_slot, holder)?;
    if holder != state.mp_myid {
        take_if_better(state, world, events, index, holder)?;
    }
    if holder == state.mp_myid {
        take_if_chosen(state, world, events, index, holder)?;
        crate::weapon_bar::update_weps(state, world, events)?;
    }
    Some(())
}

/// A bot takes the gun in hand when it holds none or ranks it higher.
///
/// Original: block in `$cTоpeо`, game/scripts/frame2.js:15097–15104
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn take_if_better(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    holder: f64,
) -> Option<()> {
    let held = world.mens.get(slot(holder)?)?.curwea;
    let is_better = held == -1.0 || {
        let picked = calc_wep_priority(state, world, index)?;
        let current = calc_wep_priority(state, world, held)?;
        picked > current
    };
    if is_better {
        if gun(world, index)?.wep >= 0.0 {
            world.mens.get_mut(slot(holder)?)?.curwea = index;
            gun_mut(world, index)?.clip.deadtim = 0.0;
            changed_gun(state, world, events, holder)?;
        }
    }
    Some(())
}

/// The local player takes the gun in hand with `auto_pick_new_weps`, or
/// at the first frame when it is the gun chosen in the menu; otherwise
/// its weapon slot icon shows a new gun.
///
/// Original: block in `$cTоpeо`, game/scripts/frame2.js:15107–15121
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn take_if_chosen(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    holder: f64,
) -> Option<()> {
    let (first_chooser, second_chooser) = CHOSEN_GUN_CHARACTERS;
    let character_kind = world.mens.get(slot(holder)?)?.char;
    let picked = gun(world, index)?;
    let weapon = picked.wep;
    let is_taken = (state.auto_pick_new_weps && !state.firstframe)
        || (character_kind == first_chooser && state.firstframe && state.cur_a == picked.model)
        || (character_kind == second_chooser && state.firstframe && state.cur_b == picked.model);
    if is_taken {
        if weapon >= 0.0 {
            world.mens.get_mut(slot(holder)?)?.curwea = index;
            changed_gun(state, world, events, holder)?;
        }
    } else {
        let (first_slot, last_slot) = WEAPON_SLOTS;
        if !state.firstframe {
            if weapon >= first_slot {
                if weapon <= last_slot {
                    events.push(Event::WeaponSlotFrame(weapon, NEW_GUN_SLOT_FRAME));
                }
            }
        }
    }
    Some(())
}

/// Remove gun `index`: it is no longer in use or shown, its atoms are
/// disposed of, and its clip leaves the scene (an event).
///
/// Original: `$oОHМp`, game/scripts/frame2.js:8269–8295
/// Flash: `DestroyGun`, `flash/pb2_re34_fla/MainTimeline.as:9989`
///
/// # Quirk
/// The gun's `b_p1` and `b_p2` become `undefined`, held here as NaN,
/// which names no atom.
pub fn destroy_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let removed = gun_mut(world, index)?;
    removed.io = false;
    removed.clip.visible = false;
    write(
        &mut world.atoms.aactive,
        index + state.owner_base_guns,
        ScriptValue::Boolean(false),
    )?;
    let front = gun(world, index)?.b_p1;
    dispose_atom(state, world, front)?;
    let rear = gun(world, index)?.b_p2;
    dispose_atom(state, world, rear)?;
    let removed = gun_mut(world, index)?;
    removed.b_p1 = None;
    removed.b_p2 = None;
    events.push(Event::RemoveGunClip(index));
    Some(())
}

/// The clip of gun `index` at its front atom, turned along its two atoms,
/// as drawn at `time`; the global `mc`, the gun at this call, keeps the
/// atoms' own position and angle.
///
/// Original: `$орООр` of `$еАеО1`, game/scripts/frame2.js:9062–9075
pub fn place_from_atoms(state: &State, world: &mut World, index: f64, time: f64) -> Option<()> {
    let (half_turn, quarter_turn) = DEGREES;
    let front_atom = gun(world, index)?.b_p1;
    let mut front = Point::default();
    interpolated_atom_position(state, world, front_atom, time, &mut front)?;
    let rear_atom = gun(world, index)?.b_p2;
    let mut rear = Point::default();
    interpolated_atom_position(state, world, rear_atom, time, &mut rear)?;
    let placed = gun_mut(world, index)?;
    placed.position_horizontal = front.position_horizontal;
    placed.position_vertical = front.position_vertical;
    placed.rotation = -js_atan2(
        front.position_horizontal - rear.position_horizontal,
        front.position_vertical - rear.position_vertical,
    ) / PI
        * half_turn
        - quarter_turn;
    let mc = slot(index)?;
    if state.mc.gun() != Some(mc) {
        return None;
    }
    let atoms = &world.atoms;
    let front_horizontal = element(&atoms.ax, front_atom)?;
    let front_vertical = element(&atoms.ay, front_atom)?;
    let rotation = -js_atan2(
        element(&atoms.ax, front_atom)? - element(&atoms.ax, rear_atom)?,
        element(&atoms.ay, front_atom)? - element(&atoms.ay, rear_atom)?,
    ) / PI
        * half_turn
        - quarter_turn;
    let clip = &mut world.guns.get_mut(mc)?.clip;
    clip.atom_horizontal = front_horizontal;
    clip.atom_vertical = front_vertical;
    clip.atom_rotation = Some(rotation);
    Some(())
}

/// The gun has reloaded: it is ready at its second frame, and its class's
/// `looped` script runs.
///
/// Original: `$0TlIcM` of `$еАеО1`, game/scripts/frame2.js:9077–9085
pub fn finish_reload(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let gun_slot = slot(index)?;
    let reloaded = gun_mut(world, index)?;
    reloaded.floatframe = READY_FRAME;
    reloaded.ready = true;
    goto_and_stop(state, world, events, gun_slot, READY_FRAME)?;
    end_reached(state, world, events, gun_slot)
}

/// Whether the multiplayer reload of an unheld gun applies to the game
/// mode: the two reduced modes.
pub(crate) fn is_reduced_mode(game_mode: f64) -> bool {
    game_mode == FIRST_REDUCED_MODE || game_mode == crate::contact::SECOND_REDUCED_MODE
}

/// `$ММ.$pTcHМ`, no character or no gun.
///
/// Original: `$ММ.$pTcHМ`, game/scripts/libs/flash.js:251–251
pub(crate) const NOBODY: f64 = -1.0;

/// First and last weapon slot a character owns a gun in,
/// `$ММ.$НeеIА` and `$ММ.$АTlcI`.
///
/// Original: `$ММ.$НeеIА`, game/scripts/libs/flash.js:213–214
const OWNED_SLOTS: (f64, f64) = (0.0, 9.0);

/// The setter of `picken_by` that every gun has: a new holder first
/// frees the weapon slot of the gun's owner, who drops it from its hand
/// (the local player also stops firing), then a character with that slot
/// free becomes the owner. `None` where the original throws: an owner
/// whose slot holds another gun outside a quick save load.
///
/// Original: setter of `picken_by` in `$еАеО1`, game/scripts/frame2.js:8868–8981
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparisons and nested tests"
)]
pub fn set_picken_by(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun: usize,
    value: f64,
) -> Option<()> {
    let current = world.guns.get(gun)?;
    if current.picken_by == value {
        return Some(());
    }
    let mut is_local_drop = false;
    if !current.forcars {
        if current.picken_by != NOBODY {
            if let Some(owner) = current.clip.owner {
                let idd = current.idd;
                let owned = slot(current.clip.owner_slot)?;
                let holder = world.mens.get_mut(owner)?;
                if !state.quicksave_loading {
                    if *holder.weapon_slots.get(owned)? != Some(idd) {
                        return None;
                    }
                }
                *holder.weapon_slots.get_mut(owned)? = None;
                if holder.curwea == idd {
                    holder.curwea = NOBODY;
                    let owner_idd = holder.idd;
                    changed_gun(state, world, events, owner_idd)?;
                    if owner_idd == state.mp_myid {
                        is_local_drop = true;
                        let holder = world.mens.get_mut(owner)?;
                        holder.act_fire = false;
                        holder.fire_pending = false;
                        state.is_fire_held = false;
                    }
                }
                let clip = &mut world.guns.get_mut(gun)?.clip;
                clip.owner = None;
                clip.owner_slot = NOBODY;
            }
        }
    }
    let changed = world.guns.get_mut(gun)?;
    changed.picken_by = value;
    let (first_slot, last_slot) = OWNED_SLOTS;
    let (weapon, idd, forcars) = (changed.wep, changed.idd, changed.forcars);
    if !forcars {
        if value >= 0.0 && value < crate::atom::index_value(world.mens.len())? {
            if let Some(holder_slot) = slot(value) {
                if weapon >= first_slot && weapon <= last_slot {
                    if let Some(owned) = slot(weapon) {
                        let holder = world.mens.get_mut(holder_slot)?;
                        if holder.weapon_slots.get(owned)?.is_none() {
                            *holder.weapon_slots.get_mut(owned)? = Some(idd);
                            let clip = &mut world.guns.get_mut(gun)?.clip;
                            clip.owner = Some(holder_slot);
                            clip.owner_slot = weapon;
                        }
                    }
                }
            }
        }
    }
    if is_local_drop {
        crate::weapon_bar::update_weps(state, world, events)?;
    }
    Some(())
}
