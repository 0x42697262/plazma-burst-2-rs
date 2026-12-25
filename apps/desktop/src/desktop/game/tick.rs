//! One tick of the game, and the place it stopped when it returns `None`.
//!
//! [`pb2_game::frame::on_enter_frame`] returns `None` without saying where.
//! [`tick`] keeps the state from before the tick and the clock values the
//! tick read; on `None`, [`locate`] runs the frame's public callees one by
//! one in the frame's order on that copy, with the same clock values, and
//! names the first one that returns `None`, with the first line of its
//! original. The anti-tamper checks (frame2.js:38010–38123) and the region
//! buttons (28274–28305) are private to the frame and not run there; a
//! `None` none of the callees repeats is reported at the frame itself.
use crate::desktop::game::start::Game;
use crate::desktop::game::stop::Stop;
use pb2_game::contact::Events;
use pb2_game::frame::{FrameInput, FrameLocals};
use std::cell::RefCell;

/// The frame handler `onEnterFrame`.
///
/// Original: `$cHIIH`, game/scripts/frame2.js:38276
const FRAME: (&str, u32) = ("onEnterFrame", 38276);

/// Run the stage's listener of the game's timer lists, which every
/// dispatch runs before the frame handler, with a level or without.
/// `clock` is `getTimer()`.
///
/// # Errors
/// [`Stop::TimerLists`] where it returns `None`.
pub(crate) fn run_timeouts(game: &mut Game, clock: &mut impl FnMut() -> f64) -> Result<(), Stop> {
    let mut events = Events::default();
    pb2_game::timeouts::run_timeouts(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        clock,
    )
    .ok_or(Stop::TimerLists)
}

/// Run one tick. `clock` is `getTimer()`.
///
/// # Errors
/// [`Stop::Frame`] where the tick returns `None`.
pub(crate) fn tick(
    game: &mut Game,
    input: FrameInput,
    clock: &mut impl FnMut() -> f64,
) -> Result<Events, Stop> {
    let before = game.clone();
    let mut read = Vec::new();
    let mut recording = || {
        let value = clock();
        read.push(value);
        value
    };
    let mut events = Events::default();
    let finished = pb2_game::frame::on_enter_frame(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &mut events,
        input,
        &mut recording,
    );
    if finished.is_some() {
        return Ok(events);
    }
    if game.state.draws.is_empty() {
        return Err(Stop::Draws);
    }
    if let Some((case, line)) = pb2_game::trigger::stop_of(&events) {
        return Err(Stop::Trigger(case, line));
    }
    let (callee, line) = locate(before, input, &read);
    Err(Stop::Frame {
        callee,
        script: "frame2.js",
        line,
    })
}

/// The clock values a tick read, given again in order; the last one
/// repeats once they run out.
fn replay(read: &[f64]) -> impl FnMut() -> f64 + '_ {
    let mut index = 0;
    move || {
        let value = read
            .get(index)
            .or_else(|| read.last())
            .copied()
            .unwrap_or_default();
        index += 1;
        value
    }
}

