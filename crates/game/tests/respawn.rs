//! Hand-built checks of `handle_respawn_and_level_end`: the death
//! screen of a living player, of a dead player in single player and in
//! a multiplayer match, the level end, the multiplayer respawn search,
//! the respawn itself and the guns of `dm_slots_on_spawn`. Each
//! expected value is the original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::field_reassign_with_default,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, LevelEnd, Player, State};
use pb2_game::integration::Gun;
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::map_load::character::{CharacterValue, PartModels};
use pb2_game::map_load::level::Level;
use pb2_game::respawn::TimeoutCall;
use pb2_game::respawn::handle_respawn_and_level_end;
use pb2_game::respawn::level_end::MainFrame;
use pb2_game::respawn::respawn_at::spawn_guns_later;
use pb2_game::respawn::spawn_guns::spawn_guns;
use pb2_game::script_value::ScriptValue;

/// The local player 0, alive, with the death screen shown at `alpha`
/// and both speeds 1. Its part models are 1, as the loader gives every
/// character a number (a spawn's frame change throws on `undefined`).
fn shown(alpha: f64) -> (State, World, Level) {
    let mut state = State::default();
    state.darkness_visible = true;
    state.darkness_alpha = alpha;
    state.wspeed = 1.0;
    state.gspeed = 1.0;
    state.level_end_force = LevelEnd::Continue;
    state.frame_rate.mp_fps = 30.0;
    state.system_non_stop = true;
    let world = World {
        mens: vec![Player {
            io: true,
            isplayer: true,
            hea: 100.0,
            hmax: 100.0,
            b_toe: Some(0.0),
            b_body: Some(0.0),
            b_arm1: Some(0.0),
            b_arm2: Some(0.0),
            b_leg1: Some(0.0),
            b_leg2: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            b_brk1: Some(0.0),
            b_brk2: Some(0.0),
            models: PartModels::all(&CharacterValue::number(1.0)),
            ..Player::default()
        }],
        ..World::default()
    };
    (state, world, Level::default())
}

/// Run the function with clocks that return `now`.
fn run(state: &mut State, world: &mut World, level: &mut Level, now: f64) -> (Option<()>, Events) {
    let mut events = Events::default();
    let result =
        handle_respawn_and_level_end(state, world, level, &mut events, &mut || now, &mut || now);
    (result, events)
}

/// A living player's death screen lightens by `0.1*wspeed`.
#[test]
fn a_living_player_lightens_the_death_screen() {
    let (mut state, mut world, mut level) = shown(0.5);
    let (result, events) = run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.darkness_alpha, 0.5 - 0.1 * 1.0);
    assert!(state.darkness_visible);
    assert_eq!(state.respawn.respawn_logic_last_addr, 1.0);
    assert!(events.0.is_empty());
}

/// Lightening below zero stops at zero; a clear screen hides.
#[test]
fn a_clear_death_screen_hides() {
    let (mut state, mut world, mut level) = shown(0.05);
    run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(state.darkness_alpha, 0.0);
    assert!(state.darkness_visible);
    run(&mut state, &mut world, &mut level, 0.0);
    assert!(!state.darkness_visible);
}

/// The menu or the settings screen leave everything alone.
#[test]
fn an_open_menu_or_settings_screen_stops_everything() {
    let (mut state, mut world, mut level) = shown(0.5);
    state.respawn.respawn_logic_last_addr = 7.0;
    state.frame_close.menu_shown = true;
    run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(state.darkness_alpha, 0.5);
    assert_eq!(state.respawn.respawn_logic_last_addr, 0.0);
    state.frame_close.menu_shown = false;
    state.respawn.settings_shown = true;
    run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(state.darkness_alpha, 0.5);
}

/// A dead single player: the frame rate drops to 5, the screen darkens
/// by `0.01*wspeed` and the white flash fades under it.
#[test]
fn a_dead_single_player_darkens_and_caps_the_frame_rate() {
    let (mut state, mut world, mut level) = shown(0.2);
    world.mens[0].dead = true;
    state.whitness_alpha = 0.9;
    let (result, _) = run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.frame_rate.mp_fps, 5.0);
    let darkness = 0.2 + 0.01 * 1.0;
    assert_eq!(state.darkness_alpha, darkness);
    assert_eq!(state.whitness_alpha, 1.0 - darkness);
    assert!(state.system_non_stop);
    assert_eq!(state.respawn.respawn_logic_last_addr, 6.0);
}

/// Darkening past 1 stops at 1 within the same tick.
#[test]
fn darkness_stops_at_one() {
    let (mut state, mut world, mut level) = shown(0.995);
    world.mens[0].dead = true;
    run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(state.darkness_alpha, 1.0);
}

