//! The third pass of `LoadMap` over the elements, which resolves the `#`
//! names of regions, triggers, timers and characters to indices, and the
//! characters who start in a vehicle, with `put_in_car`.
#![expect(
    clippy::float_cmp,
    reason = "Keep the original's nested tests and its loose comparisons"
)]
use crate::atom::{World, slot};
use crate::contact::{Events, Player, State};
use crate::map_load::LoadError;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::level::{ActionTarget, Level};
use crate::map_load::prologue::check_deadline;
use crate::map_load::uid::{decode_uid, decode_use_target};
use crate::map_xml::XmlElement;
use crate::physics::dist2_d;
use crate::region::UseTarget;
use crate::weapon::changed_gun;
use crate::weapon_bar::update_weps;
use alloc::vec::Vec;

/// `incar` of a character who looks for the nearest free vehicle.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12773–12773
const NEAREST_VEHICLE: f64 = -2.0;

/// How near a free vehicle must be.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:12782–12782
const VEHICLE_REACH: f64 = 100.0;

/// The game scale while the local player drives a vehicle of kind 0, then
/// of kind 1.
///
/// Original: literals in `$OcАe1`, game/scripts/frame2.js:14763–14765
const DRIVING_SCALES: (f64, f64) = (0.75, 0.5);

/// `incar` as JavaScript holds it: the text a map gave, or a number.
#[must_use]
pub fn incar(player: &Player) -> UseTarget {
    match &player.incar_text {
        Some(text) => UseTarget::Name(text.clone()),
        None => UseTarget::Index(player.incar),
    }
}

/// `mens[at].incar = value`.
fn set_incar(player: &mut Player, value: UseTarget) {
    match value {
        UseTarget::Name(text) => player.incar_text = Some(text),
        UseTarget::Index(number) => {
            player.incar_text = None;
            player.incar = number;
        }
    }
}

/// The statements after the second pass: a spectator takes player id 0
/// and the multiplayer interface is reset (`$оTpТо`, frame2.js:1230–1245,
/// which only calls `HUD.$ТНООH`, a screen function). The calls of the
/// empty function `$еАT1ее` (12664, 12676) and the stop addresses are
/// not kept.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12664–12680
pub(crate) fn after_second_pass(state: &mut State, events: &mut Vec<MapEvent>) {
    if state.mp_spectator {
        state.mp_myid = 0.0;
    }
    events.push(MapEvent::HudReset);
}

/// The third loop over the elements: each region's, trigger action's,
/// timer's and character's target goes through `decode_uid`, in the
/// order the elements made them.
///
/// # Errors
/// [`LoadError::Thrown`] where the original throws: the deadline, an
/// element whose `name` or `attributes` is not a function, or an object
/// that does not exist; [`LoadError::Unrepresentable`] for a method's
/// source text.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12682–12766
pub(crate) fn third_pass(
    state: &State,
    world: &mut World,
    level: &mut Level,
    elements: &[XmlElement],
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut regions_seen = 0_usize;
    let mut triggers_seen = 0_usize;
    let mut timers_seen = 0_usize;
    let mut characters_seen = 0_usize;
    for element in elements {
        check_deadline(state, deadline, date_now, events)?;
        let name = element.name().map_err(|_| LoadError::Thrown(12694))?;
        Attributes::of(element, 12703)?;
        if name == "region" {
            let region = world
                .regions
                .get_mut(regions_seen)
                .ok_or(LoadError::Thrown(12715))?;
            region.use_target = decode_use_target(level, &region.use_target);
            if let Some(record) = level.regions.get_mut(regions_seen) {
                record.use_target = region.use_target.clone();
            }
            regions_seen += 1;
        } else if name == "trigger" {
            decode_trigger(level, triggers_seen)?;
            triggers_seen += 1;
        } else if name == "timer" {
            let timer = world
                .timers
                .get_mut(timers_seen)
                .and_then(Option::as_mut)
                .ok_or(LoadError::Thrown(12744))?;
            timer.actions_target = decode_use_target(level, &timer.actions_target);
            timers_seen += 1;
        } else if name == "player" || name == "enemy" {
            let player = world
                .mens
                .get_mut(characters_seen)
                .ok_or(LoadError::Thrown(12758))?;
            let decoded = decode_use_target(level, &incar(player));
            set_incar(player, decoded);
            player.ondeath = decode_use_target(level, &player.ondeath);
            characters_seen += 1;
        }
    }
    Ok(())
}