/// The first callee of the frame that returns `None` on `game`, and the
/// first line of its original.
///
/// Original: `start_frame`, game/scripts/frame2.js:38300
/// Original: `prepare_world_step`, game/scripts/frame2.js:38395
/// Original: `physics`, game/scripts/frame2.js:25063
/// Original: `update_atom_path_cache`, game/scripts/frame2.js:18019
/// Original: `door_logic`, game/scripts/frame2.js:28196
/// Original: `bullet_logic`, game/scripts/frame2.js:28390
/// Original: `player_logic`, game/scripts/frame2.js:33269
/// Original: `think_of_flakes`, game/scripts/frame2.js:5848
/// Original: `effects_logic`, game/scripts/frame2.js:33002
fn locate(mut game: Game, input: FrameInput, read: &[f64]) -> (&'static str, u32) {
    let clock = &mut replay(read);
    let Game {
        state,
        world,
        level,
        ..
    } = &mut game;
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    pb2_game::frame::take_pressed_buttons(state);
    let Some(started) = pb2_game::frame::start_frame(state, &mut events, input, clock) else {
        return ("start_frame", 38300);
    };
    if let Some(frame_time) = started {
        if state.system_non_stop {
            if pb2_game::frame::prepare_world_step(state, world, &mut events).is_none() {
                return ("prepare_world_step", 38395);
            }
            let moved = {
                let shared_clock = RefCell::new(&mut *clock);
                pb2_game::integration::physics(state, world, &mut events, frame_time, &|| {
                    (shared_clock.borrow_mut())()
                })
            };
            if moved.is_none() {
                return ("physics", 25063);
            }
            if pb2_game::physics::get_lite_phys(state.lite_phys) {
                state.lite_phys_tim = !state.lite_phys_tim;
            }
            if pb2_game::frame::update_atom_path_cache(state, world, clock()).is_none() {
                return ("update_atom_path_cache", 18019);
            }
            let doors = {
                let shared_clock = RefCell::new(&mut *clock);
                pb2_game::door_logic::door_logic(
                    state,
                    world,
                    level,
                    &mut events,
                    &|| (shared_clock.borrow_mut())(),
                    frame_time,
                )
            };
            if doors.is_none() {
                return ("door_logic", 28196);
            }
            let bullets = {
                let shared_clock = RefCell::new(&mut *clock);
                pb2_game::bullet_logic::bullet_logic(
                    state,
                    world,
                    level,
                    &mut events,
                    frame_time,
                    &|| (shared_clock.borrow_mut())(),
                )
            };
            if bullets.is_none() {
                return ("bullet_logic", 28390);
            }
            let players = {
                let shared_clock = RefCell::new(&mut *clock);
                pb2_game::player_logic::player_logic(
                    state,
                    world,
                    level,
                    &mut events,
                    &|| (shared_clock.borrow_mut())(),
                    frame_time,
                )
            };
            if players.is_none() {
                return ("player_logic", 33269);
            }
            if pb2_game::flakes::think_of_flakes(state, &world.water).is_none() {
                return ("think_of_flakes", 5848);
            }
            if pb2_game::effects_logic::effects_logic(state, world, &mut events, frame_time)
                .is_none()
            {
                return ("effects_logic", 33002);
            }
            if let Some(found) = locate_systems(&mut game, &mut locals, frame_time, clock) {
                return found;
            }
        }
        if let Some(found) = locate_tail(&mut game, &mut locals, clock) {
            return found;
        }
    }
    let Game {
        state,
        world,
        level,
        ..
    } = &mut game;
    let shared = RefCell::new(clock);
    let mut timer = || (shared.borrow_mut())();
    let mut date_now = || (shared.borrow_mut())();
    if pb2_game::respawn::handle_respawn_and_level_end(
        state,
        world,
        level,
        &mut events,
        &mut timer,
        &mut date_now,
    )
    .is_none()
    {
        return ("handle_respawn_and_level_end", 42163);
    }
    FRAME
}

