use crate::desktop::{Assets, BladeButton, HEIGHT, SCENE_ERROR, START, Scene, WIDTH, spawn};
use pb2_preview::preview::Cache;
use pb2_sim::{Milliseconds, MovementInput, MovementKey};
use std::path::Path;
use tiny_skia::Pixmap;

#[test]
fn blade_taps_survive_one_update_and_holds_end_on_release() {
    let mut button = BladeButton::default();
    button.set(true);
    button.set(false);
    assert!(button.sample());
    assert!(!button.sample());
    button.set(true);
    assert!(button.sample());
    assert!(button.sample());
    button.set(false);
    assert!(!button.sample());
}

#[test]
#[ignore = "requires local flash_export assets and ffmpeg"]
fn original_assets_follow_live_controls() -> Result<(), String> {
    const DELTA: Milliseconds = Milliseconds(16);
    const CROSSING: usize = 1000;
    const CONTACT: f64 = 11.;
    const RUN: usize = 40;
    const LAND: usize = 90;
    let directory = std::env::var_os("PB2_ASSETS").ok_or(SCENE_ERROR)?;
    let player = spawn()?;
    let mut scene = Scene {
        stage: crate::desktop::stage::Stage::demo()?,
        assets: Assets::load(Path::new(&directory))?,
        audio: None,
        player: player.clone(),
        view: crate::desktop::View::new(&player),
        controls: MovementInput::default(),
        blade: BladeButton::default(),
        cursor: None,
        frame: Pixmap::new(WIDTH, HEIGHT).ok_or(SCENE_ERROR)?,
        cache: Cache::default(),
    };
    let update = |scene: &mut Scene| {
        scene.step(
            Milliseconds(scene.view.time.0.saturating_add(DELTA.0)),
            DELTA,
        )
    };
    scene.draw()?;
    let idle = scene.frame.clone();
    scene.controls.set(MovementKey::Right, true);
    for _tick in 0..RUN {
        update(&mut scene)?;
    }
    scene.draw()?;
    assert!(scene.player.position().0 > START.0);
    assert!(scene.frame.data() != idle.data());
    scene.controls.set(MovementKey::Jump, true);
    update(&mut scene)?;
    scene.controls = MovementInput::default();
    update(&mut scene)?;
    assert!(!scene.player.is_standing());
    assert!(scene.player.position().1 < START.1);
    scene.draw()?;
    let charge = scene.player.blades().0;
    scene.blade.set(true);
    update(&mut scene)?;
    scene.blade.set(false);
    assert!(scene.player.blades().0 < charge);
    for _tick in 0..LAND {
        update(&mut scene)?;
    }
    assert!(scene.player.position().0 > START.0);
    assert!(scene.player.is_standing());
    scene.controls.set(MovementKey::Crouch, true);
    update(&mut scene)?;
    assert!(scene.player.sit() > 0.);
    scene.cursor = Some(pb2_sim::Offset {
        horizontal: 0.,
        vertical: 0.,
    });
    update(&mut scene)?;
    assert!(scene.player.side() < 0.);
    scene.draw()?;
    let left = scene.frame.clone();
    scene.cursor = Some(pb2_sim::Offset {
        horizontal: f64::from(WIDTH),
        vertical: 0.,
    });
    update(&mut scene)?;
    assert!(scene.player.side() > 0.);
    scene.draw()?;
    assert!(scene.frame.data() != left.data());
    scene.toggle_physics();
    scene.controls = MovementInput::default();
    for expected in [false, true, false, true] {
        update(&mut scene)?;
        assert_eq!(scene.player.records_atoms(), expected);
        scene.draw()?;
    }
    assert!(scene.view.points.ready());
    scene.reset();
    assert_eq!(scene.player.physics(), pb2_sim::PhysicsQuality::Lite);
    assert!(!scene.view.points.ready());
    for _mode in 0..2 {
        scene.cursor = None;
        for (key, edge) in [
            (
                MovementKey::Right,
                crate::desktop::RIGHT_WALL.left - CONTACT,
            ),
            (MovementKey::Left, crate::desktop::LEFT_WALL.width + CONTACT),
        ] {
            scene.controls = MovementInput::default();
            scene.controls.set(key, true);
            for _tick in 0..CROSSING {
                update(&mut scene)?;
            }
            let current = scene.player.position().0;
            update(&mut scene)?;
            let next = scene.player.position().0;
            assert!(current.to_bits() == edge.to_bits() || next.to_bits() == edge.to_bits());
            for position in [current, next] {
                assert!((position - edge).abs() < 1.);
            }
            scene.draw()?;
        }
        scene.toggle_physics();
    }
    scene.draw()?;
    Ok(())
}
