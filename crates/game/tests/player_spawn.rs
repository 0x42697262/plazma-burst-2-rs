//! `spawn_player_immediately` (frame2.js:24126–24272) on worlds built by
//! hand. The samplers record no call of it (no scene spawns a character
//! late or mends a broken limb), so these pin its writes and the order of
//! its display steps.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, SpawnStep, State};
use pb2_game::spawn::spawn_player_immediately;

fn character(idd: f64, team: f64) -> Player {
    Player {
        io: true,
        isplayer: true,
        hea: 100.0,
        curwea: -1.0,
        idd,
        team,
        notspawned: true,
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
        ..Player::default()
    }
}

/// The first hero (`char` 1) on the local player's team in single
/// player: marked spawned, the first skin in `i3`, the clip frames, the
/// shown health bar, then the gun and psi redraw of `changed_gun` and
/// `redraw_psi`.
#[test]
fn a_hero_of_the_local_team_spawns_with_its_skin() {
    let mut state = State {
        plazma_game: true,
        i3: 7.0,
        ..State::default()
    };
    let mut hero = character(1.0, 0.0);
    hero.char = 1.0;
    let mut world = World {
        mens: vec![character(0.0, 0.0), hero],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 1.0),
        Some(())
    );
    assert!(!world.mens[1].notspawned);
    assert_eq!(state.i3, 0.0);
    assert_eq!(world.mens[1].wep_pause, 1.0);
    assert!(world.mens[1].arm1_psi_visible);
    assert_eq!(
        events.0,
        [
            Event::SpawnDisplay(1.0, SpawnStep::Frames),
            Event::SpawnDisplay(1.0, SpawnStep::InfoText),
            Event::SpawnDisplay(1.0, SpawnStep::Nick),
            Event::ShowGui(1.0),
            Event::SpawnDisplay(1.0, SpawnStep::Skin(0.0)),
            Event::SpawnDisplay(1.0, SpawnStep::Models),
            Event::RedrawClipScales(1.0),
            Event::RedrawClipScales(1.0),
        ]
    );
}

/// An enemy that is already spawned and dead in single player: no clip
/// frames, a hidden health bar, `i3` back to -1 without a skin.
#[test]
fn a_spawned_enemy_hides_its_bar_and_has_no_skin() {
    let mut state = State {
        plazma_game: true,
        ..State::default()
    };
    let mut enemy = character(1.0, 1.0);
    enemy.notspawned = false;
    enemy.hea = -5.0;
    let mut world = World {
        mens: vec![character(0.0, 0.0), enemy],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 1.0),
        Some(())
    );
    assert_eq!(state.i3, -1.0);
    assert!(!world.mens[1].arm1_psi_visible);
    assert_eq!(
        events.0,
        [
            Event::SpawnDisplay(1.0, SpawnStep::InfoText),
            Event::SpawnDisplay(1.0, SpawnStep::Nick),
            Event::GuiVisible(1.0, false),
            Event::SpawnDisplay(1.0, SpawnStep::Models),
            Event::RedrawClipScales(1.0),
            Event::RedrawClipScales(1.0),
        ]
    );
}

/// The local player in multiplayer: the disabled info check logs, the bar
/// shows, `i3` is untouched and `changed_gun` asks for the weapon bar.
#[test]
fn the_local_player_in_multiplayer_logs_the_disabled_check() {
    let mut state = State {
        mp_mode: true,
        i3: 7.0,
        ..State::default()
    };
    let mut world = World {
        mens: vec![character(0.0, 0.0)],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 0.0),
        Some(())
    );
    assert_eq!(state.i3, 7.0);
    assert_eq!(
        events.0,
        [
            Event::SpawnDisplay(0.0, SpawnStep::Frames),
            Event::SpawnDisplay(0.0, SpawnStep::InfoText),
            Event::DebugTrace("CheckIfPlayerInfoUpdateNeeded has been disabled"),
            Event::SpawnDisplay(0.0, SpawnStep::Nick),
            Event::ShowGui(0.0),
            Event::SpawnDisplay(0.0, SpawnStep::Models),
            Event::UpdateWeps,
            Event::RedrawClipScales(0.0),
            Event::RedrawClipScales(0.0),
        ]
    );
}

/// A bot in multiplayer hides its bar; a player list entry without a
/// character is left alone.
#[test]
fn bots_hide_their_bar_and_list_entries_stay() {
    let mut state = State {
        mp_mode: true,
        mp_myid: 0.0,
        ..State::default()
    };
    let mut bot = character(1.0, 0.0);
    bot.isplayer = false;
    let mut entry = character(2.0, 0.0);
    entry.list_only = true;
    let mut world = World {
        mens: vec![character(0.0, 0.0), bot, entry],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 1.0),
        Some(())
    );
    assert!(events.0.contains(&Event::GuiVisible(1.0, false)));
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 2.0),
        Some(())
    );
    assert!(world.mens[2].notspawned);
    assert!(events.0.is_empty());
}

/// In single player the original reads the local player's team: without
/// that character it throws.
#[test]
fn a_missing_local_player_throws_in_single_player() {
    let mut state = State {
        mp_myid: 3.0,
        ..State::default()
    };
    let mut world = World {
        mens: vec![character(0.0, 0.0)],
        ..World::default()
    };
    let mut events = Events::default();
    assert_eq!(
        spawn_player_immediately(&mut state, &mut world, &mut events, 0.0),
        None
    );
    assert!(!world.mens[0].notspawned);
}