/// Once dark, a failed level that became a restart stops the game and
/// leaves for the loading screen, whose frame change builds it (with no
/// earlier frame change, the previous label is still `'?'`, so `StopGame`
/// does not run; sound is off, so the looping sounds are not mixed).
#[test]
fn a_dark_restart_goes_to_the_loading_screen() {
    let (mut state, mut world, mut level) = shown(1.0);
    world.mens[0].dead = true;
    state.level_end_force = LevelEnd::Restart;
    state.main_timeline_frame = 18.0;
    state.sound_mix.nonmute = false;
    let (result, events) = run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(result, Some(()));
    assert!(!state.system_non_stop);
    assert_eq!(state.main_timeline_frame, MainFrame::Loading.frame());
    assert_eq!(
        events.0,
        [
            Event::LastError(""),
            Event::Screen(ScreenEvent::LayersVisible(false)),
            Event::Screen(ScreenEvent::CreateLoadingScreen),
            Event::Screen(ScreenEvent::StageScaleShowAll),
            Event::Screen(ScreenEvent::StageAlignDefault),
            Event::Screen(ScreenEvent::HideLevelTitle),
            Event::Screen(ScreenEvent::RewindLevelTitle),
            Event::Screen(ScreenEvent::StageQualityHigh),
            Event::LastError(""),
            Event::Screen(ScreenEvent::CursorTextVisible(false)),
        ]
    );
    assert_eq!(state.respawn.respawn_logic_last_addr, 16.0);
}

/// An exit in single player stops the talker, clears the time spent and
/// leaves for the campaign, whose screen then hides its score panel, as
/// the time spent is under 3 ticks, and saves the game; the page call
/// is never made.
#[test]
fn a_dark_exit_goes_to_the_campaign() {
    let (mut state, mut world, mut level) = shown(1.0);
    state.level_end_force = LevelEnd::Exit;
    state.respawn.has_talkerch = true;
    state.fun_time_spend = 1234.0;
    let (result, events) = run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.fun_time_spend, 0.0);
    assert_eq!(state.main_timeline_frame, MainFrame::Campaign.frame());
    assert_eq!(
        events.0.get(..4),
        Some(
            &[
                Event::StopTalker,
                Event::LastError(""),
                Event::Screen(ScreenEvent::LayersVisible(false)),
                Event::Screen(ScreenEvent::CreateCampaignScreen),
            ][..]
        )
    );
    assert_eq!(events.0.last(), Some(&Event::SaveGame));
    assert_eq!(state.main_timeline.camp_score_shown, Some(false));
    assert_eq!(state.respawn.respawn_logic_last_addr, 16.0);
}

/// A completed level darkens fast once its last badge is 8 seconds old,
/// and at the single-player step too.
#[test]
fn a_completed_level_darkens_after_its_badge() {
    let (mut state, mut world, mut level) = shown(0.6);
    state.level_end_force = LevelEnd::Complete;
    state.respawn.last_badge = 1000.0;
    run(&mut state, &mut world, &mut level, 5000.0);
    assert_eq!(state.darkness_alpha, 0.6 + 0.01 * 1.0);
    run(&mut state, &mut world, &mut level, 9001.0);
    assert_eq!(
        state.darkness_alpha,
        0.6 + 0.01 * 1.0 + 0.1 * 1.0 + 0.01 * 1.0
    );
}

/// The credits fade grows first; past 1.5 the death screen darkens.
#[test]
fn the_credits_fade_in_before_the_death_screen() {
    let (mut state, mut world, mut level) = shown(0.0);
    state.level_end_force = LevelEnd::Credits;
    state.respawn.fade_alpha = 1.49;
    run(&mut state, &mut world, &mut level, 0.0);
    assert!(state.respawn.fade_visible);
    assert_eq!(state.respawn.fade_alpha, 1.49 + 0.02 * 1.0);
    assert_eq!(state.darkness_alpha, 0.01 * 1.0);
}

/// A dead player in a team match darkens at the respawn timer's speed
/// but stays clear while the camera follows a living player.
#[test]
fn a_team_match_keeps_the_screen_clear_while_watching_the_living() {
    let (mut state, mut world, mut level) = shown(0.2);
    world.mens[0].dead = true;
    state.mp_mode = true;
    state.spawn = false;
    state.game_mode = 2.0;
    state.death_cam = -1.0;
    level.multiplayer_repsawn_timer_speed = 2.0;
    run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(state.darkness_alpha, 0.0);
    assert_eq!(state.frame_rate.mp_fps, 30.0);
}

/// Watching a dead player in a team match, the darkness stops at 0.5.
#[test]
fn a_team_match_watching_the_dead_stops_at_half() {
    let (mut state, mut world, mut level) = shown(0.45);
    world.mens[0].dead = true;
    state.mp_mode = true;
    state.game_mode = 2.0;
    state.death_cam = 0.0;
    level.multiplayer_repsawn_timer_speed = 10.0;
    run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(state.darkness_alpha, 0.5);
}

