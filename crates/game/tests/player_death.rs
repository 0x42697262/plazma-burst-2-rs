//! The death block of `player_logic` and the held grenade of
//! `spawn_held_grenade` with `create_point`, `nextpul` and the projectile
//! slot disposal it calls, on worlds built by hand. No player snapshot
//! has a death, a projectile spawn or a new atom, so these tests pin the
//! order of writes and random draws.
#![cfg(feature = "physics")]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, Projectile, World};
use pb2_game::constraint::Chains;
use pb2_game::contact::{Event, Events, LevelEnd, Player, Sound, State, VoiceList};
use pb2_game::last_shot_by_gun::LastShotByGun;
use pb2_game::map_load::voices::{InheritedVoice, VoiceHeld};
use pb2_game::player_logic::player_logic;
use pb2_game::region::UseTarget;
use pb2_game::script_value::ScriptValue;
use pb2_game::site::Site;
use std::f64::consts::PI;

/// Atom slots of each character: body 0, toe 1, legs 2 and 3, arms 4
/// and 5, head 6 and 7, shifted by 8 per character.
const ATOMS_PER_CHARACTER: usize = 8;

fn character(slot: usize, team: f64, isplayer: bool) -> Player {
    let base = f64::from(u32::try_from(slot * ATOMS_PER_CHARACTER).unwrap());
    Player {
        io: true,
        isplayer,
        hea: 0.0,
        hmax: 100.0,
        incar: -1.0,
        hunt: -1.0,
        curwea: -1.0,
        team,
        lastshotby: -1.0,
        lastshotbygun: LastShotByGun::Number(-1.0),
        ondeath: UseTarget::Index(-1.0),
        arm_nade: ScriptValue::Undefined,
        voice_death_lines: 4.0,
        hp_legs: 150.0,
        hp_arms: 50.0,
        hp_body: 120.0,
        hp_head: 100.0,
        stability: 1.0,
        idd: f64::from(u32::try_from(slot).unwrap()),
        b_body: Some(base),
        b_toe: Some(base + 1.0),
        b_leg1: Some(base + 2.0),
        b_leg2: Some(base + 3.0),
        b_arm1: Some(base + 4.0),
        b_arm2: Some(base + 5.0),
        b_head_start: Some(base + 6.0),
        b_head_end: Some(base + 7.0),
        b_brk1: Some(base),
        b_brk2: Some(base + 1.0),
        ..Player::default()
    }
}

fn world(players: Vec<Player>) -> World {
    let count = players.len() * ATOMS_PER_CHARACTER;
    let numbers: Vec<f64> = (0..count)
        .map(|index| f64::from(u32::try_from(index).unwrap()))
        .collect();
    let mut world = World {
        atoms: Atoms {
            ax: numbers.clone(),
            ay: numbers.iter().map(|value| value * 2.0).collect(),
            atox: numbers.iter().map(|value| value / 4.0).collect(),
            atoy: numbers.iter().map(|value| -value).collect(),
            lax: numbers.clone(),
            lay: numbers.clone(),
            arad: vec![1.0; count],
            around: vec![false; count],
            amat: vec![0.0; count],
            aof: vec![0.0; count],
            aio: vec![ScriptValue::Boolean(true); count],
            atim: vec![ScriptValue::Number(0.0); count],
            ainwater: vec![false; count],
            ainwater_shape: vec![-1.0; count],
            ablood: vec![0.0; count],
            ..Atoms::default()
        },
        mens: players,
        ..World::default()
    };
    world.atom_hash.atom_hash_cell_size = 100.0;
    world.atom_hash.atom_hash_keys = vec![0.0; count];
    world.atom_interpolation_samples = vec![None; count];
    world
}

fn state(players: f64) -> State {
    State {
        playerstotal: players,
        atotal: players * 8.0,
        gspeed: 1.0,
        gspeed2: 1.0,
        global_regen_delay: 1.0,
        render_min_x: -1000.0,
        render_max_x: 1000.0,
        render_min_y: -1000.0,
        render_max_y: 1000.0,
        g_minx: -1000.0,
        g_maxx: 1000.0,
        g_miny: -1000.0,
        g_maxy: 1000.0,
        trigger_player_initiator: -1.0,
        trigger_player_killer: -1.0,
        hints: true,
        owner_base_projectiles: 1000.0,
        pulsmax: 3.0,
        ..State::default()
    }
}

fn run(state: &mut State, world: &mut World, date_now: f64) -> (Option<()>, Vec<Event>) {
    let mut events = Events::default();
    let result = player_logic(
        state,
        world,
        &mut pb2_game::map_load::level::Level::default(),
        &mut events,
        &|| date_now,
        date_now,
    );
    (result, without_appearance(events.0))
}

