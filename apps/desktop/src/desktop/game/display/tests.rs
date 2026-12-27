//! The canvas's transforms, opacity and blend modes as a clip sets them,
//! the frame a part's clip draws, and a texture drawn through the list.
use crate::desktop::game::display::sheet::{Frame, Part, SHEET_RESOLUTION, part_of_files};
use crate::desktop::game::display::{
    Blending, Clip, Context, DrawImage, Matrix, enter, render_recursively,
};
use tiny_skia::{BlendMode, Color, Pixmap};

/// Whether two matrices agree to rounding.
fn close(left: Matrix, right: Matrix) -> bool {
    let pairs = [
        (left.scale_x, right.scale_x),
        (left.skew_y, right.skew_y),
        (left.skew_x, right.skew_x),
        (left.scale_y, right.scale_y),
        (left.translate_x, right.translate_x),
        (left.translate_y, right.translate_y),
    ];
    pairs.iter().all(|(one, other)| (one - other).abs() < 1e-12)
}

/// A clip moves, then turns, then scales: a point of the clip at
/// `(1, 0)` with a turn of 90 degrees and a scale of 2 lands 2 below
/// the clip's position.
#[test]
fn a_clip_moves_then_turns_then_scales() {
    let clip = Clip {
        horizontal: 10.0,
        vertical: 20.0,
        rotation: 90.0,
        scale_x: 2.0,
        scale_y: 3.0,
        ..Clip::default()
    };
    let inside = enter(Context::default(), &clip);
    let matrix = inside.matrix;
    let point = (
        matrix.scale_x + matrix.translate_x,
        matrix.skew_y + matrix.translate_y,
    );
    assert!((point.0 - 10.0).abs() < 1e-12, "{point:?}");
    assert!((point.1 - 22.0).abs() < 1e-12, "{point:?}");
    let expected = Matrix::IDENTITY
        .translate(10.0, 20.0)
        .rotate(core::f64::consts::FRAC_PI_2)
        .scale(2.0, 3.0);
    assert!(close(matrix, expected));
}

/// A clip that asks for a rounded position moves by the rounded one,
/// halves up.
#[test]
fn a_rounded_position_rounds_halves_up() {
    let clip = Clip {
        horizontal: 2.5,
        vertical: -2.5,
        round_position: true,
        ..Clip::default()
    };
    let matrix = enter(Context::default(), &clip).matrix;
    assert_eq!(
        (matrix.translate_x.to_bits(), matrix.translate_y.to_bits()),
        (3.0_f64.to_bits(), (-2.0_f64).to_bits())
    );
}

/// # Quirk
/// The opacity below 1 replaces the parent's; 1 keeps it. A blend mode
/// other than normal replaces the parent's; normal keeps it.
#[test]
fn opacity_replaces_the_parents() {
    let parent = Clip {
        alpha: 0.2,
        blending: Blending::Screen,
        ..Clip::default()
    };
    let outer = enter(Context::default(), &parent);
    let half = enter(
        outer,
        &Clip {
            alpha: 0.5,
            ..Clip::default()
        },
    );
    assert!(half.alpha.to_bits() == 0.5_f64.to_bits());
    assert_eq!(half.blending, Blending::Screen);
    let whole = enter(outer, &Clip::default());
    assert!(whole.alpha.to_bits() == 0.2_f64.to_bits());
    let added = enter(
        outer,
        &Clip {
            blending: Blending::Additive,
            ..Clip::default()
        },
    );
    assert_eq!(added.blending.blend_mode(), BlendMode::Plus);
    let modes = [
        (Blending::Normal, BlendMode::SourceOver),
        (Blending::Additive, BlendMode::Plus),
        (Blending::Multiply, BlendMode::Multiply),
        (Blending::Overlay, BlendMode::Overlay),
        (Blending::Screen, BlendMode::Screen),
    ];
    for (blending, mode) in modes {
        assert_eq!(blending.blend_mode(), mode);
    }
}

/// A part's clip draws `frames[currentFrame-1]` at minus its
/// registration point, at its resolution over the part's; a frame of no
/// size draws nothing; a frame past the last does not exist.
#[test]
fn a_part_draws_the_frame_before_current_frame() {
    let part = Part {
        frames: vec![
            Frame {
                texture: 3,
                left: 10.0,
                top: 20.0,
                width: 30.0,
                height: 40.0,
                registration_x: 5.0,
                registration_y: 6.0,
            },
            Frame {
                texture: 3,
                left: 0.0,
                top: 0.0,
                width: 0.0,
                height: 40.0,
                registration_x: 0.0,
                registration_y: 0.0,
            },
        ],
        scale: SHEET_RESOLUTION,
    };
    assert_eq!(
        part.frame_graphics(1.0, 1.0),
        Some(vec![DrawImage {
            texture: 3,
            source: (10.0, 20.0, 30.0, 40.0),
            destination: (-2.5, -3.0, 15.0, 20.0),
        }])
    );
    assert_eq!(part.frame_graphics(2.0, 1.0), Some(Vec::new()));
    assert_eq!(part.frame_graphics(3.0, 1.0), None);
    assert_eq!(part.frame_graphics(0.0, 1.0), None);
}

