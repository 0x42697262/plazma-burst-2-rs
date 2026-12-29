//! Hand-built checks of the frame's last blocks: the tooltip, the chat, the
//! hint, `update_gravitator_vol`, `damage_sound_logic` and the team
//! buttons. Each expected value is the original's arithmetic or text
//! written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::field_reassign_with_default,
    reason = "Hand-built states set field by field and compared exactly as the original computes"
)]

use pb2_game::atom::{Vehicle, World};
use pb2_game::chat::update_chat;
use pb2_game::contact::{Event, Events, Player, Sound, State};
use pb2_game::frame::FrameLocals;
use pb2_game::frame_close::close_frame;
use pb2_game::gravitator_sound::{LoopSound, LoopSoundAction, update_gravitator_vol};
use pb2_game::hint::update_hint;
use pb2_game::hit_sound::{damage_report, damage_sound_logic, queue_frag};
use pb2_game::integration::Gun;
use pb2_game::map_load::character::CharacterRecord;
use pb2_game::map_load::decor::DecorRecord;
use pb2_game::map_load::level::{Level, VehicleRecord};
use pb2_game::script_value::ScriptValue;
use pb2_game::tooltip::update_tooltip;

/// A resting cursor at (100, 100) with `game` at (10, 20) and scale 1,
/// and the local player 0 of team 0.
fn resting() -> (State, World, Level, FrameLocals) {
    let mut state = State::default();
    state.tooltips = true;
    state.game_scale = 1.0;
    state.game_horizontal = 10.0;
    state.game_vertical = 20.0;
    state.cursor_position = (100.0, 100.0);
    state.tooltip.lastcurx = 110.0;
    state.tooltip.lastcury = 120.0;
    state.playerstotal = 1.0;
    let world = World {
        mens: vec![Player {
            io: true,
            alpha: 1.0,
            hmax: 100.0,
            incar: -1.0,
            b_body: Some(0.0),
            hunt: -1.0,
            b_toe: Some(0.0),
            b_arm1: Some(0.0),
            b_arm2: Some(0.0),
            b_leg1: Some(0.0),
            b_leg2: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            b_brk1: Some(0.0),
            b_brk2: Some(0.0),
            ..Player::default()
        }],
        ..World::default()
    };
    let level = Level {
        characters: vec![CharacterRecord::default()],
        ..Level::default()
    };
    (state, world, level, FrameLocals::default())
}

/// Moving the cursor 10 pixels or more marks where it stopped and lets
/// the text be built again.
#[test]
fn a_moving_cursor_marks_where_it_stopped() {
    let (mut state, world, level, mut locals) = resting();
    state.tooltip.lastcurx = 0.0;
    state.tooltip.tooltip_updated = true;
    state.tooltip.rest_time = 5.0;
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        Some(())
    );
    assert_eq!(state.tooltip.lastcurx, 110.0);
    assert_eq!(state.tooltip.lastcury, 120.0);
    assert_eq!(state.tooltip.rest_time, 0.0);
    assert!(!state.tooltip.tooltip_updated);
    assert_eq!(state.tooltip.text, None);
}

/// An acid water tells its damage per second and the seconds the local
/// player has: `floor(100/2/30*10)/10`.
#[test]
fn acid_tells_its_damage() {
    let (mut state, mut world, mut level, mut locals) = resting();
    state.watertotal = 1.0;
    state.tooltip.acid_name = Some("Acid".to_owned());
    world.water.wax = vec![50.0].into();
    world.water.way = vec![50.0].into();
    world.water.waw = vec![100.0];
    world.water.wah = vec![100.0];
    world.water.wa_friction = vec![ScriptValue::Boolean(true)];
    world.water.wadamage = vec![2.0].into();
    world.atoms.ax = vec![1000.0];
    world.atoms.ay = vec![1000.0];
    level.characters[0].nickname = "Me".to_owned();
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        Some(())
    );
    let expected = "<font color='#FF0000'>Acid</font>\n60 damage per second\n\
                    <font color='#FFFF00'>1.6 seconds to die</font>\n";
    assert_eq!(state.tooltip.text.as_deref(), Some(expected));
    assert_eq!(
        state.str_value,
        Some(pb2_game::contact::StrValue::Text(expected.to_owned()))
    );
    assert!(state.tooltip.tooltip_updated);
    assert!(state.ok);
    assert_eq!(locals.second_loop_index, Some(0.0));
    assert_eq!(locals.loop_index, Some(0.0));
}

