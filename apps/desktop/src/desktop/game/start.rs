//! Start a level as the page does: the page's declarations, the stage's
//! frame change to `gaming`, the part of `StartGame` that sets
//! simulation globals, and its call of `LoadMap`.
//!
//! `StartGame` (game/scripts/frame18.js:11–1773) is not translated in
//! `pb2_game`. Of its statements this sets only the literal writes of
//! [`State`] globals before `LoadMap` ([`values::start_literals`]) and the
//! few computed ones below; the screens, sounds, listeners and the calls
//! it makes are left out.
use crate::desktop::game::stop::Stop;
use crate::desktop::game::values;
use pb2_game::atom::World;
use pb2_game::contact::{LevelEnd, State};
use pb2_game::main_timeline::{FrameLabel, PreviousLabel};
use pb2_game::map_load::level::Level;
use pb2_game::map_load::{LoadError, LoadInput, load_map};

/// The game's state between ticks.
#[derive(Debug, Clone, Default)]
pub(crate) struct Game {
    pub(crate) state: State,
    pub(crate) world: World,
    pub(crate) level: Level,
}

/// Name the page gives the player before a login.
///
/// Original: literal, game/scripts/frame2.js:2393
const NICKNAME: &str = "Player";

/// `vs_salt` takes this many values.
///
/// Original: literal, game/scripts/frame2.js:8565
const SALT_RANGE: f64 = 10.0;

/// Values of the level start's rules in a multiplayer app and otherwise:
/// regeneration delay, fall damage, fall sensitivity, high physics boost.
///
/// Original: literals in `StartGame`, game/scripts/frame18.js:77–83
const APP_RULES: [(f64, f64); 4] = [(2.0, 1.0), (1.0, 1.0), (0.9, 1.0), (2.8, 1.0)];

/// The first value in a multiplayer app, the second otherwise: the
/// conditional `($pMМ1&&$IHТcc)? app : other` of `StartGame`.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:77
fn app_rule(is_app: bool, (app, other): (f64, f64)) -> f64 {
    if is_app {
        app
    } else {
        other
    }
}

/// The page's state before the level: the declarations, then the two
/// that read the clock and the one that draws a random number.
///
/// Original: declarations, game/scripts/frame2.js:4153, 4156 and 8565
fn declare(state: &mut State, clock: &mut impl FnMut() -> f64) -> Option<()> {
    values::declare(state);
    state.fps_last = clock();
    state.fps_now = clock();
    let draw = state.draws.pop_front()?;
    state.vs_salt = (draw * SALT_RANGE).floor();
    Some(())
}

/// The computed writes of `StartGame` before `LoadMap`, after the literal
/// ones of [`values::start_literals`].
///
/// Original: statements of `StartGame`, game/scripts/frame18.js:40, 57, 77, 79, 80, 83, 89, 90, 92, 230 and 362
fn start_game(state: &mut State) {
    values::start_literals(state);
    state.kinetic_module_enabled = !state.mp_mode;
    state.lock_camera_region = None;
    let is_app = state.mp_mode && state.mp_app;
    let [regen, fall_damage, fall_sensitivity, boost] =
        APP_RULES.map(|values| app_rule(is_app, values));
    state.global_regen_delay = regen;
    state.global_fall_damage_mult = fall_damage;
    state.global_fall_sensitivity_mult = fall_sensitivity;
    state.boost_high_physics = boost;
    state.temp_keep_dmg_belows.clear();
    state.temp_ignore_gun_pick.clear();
    state.possible_bullet_data.clear();
    state.surf_lnk_to.clear();
    state.level_end_force = LevelEnd::Continue;
}

/// Load `map_text` into a new game. `clock` is `getTimer()`; random draws
/// come from the queue of the returned state, filled by `fill`.
///
/// The stage goes to `gaming` (flash.js:993–1007), whose frame change
/// (flash.js:3423–3559) runs `StartGame`; `StartGame` calls `LoadMap`
/// (frame18.js:1109) and reads the clock (1110). The frame change then
/// marks the mouse as moved and stores the frame (3529, 3550–3553).
///
/// # Errors
/// [`Stop`] where the loader reaches code not translated yet, writes a
/// value this crate cannot hold, or does not load the map.
///
/// Original: block in `stage._onFrameChanged`, game/scripts/flash.js:3425–3437
/// Original: block in `stage._onFrameChanged`, game/scripts/flash.js:3529, 3550, 3551 and 3553
/// Original: statements of `StartGame`, game/scripts/frame18.js:1109, 1110 and 1779
pub(crate) fn load(
    map_text: String,
    clock: &mut impl FnMut() -> f64,
    fill: &mut impl FnMut(&mut State),
) -> Result<Game, Stop> {
    let mut game = Game::default();
    fill(&mut game.state);
    declare(&mut game.state, clock).ok_or(Stop::Draws)?;
    let state = &mut game.state;
    state.main_timeline_frame = FrameLabel::Gaming.frame();
    state.main_timeline.frame_change_locked = true;
    state.main_timeline.game_visible = true;
    start_game(state);
    let input = LoadInput {
        map_text,
        nickname: NICKNAME.into(),
        has_blood_overlays: true,
        ..LoadInput::default()
    };
    let mut events = Vec::new();
    let mut date_now = || clock();
    let loaded = load_map(
        &mut game.state,
        &mut game.world,
        &mut game.level,
        &input,
        &mut date_now,
        &mut events,
    )
    .map_err(|error| match error {
        LoadError::Untranslated(line) => Stop::Load(line),
        LoadError::Unrepresentable(line) => Stop::Unrepresentable(line),
        LoadError::Thrown(line) => Stop::Thrown(line),
        LoadError::Xml(_) => Stop::MapText,
    })?;
    if !loaded {
        return Err(Stop::NotLoaded);
    }
    let state = &mut game.state;
    state.mp_ping1 = clock();
    state.main_timeline.mp_level_started = false;
    pb2_game::main_timeline::mouse_move_handler(state);
    state.main_timeline.previous_frame = state.main_timeline_frame;
    state.main_timeline.previous_frame_label = PreviousLabel::Label(FrameLabel::Gaming);
    state.main_timeline.frame_change_locked = false;
    Ok(game)
}
