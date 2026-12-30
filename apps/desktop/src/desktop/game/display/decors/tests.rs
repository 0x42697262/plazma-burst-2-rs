//! The decorations as the page assembles them: their layers and order,
//! the sprites of their frame logic, `on_move`, the animation and the
//! occlusion test.
use crate::desktop::game::display::decors::{
    DecorLook, DecorParts, FrontChild, GameChild, SpriteKind,
};
use pb2_game::contact::{Event, Events};
use pb2_game::level_variables::VariableValue;
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::map_load::decor::{DecorPlacement, DecorRecord};
use pb2_game::map_load::events::MapEvent;
use pb2_game::page::Game;
use pb2_game::trigger::events::TriggerEvent;

/// A placement at `(horizontal, vertical)` turned by `rotation`.
fn placement(horizontal: f64, vertical: f64, rotation: VariableValue) -> DecorPlacement {
    DecorPlacement {
        position_horizontal: horizontal,
        position_vertical: vertical,
        rotation,
        scale_x: 1.0,
        scale_y: 1.0,
    }
}

/// A decoration made at `depth` and sent to `label`, as the loader does.
fn made(index: f64, depth: f64, label: &str, at: &DecorPlacement) -> Vec<MapEvent> {
    vec![
        MapEvent::DecorMade { index, depth },
        MapEvent::DecorFrame {
            index,
            label: label.to_owned(),
            placement: at.clone(),
        },
    ]
}

/// A level start that loads `steps`.
fn level(steps: Vec<MapEvent>) -> Events {
    Events(vec![
        Event::Screen(ScreenEvent::CreateGameHud),
        Event::LoadMap(steps),
    ])
}

/// A decoration of depth 0 goes to the bottom of `game`, one of depth 1
/// to its top, one of depth 2 to `graphics_3d_front` before the loader's
/// later children; a level start empties them.
#[test]
fn decorations_take_their_layers_in_order() {
    let still = placement(0.0, 0.0, VariableValue::Number(0.0));
    let mut steps = Vec::new();
    for (index, depth) in [(0.0, 0.0), (1.0, 1.0), (2.0, 0.0), (3.0, 1.0), (4.0, 2.0)] {
        steps.extend(made(index, depth, "stone", &still));
    }
    let mut look = DecorLook::default();
    look.follow(&level(steps));
    assert_eq!(look.game_layer, [2, 0, 1, 3].map(GameChild::Decor).to_vec());
    assert_eq!(
        look.front_layer,
        vec![FrontChild::Decor(4), FrontChild::LoadEnd]
    );
    look.follow(&level(Vec::new()));
    assert!(look.game_layer.is_empty());
    assert_eq!(look.front_layer, vec![FrontChild::LoadEnd]);
}

/// The rays of `antigravity` are placed by `on_move` from the
/// decoration's place and turn: their offset (-0.15, -9.35) turned by
/// 90 degrees; a frame change removes them, and the rays of a frame
/// changed after the level loaded go to the top of `graphics_3d_front`.
#[test]
fn the_rays_follow_their_decoration() {
    let turned = placement(100.0, 50.0, VariableValue::Number(90.0));
    let mut look = DecorLook::default();
    look.follow(&level(made(0.0, 1.0, "antigravity", &turned)));
    let rays = look.sprites.first().cloned().flatten();
    let place = rays
        .as_ref()
        .map(|sprite| (sprite.kind, sprite.horizontal, sprite.vertical));
    assert!(
        place.is_some_and(|(kind, horizontal, vertical)| kind == SpriteKind::Rays
            && (horizontal - 109.35).abs() < 1e-9
            && (vertical - 49.85).abs() < 1e-9),
        "{place:?}"
    );
    assert_eq!(
        look.front_layer,
        vec![FrontChild::Sprite(0), FrontChild::LoadEnd]
    );
    look.follow(&Events(vec![Event::Trigger(TriggerEvent::DecorFrame(
        0.0,
        "teleport".to_owned(),
        turned,
    ))]));
    assert_eq!(look.sprites.first(), Some(&None));
    assert_eq!(
        look.front_layer,
        vec![FrontChild::LoadEnd, FrontChild::Sprite(1)]
    );
    assert_eq!(
        look.sprites
            .get(1)
            .cloned()
            .flatten()
            .map(|sprite| sprite.kind),
        Some(SpriteKind::Rays2)
    );
}

/// A turn that is a text joins the glow's added turn as a text, as `+`
/// does: `"45"` and 180 make `"45180"`.
#[test]
fn a_text_turn_joins_the_glows_turn() {
    let texted = placement(0.0, 0.0, VariableValue::Text("45".to_owned()));
    let mut look = DecorLook::default();
    look.follow(&level(made(0.0, 1.0, "ray_right", &texted)));
    assert_eq!(
        look.sprites
            .first()
            .cloned()
            .flatten()
            .map(|sprite| sprite.rotation),
        Some(VariableValue::Text("45180".to_owned()))
    );
}

