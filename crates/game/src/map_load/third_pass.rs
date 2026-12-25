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
use crate::map_load::stop_address;
use crate::map_load::uid::{decode_uid, decode_use_target};
use crate::map_xml::XmlElement;
use crate::physics::dist2_d;
use crate::region::UseTarget;
use crate::site::Site;
use crate::vehicle_kinds::seat::{SeatCheck, put_in_car};
use alloc::vec::Vec;

/// `incar` of a character who looks for the nearest free vehicle.
const NEAREST_VEHICLE: f64 = -2.0;

/// How near a free vehicle must be.
const VEHICLE_REACH: f64 = 100.0;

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
/// and the multiplayer interface is reset (`reset_multiplayer_interface`,
/// which only calls `HUD.make_coop_timer`, a screen function), between
/// the steps of the stop address.
pub(crate) fn after_second_pass(state: &mut State, level: &mut Level, events: &mut Vec<MapEvent>) {
    stop_address::note("L-map 5");
    if state.mp_spectator {
        state.mp_myid = 0.0;
    }
    stop_address::note("L-map 5.1");
    events.push(MapEvent::HudReset);
    stop_address::set(&mut level.stop_address, 5001.0);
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
        stop_address::set(&mut level.stop_address, 5002.0);
        let name = element
            .name()
            .map_err(|_| LoadError::Thrown(Site::ThirdPass1))?;
        stop_address::set(&mut level.stop_address, 5003.0);
        stop_address::set(&mut level.stop_address, 5004.0);
        Attributes::of(element, Site::ThirdPass2)?;
        let attribute_count = element.attributes().map_or(0, |pairs| pairs.len());
        for _ in 0..attribute_count {
            stop_address::set(&mut level.stop_address, 5005.0);
            stop_address::set(&mut level.stop_address, 5006.0);
        }
        stop_address::set(&mut level.stop_address, 5007.0);
        if name == "region" {
            stop_address::set(&mut level.stop_address, 5008.0);
            let region = world
                .regions
                .get_mut(regions_seen)
                .ok_or(LoadError::Thrown(Site::ThirdPass3))?;
            region.use_target = decode_use_target(level, &region.use_target);
            if let Some(record) = level.regions.get_mut(regions_seen) {
                record.use_target = region.use_target.clone();
            }
            stop_address::set(&mut level.stop_address, 5009.0);
            regions_seen += 1;
        } else if name == "trigger" {
            decode_trigger(level, triggers_seen)?;
            triggers_seen += 1;
        } else if name == "timer" {
            stop_address::set(&mut level.stop_address, 5014.0);
            let timer = world
                .timers
                .get_mut(timers_seen)
                .and_then(Option::as_mut)
                .ok_or(LoadError::Thrown(Site::ThirdPass4))?;
            timer.actions_target = decode_use_target(level, &timer.actions_target);
            stop_address::set(&mut level.stop_address, 5015.0);
            timers_seen += 1;
        } else if name == "player" || name == "enemy" {
            stop_address::set(&mut level.stop_address, 5016.0);
            let player = world
                .mens
                .get_mut(characters_seen)
                .ok_or(LoadError::Thrown(Site::ThirdPass5))?;
            let decoded = decode_use_target(level, &incar(player));
            set_incar(player, decoded);
            stop_address::set(&mut level.stop_address, 5017.0);
            let ondeath = decode_use_target(level, &player.ondeath);
            player.ondeath = ondeath;
            characters_seen += 1;
        }
        stop_address::set(&mut level.stop_address, 5018.0);
    }
    Ok(())
}

/// Each action target of trigger `at` through `decode_uid`.
fn decode_trigger(level: &mut Level, at: usize) -> Result<(), LoadError> {
    stop_address::set(&mut level.stop_address, 5010.0);
    let total = level
        .triggers
        .get(at)
        .ok_or(LoadError::Thrown(Site::DecodeTrigger1))?
        .actions_total;
    let mut index = 0.0;
    while index < total {
        stop_address::set(&mut level.stop_address, 5011.0);
        let position = slot(index).ok_or(LoadError::Unrepresentable(Site::DecodeTrigger2))?;
        let target_a = decode_action(level, at, position, ActionSide::First)?;
        set_action(level, at, position, ActionSide::First, target_a)?;
        stop_address::set(&mut level.stop_address, 5012.0);
        let target_b = decode_action(level, at, position, ActionSide::Second)?;
        set_action(level, at, position, ActionSide::Second, target_b)?;
        stop_address::set(&mut level.stop_address, 5013.0);
        index += 1.0;
    }
    Ok(())
}

/// `actions_target_a` or `actions_target_b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActionSide {
    /// `actions_target_a`.
    First,
    /// `actions_target_b`.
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
    let trigger = level
        .triggers
        .get(at)
        .ok_or(LoadError::Thrown(Site::DecodeTrigger2))?;
    let (list, line) = match side {
        ActionSide::First => (&trigger.actions_target_a, Site::DecodeTrigger2),
        ActionSide::Second => (&trigger.actions_target_b, Site::DecodeAction),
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
    let trigger = level
        .triggers
        .get_mut(at)
        .ok_or(LoadError::Thrown(Site::DecodeTrigger2))?;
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
    .ok_or(LoadError::Unrepresentable(Site::DecodeTrigger2))
}

