//! Hand-built checks of the flare loop (frame2.js:41202–41264) where the
//! captured scene, played at high quality, does not reach: the ghosts
//! hide at low quality. Each expected value is the original's arithmetic
//! written out.
#![cfg(feature = "physics")]
#![expect(
    clippy::float_cmp,
    reason = "Hand-built worlds compared exactly as the original computes"
)]

use pb2_game::atom::World;
use pb2_game::contact::{Event, Events, State};
use pb2_game::flare::{Flare, Flares, update_flares};
use pb2_game::frame::FrameLocals;
use pb2_game::map_load::level::ClipRef;

fn screen() -> State {
    State {
        game_scale: 1.0,
        screen_x: 800.0,
        screen_y: 400.0,
        hscreen_x: 400.0,
        hscreen_y: 200.0,
        ..State::default()
    }
}

/// At low quality a visible flare hides its ghosts once, and the loop
/// leaves `i` at `flarestotal` and `mc` at the last flare.
#[test]
fn low_quality_hides_the_ghosts() {
    let mut state = screen();
    let mut world = World {
        flares: Flares {
            flarestotal: 1.0,
            flare: vec![Flare {
                position_horizontal: 100.0,
                position_vertical: 100.0,
                alpha: 0.5,
                ..Flare::default()
            }],
            flare_power: vec![1.0],
        },
        ..World::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        update_flares(&mut state, &mut world, &mut events, &mut locals, 7.0),
        Some(())
    );
    let found = world.flares.flare.first().copied().unwrap_or_default();
    assert_eq!(found.alpha, 0.75);
    assert!(found.visible);
    assert!(found.ghosts.iter().all(|ghost| !ghost.visible));
    assert_eq!(locals.loop_index, Some(1.0));
    assert_eq!(state.mc, ClipRef::Flare(0));
    assert!(events.0.is_empty());
}

/// At high quality the ghosts line up with the screen's center and take
/// the frame's time stamp; a missing flare throws.
#[test]
fn high_quality_places_the_ghosts() {
    let mut state = State {
        hq: true,
        ..screen()
    };
    let mut world = World {
        flares: Flares {
            flarestotal: 2.0,
            flare: vec![Flare {
                position_horizontal: 100.0,
                position_vertical: 100.0,
                ..Flare::default()
            }],
            flare_power: vec![1.0],
        },
        ..World::default()
    };
    let mut events = Events::default();
    let mut locals = FrameLocals::default();
    assert_eq!(
        update_flares(&mut state, &mut world, &mut events, &mut locals, 7.0),
        None
    );
    let found = world.flares.flare.first().copied().unwrap_or_default();
    let reach = found.ghosts.map(|ghost| ghost.position_horizontal);
    assert_eq!(
        reach,
        [
            300.0 * 0.4,
            300.0 * 0.8,
            300.0 * 1.4,
            300.0 * 1.8,
            300.0 * 1.5
        ]
    );
    assert_eq!(events.0, vec![Event::FlareInterpolation(0.0, 7.0)]);
}