/// The events of the blocks before the appearance, whose redraw, health
/// bar and skin events `player_appearance.rs` pins.
fn without_appearance(events: Vec<Event>) -> Vec<Event> {
    events
        .into_iter()
        .filter(|event| {
            !matches!(
                event,
                Event::RedrawCharacter(..)
                    | Event::LimbBones(..)
                    | Event::UpdateHealthBar(..)
                    | Event::AnimateSkin(..)
            )
        })
        .collect()
}

#[test]
fn a_single_player_death_fails_the_level_after_two_draws() {
    let mut world = world(vec![character(0, 1.0, true)]);
    let mut state = state(1.0);
    state.draws = [0.6, 0.25].into();
    let voice = pb2_game::positioned_sound::voice_transform(&state, 0.0, 0.0);
    let (result, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(
        events,
        vec![
            Event::SayAlways(0.0, VoiceList::Death, 2.0, (0.0, 0.0), 0.0, voice),
            Event::ShakeView(
                (0.25 * PI * 2.0).sin() * 200.0,
                (0.25 * PI * 2.0).cos() * 200.0
            ),
            Event::ClearViewInterpolation,
            Event::LastError("BAD LUCK, YOU DIED."),
        ]
    );
    assert_eq!(
        state.hint.current_hint, "Try not to kill yourself.",
        "set_hint writes current_hint"
    );
    assert!(state.draws.is_empty());
    assert_eq!(state.game_horizontal, (0.25 * PI * 2.0).sin() * 200.0);
    assert_eq!(
        state.xx,
        pb2_js_number::js_atan2(1.0, 2.0),
        "the redraw's spine angle replaces the death's xx"
    );
    assert_eq!(state.level_end_force, LevelEnd::Failed);
    assert!(state.darkness_visible);
    let dead = &world.mens[0];
    assert!(dead.dead && dead.dying);
    assert_eq!(dead.stability, -2.0);
    assert_eq!(
        (dead.hp_legs, dead.hp_arms, dead.hp_body),
        (100.0, 50.0, 100.0)
    );
    let (again, events) = run(&mut state, &mut world, 0.0);
    assert_eq!((again, events), (Some(()), Vec::new()));
}

/// A death of a character whose voice a trigger made `undefined` (case
/// 537 with a key `voices` does not own) throws where it reads the death
/// lines, before the draws, and records where.
#[test]
fn a_death_without_voice_lists_throws_at_the_death_lines() {
    for held in [
        VoiceHeld::Undefined,
        VoiceHeld::Inherited(InheritedVoice::Method),
        VoiceHeld::Inherited(InheritedVoice::Prototype),
    ] {
        let mut dying = character(0, 1.0, true);
        dying.voice_held = held;
        let mut world = world(vec![dying]);
        let mut state = state(1.0);
        state.draws = [0.6, 0.25].into();
        let (result, events) = run(&mut state, &mut world, 0.0);
        assert_eq!((result, events), (None, Vec::new()));
        assert_eq!(state.draws.len(), 2, "no line is drawn");
        assert_eq!(
            pb2_game::thrown::catch(&mut state).map(|thrown| thrown.site),
            Some(Site::DeathVoiceLines)
        );
    }
}

#[test]
fn a_shooter_changes_the_text() {
    let mut players = vec![character(0, 1.0, true)];
    players[0].lastshotby = 3.0;
    let mut world = world(players);
    let mut state = state(1.0);
    state.hints = false;
    state.draws = [0.0, 0.0].into();
    let (_, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(events.last(), Some(&Event::LastError("YOU ARE DEAD.")));
}

#[test]
fn casual_rules_hand_the_controls_to_the_nearest_teammate() {
    let mut players = vec![
        character(0, 1.0, true),
        character(1, 1.0, false),
        character(2, 1.0, false),
        character(3, 2.0, false),
    ];
    for (slot, position) in [(1, 300.0), (2, 100.0), (3, 50.0)] {
        players[slot].hea = 100.0;
        players[slot].position_horizontal = position;
    }
    players[2].voice_death_lines = 0.0;
    players[0].voice_death_lines = 0.0;
    let mut world = world(players);
    let mut state = state(4.0);
    let master_volume = state.sound_mix.master_volume;
    state.render_min_x = 5000.0;
    state.render_max_x = 6000.0;
    state.casual_mode = true;
    state.draws = [0.5].into();
    let (result, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.mp_myid, 2.0);
    assert_eq!(state.gspeed, 0.01);
    assert!(world.mens[2].isplayer && !world.mens[0].isplayer);
    assert_eq!(
        events,
        vec![
            Event::ShowNewActive,
            Event::PlaySoundFull(Sound::TeamSwitch, master_volume),
            Event::UpdateWeps,
            Event::GuiFrame(2.0, 1.0),
        ]
    );
    assert!(!state.darkness_visible);
    assert_eq!(state.level_end_force, LevelEnd::Exit);
}

#[test]
fn casual_rules_without_a_teammate_fail_the_team() {
    let mut players = vec![character(0, 1.0, true)];
    players[0].voice_death_lines = 0.0;
    let mut world = world(players);
    let mut state = state(1.0);
    state.casual_mode = true;
    state.draws = [0.5].into();
    let (_, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(
        events,
        vec![
            Event::ShakeView(PI.sin() * 200.0, PI.cos() * 200.0),
            Event::LastError("YOUR TEAM IS DEAD."),
        ]
    );
    assert_eq!(state.hint.current_hint, "Your team is dead.");
    assert_eq!(state.game_vertical, PI.cos() * 200.0);
}

/// The kill counts badges 0, 19, 1, 18, 4 and 5 through `inc_badge`:
/// badge 4 ("when you are dying", one count) is reached at the clock's
/// time and said in the chat; each count saves the game.
#[test]
fn a_sword_kill_of_an_enemy_awards_its_badges() {
    let mut players = vec![character(0, 1.0, true), character(1, 2.0, false)];
    players[0].hea = 100.0;
    players[0].stability = 0.0;
    players[0].dying = true;
    players[1].lastshotby = 0.0;
    players[1].lastshotbygun = LastShotByGun::Number(-11.0);
    players[1].char = 12.0;
    players[1].voice_death_lines = 0.0;
    players[1].real_hea = 0.0;
    let mut world = world(players);
    let mut state = state(2.0);
    state.pro_bots = true;
    state.main_timeline.level_start.badges_enabled = true;
    state.draws = [0.5].into();
    let (result, events) = run(&mut state, &mut world, 1234.0);
    assert_eq!(result, Some(()));
    assert_eq!(state.fun_eliminated, 1.0);
    let counted: Vec<Option<f64>> = [0, 19, 1, 18, 4, 5, 3]
        .iter()
        .map(|id| state.badges.badge_stat.get(*id).copied())
        .collect();
    assert_eq!(
        counted,
        [1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.0].map(Some).to_vec()
    );
    assert_eq!(state.badges.badge_reached.get(4), Some(&true));
    assert_eq!(Some(state.respawn.last_badge), Some(1234.0));
    let saves = events
        .iter()
        .filter(|event| matches!(event, Event::SaveGame))
        .count();
    assert_eq!(saves, 6);
    assert!(events.contains(&Event::PlaySoundFull(
        Sound::BadgeEarned,
        state.sound_mix.master_volume
    )));
}

#[test]
fn a_death_trigger_runs() {
    let mut players = vec![character(0, 1.0, true)];
    players[0].ondeath = UseTarget::Index(2.0);
    players[0].lastshotby = 4.0;
    players[0].voice_death_lines = 0.0;
    let mut world = world(players);
    let mut state = state(1.0);
    state.draws = [0.5].into();
    state.main_timeline_frame = pb2_game::main_timeline::FrameLabel::Gaming.frame();
    let (result, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(result, Some(()));
    assert!(events.contains(&pb2_game::contact::Event::Trigger(
        pb2_game::trigger::events::TriggerEvent::TriggerNotFound
    )));
    assert_eq!(state.trigger_player_initiator, 0.0);
    assert_eq!(state.trigger_player_killer, 4.0);
    assert!(world.mens[0].dying);
}

#[test]
fn the_multiplayer_death_report_forgets_an_old_shooter_and_sends_the_pose() {
    let mut players = vec![character(0, 1.0, true)];
    players[0].lastshotby = 3.0;
    players[0].whenlastshot = 1000.0;
    players[0].curwea = 2.0;
    let mut world = world(players);
    let mut state = state(1.0);
    state.mp_mode = true;
    state.mp_spectator = true;
    state.mp_enc_deaths = 0.0;
    state.draws = [0.5].into();
    let (_, events) = run(&mut state, &mut world, 9000.0);
    assert_eq!(state.mp_enc_deaths, 0.0);
    assert!(!events.contains(&Event::GcTime));
    state.mp_spectator = false;
    world.mens[0].dead = false;
    state.mp_real_deaths = 0.0;
    state.draws = [0.5, 0.5].into();
    let (_, events) = run(&mut state, &mut world, 9000.0);
    assert_eq!(state.mp_enc_deaths, 1.0);
    assert_eq!(state.mp_gbd, 2.0);
    assert_eq!(world.mens[0].lastshotby, -1.0);
    let pose = events
        .iter()
        .find_map(|event| match event {
            Event::AnnounceDeathPose(index, pose) => Some((*index, pose.clone())),
            _ => None,
        })
        .unwrap();
    assert_eq!(pose.0, 0.0);
    assert_eq!(pose.1[..4], [2.0, 4.0, 0.5, -2.0]);
    assert_eq!(pose.1.len(), 40);
    assert_eq!(events.last(), Some(&Event::GcTime));
}

#[test]
fn april_grenades_spawn_three_held_grenades() {
    let mut players = vec![character(0, 1.0, true)];
    players[0].ang = 0.5;
    let mut world = world(players);
    world.atoms.aio[3] = ScriptValue::Number(-1.0);
    world.chains = Chains {
        chio: vec![ScriptValue::Boolean(true); 2],
        ch_p: vec![3.0, 0.0],
        ch_c: vec![1.0, 2.0],
        chtotal: 2.0,
        ..Chains::default()
    };
    world.puls = vec![
        None,
        Some(Projectile {
            visible: false,
            attached: -1.0,
            ..Projectile::default()
        }),
    ];
    let mut state = state(1.0);
    state.april_2025 = true;
    state.draws = [0.0, 0.25, 0.5, 0.75, 0.9].into();
    let (result, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(result, Some(()));
    let sounds = events
        .iter()
        .filter(|event| matches!(event, Event::PlaySound(Sound::NadeThrow, _, _, _)))
        .count();
    assert_eq!(sounds, 3);
    assert!(state.draws.is_empty());
    assert_eq!(
        world.chains.chio[0],
        ScriptValue::Number(-1.0),
        "the reused atom drops its chain"
    );
    assert_eq!(world.chains.chio[1], ScriptValue::Boolean(true));
    assert_eq!(state.atotal, 10.0);
    let attached: Vec<f64> = world
        .puls
        .iter()
        .map(|bullet| bullet.as_ref().map_or(f64::NAN, |found| found.attached))
        .collect();
    assert_eq!(attached[..3], [3.0, 8.0, 9.0]);
    let lives: Vec<f64> = world
        .puls
        .iter()
        .take(3)
        .map(|bullet| bullet.as_ref().unwrap().life)
        .collect();
    assert_eq!(lives, [0.0, 3.0, 6.0]);
    let first = world.puls[0].as_ref().unwrap();
    assert_eq!(first.current_frame, 11.0);
    assert_eq!(first.thisis, -1.0);
    assert_eq!(first.rotation, 90.0 - (0.5 + PI) / PI * 180.0);
    assert_eq!(first.position_horizontal, 5.0);
    assert_eq!(first.ignored.len(), 1);
    assert_eq!(world.mens[0].arm_nade, ScriptValue::Number(9.0));
    assert_eq!(world.atoms.aof[9], 1002.0);
    assert_eq!(
        world.atoms.atox[9],
        (0.75 * PI * 2.0).sin() * 15.0 + world.atoms.atox[0]
    );
    assert_eq!(world.atoms.atox[3], (0.25 * PI * 2.0).sin() * 15.0);
    assert_eq!(world.atoms.aactive[3], ScriptValue::Number(1000.0));
    assert_eq!(world.atoms.aactive[1001], ScriptValue::Boolean(true));
    assert_eq!(state.pulscur, 3.0);
}

#[test]
fn nextpul_grows_the_slots_when_every_one_is_used() {
    let mut players = vec![character(0, 1.0, true)];
    players[0].voice_death_lines = 1.0;
    let mut world = world(players);
    let visible = Projectile {
        visible: true,
        attached: -1.0,
        ..Projectile::default()
    };
    world.puls = vec![
        None,
        Some(visible.clone()),
        Some(visible.clone()),
        Some(visible),
    ];
    let mut state = state(1.0);
    state.april_2025 = true;
    state.draws = [0.0, 0.0, 0.0, 0.0, 0.0].into();
    let (result, events) = run(&mut state, &mut world, 0.0);
    assert_eq!(result, Some(()));
    assert!(events.contains(&Event::DebugTrace("bullets inc")));
    assert_eq!(state.pulsmax, 6.0);
    assert_eq!(state.pulscur, 6.0);
}
