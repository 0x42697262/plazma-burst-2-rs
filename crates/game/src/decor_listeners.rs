//! The frame listener a decoration's frame logic adds (`AssembleDecorMovieClip`'s
//! `animate_decor`): the stage runs it after the game's frame handler, in
//! the order the decorations first got it. What it changes of the game:
//! frame 76 (`hakase`) turns the decoration back and forth, moving it up
//! and down from the place its `on_move` copied, and hides it after
//! twelve turns seen on the screen; frame 15 (`ship_noir`) counts its
//! explosion sprite's frames and, at 60, explodes three times under the
//! ship, plays its sound and runs trigger 1 (or 0) between the variable
//! guards. Its sprites' frames are the display's.
use crate::atom::World;
use crate::contact::{Events, Sound, State};
use crate::level_variables::VariableValue;
use crate::map_load::decor::{DecorRecord, frame_of};
use crate::map_load::level::Level;
use crate::region::UseTarget;
use crate::site::Site;

/// The frames whose frame logic adds the frame listener.
pub const LISTENING_FRAMES: [usize; 14] = [5, 6, 7, 8, 9, 10, 11, 15, 17, 33, 34, 71, 74, 76];

/// The frame of `ship_noir`.
pub const SHIP_FRAME: usize = 15;

/// The frame of `hakase`.
pub const HAKASE_FRAME: usize = 76;

/// The listener's speed per `gspeed`.
const SPEED_PER_GSPEED: f64 = 2.0;

/// The turn counter's limit before the decoration turns over.
const TURN_LIMIT: f64 = 15.0;

/// The factor that turns the decoration over.
const TURN_OVER: f64 = -1.0;

/// The turns seen on the screen after which the decoration hides.
const TURNS_SEEN: f64 = 12.0;

/// How far the decoration rises over a turn.
const RISE: f64 = 3.0;

/// The turn in degrees over a turn.
const TURN_DEGREES: f64 = 15.0;

/// The explosion sprite's frame at which the ship explodes.
const EXPLOSION_FRAME: f64 = 60.0;

/// How far above the decoration the explosions are.
const EXPLOSION_RISE: f64 = 40.0;

/// How far beside the middle explosion the others are.
const EXPLOSION_SIDE: f64 = 150.0;

/// The middle explosion's size, power and wave: `50*5`, `25*0.6`,
/// `20*10`.
const MIDDLE_EXPLOSION: (f64, f64, f64) = (50.0 * 5.0, 25.0 * 0.6, 20.0 * 10.0);

/// The side explosions' size, power and wave: `30*5`, `15*0.6`, `10*10`.
const SIDE_EXPLOSION: (f64, f64, f64) = (30.0 * 5.0, 15.0 * 0.6, 10.0 * 10.0);

/// The explosions' cause, `-1`.
const NO_CAUSE: f64 = -1.0;

/// The explosions' source, the text `ship`.
const SHIP_SOURCE: &str = "ship";

/// The index of the sprite of the explosion.
const EXPLOSION_SPRITE: usize = 1;

/// `x||0`.
fn or_zero(value: Option<f64>) -> f64 {
    match value {
        Some(number) if number != 0.0 && !number.is_nan() => number,
        Some(_) | None => 0.0,
    }
}

/// `animate_decor.start()`: the listener listens, the stage taking the
/// clip in its order the first time.
fn listen(level: &mut Level, at: usize) {
    if let Some(record) = level.decors.get_mut(at) {
        if record.listening {
            return;
        }
        record.listening = true;
    }
    if !level.decor_listener_order.contains(&at) {
        level.decor_listener_order.push(at);
    }
}

/// The listener's part of decoration `at`'s frame change to `frame`:
/// `beforeFrameChange` removes the sprites and the listener; frame 15
/// makes its two sprites, marks the ship unexploded and plays
/// `ship_incoming`; the listening frames add the listener.
///
/// # Errors
/// Where `PlaySound_full` throws.
pub(crate) fn change_frame(
    state: &mut State,
    level: &mut Level,
    events: &mut Events,
    (at, frame): (usize, Option<usize>),
) -> Result<(), Site> {
    if let Some(record) = level.decors.get_mut(at) {
        record.ship_sprites = None;
        record.listening = false;
    }
    if frame == Some(SHIP_FRAME) {
        if let Some(record) = level.decors.get_mut(at) {
            record.ship_sprites = Some([None, None]);
            record.ship_exploded = Some(false);
        }
        crate::positioned_sound::play_sound_full(state, events, Sound::ShipIncoming)
            .ok_or(Site::ShipIncoming)?;
    }
    if frame.is_some_and(|number| LISTENING_FRAMES.contains(&number)) {
        listen(level, at);
    }
    Ok(())
}

/// `x>screen_min_x && x<screen_max_x && y>screen_min_y && y<screen_max_y`.
fn is_on_screen(state: &State, (horizontal, vertical): (f64, f64)) -> bool {
    horizontal > state.screen_min_x
        && horizontal < state.screen_max_x
        && vertical > state.screen_min_y
        && vertical < state.screen_max_y
}