/// Each action target of trigger `at` through `decode_uid`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:12723–12737
fn decode_trigger(level: &mut Level, at: usize) -> Result<(), LoadError> {
    let total = level
        .triggers
        .get(at)
        .ok_or(LoadError::Thrown(12723))?
        .actions_total;
    let mut index = 0.0;
    while index < total {
        let position = slot(index).ok_or(LoadError::Unrepresentable(12732))?;
        let target_a = decode_action(level, at, position, ActionSide::First)?;
        set_action(level, at, position, ActionSide::First, target_a)?;
        let target_b = decode_action(level, at, position, ActionSide::Second)?;
        set_action(level, at, position, ActionSide::Second, target_b)?;
        index += 1.0;
    }
    Ok(())
}

/// `actions_target_a` or `actions_target_b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionSide {
    /// `actions_target_a` (12732).
    First,
    /// `actions_target_b` (12734).
    Second,
}

/// `decode_uid(triggers[at].actions_target_x[position])`; a hole reads as
/// `undefined`.
fn decode_action(
    level: &Level,
    at: usize,
    position: usize,
    side: ActionSide,
) -> Result<UseTarget, LoadError> {
    let trigger = level.triggers.get(at).ok_or(LoadError::Thrown(12732))?;
    let (list, line) = match side {
        ActionSide::First => (&trigger.actions_target_a, 12732),
        ActionSide::Second => (&trigger.actions_target_b, 12734),
    };
    match list.get(position) {
        None => decode_uid(level, &crate::map_load::level::MapText::Undefined, line),
        Some(ActionTarget::Text(text)) => decode_uid(level, text, line),
        Some(ActionTarget::Decoded(target)) => Ok(decode_use_target(level, target)),
    }
}

/// `triggers[at].actions_target_x[position] = value`.
fn set_action(
    level: &mut Level,
    at: usize,
    position: usize,
    side: ActionSide,
    value: UseTarget,
) -> Result<(), LoadError> {
    let trigger = level.triggers.get_mut(at).ok_or(LoadError::Thrown(12732))?;
    let list = match side {
        ActionSide::First => &mut trigger.actions_target_a,
        ActionSide::Second => &mut trigger.actions_target_b,
    };
    crate::projectile::put(
        list,
        position,
        ActionTarget::Text(crate::map_load::level::MapText::Undefined),
        ActionTarget::Decoded(value),
    )
    .ok_or(LoadError::Unrepresentable(12732))
}

/// Characters whose `incar` is -2 get into the first free vehicle within
/// [`VEHICLE_REACH`], or stay on foot; those with a vehicle index or
/// name get into it. The global `i2` is the vehicle loop's variable.
///
/// # Errors
/// [`LoadError::Thrown`] where a character or vehicle does not exist; as
/// [`put_in_car`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:12768–12803
pub(crate) fn place_in_vehicles(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut index = 0.0;
    while index < state.playerstotal {
        let at = slot(index).ok_or(LoadError::Thrown(12773))?;
        let current = incar(world.mens.get(at).ok_or(LoadError::Thrown(12773))?);
        if current == UseTarget::Index(NEAREST_VEHICLE) {
            state.i2 = 0.0;
            while state.i2 < state.vehiclestotal {
                let vehicle = slot(state.i2)
                    .and_then(|vehicle_at| world.vehicles.get(vehicle_at))
                    .ok_or(LoadError::Thrown(12779))?;
                if vehicle.master == -1.0 {
                    let player = world.mens.get(at).ok_or(LoadError::Thrown(12782))?;
                    let distance = dist2_d(
                        player.position_horizontal,
                        player.position_vertical,
                        vehicle.position_horizontal,
                        vehicle.position_vertical,
                    );
                    if distance < VEHICLE_REACH {
                        let target = UseTarget::Index(state.i2);
                        put_in_car(state, world, (index, target), events)?;
                        state.i2 = state.vehiclestotal;
                    }
                }
                state.i2 += 1.0;
            }
            let player = world.mens.get_mut(at).ok_or(LoadError::Thrown(12791))?;
            if incar(player) == UseTarget::Index(NEAREST_VEHICLE) {
                set_incar(player, UseTarget::Index(-1.0));
            }
        } else {
            let is_index = matches!(current, UseTarget::Index(number) if number >= 0.0);
            let is_text = matches!(current, UseTarget::Name(_));
            if is_index || is_text {
                let target = decode_use_target(level, &current);
                put_in_car(state, world, (index, target), events)?;
            }
        }
        index += 1.0;
    }
    Ok(())
}

