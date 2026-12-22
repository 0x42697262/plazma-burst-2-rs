//! Getting into and out of a vehicle: `put_in_car` and `putout_car`
//! (frame2.js:14742–14816).
use crate::contact::{Event, Events, State};
use crate::vehicle_kinds::{NameColor, character, character_mut, vehicle, vehicle_mut};

/// Zoom while the local player drives a car (kind 0) and a walker
/// (kind 1).
///
/// Original: literals in `$OcАe1`, game/scripts/frame2.js:14763–14766
const DRIVING_ZOOM: (f64, f64) = (0.75, 0.5);

/// Zoom after the local player gets out, `$eTIIo`, which nothing
/// changes.
///
/// Original: `$eTIIo`, game/scripts/frame2.js:4176–4176
const WALKING_ZOOM: f64 = 1.0;

/// Height above the vehicle at which the driver gets out.
///
/// Original: literal in `$МTMcе`, game/scripts/frame2.js:14804–14804
const GET_OUT_HEIGHT: f64 = 50.0;

/// Whether a call checks multiplayer first, the parameter `$еeрIОM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatCheck {
    /// `false`, the default: in multiplayer a human player is left alone.
    Checked,
    /// `true`.
    Forced,
}

/// `put_in_car(a, b, force)`: player `driver` drives vehicle `index`. The
/// local player 0 zooms out and shows the vehicle's health bar; the
/// vehicle's name takes the driver's color. `incar` becomes the number
/// `index`, so a `#` name the map gave it ([`crate::contact::Player::incar_text`])
/// is dropped.
///
/// Original: `$OcАe1`, game/scripts/frame2.js:14742–14783
/// Flash: `PutInCar`, `flash/pb2_re34_fla/MainTimeline.as:15378`
///
/// # Quirk
/// A player already driving another vehicle (14749–14753) runs only the
/// statement `8;`.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
pub fn put_in_car(
    state: &mut State,
    world: &mut crate::atom::World,
    events: &mut Events,
    driver: f64,
    index: f64,
    check: SeatCheck,
) -> Option<()> {
    if check == SeatCheck::Checked {
        if state.mp_mode && character(world, driver)?.isplayer {
            return Some(());
        }
    }
    let incar = character(world, driver)?.incar;
    if incar >= 0.0 {
        if incar != index {}
    }
    crate::weapon::changed_gun(state, world, events, driver)?;
    vehicle_mut(world, index)?.master = driver;
    character_mut(world, driver)?.incar = index;
    character_mut(world, driver)?.incar_text = None;
    character_mut(world, driver)?.alpha = 0.0;
    let curwea = character(world, driver)?.curwea;
    vehicle_mut(world, index)?.lastgun = curwea;
    if driver == 0.0 {
        let (car_zoom, walker_zoom) = DRIVING_ZOOM;
        if vehicle(world, index)?.typ == 0.0 {
            state.game_scale = car_zoom;
        }
        if vehicle(world, index)?.typ == 1.0 {
            state.game_scale = walker_zoom;
        }
        state.key_pick = false;
        events.push(Event::VehicleHealthShown(true));
        events.push(Event::VehicleNameColor(index, NameColor::Player));
    } else {
        let team = character(world, driver)?.team;
        if team == character(world, state.mp_myid)?.team {
            events.push(Event::VehicleNameColor(index, NameColor::Friendly));
        } else {
            events.push(Event::VehicleNameColor(index, NameColor::Enemy));
        }
    }
    if driver == state.mp_myid {
        crate::weapon_bar::update_weps(state, world, events)?;
    }
    Some(())
}

/// `putout_car(b, force)`: the driver of vehicle `index` gets out 50
/// units above it, standing, still and shown, with the gun it had; the
/// local player zooms back in and hides the vehicle's health bar.
///
/// Original: `$МTMcе`, game/scripts/frame2.js:14785–14816
/// Flash: `PutoutCar`, `flash/pb2_re34_fla/MainTimeline.as:15424`
#[expect(
    clippy::float_cmp,
    reason = "The original compares the driver loosely, both numbers"
)]
pub fn putout_car(
    state: &mut State,
    world: &mut crate::atom::World,
    events: &mut Events,
    index: f64,
    check: SeatCheck,
) -> Option<()> {
    if check == SeatCheck::Checked {
        let master = vehicle(world, index)?.master;
        if state.mp_mode && (master != -1.0 && character(world, master)?.isplayer) {
            return Some(());
        }
    }
    if vehicle(world, index)?.master != -1.0 {
        if vehicle(world, index)?.master == state.mp_myid {
            state.game_scale = WALKING_ZOOM;
            state.key_pick = false;
            events.push(Event::VehicleHealthShown(false));
            crate::weapon_bar::update_weps(state, world, events)?;
        }
        let master = vehicle(world, index)?.master;
        crate::weapon::changed_gun(state, world, events, master)?;
        let master = vehicle(world, index)?.master;
        character_mut(world, master)?.incar = -1.0;
        let master = vehicle(world, index)?.master;
        character_mut(world, master)?.stability = 1.0;
        let left = vehicle(world, index)?;
        let (master, vertical) = (left.master, left.position_vertical);
        character_mut(world, master)?.position_vertical = vertical - GET_OUT_HEIGHT;
        let master = vehicle(world, index)?.master;
        character_mut(world, master)?.tox = 0.0;
        let master = vehicle(world, index)?.master;
        character_mut(world, master)?.toy = 0.0;
        let master = vehicle(world, index)?.master;
        character_mut(world, master)?.alpha = 1.0;
        let left = vehicle(world, index)?;
        let (master, lastgun) = (left.master, left.lastgun);
        character_mut(world, master)?.curwea = lastgun;
        let master = vehicle(world, index)?.master;
        crate::weapon::changed_gun(state, world, events, master)?;
        vehicle_mut(world, index)?.master = -1.0;
    }
    events.push(Event::VehicleNameColor(index, NameColor::Empty));
    Some(())
}
