//! Hand-built checks of the gun loop's callees that no captured scene
//! reaches: the `ThinkNow` scripts (no captured gun has one), the
//! `looped` scripts and an untranslated frame script (pistols only), the
//! removal of a gun (no gun faded out), the `picken_by` setter with an
//! owner (the setter's closure is not recorded), and the pickup delay of
//! a dropped gun, and the timer loop (no captured map has a timer). Each expected value is the original's arithmetic
//! written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    clippy::field_reassign_with_default,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, Sound, State};
use pb2_game::frame::FrameLocals;
use pb2_game::gun_drop::IgnoredGunPick;
use pb2_game::gun_frame::{end_reached, goto_and_stop, next_frame};
use pb2_game::gun_pickup::{destroy_gun, finish_reload, ignore_gun_pick_temp_can_i, set_picken_by};
use pb2_game::gun_script::{ThinkNowScript, think_now};
use pb2_game::integration::Gun;
use pb2_game::region::{Timer, UseTarget};
use pb2_game::script_value::ScriptValue;
use pb2_game::timer_loop::update_timers;

fn gun(model: &str) -> Gun {
    Gun {
        model: model.to_owned(),
        total_frames: 30.0,
        current_frame: 5.0,
        picken_by: -1.0,
        ..Gun::default()
    }
}

/// `think_now` of `lazyrain_alien_laser_rifle` counts `fire_tim` down,
/// then refills 60 shots with a sound.
#[test]
fn think_now_refills_after_the_cooldown() {
    let mut rifle = gun("lazyrain_alien_laser_rifle");
    rifle.clip.fire_tim = 0.5;
    rifle.shots_left = 3.0;
    let mut events = Events::default();
    let mut state = pb2_game::contact::State::default();
    let sound = pb2_game::positioned_sound::positioned_transform(&state, 0.0, 0.0);
    think_now(
        ThinkNowScript::LazyrainAlienLaserRifle,
        &mut state,
        &mut rifle,
        &mut events,
        0.75,
    );
    assert_eq!(rifle.clip.fire_tim, -0.25);
    assert_eq!(rifle.shots_left, 3.0);
    think_now(
        ThinkNowScript::LazyrainAlienLaserRifle,
        &mut state,
        &mut rifle,
        &mut events,
        0.75,
    );
    assert_eq!(rifle.shots_left, 60.0);
    assert_eq!(
        events.0,
        [Event::PlaySound(Sound::Beam1RechargeB, 0.0, 0.0, sound)]
    );
    think_now(
        ThinkNowScript::GunOicw,
        &mut state,
        &mut rifle,
        &mut events,
        0.75,
    );
    assert_eq!(rifle.shots_left, 60.0);
}

/// `finish_reload` makes the gun ready at frame 2, and the `looped`
/// script of `gun_m4a1` moves its hands.
#[test]
fn finish_reload_runs_the_looped_script() {
    let mut world = World::default();
    world.guns = vec![gun("gun_m4a1")];
    let mut events = Events::default();
    let mut state = State::default();
    assert!(finish_reload(&mut state, &mut world, &mut events, 0.0).is_some());
    let reloaded = &world.guns[0];
    assert!(reloaded.ready);
    assert_eq!(reloaded.floatframe, 2.0);
    assert_eq!(reloaded.current_frame, 2.0);
    assert_eq!((reloaded.xpos1, reloaded.xpos2), (0.4, 1.0));
    world.guns = vec![gun("gun_sniper")];
    assert!(end_reached(&mut state, &mut world, &mut events, 0).is_some());
    assert_eq!(events.0, [Event::RifleStatusVisible(0.0, true)]);
}