/// The animation advances the rays by twice `gspeed` a tick, looping
/// from frame 21 back to 16, and only while the decoration is visible
/// and the game runs; a decoration whose last occlusion test failed
/// keeps its sprites' frames.
#[test]
fn the_rays_animate_and_loop() {
    let still = placement(0.0, 0.0, VariableValue::Number(0.0));
    let mut look = DecorLook::default();
    look.follow(&level(made(0.0, 1.0, "antigravity", &still)));
    let mut game = Game::default();
    game.level.decors = vec![DecorRecord {
        visible: true,
        ..DecorRecord::default()
    }];
    game.state.gspeed = 1.5;
    game.state.system_non_stop = true;
    let frame = |look: &DecorLook| {
        look.sprites
            .first()
            .cloned()
            .flatten()
            .map(|sprite| sprite.current_frame)
    };
    for _ in 0..7 {
        look.animate(&game);
    }
    assert_eq!(frame(&look), Some(16.0));
    look.animate(&game);
    assert_eq!(frame(&look), Some(19.0));
    look.record_occlusion(&[(0, false)]);
    look.animate(&game);
    assert_eq!(frame(&look), Some(19.0));
    game.state.system_non_stop = false;
    look.record_occlusion(&[(0, true)]);
    look.animate(&game);
    assert_eq!(frame(&look), Some(19.0));
}

/// The occlusion test: a decoration whose 30 by 30 bitmap reaches the
/// screen draws; one farther than that does not; a turn doubles the
/// radius.
#[test]
fn the_occlusion_test_widens_the_screen() {
    let mut look = DecorLook::default();
    let still = placement(0.0, 0.0, VariableValue::Number(0.0));
    let mut steps = made(0.0, 1.0, "", &still);
    steps.extend(made(1.0, 1.0, "", &still));
    steps.extend(made(2.0, 1.0, "", &still));
    look.follow(&level(steps));
    let mut game = Game::default();
    game.state.screen_max_x = 800.0;
    game.state.screen_max_y = 400.0;
    let record = |horizontal: f64, rotation: f64| DecorRecord {
        position_horizontal: horizontal,
        position_vertical: 100.0,
        rotation: VariableValue::Number(rotation),
        scale_x: VariableValue::Number(1.0),
        scale_y: VariableValue::Number(1.0),
        visible: true,
        alpha: 1.0,
        ..DecorRecord::default()
    };
    game.level.decors = vec![record(840.0, 0.0), record(850.0, 0.0), record(850.0, 5.0)];
    let clips = look.clips(&game, (&DecorParts::default(), &|_| None), 0.0);
    let results: Vec<Option<(usize, bool)>> =
        clips.game_layer.iter().map(|clip| clip.occlusion).collect();
    assert_eq!(
        results,
        vec![Some((0, true)), Some((1, false)), Some((2, true))]
    );
}

/// The occlusion radius is kept from the first test a drawing reached:
/// a decoration whose bitmap moves out of reach still draws with the
/// radius of its first test, until case 34 (`forget_occlusion`) or a
/// frame change clears it; a test the drawing did not reach keeps
/// nothing.
#[test]
fn the_occlusion_radius_is_kept_until_forgotten() {
    let mut look = DecorLook::default();
    let still = placement(0.0, 0.0, VariableValue::Number(0.0));
    look.follow(&level(made(0.0, 1.0, "", &still)));
    let mut game = Game::default();
    game.state.screen_max_x = 800.0;
    game.state.screen_max_y = 400.0;
    let record = |bitmap_horizontal: f64| DecorRecord {
        position_horizontal: 850.0,
        position_vertical: 100.0,
        rotation: VariableValue::Number(0.0),
        scale_x: VariableValue::Number(1.0),
        scale_y: VariableValue::Number(1.0),
        bitmap_horizontal,
        visible: true,
        alpha: 1.0,
        ..DecorRecord::default()
    };
    let test = |look: &DecorLook, game: &Game, reached: bool| {
        let clips = look.clips(game, (&DecorParts::default(), &|_| None), 0.0);
        let result = clips.game_layer.first().and_then(|clip| clip.occlusion);
        if let (true, Some(found)) = (reached, result) {
            look.record_occlusion(&[found]);
        }
        result
    };
    game.level.decors = vec![record(-60.0)];
    assert_eq!(test(&look, &game, false), Some((0, true)));
    game.level.decors = vec![record(0.0)];
    assert_eq!(test(&look, &game, true), Some((0, false)));
    game.level.decors = vec![record(-60.0)];
    assert_eq!(test(&look, &game, true), Some((0, false)));
    look.follow(&Events(vec![Event::Trigger(TriggerEvent::DecorShapes(
        0.0,
    ))]));
    assert_eq!(test(&look, &game, true), Some((0, true)));
    game.level.decors = vec![record(0.0)];
    assert_eq!(test(&look, &game, true), Some((0, true)));
    look.follow(&Events(vec![Event::Trigger(TriggerEvent::DecorFrame(
        0.0,
        String::from("stone"),
        still,
    ))]));
    assert_eq!(test(&look, &game, true), Some((0, false)));
}