/// `put_in_car(a, b)` with `$еeрIОM` false, its only form in the loader:
/// character `a` gets into vehicle `b`, unless it is a player in
/// multiplayer. The character's transparency and the vehicle's label
/// color are [`MapEvent::EnteredVehicle`].
///
/// # Errors
/// [`LoadError::Thrown`] where the character or the vehicle does not
/// exist (14745, 14755) or `mens[mp_myid]` does not (14776);
/// [`LoadError::Unrepresentable`] where a callee cannot run.
///
/// Original: `$OcАe1`, game/scripts/frame2.js:14742–14784
/// Flash: `PutInCar`, `flash/pb2_re34_fla/MainTimeline.as:15378`
pub fn put_in_car(
    state: &mut State,
    world: &mut World,
    (character, vehicle): (f64, UseTarget),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let at = slot(character).ok_or(LoadError::Thrown(14745))?;
    let player = world.mens.get(at).ok_or(LoadError::Thrown(14745))?;
    if state.mp_mode && player.isplayer {
        return Ok(());
    }
    let mut called = Events(Vec::new());
    changed_gun(state, world, &mut called, character).ok_or(LoadError::Unrepresentable(14754))?;
    events.extend(called.0.drain(..).map(MapEvent::Simulation));
    let UseTarget::Index(vehicle_index) = vehicle else {
        return Err(LoadError::Thrown(14755));
    };
    let vehicle_at = slot(vehicle_index).ok_or(LoadError::Thrown(14755))?;
    world
        .vehicles
        .get_mut(vehicle_at)
        .ok_or(LoadError::Thrown(14755))?
        .master = character;
    let player = world.mens.get_mut(at).ok_or(LoadError::Thrown(14756))?;
    set_incar(player, UseTarget::Index(vehicle_index));
    let curwea = player.curwea;
    let team = player.team;
    let vehicle = world
        .vehicles
        .get_mut(vehicle_at)
        .ok_or(LoadError::Thrown(14758))?;
    vehicle.lastgun = curwea;
    let mut label = VehicleLabel::Player;
    if character == 0.0 {
        let (car_scale, truck_scale) = DRIVING_SCALES;
        if vehicle.typ == 0.0 {
            state.game_scale = car_scale;
        }
        if vehicle.typ == 1.0 {
            state.game_scale = truck_scale;
        }
        state.key_pick = false;
    } else {
        let my_team = slot(state.mp_myid)
            .and_then(|mine| world.mens.get(mine))
            .ok_or(LoadError::Thrown(14776))?
            .team;
        label = VehicleLabel::Enemy;
        if team == my_team {
            label = VehicleLabel::Friendly;
        }
    }
    events.push(MapEvent::EnteredVehicle {
        character,
        vehicle: vehicle_index,
        label,
    });
    if character == state.mp_myid {
        update_weps(state, world, &mut called).ok_or(LoadError::Unrepresentable(14783))?;
        events.extend(called.0.into_iter().map(MapEvent::Simulation));
    }
    Ok(())
}

/// The color of a vehicle's label after `put_in_car`: `$Aoppе`, `$TНА1l`
/// or `$AНMee` (frame2.js:4165–4167).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleLabel {
    /// The local player drives it; the vehicle's health bar is shown.
    Player,
    /// An ally of the local player.
    Friendly,
    /// An enemy.
    Enemy,
}