/// A part of separate files: each frame is its whole drawable, the
/// textures in order.
#[test]
fn a_part_of_files_has_a_frame_a_file() -> Result<(), String> {
    let drawables = vec![
        Pixmap::new(4, 2).ok_or("pixmap")?,
        Pixmap::new(6, 8).ok_or("pixmap")?,
    ];
    let part = part_of_files(&drawables, 7);
    assert_eq!(part.frames.len(), 2);
    let second = part.frames.get(1).ok_or("second frame")?;
    assert_eq!(second.texture, 8);
    assert!(
        second.width.to_bits() == 6.0_f64.to_bits() && second.height.to_bits() == 8.0_f64.to_bits()
    );
    Ok(())
}

/// A texture drawn through a clip at the drawable resolution lands one
/// to one; a hidden clip and a clip of opacity 0 draw nothing.
#[test]
fn a_texture_lands_where_the_clip_puts_it() -> Result<(), String> {
    let mut texture = Pixmap::new(2, 2).ok_or("pixmap")?;
    texture.fill(Color::from_rgba8(200, 100, 50, 255));
    let textures = vec![Some(texture)];
    let picture = Clip {
        horizontal: 1.0,
        vertical: 1.0,
        graphics: Some(vec![DrawImage {
            texture: 0,
            source: (0.0, 0.0, 2.0, 2.0),
            destination: (0.0, 0.0, 2.0, 2.0),
        }]),
        ..Clip::default()
    };
    let mut canvas = Pixmap::new(4, 4).ok_or("pixmap")?;
    render_recursively(&picture, Context::default(), &mut canvas, &textures);
    let at = |canvas: &Pixmap, column: u32, row: u32| {
        canvas
            .pixel(column, row)
            .map(|pixel| (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()))
    };
    assert_eq!(at(&canvas, 1, 1), Some((200, 100, 50, 255)));
    assert_eq!(at(&canvas, 2, 2), Some((200, 100, 50, 255)));
    assert_eq!(at(&canvas, 0, 0), Some((0, 0, 0, 0)));
    for hidden in [
        Clip {
            visible: false,
            ..picture.clone()
        },
        Clip {
            alpha: 0.0,
            ..picture.clone()
        },
    ] {
        let mut empty = Pixmap::new(4, 4).ok_or("pixmap")?;
        render_recursively(&hidden, Context::default(), &mut empty, &textures);
        assert!(empty.pixels().iter().all(|pixel| pixel.alpha() == 0));
    }
    Ok(())
}

/// The sky follows the level start's untinted transform, a trigger's
/// color, a trigger's multipliers and its visibility, in order.
#[test]
fn the_sky_follows_its_events() {
    use crate::desktop::game::display::color::ColorTransform;
    use crate::desktop::game::display::sky::SkyLook;
    use pb2_game::contact::{Event, Events};
    use pb2_game::level_variables::VariableValue;
    use pb2_game::main_timeline::events::ScreenEvent;
    use pb2_game::trigger::events::TriggerEvent;
    let mut look = SkyLook::default();
    assert_eq!(look.color_transform, None);
    assert!(look.visible);
    look.follow(&Events(vec![Event::Screen(ScreenEvent::SkyColorReset)]));
    assert_eq!(
        look.color_transform,
        Some(ColorTransform::of_numbers([1.0, 1.0, 1.0]))
    );
    look.follow(&Events(vec![
        Event::Trigger(TriggerEvent::SkyColor(0.5, 1.0, 2.0)),
        Event::Screen(ScreenEvent::SkyVisible(false)),
    ]));
    assert_eq!(
        look.color_transform,
        Some(ColorTransform::of_numbers([0.5, 1.0, 2.0]))
    );
    assert!(!look.visible);
    let multipliers = [
        VariableValue::Text("0.25".to_owned()),
        VariableValue::Number(1.0),
        VariableValue::Undefined,
    ];
    look.follow(&Events(vec![Event::Trigger(TriggerEvent::SkyMultipliers(
        multipliers.clone(),
    ))]));
    assert_eq!(
        look.color_transform,
        Some(ColorTransform::of_variables(&multipliers))
    );
}