/// `ship_noir` adds a falkok ship at the top of `game` with its three
/// rays; the ship flies with its counter, and once the game exploded it
/// the explosion shows, the ship hides and its rays go.
#[test]
fn the_ship_flies_and_explodes() {
    let still = placement(100.0, 50.0, VariableValue::Number(0.0));
    let mut look = DecorLook::default();
    look.follow(&level(made(0.0, 1.0, "ship_noir", &still)));
    assert_eq!(
        look.game_layer,
        vec![GameChild::Decor(0), GameChild::Ship(0)]
    );
    let rays = look.sprites.iter().flatten().count();
    assert_eq!(rays, 3);
    let mut game = Game::default();
    game.level.decors = vec![DecorRecord {
        label: "ship_noir".to_owned(),
        position_horizontal: 100.0,
        position_vertical: 50.0,
        scale_x: VariableValue::Number(1.0),
        scale_y: VariableValue::Number(1.0),
        visible: true,
        listening: true,
        ship_sprites: Some([Some(47.0), Some(47.0)]),
        ship_exploded: Some(false),
        ..DecorRecord::default()
    }];
    game.state.system_non_stop = true;
    look.animate(&game);
    let flown = look
        .ships
        .get(&0)
        .map(|ship| ship.placement.position_horizontal);
    let morph = (47.0 - 1.5 - 35.0) / (59.0 - 35.0);
    let expected = 100.0 + -5.95 * morph + -145.85 * (1.0 - morph);
    assert!(
        flown.is_some_and(|place| (place - expected).abs() < 1e-9),
        "{flown:?}"
    );
    if let Some(record) = game.level.decors.first_mut() {
        record.ship_exploded = Some(true);
        record.ship_sprites = Some([Some(60.0), Some(60.0)]);
    }
    look.animate(&game);
    let ship = look.ships.get(&0).cloned();
    assert!(
        ship.as_ref()
            .is_some_and(|found| !found.visible && found.explosion_visible)
    );
    assert_eq!(ship.map(|found| found.explosion_frame), Some(60.0));
    assert_eq!(look.sprites.iter().flatten().count(), 0);
}

/// A decoration a trigger interpolates takes two samples and is drawn
/// between them at the drawing's moment, its turn from the samples'
/// sines and cosines; a third sample pushes the oldest out.
#[test]
fn an_interpolated_decoration_is_drawn_between_its_samples() {
    let still = placement(0.0, 0.0, VariableValue::Number(0.0));
    let mut look = DecorLook::default();
    look.follow(&level(made(0.0, 1.0, "stone", &still)));
    for (time, place, rotation) in [
        (1000.0, (0.0, 0.0), 0.0),
        (1050.0, (10.0, 20.0), 90.0),
        (1100.0, (20.0, 40.0), 90.0),
    ] {
        look.follow(&Events(vec![Event::DecorInterpolation(
            time,
            vec![(0.0, place, rotation)],
        )]));
    }
    let mut game = Game::default();
    game.state.unlimited_screen_refresh_rate = true;
    game.state.system_non_stop = true;
    game.state.screen_max_x = 800.0;
    game.state.screen_max_y = 400.0;
    game.level.decors = vec![DecorRecord {
        position_horizontal: 20.0,
        position_vertical: 40.0,
        rotation: VariableValue::Number(5.0),
        scale_x: VariableValue::Number(1.0),
        scale_y: VariableValue::Number(1.0),
        visible: true,
        alpha: 1.0,
        ..DecorRecord::default()
    }];
    let clips = look.clips(&game, (&DecorParts::default(), &|_| None), 1125.0);
    let drawn = clips
        .game_layer
        .first()
        .map(|clip| (clip.horizontal, clip.vertical, clip.rotation));
    assert!(
        drawn.is_some_and(
            |(horizontal, vertical, rotation)| (horizontal - 15.0).abs() < 1e-9
                && (vertical - 30.0).abs() < 1e-9
                && (rotation - 90.0).abs() < 1e-9
        ),
        "{drawn:?}"
    );
}
