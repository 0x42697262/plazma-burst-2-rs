//! Hand-built checks of `update_weps` (frame2.js:4953–5125): no captured
//! scene records `grenades_total` around it, and none plays the
//! multiplayer app. Each expected value is the original's arithmetic
//! written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built worlds compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, Player, State};
use pb2_game::integration::Gun;
use pb2_game::weapon_bar::update_weps;

fn grenade(holder: f64) -> Gun {
    Gun {
        model: "item_grenade".to_owned(),
        io: true,
        picken_by: holder,
        ..Gun::default()
    }
}

fn world_with(guns: Vec<Gun>) -> World {
    let mut world = World::default();
    world.mens.push(Player {
        hea: 150.0,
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
        ..Player::default()
    });
    world.guns = guns;
    world
}

/// In single player the bar counts the frag grenades the local player
/// holds, at most six, into `grenades_total` (frame2.js:5013–5027); a
/// grenade held by another character or for a vehicle is not counted.
/// The loop variables are globals: the grenade loop leaves `upd_weps_i2`
/// at `gunstotal`, and the last icon loop (5080) `upd_weps_i` at 6.
#[test]
fn single_player_recounts_the_frag_grenades() {
    let mut vehicle_grenade = grenade(0.0);
    vehicle_grenade.forcars = true;
    let mut guns: Vec<Gun> = (0..7).map(|_| grenade(0.0)).collect();
    guns.push(grenade(1.0));
    guns.push(vehicle_grenade);
    guns.push(Gun {
        model: "gun_pistol".to_owned(),
        io: true,
        ..Gun::default()
    });
    let mut world = world_with(guns);
    let mut state = State {
        plazma_game: true,
        gunstotal: 10.0,
        grenades_total: 2.0,
        ..State::default()
    };
    let mut events = Events::default();
    assert_eq!(update_weps(&mut state, &mut world, &mut events), Some(()));
    assert_eq!(state.grenades_total, 6.0);
    assert_eq!(state.upd_weps_i, 6.0);
    assert_eq!(state.upd_weps_i2, 10.0);
    assert_eq!(events.0, vec![Event::UpdateWeps]);
    assert_eq!(world.mens.first().map(|me| me.hea), Some(150.0));
}

/// In the multiplayer app the local player's health is capped at `hmax`
/// (frame2.js:5074–5075) and `grenades_total` is kept.
#[test]
fn multiplayer_app_caps_the_health() {
    let mut world = world_with(vec![grenade(0.0)]);
    let mut state = State {
        plazma_game: true,
        mp_mode: true,
        mp_app: true,
        gunstotal: 1.0,
        grenades_total: 3.0,
        ..State::default()
    };
    let mut events = Events::default();
    assert_eq!(update_weps(&mut state, &mut world, &mut events), Some(()));
    assert_eq!(state.grenades_total, 3.0);
    assert_eq!(world.mens.first().map(|me| me.hea), Some(100.0));
}

/// A missing local player throws at its `curwea` (frame2.js:4981).
#[test]
fn a_missing_local_player_throws() {
    let mut world = World::default();
    let mut state = State {
        mp_myid: 2.0,
        ..State::default()
    };
    let mut events = Events::default();
    assert_eq!(update_weps(&mut state, &mut world, &mut events), None);
}
