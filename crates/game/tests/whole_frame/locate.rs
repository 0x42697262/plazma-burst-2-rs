//! Name the callee of the frame that returned `None`, for a failed
//! sample's report: the public callees of
//! [`pb2_game::frame::on_enter_frame`] in its order. The anti-tamper
//! checks, the region buttons and `bullet_logic` are private to the frame
//! and are not run here; a `None` before the first callee run here names
//! the frame start.

use crate::whole_frame::Game;
use pb2_game::contact::Events;
use pb2_game::frame::{FrameInput, FrameLocals};

/// The first callee that returns `None`; when every one runs here, the
/// `None` came from a callee not run here.
pub(crate) fn first_none(game: &mut Game, input: FrameInput, clock_value: f64) -> &'static str {
    let clock = &mut || clock_value;
    let Game {
        state,
        world,
        level,
    } = game;
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    pb2_game::frame::take_pressed_buttons(state);
    let Some(started) =
        pb2_game::frame::start_frame(state, world, level, &mut events, input, clock)
    else {
        return "start_frame";
    };
    let Some(frame_time) = started else {
        return "start_frame threw";
    };
    if state.system_non_stop {
        if pb2_game::frame::prepare_world_step(state, world, &mut events).is_none() {
            return "prepare_world_step";
        }
        let now = clock();
        if pb2_game::integration::physics(state, world, &mut events, frame_time, &|| now).is_none()
        {
            return "physics";
        }
        if pb2_game::frame::update_atom_path_cache(state, world, clock()).is_none() {
            return "update_atom_path_cache";
        }
        if pb2_game::door_logic::door_logic(
            state,
            world,
            level,
            &mut events,
            &|| clock_value,
            frame_time,
        )
        .is_none()
        {
            return "door_logic";
        }
        if pb2_game::player_logic::player_logic(
            state,
            world,
            level,
            &mut events,
            &|| clock_value,
            frame_time,
        )
        .is_none()
        {
            return "player_logic";
        }
        if pb2_game::flakes::think_of_flakes(state, &world.water).is_none() {
            return "think_of_flakes";
        }
        if pb2_game::effects_logic::effects_logic(state, world, &mut events, frame_time).is_none() {
            return "effects_logic";
        }
        if pb2_game::camera::update_camera(state, world, &mut events, &mut locals, clock).is_none()
        {
            return "update_camera";
        }
        if pb2_game::camera::update_view(state, world, &mut events, &mut locals, frame_time)
            .is_none()
        {
            return "update_view";
        }
        if pb2_game::vehicle::update_vehicles(
            state,
            world,
            &mut events,
            &mut locals,
            frame_time,
            clock,
        )
        .is_none()
        {
            return "update_vehicles";
        }
        if pb2_game::gun_loop::update_guns(
            state,
            world,
            level,
            &mut events,
            &mut locals,
            frame_time,
            clock,
        )
        .is_none()
        {
            return "update_guns";
        }
        if pb2_game::timer_loop::update_timers(
            state,
            world,
            level,
            &mut events,
            &|| clock_value,
            &mut locals,
        )
        .is_none()
        {
            return "update_timers";
        }
        let barrel_clock = || clock_value;
        if pb2_game::barrel_loop::update_barrels(
            state,
            world,
            &mut events,
            &mut locals,
            frame_time,
            &barrel_clock,
        )
        .is_none()
        {
            return "update_barrels";
        }
        if pb2_game::flare::update_flares(state, world, &mut events, &mut locals, frame_time)
            .is_none()
        {
            return "update_flares";
        }
        if pb2_game::flare::record_interpolation(state, world, (level, &mut events), frame_time)
            .is_none()
        {
            return "record_interpolation";
        }
        if pb2_game::hud::update_bars(state, world, &mut locals).is_none() {
            return "update_bars";
        }
        if pb2_game::held_grenade::update_held_grenade(state, world, &mut events, &|| clock_value)
            .is_none()
        {
            return "update_held_grenade";
        }
        if pb2_game::frame_end::end_world_step(state, world, clock).is_none() {
            return "end_world_step";
        }
    }
    if pb2_game::frame_tail::show_my_player(state, world).is_none() {
        return "show_my_player";
    }
    pb2_game::frame_tail::measure_simulation(state, clock);
    match pb2_game::crosshair::update_crosshair(state, world) {
        None => return "update_crosshair",
        Some(true) => {
            if pb2_game::tooltip::update_tooltip(state, world, level, &mut locals).is_none() {
                return "update_tooltip";
            }
        }
        Some(false) => {}
    }
    if pb2_game::chat::update_chat(state, &mut locals).is_none() {
        return "update_chat";
    }
    if pb2_game::hint::update_hint(state, &mut events).is_none() {
        return "update_hint";
    }
    if pb2_game::frame_close::close_frame(state, world, level, &mut events, clock).is_none() {
        return "close_frame";
    }
    let mut date_now = || clock_value;
    if pb2_game::respawn::handle_respawn_and_level_end(
        state,
        world,
        level,
        &mut events,
        clock,
        &mut date_now,
    )
    .is_none()
    {
        return "handle_respawn_and_level_end";
    }
    "the anti-tamper checks, the region buttons or bullet_logic"
}