/// Frame 76's part of the listener: the turn counter grows by twice
/// `gspeed`; past 15 the decoration turns over, the counter restarts and
/// a turn on the screen counts, hiding it at twelve; then it takes its
/// copied place, risen by the counter, and its tilt.
fn turn_hakase(state: &State, record: &mut DecorRecord) {
    let arrays = &state.level_variables.arrays;
    let mut spin = or_zero(record.spin) + state.gspeed * SPEED_PER_GSPEED;
    record.spin = Some(spin);
    if spin > TURN_LIMIT {
        record.scale_x = VariableValue::Number(record.scale_x.to_number(arrays) * TURN_OVER);
        spin = 0.0;
        record.spin = Some(spin);
        let place = (record.position_horizontal, record.position_vertical);
        if is_on_screen(state, place) {
            record.flips_on_screen += 1.0;
            if record.flips_on_screen >= TURNS_SEEN {
                record.visible = false;
            }
        }
    }
    let (copied_horizontal, copied_vertical) = record.moved_position.unwrap_or((
        crate::script_value::UNDEFINED_NUMBER,
        crate::script_value::UNDEFINED_NUMBER,
    ));
    record.position_horizontal = copied_horizontal;
    record.position_vertical = copied_vertical - RISE + spin / TURN_LIMIT * RISE;
    record.rotation = VariableValue::Number(
        0.0 - spin / TURN_LIMIT * TURN_DEGREES * record.scale_x.to_number(arrays),
    );
}

/// The trigger the ship's explosion runs: 1 where there are more than
/// one, else 0 where there is one.
fn ship_trigger(count: f64) -> Option<f64> {
    if SECOND_TRIGGER < count {
        return Some(SECOND_TRIGGER);
    }
    if FIRST_TRIGGER < count {
        return Some(FIRST_TRIGGER);
    }
    None
}

/// The first trigger's index.
const FIRST_TRIGGER: f64 = 0.0;

/// The second trigger's index.
const SECOND_TRIGGER: f64 = 1.0;

/// Frame 15's callback after the sprites: once the explosion sprite's
/// counter reaches 60, the ship explodes.
///
/// # Errors
/// Where a callee throws or stops, the place of the original.
fn explode_ship(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (at, clock): (usize, &dyn Fn() -> f64),
) -> Result<(), Site> {
    let Some(record) = level.decors.get(at) else {
        return Ok(());
    };
    let explosion = record
        .ship_sprites
        .and_then(|sprites| sprites.get(EXPLOSION_SPRITE).copied().flatten());
    let is_due = record.ship_exploded != Some(true)
        && explosion.is_some_and(|counter| counter >= EXPLOSION_FRAME);
    if !is_due {
        return Ok(());
    }
    let place = (record.position_horizontal, record.position_vertical);
    crate::frame::var_change_prevent_start(state, world, level).ok_or(Site::ShipGuard)?;
    if let Some(record) = level.decors.get_mut(at) {
        record.ship_exploded = Some(true);
    }
    crate::positioned_sound::play_sound_full(state, events, Sound::ShipExplosion)
        .ok_or(Site::ShipSound)?;
    let (horizontal, vertical) = (place.0, place.1 - EXPLOSION_RISE);
    for (center, strength) in [
        ((horizontal, vertical), MIDDLE_EXPLOSION),
        ((horizontal - EXPLOSION_SIDE, vertical), SIDE_EXPLOSION),
        ((horizontal + EXPLOSION_SIDE, vertical), SIDE_EXPLOSION),
    ] {
        crate::vehicle_kinds::blast::physics_explosion(
            state,
            world,
            events,
            center,
            strength,
            NO_CAUSE,
            SHIP_SOURCE,
            clock,
        )
        .ok_or(Site::ShipExplosions)?;
    }
    if let Some(index) = ship_trigger(level.triggerstotal) {
        crate::trigger::exec_trigger(
            &mut crate::trigger::Game {
                state,
                world,
                level,
                events,
                clock: crate::trigger::Clock(clock, None),
            },
            &UseTarget::Index(index),
        )
        .ok_or(Site::ShipTrigger)?;
    }
    crate::frame::var_change_prevent_end(state, world, level, events).ok_or(Site::ShipGuardEnd)?;
    Ok(())
}

/// The decorations' frame listeners, in the stage's order: each listening
/// decoration that is visible, while the game runs, runs frame 76's turn
/// or frame 15's sprite counters and explosion.
///
/// # Errors
/// The place of the original where a callee throws or stops.
pub fn run(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Result<(), Site> {
    let order = level.decor_listener_order.clone();
    for at in order {
        let Some(record) = level.decors.get(at) else {
            continue;
        };
        if !record.listening || !record.visible || !state.system_non_stop {
            continue;
        }
        let frame = frame_of(&record.label);
        let mut speed = state.gspeed * SPEED_PER_GSPEED;
        if frame == Some(SHIP_FRAME) {
            if record.ship_exploded == Some(true) {
                speed = state.gspeed;
            }
        } else if let (Some(HAKASE_FRAME), Some(record)) = (frame, level.decors.get_mut(at)) {
            turn_hakase(state, record);
        }
        let has_callback = level
            .decors
            .get(at)
            .is_some_and(|record| record.ship_sprites.is_some());
        if let Some(sprites) = level
            .decors
            .get_mut(at)
            .and_then(|record| record.ship_sprites.as_mut())
        {
            for counter in sprites.iter_mut() {
                *counter = Some(or_zero(*counter) + speed);
            }
        }
        if has_callback {
            explode_ship(state, world, level, events, (at, clock))?;
        }
    }
    Ok(())
}