/// A harmless water whose name the level never set leaves `str`
/// `undefined`.
#[test]
fn unnamed_water_is_undefined() {
    let (mut state, mut world, level, mut locals) = resting();
    state.watertotal = 1.0;
    world.water.wax = vec![50.0].into();
    world.water.way = vec![50.0].into();
    world.water.waw = vec![100.0];
    world.water.wah = vec![100.0];
    world.water.wa_friction = vec![ScriptValue::Number(1.0)];
    world.water.wadamage = vec![0.0].into();
    world.atoms.ax = vec![1000.0];
    world.atoms.ay = vec![1000.0];
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        Some(())
    );
    assert_eq!(state.tooltip.text, None);
    assert_eq!(locals.second_loop_index, Some(0.0));
}

/// The local player under the cursor is named green as "You"; a living
/// character stops the guns from being named.
#[test]
fn the_local_player_is_you() {
    let (mut state, mut world, mut level, mut locals) = resting();
    world.atoms.ax = vec![90.0];
    world.atoms.ay = vec![80.0];
    level.characters[0].nickname = "Hero".to_owned();
    state.gunstotal = 1.0;
    world.guns = vec![Gun::default()];
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        Some(())
    );
    assert_eq!(
        state.tooltip.text.as_deref(),
        Some("Hero\n<font color='#00FF00'>You</font>")
    );
    assert!(!state.ok);
    assert_eq!(locals.loop_index, Some(1.0));
}

/// An enemy bot hunting no one is inactive and red.
#[test]
fn an_idle_enemy_bot_is_inactive() {
    let (mut state, mut world, mut level, mut locals) = resting();
    state.playerstotal = 2.0;
    world.mens.push(Player {
        io: true,
        team: 1.0,
        incar: -1.0,
        hunt: -1.0,
        alpha: 1.0,
        b_body: Some(1.0),
        b_toe: Some(0.0),
        b_arm1: Some(0.0),
        b_arm2: Some(0.0),
        b_leg1: Some(0.0),
        b_leg2: Some(0.0),
        b_head_start: Some(0.0),
        b_head_end: Some(0.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    });
    world.mens[0].alpha = 0.0;
    world.atoms.ax = vec![0.0, 90.0];
    world.atoms.ay = vec![0.0, 80.0];
    level.characters.push(CharacterRecord {
        nickname: "Grunt".to_owned(),
        ..CharacterRecord::default()
    });
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        Some(())
    );
    assert_eq!(
        state.tooltip.text.as_deref(),
        Some("Grunt\n<font color='#FF0000'>Inactive Enemy</font>")
    );
}