/// Entering frame 8 of `gun_glock` runs its script: in the level, an
/// empty magazine sends it to frame 14 to reload; `nextFrame` past
/// the end wraps to frame 1; `gotoAndStop` clamps to the clip's
/// frames.
#[test]
fn frame_changes_follow_the_movie_clip() {
    let mut world = World::default();
    world.guns = vec![gun("gun_glock")];
    world.guns[0].total_frames = 30.0;
    world.guns[0].clip.curbullets = 1.0;
    world.guns[0].clip.maxbullets = 10.0;
    let mut events = Events::default();
    let mut state = State::default();
    state.main_timeline_frame = pb2_game::main_timeline::FrameLabel::Gaming.frame();
    world.guns[0].current_frame = 7.0;
    assert!(next_frame(&mut state, &mut world, &mut events, 0).is_some());
    assert_eq!(world.guns[0].clip.curbullets, 0.0);
    assert_eq!(
        (world.guns[0].current_frame, world.guns[0].floatframe),
        (14.0, 14.0)
    );
    world.guns = vec![gun("gun_pistol")];
    world.guns[0].current_frame = 30.0;
    assert!(next_frame(&mut state, &mut world, &mut events, 0).is_some());
    assert_eq!(world.guns[0].current_frame, 1.0);
    assert!(goto_and_stop(&mut state, &mut world, &mut events, 0, 40.0).is_some());
    assert_eq!(world.guns[0].current_frame, 30.0);
}

/// Frame 25 of `gun_rl`: in the level, a launcher nobody holds goes
/// back to frame 23; a held one is loaded and plays `rl_reload`.
/// Frame 14 of `gun_gl` makes the gun ready at frame 2 outside
/// multiplayer.
#[test]
fn rocket_and_grenade_launcher_scripts_run() {
    let mut world = World::default();
    world.guns = vec![gun("gun_rl")];
    world.guns[0].current_frame = 24.0;
    let mut events = Events::default();
    let mut state = State::default();
    state.main_timeline_frame = pb2_game::main_timeline::FrameLabel::Gaming.frame();
    assert!(next_frame(&mut state, &mut world, &mut events, 0).is_some());
    assert_eq!(
        (world.guns[0].current_frame, world.guns[0].floatframe),
        (23.0, 23.0)
    );
    assert_eq!((world.guns[0].xpos1, world.guns[0].xpos2), (0.6, 1.0));
    world.mens = vec![Player {
        curwea: 0.0,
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
    }];
    world.guns[0].picken_by = 0.0;
    world.guns[0].idd = 0.0;
    world.guns[0].xpos2 = 0.0;
    world.guns[0].current_frame = 24.0;
    let sound = pb2_game::positioned_sound::positioned_transform(&state, 0.0, 0.0);
    assert!(next_frame(&mut state, &mut world, &mut events, 0).is_some());
    assert_eq!(world.guns[0].current_frame, 25.0);
    assert_eq!((world.guns[0].xpos1, world.guns[0].xpos2), (0.6, 1.0));
    assert_eq!(
        events.0,
        [Event::PlaySound(Sound::RlReload, 0.0, 0.0, sound)]
    );
    world.guns = vec![gun("gun_gl")];
    world.guns[0].current_frame = 13.0;
    assert!(next_frame(&mut state, &mut world, &mut events, 0).is_some());
    assert!(world.guns[0].ready);
    assert_eq!(world.guns[0].current_frame, 2.0);
}

/// `destroy_gun` takes the gun out of use and disposes of its atoms.
#[test]
fn destroy_gun_disposes_of_its_atoms() {
    let mut world = World::default();
    world.guns = vec![Gun {
        io: true,
        b_p1: Some(0.0),
        b_p2: Some(1.0),
        ..gun("gun_pistol")
    }];
    world.guns[0].clip.visible = true;
    world.atoms.aio = vec![ScriptValue::Boolean(true); 2];
    world.atoms.ax = vec![0.0; 2];
    world.atoms.ay = vec![0.0; 2];
    world.atoms.aof = vec![0.0; 2];
    world.atom_interpolation_samples = vec![None, None];
    let mut state = State {
        owner_base_guns: 2.0,
        ..State::default()
    };
    world.atoms.aactive = vec![ScriptValue::Boolean(true); 3];
    let mut events = Events::default();
    assert!(destroy_gun(&mut state, &mut world, &mut events, 0.0).is_some());
    let removed = &world.guns[0];
    assert!(!removed.io);
    assert!(!removed.clip.visible);
    assert_eq!((removed.b_p1, removed.b_p2), (None, None));
    assert_eq!(world.atoms.aactive[2], ScriptValue::Boolean(false));
    assert_eq!(events.0.last(), Some(&Event::RemoveGunClip(0.0)));
}

