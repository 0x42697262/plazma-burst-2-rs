//! A teleport grenade going off (frame2.js:30871–30922, inside the block
//! of [`crate::bullet_logic::fuse::fuse`]): its thrower, if alive, moves
//! to it with every atom it owns or carries, keeps the grenade's speed,
//! and lets go of what it holds ([`release_holds`]).
use crate::atom::{World, slot};
use crate::barrel::number_at;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Event, Events, Sound, State, Subject};
use crate::effect::effect;
use crate::interpolation::clear_atom_interpolation;
use crate::map_load::level::Level;
use crate::physics::get_lite_phys;
use crate::projectile::projectile;

/// Height above a character's position of its teleport effect.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30913–30918
const EFFECT_HEIGHT: f64 = 41.0;

/// Effect kind of a teleport (`eff_teleport`).
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30913–30918
const TELEPORT_EFFECT: f64 = 14.0;

/// The thrower `mens[master]`, kept in the global `mcc`, moves by the
/// offset from its toe to the grenade, kept in the globals `u` and `v`
/// (`horizontal_contact`, `vertical_contact`); the local player's camera
/// follows. The loop variable is the global `i4`. `None` where the
/// original throws: a missing projectile, thrower or gun, an atom write
/// outside the arrays, or [`release_holds`].
#[expect(
    clippy::float_cmp,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn teleport(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let grenade = projectile(world, pass.index)?;
    crate::positioned_sound::play_sound(
        state,
        events,
        Sound::PortnadeExplode,
        grenade.position_horizontal,
        grenade.position_vertical,
    )?;
    let thrower = slot(grenade.master)?;
    world.mens.get(thrower)?;
    state.mcc = Some(Subject::Character(thrower));
    if world.mens.get(thrower)?.hea > 0.0 {
        world.mens.get_mut(thrower)?.stability = -1.0;
        let toe = world.mens.get(thrower)?.b_toe;
        let grenade = projectile(world, pass.index)?;
        state.horizontal_contact = number_at(&world.atoms.ax, toe) - grenade.position_horizontal;
        state.vertical_contact = number_at(&world.atoms.ay, toe) - grenade.position_vertical;
        let (speed_horizontal, speed_vertical, master) = (grenade.spx, grenade.spy, grenade.master);
        let moved = world.mens.get_mut(thrower)?;
        moved.tox += speed_horizontal;
        moved.toy += speed_vertical;
        if master == state.mp_myid {
            state.game_horizontal += state.horizontal_contact;
            state.game_vertical += state.vertical_contact;
            events.push(Event::MoveView(state.game_horizontal, state.game_vertical));
            events.push(Event::ClearViewInterpolation);
        }
        state.i4 = 0.0;
        while state.i4 < state.atotal {
            if is_carried(state, world, thrower)? {
                move_atom(state, world, pass)?;
            }
            state.i4 += 1.0;
        }
        let moved = world.mens.get(thrower)?;
        let (horizontal, vertical) = (moved.position_horizontal, moved.position_vertical);
        effect(
            state,
            world,
            events,
            horizontal,
            vertical - EFFECT_HEIGHT,
            TELEPORT_EFFECT,
            1.0,
            0.0,
        )?;
        let moved = world.mens.get_mut(thrower)?;
        moved.position_horizontal -= state.horizontal_contact;
        moved.position_vertical -= state.vertical_contact;
        let (horizontal, vertical) = (moved.position_horizontal, moved.position_vertical);
        effect(
            state,
            world,
            events,
            horizontal,
            vertical - EFFECT_HEIGHT,
            TELEPORT_EFFECT,
            1.0,
            0.0,
        )?;
        release_holds(world, level, thrower)?;
    }
    Some(())
}

/// Whether atom `i4` belongs to the thrower or to a gun it holds
/// (frame2.js:30896–30897). `None` where an owner in the gun range names
/// no gun.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn is_carried(state: &State, world: &World, thrower: usize) -> Option<bool> {
    let owner = number_at(&world.atoms.aof, state.i4);
    let idd = world.mens.get(thrower)?.idd;
    if owner == idd {
        return Some(true);
    }
    if owner >= state.owner_base_guns && owner < state.owner_base_guns + state.owner_range {
        let gun = world.guns.get(slot(owner - state.owner_base_guns)?)?;
        return Some(gun.picken_by == idd);
    }
    Some(false)
}

/// Atom `i4` moves back by `u`, `v` (its last position too under light
/// physics), takes the grenade's speed, and drops its interpolation
/// (frame2.js:30899–30911).
fn move_atom(state: &State, world: &mut World, pass: &Pass) -> Option<()> {
    let atom = slot(state.i4)?;
    let (offset_horizontal, offset_vertical) = (state.horizontal_contact, state.vertical_contact);
    *world.atoms.ax.get_mut(atom)? -= offset_horizontal;
    *world.atoms.ay.get_mut(atom)? -= offset_vertical;
    let speed_horizontal = projectile(world, pass.index)?.spx;
    *world.atoms.atox.get_mut(atom)? += speed_horizontal;
    let speed_vertical = projectile(world, pass.index)?.spy;
    *world.atoms.atoy.get_mut(atom)? += speed_vertical;
    if get_lite_phys(state.lite_phys) {
        *world.atoms.lax.get_mut(atom)? -= offset_horizontal;
        *world.atoms.lay.get_mut(atom)? -= offset_vertical;
    }
    clear_atom_interpolation(world, state.i4)
}

/// The character's method `$ОНMIА`: it lets go of the ledge or rope it
/// holds, calling that vehicle's `$oАOТТI` when the vehicle has it
/// ([`crate::vehicle::remove_rider`]), and leaves its vehicle. `None`
/// where the original throws: a missing character, or a character in a
/// vehicle, whose exit calls `$eeМНl`, a function no script defines
/// (`PutOutCar` in the Flash game, `$МTMcе` in this build).
///
/// Original: `$ОНMIА`, game/scripts/frame2.js:8121–8135
///
/// # Quirk
/// A teleported thrower in a vehicle makes the original throw a
/// `ReferenceError`.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
pub(crate) fn release_holds(world: &mut World, level: &Level, character: usize) -> Option<()> {
    let holding = world.mens.get(character)?.holding_vehicle;
    let held = slot(holding).filter(|index| world.vehicles.get(*index).is_some());
    if let Some(index) = held {
        let has_method = level
            .vehicles
            .get(index)
            .is_some_and(|record| record.holder_methods);
        if has_method {
            crate::vehicle::remove_rider(world, holding, character)?;
        }
        world.mens.get_mut(character)?.holding_vehicle = -1.0;
    }
    if world.mens.get(character)?.incar != -1.0 {
        return None;
    }
    Some(())
}