/// The second reduced mode with many players in the room darkens at the
/// slow step.
#[test]
fn a_crowded_second_reduced_mode_darkens_slowly() {
    let (mut state, mut world, mut level) = shown(0.2);
    world.mens[0].dead = true;
    state.mp_mode = true;
    state.game_mode = 3.0;
    state.respawn.room_players = 5.0;
    level.multiplayer_repsawn_timer_speed = 2.0;
    run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(state.darkness_alpha, 0.2 + 0.005 * 1.0 * 2.0);
}

/// A dark multiplayer death with a respawn pending only resumes the game.
#[test]
fn a_pending_respawn_only_resumes_the_game() {
    let (mut state, mut world, mut level) = shown(1.0);
    world.mens[0].dead = true;
    state.mp_mode = true;
    state.game_mode = 1.0;
    level.frame_guard = true;
    let (result, events) = run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(result, Some(()));
    assert!(state.system_non_stop);
    assert_eq!(state.respawn.respawn_logic_last_addr, 8.0);
    assert!(events.0.is_empty());
}

/// The respawn model `"v2"` asks the server for a place in its queue,
/// with the count of maps loaded, and waits for the answer.
#[test]
fn the_v2_respawn_model_asks_the_server() {
    let (mut state, mut world, mut level) = shown(1.0);
    world.mens[0].dead = true;
    state.mp_mode = true;
    state.game_mode = 3.0;
    level.load_count = 4.0;
    state.multiplayer.match_details = Some(pb2_game::multiplayer::MatchDetails {
        fields: vec![(
            String::from("respawn_model"),
            pb2_game::map_load::first_pass::skin_properties::SkinValue::Text(String::from(
                pb2_game::multiplayer::RESPAWN_MODEL_V2,
            )),
        )],
    });
    let (result, events) = run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(result, Some(()));
    assert!(level.frame_guard);
    assert!(events.0.contains(&Event::EnterRespawnQueue(4.0)));
}

/// A match without its details throws where the respawn model is read.
#[test]
fn a_match_without_details_stops_at_the_respawn_model() {
    let (mut state, mut world, mut level) = shown(1.0);
    world.mens[0].dead = true;
    state.mp_mode = true;
    state.game_mode = 3.0;
    let (result, _) = run(&mut state, &mut world, &mut level, 0.0);
    assert_eq!(result, None);
    assert!(level.frame_guard);
}

/// Without walls no point has a floor, so the search draws all 3000
/// points and the local player respawns at the last; its atoms follow,
/// the server hears of it, and four timers are set. The match's details
/// name no respawn model.
#[test]
fn a_search_without_walls_respawns_at_the_last_point() {
    let (mut state, mut world, mut level) = shown(1.0);
    state.multiplayer.match_details = Some(pb2_game::multiplayer::MatchDetails::default());
    world.mens[0].dead = true;
    world.mens[0].hea = 0.0;
    world.mens[0].respawns = 2.0;
    world.mens[0].b_toe = Some(0.0);
    world.atoms.ax = vec![5.0];
    world.atoms.ay = vec![6.0];
    world.atoms.lax = vec![5.0];
    world.atoms.lay = vec![6.0];
    world.atoms.atox = vec![3.0];
    world.atoms.atoy = vec![4.0];
    world.atoms.ablood = vec![1.0];
    world.atoms.aof = vec![0.0];
    state.atotal = 1.0;
    state.mp_mode = true;
    state.game_mode = 1.0;
    state.game_scale = 1.0;
    state.hscreen_x = 400.0;
    state.hscreen_y = 200.0;
    state.g_minx = 0.0;
    state.g_maxx = 1200.0;
    state.g_miny = 0.0;
    state.g_maxy = 1200.0;
    state.spatial.near_box_bsp_left = 1.0e9;
    state.spatial.near_box_bsp_stepsize = 1.0;
    state.respawn.mp_start_grenades_count = 2.0;
    for _ in 0..6000 {
        state.draws.push_back(0.25);
    }
    state.draws.push_back(0.5);
    let (result, events) = run(&mut state, &mut world, &mut level, 700.0);
    let point = 100.0 + 1000.0 * 0.25;
    assert_eq!(state.draws.len(), 1, "every try draws twice: {result:?}");
    let player = &world.mens[0];
    assert_eq!(player.position_horizontal, point);
    assert_eq!(player.position_vertical, point);
    assert_eq!(player.hea, 100.0);
    assert!(!player.dead);
    assert_eq!(player.respawns, 3.0);
    assert_eq!(player.whenlastshot, 700.0);
    assert_eq!(world.atoms.ax[0], point);
    assert_eq!(world.atoms.lay[0], point);
    assert_eq!(world.atoms.atox[0], 0.0);
    assert_eq!(world.atoms.ablood[0], 0.0);
    assert_eq!(level.tnds, 10.0);
    assert!(!level.frame_guard);
    assert_eq!(state.grenades_total, 2.0);
    assert_eq!(state.game_horizontal, -point + 400.0);
    assert_eq!(state.game_vertical, -point + 200.0);
    assert!(events.0.contains(&Event::CopyCharacterClip(0.0)));
    assert!(events.0.contains(&Event::SendRespawn(point, point, 100.0)));
    let times: Vec<f64> = state
        .respawn
        .timeouts
        .iter()
        .map(|timeout| timeout.time)
        .collect();
    assert_eq!(times, [1200.0, 1700.0, 2200.0, 2700.0]);
    assert!(
        state
            .respawn
            .timeouts
            .iter()
            .all(|timeout| timeout.call == TimeoutCall::SpawnGunsLater)
    );
    assert!(state.system_non_stop);
    assert_eq!(result, Some(()));
}