/// The `picken_by` setter: a new holder with the weapon slot free owns
/// the gun; a later holder frees the slot and empties the owner's
/// hands.
#[test]
fn picken_by_moves_the_ownership() {
    let mut world = World::default();
    world.guns = vec![Gun {
        wep: 3.0,
        idd: 0.0,
        ..gun("gun_pistol")
    }];
    world.mens = vec![
        Player {
            idd: 0.0,
            hea: 100.0,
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
            idd: 1.0,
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
    ];
    let mut state = State {
        mp_myid: 5.0,
        ..State::default()
    };
    let mut events = Events::default();
    assert!(set_picken_by(&mut state, &mut world, &mut events, 0, 0.0).is_some());
    assert_eq!(world.mens[0].weapon_slots[3], Some(0.0));
    assert_eq!(world.guns[0].clip.owner, Some(0));
    world.mens[0].curwea = 0.0;
    assert!(set_picken_by(&mut state, &mut world, &mut events, 0, -1.0).is_some());
    assert_eq!(world.mens[0].weapon_slots[3], None);
    assert_eq!(world.mens[0].curwea, -1.0);
    assert_eq!(world.mens[0].wep_pause, 1.0);
    assert_eq!(world.guns[0].clip.owner, None);
    assert_eq!(world.guns[0].picken_by, -1.0);
}

/// `ignore_gun_pick_temp_can_i` refuses a gun dropped under a second
/// ago and forgets an older entry.
#[test]
fn a_dropped_gun_waits_a_second() {
    let mut state = State::default();
    state.temp_ignore_gun_pick = vec![IgnoredGunPick {
        gun: 2,
        timer: 100.0,
    }];
    assert!(!ignore_gun_pick_temp_can_i(&mut state, 2, &mut || 1099.0));
    assert_eq!(state.temp_ignore_gun_pick.len(), 1);
    assert!(ignore_gun_pick_temp_can_i(&mut state, 2, &mut || 1100.0));
    assert!(state.temp_ignore_gun_pick.is_empty());
}

/// The timer loop counts `gspeed` ticks, uses a call after the delay
/// and stops at the last; a timer with a trigger runs it: trigger 3
/// does not exist, which the runner reports.
#[test]
fn timers_count_down_their_calls() {
    let mut world = World::default();
    world.timers = vec![Some(Timer {
        enabledd: true,
        maxcalls: 1.0,
        ddelay: 1.0,
        ..Timer::default()
    })];
    let mut state = State {
        timerstotal: 1.0,
        gspeed: 0.75,
        ..State::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert!(
        update_timers(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 0.0,
            &mut locals,
        )
        .is_some()
    );
    let counted = world.timers[0].clone().unwrap_or_default();
    assert_eq!(
        (counted.ticknew, counted.maxcalls, counted.enabledd),
        (0.75, 1.0, true)
    );
    assert!(
        update_timers(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 0.0,
            &mut locals,
        )
        .is_some()
    );
    let called = world.timers[0].clone().unwrap_or_default();
    assert_eq!(
        (called.ticknew, called.maxcalls, called.enabledd),
        (0.0, 0.0, false)
    );
    assert_eq!(locals.loop_index, Some(1.0));
    world.timers = vec![Some(Timer {
        enabledd: true,
        maxcalls: -1.0,
        ddelay: 0.5,
        actions_target: UseTarget::Index(3.0),
        ..Timer::default()
    })];
    state.main_timeline_frame = pb2_game::main_timeline::FrameLabel::Gaming.frame();
    assert!(
        update_timers(
            &mut state,
            &mut world,
            &mut pb2_game::map_load::level::Level::default(),
            &mut events,
            &|| 0.0,
            &mut locals,
        )
        .is_some()
    );
    assert!(events.0.contains(&pb2_game::contact::Event::Trigger(
        pb2_game::trigger::events::TriggerEvent::TriggerNotFound
    )));
}
