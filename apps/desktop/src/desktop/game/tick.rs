//! One tick of the game, and the place it stopped when it returns `None`.
//!
//! [`pb2_game::frame::on_enter_frame`] returns `None` without saying where.
//! [`tick`] keeps the state from before the tick and the clock values the
//! tick read; on `None`, [`locate`] runs the frame's public callees one by
//! one in the frame's order on that copy, with the same clock values, and
//! names the first one that returns `None`, with the first line of its
//! original. The anti-tamper checks and the region buttons are private to
//! the frame and not run there; a `None` none of the callees repeats is
//! reported at the frame itself.
use crate::desktop::game::start::Game;
use crate::desktop::game::stop::Stop;
use pb2_game::contact::Events;
use pb2_game::frame::{FrameInput, FrameLocals};
use pb2_game::site::Site;
use std::cell::RefCell;

/// The frame handler `onEnterFrame`.
const FRAME: (&str, Site) = ("onEnterFrame", Site::OnEnterFrameStart);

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
    let (callee, site) = locate(before, input, &read);
    Err(Stop::Frame { callee, site })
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
fn locate(mut game: Game, input: FrameInput, read: &[f64]) -> (&'static str, Site) {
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
        return ("start_frame", Site::StartFrameStart);
    };
    if let Some(frame_time) = started {
        if state.system_non_stop {
            if pb2_game::frame::prepare_world_step(state, world, &mut events).is_none() {
                return ("prepare_world_step", Site::PrepareWorldStepStart);
            }
            let moved = {
                let shared_clock = RefCell::new(&mut *clock);
                pb2_game::integration::physics(state, world, &mut events, frame_time, &|| {
                    (shared_clock.borrow_mut())()
                })
            };
            if moved.is_none() {
                return ("physics", Site::PhysicsStart);
            }
            if pb2_game::physics::get_lite_phys(state.lite_phys) {
                state.lite_phys_tim = !state.lite_phys_tim;
            }
            if pb2_game::frame::update_atom_path_cache(state, world, clock()).is_none() {
                return ("update_atom_path_cache", Site::UpdateAtomPathCacheStart);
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
                return ("door_logic", Site::DoorLogicStart);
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
                return ("bullet_logic", Site::BulletLogicStart);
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
                return ("player_logic", Site::PlayerLogicStart);
            }
            if pb2_game::flakes::think_of_flakes(state, &world.water).is_none() {
                return ("think_of_flakes", Site::ThinkOfFlakesStart);
            }
            if pb2_game::effects_logic::effects_logic(state, world, &mut events, frame_time)
                .is_none()
            {
                return ("effects_logic", Site::EffectsLogicStart);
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
        return (
            "handle_respawn_and_level_end",
            Site::HandleRespawnAndLevelEndStart,
        );
    }
    FRAME
}

/// The per-tick systems after the effects, in the frame's order.
fn locate_systems(
    game: &mut Game,
    locals: &mut FrameLocals,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<(&'static str, Site)> {
    let Game {
        state,
        world,
        level,
        ..
    } = game;
    let mut events = Events::default();
    if pb2_game::camera::update_camera(state, world, &mut events, locals, clock).is_none() {
        return Some(("update_camera", Site::UpdateCameraStart));
    }
    if pb2_game::camera::update_view(state, world, &mut events, locals, frame_time).is_none() {
        return Some(("update_view", Site::UpdateViewStart));
    }
    if pb2_game::vehicle::update_vehicles(state, world, &mut events, locals, frame_time, clock)
        .is_none()
    {
        return Some(("update_vehicles", Site::UpdateVehiclesStart));
    }
    if pb2_game::gun_loop::update_guns(state, world, level, &mut events, locals, frame_time, clock)
        .is_none()
    {
        return Some(("update_guns", Site::UpdateGunsStart));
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
        return Some(("update_timers", Site::UpdateTimersStart));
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
        return Some(("update_barrels", Site::UpdateBarrelsStart));
    }
    if pb2_game::flare::update_flares(state, world, &mut events, locals, frame_time).is_none() {
        return Some(("update_flares", Site::UpdateFlaresStart));
    }
    if pb2_game::flare::record_interpolation(state, world, &mut events, frame_time).is_none() {
        return Some(("record_interpolation", Site::RecordInterpolationStart));
    }
    if pb2_game::hud::update_bars(state, world, locals).is_none() {
        return Some(("update_bars", Site::UpdateBarsStart));
    }
    if pb2_game::held_grenade::update_held_grenade(state, world, &mut events).is_none() {
        return Some(("update_held_grenade", Site::UpdateHeldGrenadeStart));
    }
    if pb2_game::frame_end::end_world_step(state, world, clock).is_none() {
        return Some(("end_world_step", Site::EndWorldStepStart));
    }
    None
}

/// The end of the frame's `try` body, run whether the world is paused or not.
fn locate_tail(
    game: &mut Game,
    locals: &mut FrameLocals,
    clock: &mut impl FnMut() -> f64,
) -> Option<(&'static str, Site)> {
    let Game {
        state,
        world,
        level,
        ..
    } = game;
    let mut events = Events::default();
    if pb2_game::frame_tail::show_my_player(state, world).is_none() {
        return Some(("show_my_player", Site::ShowMyPlayerStart));
    }
    pb2_game::frame_tail::measure_simulation(state, clock);
    match pb2_game::crosshair::update_crosshair(state, world) {
        None => return Some(("update_crosshair", Site::UpdateCrosshairStart)),
        Some(true) => {
            if pb2_game::tooltip::update_tooltip(state, world, level, locals).is_none() {
                return Some(("update_tooltip", Site::UpdateTooltipStart));
            }
        }
        Some(false) => {}
    }
    if pb2_game::chat::update_chat(state, locals).is_none() {
        return Some(("update_chat", Site::UpdateChatStart));
    }
    if pb2_game::hint::update_hint(state, &mut events).is_none() {
        return Some(("update_hint", Site::UpdateHintStart));
    }
    if pb2_game::frame_close::close_frame(state, world, level, &mut events, clock).is_none() {
        return Some(("close_frame", Site::CloseFrameStart));
    }
    None
}
