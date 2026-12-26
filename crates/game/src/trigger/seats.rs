//! The actions that seat characters: a character drives a vehicle, and
//! the local player becomes another character.
use crate::atom::slot;
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Stop};
use crate::vehicle_kinds::seat::{SeatCheck, put_in_car, putout_car};

/// `incar` of a character on foot, and `master` of a vehicle nobody
/// drives.
const NOBODY: f64 = -1.0;

/// The game speed the team switch starts with.
const SWITCH_SPEED: f64 = 0.01;

/// The second target of case 320 that shows the team switch.
const SHOW_SWITCH: f64 = 1.0;

/// Case 13: character A, if alive, drives vehicle B: it leaves the
/// vehicle it is in, the vehicle's driver gets out, then A gets in, each
/// forced (`putout_car` and `put_in_car` with `true`). Both targets are
/// converted and written back; a character or vehicle that does not exist
/// throws, and so does a character in a vehicle the map named by a `#`
/// text, which names no vehicle.
pub(crate) fn drive_vehicle(game: &mut Game, action: Action) -> Result<(), Stop> {
    let first = parse_integer(game.level, action, Side::First, Site::DriveVehicle1)?;
    let second = parse_integer(game.level, action, Side::Second, Site::DriveVehicle2)?;
    let driver = first
        .slot()
        .and_then(|at| game.world.mens.get(at))
        .cloned()
        .ok_or(Stop::Thrown(Site::DriveVehicle3))?;
    if driver.hea > 0.0 {
        if driver.incar_text.is_some() {
            return Err(Stop::Thrown(Site::DriveVehicle4));
        }
        if driver.incar != NOBODY {
            putout_car(
                game.state,
                game.world,
                game.events,
                driver.incar,
                SeatCheck::Forced,
            )
            .ok_or(Stop::Untranslated(Site::DriveVehicle4))?;
        }
        let master = second
            .slot()
            .and_then(|at| game.world.vehicles.get(at))
            .ok_or(Stop::Thrown(Site::DriveVehicle5))?
            .master;
        let vehicle = second.to_held_number(Site::DriveVehicle5)?;
        if master != NOBODY {
            putout_car(
                game.state,
                game.world,
                game.events,
                vehicle,
                SeatCheck::Forced,
            )
            .ok_or(Stop::Untranslated(Site::DriveVehicle6))?;
        }
        let index = first.to_held_number(Site::DriveVehicle7)?;
        put_in_car(
            game.state,
            game.world,
            game.events,
            index,
            vehicle,
            SeatCheck::Forced,
        )
        .ok_or(Stop::Untranslated(Site::DriveVehicle7))?;
    }
    Ok(())
}

/// Case 320: the local player becomes character `parse_integer(A)`
/// where it is in play (`mp_myid`, its `isplayer`, the weapon bar); with
/// `parse_integer(B)` strictly 1 the switch shows as a team switch does
/// (game speed 0.01, the banner, the sound). Neither target is written
/// back; the former index and the new one are the case's `let` locals. A
/// character that does not exist throws.
pub(crate) fn become_character(game: &mut Game, action: Action) -> Result<(), Stop> {
    let former = game.state.mp_myid;
    let chosen = read(game.level, action, Side::First, Site::BecomeCharacter1)?.parse_integer();
    let at = chosen
        .slot()
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::BecomeCharacter1))?;
    let index = chosen.to_number();
    let is_in_play = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::BecomeCharacter1))?
        .io;
    if is_in_play {
        game.state.mp_myid = index;
        let shown = read(game.level, action, Side::Second, Site::BecomeCharacter2)?.parse_integer();
        let is_shown = matches!(shown, TargetValue::Number(number) if number == SHOW_SWITCH);
        if is_shown {
            game.state.gspeed = SWITCH_SPEED;
            game.events.push(crate::contact::Event::ShowNewActive);
            crate::positioned_sound::play_sound_full(
                game.state,
                game.events,
                crate::contact::Sound::TeamSwitch,
            )
            .ok_or(Stop::Untranslated(Site::BecomeCharacter2))?;
        }
        game.world
            .mens
            .get_mut(at)
            .ok_or(Stop::Thrown(Site::BecomeCharacter3))?
            .isplayer = true;
        slot(former)
            .and_then(|found| game.world.mens.get_mut(found))
            .ok_or(Stop::Thrown(Site::BecomeCharacter4))?
            .isplayer = false;
        crate::weapon_bar::update_weps(game.state, game.world, game.events)
            .ok_or(Stop::Untranslated(Site::BecomeCharacter5))?;
    }
    Ok(())
}