/// A destroyed vehicle without a driver is only "Destroyed" and its
/// name; it leaves `ok` set, so a gun near the cursor is named after.
#[test]
fn a_gun_follows_a_destroyed_vehicle() {
    let (mut state, mut world, mut level, mut locals) = resting();
    world.mens[0].alpha = 0.0;
    state.vehiclestotal = 1.0;
    world.vehicles = vec![Vehicle {
        dead: true,
        master: -1.0,
        position_horizontal: 90.0,
        position_vertical: 80.0,
        ..Vehicle::default()
    }];
    level.vehicles = vec![VehicleRecord {
        nickname: "Tank".to_owned(),
        ..VehicleRecord::default()
    }];
    let vehicle_text = {
        let mut probe = state.clone();
        assert_eq!(
            update_tooltip(&mut probe, &world, &level, &mut locals),
            Some(())
        );
        probe.tooltip.text
    };
    assert_eq!(vehicle_text.as_deref(), Some("Destroyed Tank\n"));
    state.gunstotal = 1.0;
    let mut gun = Gun {
        io: true,
        wep: 3.0,
        command: ScriptValue::Number(-1.0),
        model: "gun_rifle".to_owned(),
        position_horizontal: 95.0,
        position_vertical: 85.0,
        ..Gun::default()
    };
    gun.clip.alpha = 1.0;
    gun.clip.visible = true;
    gun.clip.upg = ScriptValue::Number(2.0);
    world.guns = vec![gun];
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        Some(())
    );
    assert_eq!(
        state.tooltip.text.as_deref(),
        Some(
            "Assault Rifle C-01r\n<font color='#AAAAAA'>Upgrade Level: 2</font>\n\
             <font color='#FFFF00'>Slot: 3</font>"
        )
    );
}

/// A gun made with no upgrade and no team (case 179): `upg!=undefined`
/// leaves the upgrade line out, and `undefined` equals neither -1 nor the
/// player's team, so the gun reads as unknown technology.
#[test]
fn a_gun_without_upgrade_or_team_names_only_its_model() {
    let (mut state, mut world, level, mut locals) = resting();
    state.gunstotal = 1.0;
    let mut gun = Gun {
        io: true,
        wep: 3.0,
        command: ScriptValue::Undefined,
        model: "gun_rifle".to_owned(),
        position_horizontal: 95.0,
        position_vertical: 85.0,
        ..Gun::default()
    };
    gun.clip.alpha = 1.0;
    gun.clip.visible = true;
    gun.clip.upg = ScriptValue::Undefined;
    world.guns = vec![gun];
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        Some(())
    );
    assert_eq!(
        state.tooltip.text.as_deref(),
        Some("Assault Rifle C-01r\n\n<font color='#FF0000'>Unknown technology</font>")
    );
}

/// A vehicle driven by a missing character throws: `None`.
#[test]
fn a_missing_driver_throws() {
    let (mut state, mut world, mut level, mut locals) = resting();
    state.vehiclestotal = 1.0;
    world.vehicles = vec![Vehicle {
        master: 5.0,
        position_horizontal: 90.0,
        position_vertical: 80.0,
        ..Vehicle::default()
    }];
    level.vehicles = vec![VehicleRecord {
        nickname: "Car".to_owned(),
        ..VehicleRecord::default()
    }];
    assert_eq!(
        update_tooltip(&mut state, &world, &level, &mut locals),
        None
    );
    assert_eq!(locals.loop_index, Some(5.0));
}

/// A shown line below the top makes every line rise; a line out of time
/// fades by `max(0.01, 0.05*GSPEED2)` and hides at 0.
#[test]
fn chat_lines_rise_and_fade() {
    let mut state = State::default();
    state.gspeed2 = 1.0;
    let mut locals = FrameLocals::default();
    state.chat.lines[0].visible = true;
    state.chat.lines[0].position_vertical = 5.0;
    state.chat.lines[0].timer = 10.0;
    state.chat.lines[0].alpha = 0.5;
    state.chat.lines[1].visible = true;
    state.chat.lines[1].position_vertical = -30.0;
    state.chat.lines[1].alpha = 0.04;
    assert_eq!(update_chat(&mut state, &mut locals), Some(()));
    assert!(state.ok);
    assert_eq!(state.chat.chat_i, 11.0);
    assert_eq!(state.chat.lines[0].timer, 9.0);
    assert_eq!(state.chat.lines[0].alpha, 0.5 + 0.05);
    assert_eq!(state.chat.lines[0].position_vertical, 4.0);
    assert_eq!(state.chat.lines[1].alpha, 0.0);
    assert!(!state.chat.lines[1].visible);
    assert_eq!(state.chat.lines[2].position_vertical, -1.0);
    assert_eq!(locals.chat_target_alpha, Some(0.0));
}