/// The per-tick systems after the effects, in the frame's order.
///
/// Original: `update_camera`, game/scripts/frame2.js:38504
/// Original: `update_view`, game/scripts/frame2.js:38655
/// Original: `update_vehicles`, game/scripts/frame2.js:38754
/// Original: `update_guns`, game/scripts/frame2.js:40525
/// Original: `update_timers`, game/scripts/frame2.js:41073
/// Original: `update_barrels`, game/scripts/frame2.js:41110
/// Original: `update_flares`, game/scripts/frame2.js:41202
/// Original: `record_interpolation`, game/scripts/frame2.js:41266
/// Original: `update_bars`, game/scripts/frame2.js:41276
/// Original: `update_held_grenade`, game/scripts/frame2.js:41362
/// Original: `end_world_step`, game/scripts/frame2.js:41527
fn locate_systems(
    game: &mut Game,
    locals: &mut FrameLocals,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<(&'static str, u32)> {
    let Game {
        state,
        world,
        level,
        ..
    } = game;
    let mut events = Events::default();
    if pb2_game::camera::update_camera(state, world, &mut events, locals, clock).is_none() {
        return Some(("update_camera", 38504));
    }
    if pb2_game::camera::update_view(state, world, &mut events, locals, frame_time).is_none() {
        return Some(("update_view", 38655));
    }
    if pb2_game::vehicle::update_vehicles(state, world, &mut events, locals, frame_time, clock)
        .is_none()
    {
        return Some(("update_vehicles", 38754));
    }
    if pb2_game::gun_loop::update_guns(state, world, level, &mut events, locals, frame_time, clock)
        .is_none()
    {
        return Some(("update_guns", 40525));
    }
    let timers = {
        let shared_clock = RefCell::new(&mut *clock);
        pb2_game::timer_loop::update_timers(
            state,
            world,
            level,
            &mut events,
            &|| (shared_clock.borrow_mut())(),
            locals,
        )
    };
    if timers.is_none() {
        return Some(("update_timers", 41073));
    }
    let barrels = {
        let shared_clock = RefCell::new(&mut *clock);
        pb2_game::barrel_loop::update_barrels(
            state,
            world,
            &mut events,
            locals,
            frame_time,
            &|| (shared_clock.borrow_mut())(),
        )
    };
    if barrels.is_none() {
        return Some(("update_barrels", 41110));
    }
    if pb2_game::flare::update_flares(state, world, &mut events, locals, frame_time).is_none() {
        return Some(("update_flares", 41202));
    }
    if pb2_game::flare::record_interpolation(state, world, &mut events, frame_time).is_none() {
        return Some(("record_interpolation", 41266));
    }
    if pb2_game::hud::update_bars(state, world, locals).is_none() {
        return Some(("update_bars", 41276));
    }
    if pb2_game::held_grenade::update_held_grenade(state, world, &mut events).is_none() {
        return Some(("update_held_grenade", 41362));
    }
    if pb2_game::frame_end::end_world_step(state, world, clock).is_none() {
        return Some(("end_world_step", 41527));
    }
    None
}

/// The end of the frame's `try` body, run whether the world is paused or not.
///
/// Original: `show_my_player`, game/scripts/frame2.js:41607
/// Original: `update_crosshair`, game/scripts/frame2.js:41654
/// Original: `update_tooltip`, game/scripts/frame2.js:41699
/// Original: `update_chat`, game/scripts/frame2.js:41890
/// Original: `close_frame`, game/scripts/frame2.js:42028
fn locate_tail(
    game: &mut Game,
    locals: &mut FrameLocals,
    clock: &mut impl FnMut() -> f64,
) -> Option<(&'static str, u32)> {
    let Game {
        state,
        world,
        level,
        ..
    } = game;
    let mut events = Events::default();
    if pb2_game::frame_tail::show_my_player(state, world).is_none() {
        return Some(("show_my_player", 41607));
    }
    pb2_game::frame_tail::measure_simulation(state, clock);
    match pb2_game::crosshair::update_crosshair(state, world) {
        None => return Some(("update_crosshair", 41654)),
        Some(true) => {
            if pb2_game::tooltip::update_tooltip(state, world, level, locals).is_none() {
                return Some(("update_tooltip", 41699));
            }
        }
        Some(false) => {}
    }
    if pb2_game::chat::update_chat(state, locals).is_none() {
        return Some(("update_chat", 41890));
    }
    if pb2_game::hint::update_hint(state, &mut events).is_none() {
        return Some(("update_hint", 41983));
    }
    if pb2_game::frame_close::close_frame(state, world, level, &mut events, clock).is_none() {
        return Some(("close_frame", 42028));
    }
    None
}
