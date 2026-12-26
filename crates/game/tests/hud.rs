//! Hand-built checks of the health and energy bars, which no capture
//! records: the bars are display clips. Each expected value is the
//! original's arithmetic written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built worlds compared exactly as the original computes"
)]

use pb2_game::atom::{Vehicle, World};
use pb2_game::contact::{EffectKind, Player, State, StatusEffect};
use pb2_game::frame::FrameLocals;
use pb2_game::hud::update_bars;
use pb2_game::script_value::ScriptValue;

fn player(hea: f64) -> Player {
    Player {
        hea,
        hmax: 130.0,
        incar: -1.0,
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

/// A damage over time turns the box to frame 2; the health share goes to
/// `xx` and the bar, the trailing bar shrinks by 0.01 only, and with the
/// energy bar shown `xx` ends at the energy share.
#[test]
fn bars_follow_health_and_energy() {
    let mut state = State {
        energy: 50.0,
        energy_max: 200.0,
        ..State::default()
    };
    let mut hurt = player(65.0);
    hurt.effects = vec![StatusEffect {
        kind: EffectKind::Dot,
        power: pb2_game::level_variables::VariableValue::Number(1.0),
        duration: pb2_game::level_variables::VariableValue::Number(10.0),
    }];
    let world = World {
        mens: vec![hurt],
        ..World::default()
    };
    let mut locals = FrameLocals::default();
    assert_eq!(update_bars(&mut state, &world, &mut locals), Some(()));
    let hud = &state.hud;
    assert_eq!(locals.effect_index, Some(0.0));
    assert_eq!(hud.health_frame, 2.0);
    assert_eq!(hud.health_scale, 0.5);
    assert_eq!(hud.health_trail_scale, 1.0 - 0.01);
    assert_eq!(hud.health_trail_horizontal, Some(ScriptValue::Undefined));
    assert_eq!(hud.health_text, 65.0);
    assert_eq!(hud.energy_text, 50.0);
    assert_eq!(hud.energy_scale, 0.25);
    assert_eq!(state.xx, 0.25);
}

/// The `scaleX` accessor keeps a new share only when the bar's width in
/// whole pixels changes: at render scale 2 a full bar is 400 pixels, so a
/// share 0.001 lower (0.4 pixel) keeps the old one. Without the energy
/// bar `xx` stays the health share; a vehicle's bar shows its health.
#[test]
fn small_changes_keep_the_old_width() {
    let mut state = State::default();
    state.hud.energy_visible = false;
    state.hud.health_scale = 0.5;
    state.hud.health_trail_scale = 0.4;
    let mut driver = player(64.87);
    driver.incar = 0.0;
    let world = World {
        mens: vec![driver],
        vehicles: vec![Vehicle {
            hea: 20.5,
            hmax: 41.0,
            ..Vehicle::default()
        }],
        ..World::default()
    };
    let mut locals = FrameLocals::default();
    assert_eq!(update_bars(&mut state, &world, &mut locals), Some(()));
    let share = 64.87 / 130.0;
    assert_eq!(state.xx, share);
    assert_eq!(state.hud.health_scale, 0.5);
    assert_eq!(state.hud.health_trail_scale, share);
    assert_eq!(state.hud.health_frame, 1.0);
    assert_eq!(locals.effect_index, Some(0.0));
    assert_eq!(state.hud.vehicle_scale, 0.5);
    assert_eq!(state.hud.vehicle_text, 21.0);
}

/// Without a character at `mp_myid` the original throws.
#[test]
fn a_missing_player_throws() {
    let mut state = State::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        update_bars(&mut state, &World::default(), &mut locals),
        None
    );
}