/// With a short chat, timers run four times faster and a line above the
/// top fades out though in time.
#[test]
fn a_short_chat_runs_faster() {
    let mut state = State::default();
    state.gspeed2 = 0.5;
    state.chat.display_chat = 1.0;
    let mut locals = FrameLocals::default();
    state.chat.lines[3].visible = true;
    state.chat.lines[3].position_vertical = -28.0;
    state.chat.lines[3].timer = 100.0;
    state.chat.lines[3].alpha = 1.0;
    assert_eq!(update_chat(&mut state, &mut locals), Some(()));
    assert!(!state.ok);
    assert_eq!(state.chat.lines[3].timer, 98.0);
    assert_eq!(state.chat.lines[3].alpha, 0.975);
    assert_eq!(state.chat.lines[3].position_vertical, -28.0);
}

/// A new hint fades the bar out, swaps the text, then fades it in with a
/// sound; the level start's `alpha` of `true` reads as 1.
#[test]
fn a_new_hint_swaps_the_text() {
    let mut state = State::default();
    let mut events = Events::default();
    state.hint.visible = true;
    state.hint.alpha = ScriptValue::Boolean(true);
    state.hint.current_hint = "Jump".to_owned();
    assert!(update_hint(&mut state, &mut events).is_some());
    assert_eq!(state.hint.alpha, ScriptValue::Number(1.0 - 0.1));
    assert_eq!(
        events.0,
        vec![Event::PlaySoundFull(
            Sound::HintDisappear,
            state.sound_mix.master_volume
        )]
    );
    assert_eq!(state.hint.pitimer, 0.1);
    assert_eq!(state.hint.text_alpha, 0.8);
    state.hint.visible = false;
    assert!(update_hint(&mut state, &mut events).is_some());
    assert_eq!(state.hint.shown_hint, "Jump");
    assert_eq!(state.hint.text.as_deref(), Some("Jump"));
    assert!(update_hint(&mut state, &mut events).is_some());
    assert!(state.hint.visible);
    assert_eq!(state.hint.alpha, ScriptValue::Number(0.0));
    assert_eq!(
        events.0.last(),
        Some(&Event::PlaySoundFull(
            Sound::HintAppear,
            state.sound_mix.master_volume
        ))
    );
}

/// Two decorations' loudness sums into the ears and is darkened; an
/// enemy hunting the local player raises the music by 4% of its volume.
#[test]
fn gravitators_and_music_mix() {
    let mut state = State::default();
    state.main_timeline_frame = 18.0;
    state.game_scale = 1.0;
    state.dist_to_face = 600.0;
    state.darkness_alpha = 0.25;
    state.playerstotal = 2.0;
    state.sound_mix.no_wind = true;
    let world = World {
        mens: vec![
            Player {
                hunt: -1.0,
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
            },
            Player {
                io: true,
                team: 1.0,
                hunt: 0.0,
                position_horizontal: 1000.0,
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
            },
        ],
        ..World::default()
    };
    let mut level = Level {
        decors: vec![DecorRecord {
            position_horizontal: 700.0,
            position_vertical: 200.0,
            ..DecorRecord::default()
        }],
        gravitator_decors: vec![0],
        ..Level::default()
    };
    let mut events = Events::default();
    assert_eq!(
        update_gravitator_vol(&mut state, &world, &mut level, &mut events, &mut || 7.0),
        Some(())
    );
    let left = 600.0 / pb2_game::explosion::dist3_dm(0.0, 0.0, 600.0);
    let right = 600.0 / pb2_game::explosion::dist3_dm(600.0, 0.0, 600.0);
    assert_eq!(state.sound_mix.smod, Some(left));
    assert_eq!(state.xx, (right * 0.5) * (0.75 * 0.5));
    assert_eq!(state.xx2, (left * 0.5) * (0.75 * 0.5));
    assert_eq!(state.yy, 0.0);
    assert!(state.ok);
    assert!(!state.ok2);
    assert_eq!(state.loop_index, 2.0);
    assert_eq!(level.music_colddown, 0.0);
    assert_eq!(level.cur_music_volume, 0.5 * 0.04);
    assert_eq!(state.sound_mix.wind_base, 0.0);
    assert_eq!(state.sound_mix.mus_transform.volume, 1.0);
    assert!(matches!(
        events.0.first(),
        Some(Event::LoopSound(
            LoopSound::Gravitator,
            LoopSoundAction::Mix(transform)
        )) if transform.left_to_left == state.xx && transform.volume == 0.0
    ));
}