/// Characters whose `incar` is -2 get into the first free vehicle within
/// [`VEHICLE_REACH`], or stay on foot; those with a vehicle index or
/// name get into it. The global `i2` is the vehicle loop's variable.
///
/// # Errors
/// [`LoadError::Thrown`] where a character or vehicle does not exist; as
/// [`enter_vehicle`].
pub(crate) fn place_in_vehicles(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut index = 0.0;
    while index < state.playerstotal {
        stop_address::set(&mut level.stop_address, 5020.0);
        let at = slot(index).ok_or(LoadError::Thrown(Site::PlaceInVehicles1))?;
        let current = incar(
            world
                .mens
                .get(at)
                .ok_or(LoadError::Thrown(Site::PlaceInVehicles1))?,
        );
        if current == UseTarget::Index(NEAREST_VEHICLE) {
            stop_address::set(&mut level.stop_address, 5021.0);
            state.i2 = 0.0;
            while state.i2 < state.vehiclestotal {
                stop_address::set(&mut level.stop_address, 5022.0);
                let vehicle = slot(state.i2)
                    .and_then(|vehicle_at| world.vehicles.get(vehicle_at))
                    .ok_or(LoadError::Thrown(Site::PlaceInVehicles2))?;
                if vehicle.master == -1.0 {
                    stop_address::set(&mut level.stop_address, 5023.0);
                    let player = world
                        .mens
                        .get(at)
                        .ok_or(LoadError::Thrown(Site::PlaceInVehicles3))?;
                    let distance = dist2_d(
                        player.position_horizontal,
                        player.position_vertical,
                        vehicle.position_horizontal,
                        vehicle.position_vertical,
                    );
                    if distance < VEHICLE_REACH {
                        stop_address::set(&mut level.stop_address, 5024.0);
                        let target = UseTarget::Index(state.i2);
                        enter_vehicle(state, world, (index, target), events)?;
                        state.i2 = state.vehiclestotal;
                    }
                }
                state.i2 += 1.0;
            }
            stop_address::set(&mut level.stop_address, 5025.0);
            let player = world
                .mens
                .get_mut(at)
                .ok_or(LoadError::Thrown(Site::PlaceInVehicles4))?;
            if incar(player) == UseTarget::Index(NEAREST_VEHICLE) {
                set_incar(player, UseTarget::Index(-1.0));
            }
            stop_address::set(&mut level.stop_address, 5026.0);
        } else {
            let is_index = matches!(current, UseTarget::Index(number) if number >= 0.0);
            let is_text = matches!(current, UseTarget::Name(_));
            if is_index || is_text {
                stop_address::set(&mut level.stop_address, 5027.0);
                let target = decode_use_target(level, &current);
                enter_vehicle(state, world, (index, target), events)?;
                stop_address::set(&mut level.stop_address, 5028.0);
            }
        }
        stop_address::set(&mut level.stop_address, 5029.0);
        index += 1.0;
    }
    Ok(())
}

/// `put_in_car(a, b)` with `from_network` false, its only form in the
/// loader, run by [`crate::vehicle_kinds::seat::put_in_car`]: character
/// `a` gets into vehicle `b`, unless it is a player in multiplayer. Its
/// events are [`MapEvent::Simulation`]. A vehicle `#` name the third
/// pass left as text (`UseTarget::Name`) names no vehicle: `vehicles[b]`
/// is `undefined`, passed as NaN, and the call stops where the original
/// throws, after `changed_gun`.
///
/// # Errors
/// [`LoadError::Thrown`] where the character (14745 in multiplayer, else
/// 14748) or the vehicle does not exist, or `mens[mp_myid]` does not;
/// [`LoadError::Unrepresentable`] where a callee cannot run. A callee
/// that cannot run before the missing vehicle is reached is reported as
/// the vehicle's throw.
fn enter_vehicle(
    state: &mut State,
    world: &mut World,
    (character, vehicle): (f64, UseTarget),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let vehicle_index = match vehicle {
        UseTarget::Index(index) => index,
        UseTarget::Name(_) => f64::NAN,
    };
    let mut called = Events(Vec::new());
    let entered = put_in_car(
        state,
        world,
        &mut called,
        character,
        vehicle_index,
        SeatCheck::Checked,
    );
    events.extend(called.0.into_iter().map(MapEvent::Simulation));
    if entered.is_some() {
        return Ok(());
    }
    let has_character = slot(character).is_some_and(|at| world.mens.get(at).is_some());
    if !has_character {
        let line = if state.mp_mode {
            Site::EnterVehicle1
        } else {
            Site::EnterVehicle2
        };
        return Err(LoadError::Thrown(line));
    }
    let has_vehicle = slot(vehicle_index).is_some_and(|at| world.vehicles.get(at).is_some());
    if !has_vehicle {
        return Err(LoadError::Thrown(Site::EnterVehicle3));
    }
    let has_local_player = slot(state.mp_myid).is_some_and(|at| world.mens.get(at).is_some());
    if character != 0.0 && !has_local_player {
        return Err(LoadError::Thrown(Site::EnterVehicle4));
    }
    Err(LoadError::Unrepresentable(Site::EnterVehicle5))
}