/// A lying gun of the respawn slot no one stands near is brought above
/// the point with its atoms on either side, and nothing more happens
/// without a holder.
#[test]
fn a_slot_gun_is_brought_to_the_point() {
    let mut state = State::default();
    state.gunstotal = 2.0;
    state.playerstotal = 0.0;
    state.draws.push_back(0.0);
    let mut world = World {
        guns: vec![
            Gun {
                picken_by: 0.0,
                wep: 3.0,
                ..Gun::default()
            },
            Gun {
                picken_by: -1.0,
                wep: 3.0,
                b_p1: Some(0.0),
                b_p2: Some(1.0),
                total_frames: 2.0,
                ..Gun::default()
            },
        ],
        ..World::default()
    };
    world.atoms.ax = vec![0.0, 0.0];
    world.atoms.ay = vec![0.0, 0.0];
    world.atoms.lax = vec![0.0, 0.0];
    world.atoms.lay = vec![0.0, 0.0];
    world.atoms.atox = vec![9.0, 9.0];
    world.atoms.atoy = vec![9.0, 9.0];
    world.atoms.aio = vec![ScriptValue::Boolean(false), ScriptValue::Boolean(false)];
    world.atoms.atim = vec![ScriptValue::Number(5.0), ScriptValue::Number(5.0)];
    let level = Level {
        dm_slots_on_spawn: vec![pb2_game::level_variables::VariableValue::Number(3.0)],
        dm_max_guns_on_spawn: 3.0,
        ..Level::default()
    };
    let mut events = Events::default();
    let result = spawn_guns(
        &mut state,
        &mut world,
        &level,
        &mut events,
        (300.0, 400.0),
        None,
        &mut || 0.0,
    );
    assert_eq!(result, Some(()));
    let gun = &world.guns[1];
    assert_eq!(gun.position_horizontal, 300.0);
    assert_eq!(gun.position_vertical, 400.0 - 50.0);
    assert!(gun.ready);
    assert_eq!(world.atoms.ax, [290.0, 310.0]);
    assert_eq!(world.atoms.lay, [350.0, 350.0]);
    assert_eq!(world.atoms.atox, [0.0, 0.0]);
    assert_eq!(
        world.atoms.atim,
        [ScriptValue::Number(0.0), ScriptValue::Number(0.0)]
    );
    assert!(state.draws.is_empty());
}

/// Without slots no gun moves and no draw is taken.
#[test]
fn no_slots_bring_no_guns() {
    let mut state = State::default();
    state.draws.push_back(0.5);
    let mut world = World::default();
    let mut events = Events::default();
    let result = spawn_guns(
        &mut state,
        &mut world,
        &Level::default(),
        &mut events,
        (0.0, 0.0),
        Some(0.0),
        &mut || 0.0,
    );
    assert_eq!(result, Some(()));
    assert_eq!(state.draws.len(), 1);
}

/// The respawn timer does nothing while the drop key is held or for a
/// dead player.
#[test]
fn the_respawn_timer_needs_a_living_player_and_no_drop_key() {
    let (mut state, mut world, mut level) = shown(0.0);
    level.dm_slots_on_spawn = vec![pb2_game::level_variables::VariableValue::Number(3.0)];
    state.key_grab = true;
    let mut events = Events::default();
    let mut clock = || 0.0;
    assert_eq!(
        spawn_guns_later(&mut state, &mut world, &mut level, &mut events, &mut clock),
        Some(())
    );
    state.key_grab = false;
    world.mens[0].hea = 0.0;
    assert_eq!(
        spawn_guns_later(&mut state, &mut world, &mut level, &mut events, &mut clock),
        Some(())
    );
    assert!(events.0.is_empty());
}