/// Muted, nothing is mixed.
#[test]
fn mute_mixes_nothing() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.xx = 3.0;
    let mut events = Events::default();
    let mut level = Level::default();
    assert_eq!(
        update_gravitator_vol(
            &mut state,
            &World::default(),
            &mut level,
            &mut events,
            &mut || 0.0
        ),
        Some(())
    );
    assert_eq!(state.xx, 3.0);
    assert!(events.0.is_empty());
}

/// With hit sounds on, the frame's damage picks the sound and a queued
/// frag plays half a second later, then waits 15 ticks.
#[test]
fn hit_sounds_play_by_damage() {
    let mut state = State::default();
    state.hit_sound.hit_sounds = 1.0;
    damage_report(&mut state, 30.0);
    damage_report(&mut state, 30.0);
    queue_frag(&mut state, 4.0);
    queue_frag(&mut state, 4.0);
    assert_eq!(state.hit_sound.hit_frags, vec![4.0]);
    let mut events = Events::default();
    assert!(damage_sound_logic(&mut state, &mut events, 1.0).is_some());
    assert_eq!(
        events.0,
        vec![
            Event::PlaySoundFullLater(Sound::HitFrag, 500.0),
            Event::PlaySoundFull(Sound::HitDamage2, state.sound_mix.master_volume),
        ]
    );
    assert_eq!(state.hit_sound.hit_frame_damage, 0.0);
    assert_eq!(state.hit_sound.hit_frags_timer, 15.0);
    assert!(damage_sound_logic(&mut state, &mut events, 1.0).is_some());
    assert_eq!(state.hit_sound.hit_frags_timer, 14.0);
}

/// Hit sounds off: reports add nothing.
#[test]
fn hit_sounds_off() {
    let mut state = State::default();
    damage_report(&mut state, 30.0);
    queue_frag(&mut state, 1.0);
    assert_eq!(state.hit_sound.hit_frame_damage, 0.0);
    assert!(state.hit_sound.hit_frags.is_empty());
}

/// The frame's close shows the team buttons once in single player and
/// keeps the multiplayer timer.
#[test]
fn the_close_shows_the_team_buttons_once() {
    let mut state = State::default();
    state.sound_mix.nonmute = false;
    state.mp_mode = true;
    state.debug_mode = true;
    let mut events = Events::default();
    let mut level = Level::default();
    let world = World::default();
    assert_eq!(
        close_frame(&mut state, &world, &mut level, &mut events, &mut || 42.0),
        Some(())
    );
    assert_eq!(state.frame_close.gtlt, 42.0);
    assert_eq!(state.frame_close.team_buttons_shown, Some(true));
    assert_eq!(
        events.0,
        vec![
            Event::PlaceDebugScreen(0.0, 0.0),
            Event::ShowTeamButtons(true)
        ]
    );
    state.frame_close.has_coop_timer = true;
    assert_eq!(
        close_frame(&mut state, &world, &mut level, &mut events, &mut || 43.0),
        None
    );
}
