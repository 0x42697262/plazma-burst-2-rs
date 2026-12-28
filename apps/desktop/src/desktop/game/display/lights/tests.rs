//! The light map's steps: its size, the alpha changes through a clamped
//! byte array, the shadows and a lamp, and what `shadowbmp` shows.
use crate::desktop::game::display::lights::{LightMapLook, clamped_byte, made_bitmap};
use pb2_game::contact::{Event, Events};
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::lighting::{LampSprite, LightEvent, LightmapMatrix, ShadowBitmap};

/// The matrix of a light map of 20 units a pixel whose bounds start at
/// `(-100, -100)`.
const MATRIX: LightmapMatrix = LightmapMatrix {
    scale_x: 0.05,
    skew_y: 0.0,
    skew_x: 0.0,
    scale_y: 0.05,
    translate_x: 5.0,
    translate_y: 5.0,
};

/// `shadowbmp` at the light map's place and scale.
const SHOWN: ShadowBitmap = ShadowBitmap {
    smoothing: true,
    shown: true,
    visible: true,
    position_horizontal: -100.0,
    position_vertical: -100.0,
    scale_x: 20.0,
    scale_y: 20.0,
    updated: true,
};

/// The events of a load of the light map, `lamps` drawn.
fn load(lamps: Vec<LampSprite>) -> Events {
    let mut light = vec![
        LightEvent::MatrixMade(MATRIX),
        LightEvent::LightBitmapMade(10.7, 10.2),
        LightEvent::ShadowRect([-100.0, -100.0, 100.0, 200.0]),
        LightEvent::ShadowsDrawn,
        LightEvent::ShadowBitmapMade,
        LightEvent::LightMapCleared,
    ];
    light.extend(
        lamps
            .into_iter()
            .map(|sprite| LightEvent::LampDrawn(0.0, sprite)),
    );
    light.push(LightEvent::LightMapShown);
    light.push(LightEvent::ShadowBitmapShown(SHOWN));
    let mut made = vec![MapEvent::BackgroundShapesMade];
    made.extend(light.into_iter().map(MapEvent::Light));
    Events(vec![Event::LoadMap(made)])
}

/// The alpha of the shown light map's pixel.
fn alpha(look: &LightMapLook, horizontal: u32, vertical: u32) -> u8 {
    look.pixels()
        .0
        .and_then(|pixels| pixels.pixel(horizontal, vertical))
        .map_or(0, tiny_skia::PremultipliedColorU8::alpha)
}

/// A clamped byte array rounds halves to even and clamps.
#[test]
fn a_clamped_byte_rounds_halves_to_even() {
    assert_eq!(clamped_byte(38.25), 38);
    assert_eq!(clamped_byte(254.15), 254);
    assert_eq!(clamped_byte(2.5), 2);
    assert_eq!(clamped_byte(3.5), 4);
    assert_eq!(clamped_byte(-4.0), 0);
    assert_eq!(clamped_byte(300.0), 255);
    assert_eq!(clamped_byte(f64::NAN), 0);
}

/// The canvas cuts the light map's size to whole pixels.
#[test]
fn the_light_map_takes_whole_pixels() -> Result<(), String> {
    let made = made_bitmap(10.7, 3.2).ok_or("no bitmap")?;
    assert_eq!((made.width(), made.height()), (10, 3));
    assert_eq!(
        made.pixel(0, 0).map(tiny_skia::PremultipliedColorU8::alpha),
        Some(1)
    );
    Ok(())
}

/// Without lamps, a pixel without shadow ends at alpha 1 (1, then
/// `255-0.85` is 254, then `255-254`) and one in a shadow at 217 (255,
/// then 38.25 is 38, then 217).
#[test]
fn the_shadows_darken_their_rectangles() {
    let mut look = LightMapLook::default();
    look.follow(&load(Vec::new()));
    assert_eq!(alpha(&look, 7, 5), 1);
    assert_eq!(alpha(&look, 2, 5), 217);
    assert!(look.clip(0, (10.0, 10.0)).is_some());
}

/// A lamp's gradient, opaque at its center, lights the shadow there.
#[test]
fn a_lamp_lights_the_shadow_at_its_center() {
    let outline = vec![
        (-90.0, -90.0),
        (-10.0, -90.0),
        (-10.0, -10.0),
        (-90.0, -10.0),
    ];
    let sprite = LampSprite {
        center: (-50.0, -50.0),
        radius: 100.0,
        ratios: vec![0.0, 1.0],
        alphas: vec![10.0, 0.0],
        outline,
    };
    let mut look = LightMapLook::default();
    look.follow(&load(vec![sprite]));
    assert_eq!(alpha(&look, 2, 2), 0);
    assert_eq!(alpha(&look, 2, 8), 217);
}

/// A new light map leaves `shadowbmp` with the one it showed until the
/// update shows the new one.
#[test]
fn shadowbmp_keeps_the_light_map_it_shows() {
    let mut look = LightMapLook::default();
    look.follow(&load(Vec::new()));
    let (_, before) = look.pixels();
    look.follow(&Events(vec![Event::LoadMap(vec![MapEvent::Light(
        LightEvent::LightMapCleared,
    )])]));
    assert_eq!(alpha(&look, 2, 5), 217);
    look.follow(&Events(vec![Event::LoadMap(vec![MapEvent::Light(
        LightEvent::LightMapShown,
    )])]));
    let (_, after) = look.pixels();
    assert_eq!(alpha(&look, 2, 5), 217);
    assert_ne!(before, after);
}
