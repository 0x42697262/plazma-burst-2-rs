//! The canvas's transforms, opacity and blend modes as a clip sets them,
//! the frame a part's clip draws, and a texture drawn through the list.
use crate::desktop::game::display::sheet::{Frame, Part, SHEET_RESOLUTION, part_of_files};
use crate::desktop::game::display::{
    BitmapFill, Blending, Clip, Context, DrawImage, FarFill, Matrix, Operation, RectangleFill,
    enter, render_recursively,
};
use pb2_game::map_load::level::{BackgroundFill, BackgroundImage, ClipRef};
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

/// A full turn takes the same fixed-point filter as no turn. A larger
/// residual angle must keep its skew and use affine sampling.
#[test]
fn a_full_turn_does_not_change_the_image_filter() {
    const RESIDUAL: f64 = 1.0 / 32_768.0;
    let full = core::f64::consts::TAU;
    assert_eq!(Matrix::IDENTITY.rotate(full), Matrix::IDENTITY);
    assert_ne!(Matrix::IDENTITY.rotate(full + RESIDUAL), Matrix::IDENTITY);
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
        Some(vec![Operation::Image(DrawImage {
            texture: 3,
            source: (10.0, 20.0, 30.0, 40.0),
            destination: (-2.5, -3.0, 15.0, 20.0),
        })])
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
        graphics: Some(vec![Operation::Image(DrawImage {
            texture: 0,
            source: (0.0, 0.0, 2.0, 2.0),
            destination: (0.0, 0.0, 2.0, 2.0),
        })]),
        ..Clip::default()
    };
    let mut canvas = Pixmap::new(4, 4).ok_or("pixmap")?;
    let _ = render_recursively(&picture, Context::default(), &mut canvas, &textures);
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
        let _ = render_recursively(&hidden, Context::default(), &mut empty, &textures);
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

/// A 2 by 1 texture of two colors.
fn two_colors() -> Result<Pixmap, String> {
    let mut texture = Pixmap::new(2, 1).ok_or("pixmap")?;
    let colors = [
        tiny_skia::PremultipliedColorU8::from_rgba(200, 0, 0, 255).ok_or("color")?,
        tiny_skia::PremultipliedColorU8::from_rgba(0, 0, 200, 255).ok_or("color")?,
    ];
    texture.pixels_mut().copy_from_slice(&colors);
    Ok(texture)
}

/// A pixel's channels.
fn channels(canvas: &Pixmap, column: u32, row: u32) -> Option<(u8, u8, u8, u8)> {
    canvas
        .pixel(column, row)
        .map(|pixel| (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()))
}

/// The precache canvas spans the bounds widened from the origin, floored
/// and ceiled; a fill's pattern repeats from the matrix's translation;
/// outside the path the canvas stays clear.
#[test]
fn a_bitmap_fill_is_precached_from_its_translation() -> Result<(), String> {
    use crate::desktop::game::display::precache::precache;
    use pb2_game::map_load::level::EdgePanel;
    let texture = two_colors()?;
    let panel = EdgePanel {
        texture: "two",
        translate: (3.0, 2.0),
        corners: [(2.0, 2.0), (6.0, 2.0), (6.0, 4.5), (2.0, 4.5)],
    };
    let made = precache(&[panel], &|_| Some(&texture)).ok_or("no canvas")?;
    assert_eq!(made.origin, (0.0, 0.0));
    assert_eq!((made.canvas.width(), made.canvas.height()), (6, 5));
    let red = Some((200, 0, 0, 255));
    let blue = Some((0, 0, 200, 255));
    assert_eq!(channels(&made.canvas, 3, 2), red);
    assert_eq!(channels(&made.canvas, 4, 2), blue);
    assert_eq!(channels(&made.canvas, 5, 3), red);
    assert_eq!(channels(&made.canvas, 2, 2), blue);
    assert_eq!(channels(&made.canvas, 1, 2), Some((0, 0, 0, 0)));
    assert_eq!(channels(&made.canvas, 3, 1), Some((0, 0, 0, 0)));
    let away = EdgePanel {
        corners: [(-3.5, -2.0), (-1.0, -2.0), (-1.0, -1.0), (-3.5, -1.0)],
        ..panel
    };
    let widened = precache(&[away], &|_| Some(&texture)).ok_or("no canvas")?;
    assert_eq!(widened.origin, (-4.0, -2.0));
    assert_eq!((widened.canvas.width(), widened.canvas.height()), (4, 2));
    let point = EdgePanel {
        corners: [(0.0, 0.0); 4],
        ..panel
    };
    assert_eq!(precache(&[point], &|_| Some(&texture)), None);
    Ok(())
}

/// A `texture_front0` clip fills its scaled square black, its edges
/// smoothed: the square spans 1.5 to 5.25, so half of pixel 1 and a
/// quarter of pixel 5 are covered.
#[test]
fn a_texture_clip_fills_its_box() -> Result<(), String> {
    use crate::desktop::game::display::{Operation, RectangleFill};
    let clip = Clip {
        horizontal: 1.0,
        vertical: 1.0,
        scale_x: 0.025,
        scale_y: 0.02,
        graphics: Some(vec![Operation::Fill(RectangleFill {
            rectangle: (0.0, 0.0, 100.0, 100.0),
            color: [0, 0, 0, 255],
        })]),
        ..Clip::default()
    };
    let mut canvas = Pixmap::new(6, 6).ok_or("pixmap")?;
    canvas.fill(Color::WHITE);
    let context = Context {
        matrix: Matrix::IDENTITY.scale(1.5, 1.5),
        ..Context::default()
    };
    let _ = render_recursively(&clip, context, &mut canvas, &[]);
    assert_eq!(channels(&canvas, 2, 2), Some((0, 0, 0, 255)));
    assert_eq!(channels(&canvas, 0, 0), Some((255, 255, 255, 255)));
    let edge = channels(&canvas, 1, 2).ok_or("edge")?;
    assert!((120..=135).contains(&edge.0), "{edge:?}");
    assert_eq!(channels(&canvas, 5, 2), Some((191, 191, 191, 255)));
    Ok(())
}

/// The walls' layers sit at the `game` clip's place and zoom; the back
/// layer holds the shared background sprite, then the door textures at
/// their doors' places, then the box textures, then the box edge sprite;
/// the front layer its shared background sprite, then the textures
/// around the map.
#[test]
fn the_walls_layers_follow_the_loader() {
    use crate::desktop::game::display::backgrounds::{BackgroundPlaces, backgrounds};
    use crate::desktop::game::display::walls::layers;
    use pb2_game::map_load::level::TextureClip;
    let mut game = pb2_game::page::Game::default();
    game.state.game_scale = 0.5;
    let door_texture = TextureClip {
        position_horizontal: 1.0,
        position_vertical: 2.0,
        scale_x: 0.3,
        scale_y: 0.4,
    };
    game.level.surf_lnk = vec![door_texture];
    game.state.surf_lnk_to = vec![0.0];
    game.state.doors = vec![pb2_game::spatial::Door {
        position_horizontal: 50.0,
        position_vertical: 60.0,
        ..pb2_game::spatial::Door::default()
    }];
    let box_texture = TextureClip {
        position_horizontal: -10.0,
        position_vertical: 20.0,
        scale_x: 2.0,
        scale_y: 1.0,
    };
    game.level.box_textures = vec![box_texture.clone()];
    game.level.front_textures = vec![box_texture.clone(), box_texture];
    let none = |_: &pb2_game::map_load::level::BackgroundFill| None;
    let made = backgrounds(
        &game.level,
        (&BackgroundPlaces::default(), (None, None)),
        ((400.0, 215.0), 0.5),
        &none,
    );
    let no_decors = crate::desktop::game::display::decors::DecorClips {
        game_layer: Vec::new(),
        waters: Vec::new(),
        front: (Vec::new(), Vec::new()),
    };
    let no_links = crate::desktop::game::display::decors::water::SurfaceLinkSamples::default();
    let made_layers = layers(
        &game,
        ((400.0, 215.0), 0.0),
        (None, no_decors, &no_links),
        (made, None),
        (&[], None),
    );
    let (back, front) = (made_layers.back, made_layers.front);
    for layer in [&back, &front, &made_layers.game] {
        assert_eq!((layer.horizontal, layer.vertical), (400.0, 215.0));
        assert_eq!((layer.scale_x, layer.scale_y), (0.5, 0.5));
    }
    assert_eq!(back.children.len(), 4);
    let door = back
        .children
        .get(1)
        .map(|clip| (clip.horizontal, clip.vertical, clip.scale_x));
    assert_eq!(door, Some((50.0, 60.0, 0.3)));
    let wall = back
        .children
        .get(2)
        .map(|clip| (clip.horizontal, clip.vertical, clip.scale_x));
    assert_eq!(wall, Some((-10.0, 20.0, 2.0)));
    assert_eq!(
        back.children.get(3).map(|clip| clip.graphics.is_none()),
        Some(true)
    );
    assert_eq!(front.children.len(), 3);
}

/// A background fill of `image` into `sprite`, at `rectangle`.
fn background(
    sprite: Option<ClipRef>,
    image: BackgroundImage,
    (rectangle, is_far): ((f64, f64, f64, f64), bool),
) -> BackgroundFill {
    BackgroundFill {
        index: 0.0,
        foreground: false,
        sprite,
        offset: (0.0, 0.0),
        image,
        tint: None,
        rectangle,
        is_far,
    }
}

/// The backgrounds go where the loader adds their sprites: the far one
/// first, then the shared sprite with its precached canvas of the plain
/// fills, then the attached one at the place its door moved it to.
#[test]
fn the_backgrounds_take_their_sprites() {
    use crate::desktop::game::display::backgrounds::{BackgroundPlaces, backgrounds};
    use pb2_game::bullet_logic::events::BulletEvent;
    use pb2_game::contact::{Event, Events};
    use pb2_game::map_load::level::{Attachment, AttachmentChild, Level};
    let library = BackgroundImage::Library("panel_tile");
    let square = (0.0, 0.0, 10.0, 10.0);
    let mut level = Level {
        background_fills: vec![
            background(None, library, (square, false)),
            background(
                Some(ClipRef::BackgroundSprite(0)),
                BackgroundImage::Missing,
                (square, true),
            ),
            background(Some(ClipRef::BackgroundSprite(1)), library, (square, false)),
            background(None, library, ((5.0, 5.0, 2.0, 2.0), false)),
        ],
        ..Level::default()
    };
    level.attachments = vec![Attachment {
        parent: pb2_game::map_load::level::MapText::Undefined,
        child: AttachmentChild::Clip(ClipRef::BackgroundSprite(1)),
        kind: 1.0,
        id: None,
        foreground: Some(false),
        resolved: pb2_game::map_load::level::AttachmentResolved::default(),
    }];
    let mut places = BackgroundPlaces::default();
    places.follow(&Events(vec![Event::Bullet(
        BulletEvent::AttachmentClipFollows(0.0, 30.0, 40.0, 0.0),
    )]));
    let texture = |_: &pb2_game::map_load::level::BackgroundFill| Some((7, (2.0, 2.0)));
    let shared = DrawImage {
        texture: 3,
        source: (0.0, 0.0, 10.0, 10.0),
        destination: (0.0, 0.0, 10.0, 10.0),
    };
    let (back, front) = backgrounds(
        &level,
        (&places, (Some(shared), None)),
        ((0.0, 0.0), 1.0),
        &texture,
    );
    assert_eq!(front.far.len() + front.attached.len(), 0);
    assert_eq!(back.far.len(), 1);
    assert!(back.far.first().and_then(|clip| clip.prerender).is_some());
    assert_eq!(back.shared.graphics.as_ref().map(Vec::len), Some(1));
    assert_eq!(front.shared.graphics.as_ref().map(Vec::len), Some(0));
    let shared_fills = crate::desktop::game::display::backgrounds::shared_fills(&level, false);
    assert_eq!(shared_fills.len(), 2);
    let attached = back
        .attached
        .first()
        .map(|clip| (clip.horizontal, clip.vertical));
    assert_eq!(attached, Some((30.0, 40.0)));
}

/// A bitmap fill tiles its image from the matrix's translation: with a
/// two-pixel image of a red and a blue column moved by one unit, the
/// first column of the fill is blue.
#[test]
fn a_bitmap_fill_tiles_from_its_translation() -> Result<(), &'static str> {
    let mut image = Pixmap::new(2, 1).ok_or("pixmap")?;
    if let Some(pixel) = image.pixels_mut().get_mut(0) {
        *pixel = tiny_skia::ColorU8::from_rgba(255, 0, 0, 255).premultiply();
    }
    if let Some(pixel) = image.pixels_mut().get_mut(1) {
        *pixel = tiny_skia::ColorU8::from_rgba(0, 0, 255, 255).premultiply();
    }
    let clip = Clip {
        graphics: Some(vec![Operation::Bitmap(BitmapFill {
            texture: 0,
            translate: (1.0, 0.0),
            corners: [(0.0, 0.0), (4.0, 0.0), (4.0, 1.0), (0.0, 1.0)],
        })]),
        ..Clip::default()
    };
    let mut canvas = Pixmap::new(4, 1).ok_or("pixmap")?;
    let _ = render_recursively(&clip, Context::default(), &mut canvas, &[Some(image)]);
    let first = canvas.pixel(0, 0).map(|pixel| (pixel.red(), pixel.blue()));
    assert!(first.is_some_and(|(red, blue)| blue > red));
    Ok(())
}

/// A far background of a library image throws in its callback: the
/// stage draws nothing after it.
#[test]
fn a_far_library_background_stops_the_drawing() -> Result<(), &'static str> {
    let far = Clip {
        prerender: Some(FarFill {
            texture: None,
            size: (0.0, 0.0),
            rectangle: (0.0, 0.0, 4.0, 4.0),
            camera: (0.0, 0.0),
            zoom: 1.0,
        }),
        ..Clip::default()
    };
    let after = Clip {
        graphics: Some(vec![Operation::Fill(RectangleFill {
            rectangle: (0.0, 0.0, 4.0, 4.0),
            color: [255, 255, 255, 255],
        })]),
        ..Clip::default()
    };
    let stage = Clip {
        children: vec![far, after],
        ..Clip::default()
    };
    let mut canvas = Pixmap::new(4, 4).ok_or("pixmap")?;
    let flow = render_recursively(&stage, Context::default(), &mut canvas, &[]);
    assert!(flow.is_break());
    assert!(canvas.pixels().iter().all(|pixel| pixel.alpha() == 0));
    Ok(())
}

/// The drawings of `tools/oracle/fraction-draw.ts`: `sx`, `sy`, `dx` and
/// `dy` of each.
const FRACTION_OFFSETS: [(f64, f64, f64, f64); 4] = [
    (0.5, 0.5, 10.5, 20.5),
    (0.5, 0.0, 10.25, 20.75),
    (1.0, 0.5, 10.9, 20.1),
    (800.5, 800.5, 3.6, 7.3),
];

/// The side of the drawn square of `tools/oracle/fraction-draw.ts`.
const FRACTION_SIDE: f64 = 700.0;

/// The largest difference of a premultiplied channel between the app's
/// and the browser's drawing of an image a fraction of a pixel off the
/// grid: the browser's canvas is written as a PNG (its pixels divided by
/// their alpha) and read back here, each rounding once; the filter's
/// weights agree.
const FRACTION_TOLERANCE: u8 = 1;

/// A sheet drawable drawn a fraction of a pixel off the grid, from a
/// source a half pixel in, equals the pinned browser's drawing
/// (`target/screens/fraction`, `tools/oracle/fraction-draw.ts`, from the
/// browser's drawable `target/screens/sheets/decorations.png`) within
/// [`FRACTION_TOLERANCE`]. Ignored: it needs the browser's drawings.
#[test]
#[ignore = "needs the browser's drawings under target/"]
fn the_fractional_draws_match_the_browsers() -> Result<(), String> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    let drawable = Pixmap::load_png(folder.join("sheets/decorations.png"))
        .map_err(|error| error.to_string())?;
    let textures = [Some(drawable)];
    for (index, (source_left, source_top, left, top)) in FRACTION_OFFSETS.iter().enumerate() {
        let browser = Pixmap::load_png(folder.join(format!("fraction/fraction-{index}.png")))
            .map_err(|error| error.to_string())?;
        let mut canvas = Pixmap::new(1600, 800).ok_or("no canvas")?;
        let clip = Clip {
            graphics: Some(vec![Operation::Image(DrawImage {
                texture: 0,
                source: (*source_left, *source_top, FRACTION_SIDE, FRACTION_SIDE),
                destination: (*left, *top, FRACTION_SIDE, FRACTION_SIDE),
            })]),
            ..Clip::default()
        };
        let _ = render_recursively(&clip, Context::default(), &mut canvas, &textures);
        let mut largest = 0_u8;
        let mut above = [0_u64; 4];
        for (one, other) in canvas.pixels().iter().zip(browser.pixels()) {
            for difference in [
                one.red().abs_diff(other.red()),
                one.green().abs_diff(other.green()),
                one.blue().abs_diff(other.blue()),
                one.alpha().abs_diff(other.alpha()),
            ] {
                largest = largest.max(difference);
                for (limit, counted) in [0_u8, 2, 4, 8].iter().zip(above.iter_mut()) {
                    if difference > *limit {
                        *counted += 1;
                    }
                }
            }
        }
        eprintln!("fraction {index}: largest difference {largest}, above 0, 2, 4, 8: {above:?}");
        assert!(largest <= FRACTION_TOLERANCE, "fraction {index}: {largest}");
    }
    Ok(())
}

/// The filter weighs a sample's distance past a pixel's center in
/// sixteenths, rounded down: 0.9 past weighs 14/16, 0.1 past 1/16.
#[test]
#[expect(clippy::float_cmp, reason = "The weights are sixteenths, exact")]
fn a_fraction_weighs_in_sixteenths() {
    use crate::desktop::game::display::sampling::weight;
    assert_eq!(weight(0.0), 0.0);
    assert_eq!(weight(0.9), 0.875);
    assert_eq!(weight(0.1), 0.0625);
    assert_eq!(weight(0.25), 0.25);
}

/// Without smoothing, a drawn image covers the pixels between its edges
/// each rounded to `floor(edge + 0.5)`.
#[test]
fn an_unsmoothed_image_rounds_its_edges() {
    use crate::desktop::game::display::snapped_rectangle;
    let doubled = Matrix::IDENTITY.scale(2.0, 2.0);
    let rectangle = snapped_rectangle(doubled, (5.25, 1.0, 10.0, 2.25));
    assert_eq!(rectangle, (11.0, 2.0, 31.0, 7.0));
}

/// The transforms of `tools/oracle/fraction-draw.ts`: `a` to `f` of each.
const TRANSFORMS: [[f64; 6]; 9] = [
    [1.5, 0.0, 0.0, 1.5, 100.3, 50.6],
    [-1.5, 0.0, 0.0, 1.5, 700.3, 50.6],
    [0.8, 0.0, 0.0, 0.8, 100.7, 50.2],
    [2.0, 0.0, 0.0, 2.0, 20.0, 30.0],
    [0.5, 0.0, 0.0, 0.5, 30.4, 60.9],
    [0.866, 0.5, -0.5, 0.866, 400.2, 40.7],
    [1.0, 0.0, 0.0, 1.25, 50.5, 70.25],
    [1.996_074, -0.125_254, 0.125_254, 1.996_074, 100.3, 60.7],
    [-1.996_074, 0.125_254, 0.125_254, 1.996_074, 900.3, 60.7],
];

/// `(x, y, width, height)`.
type Rectangle = (f64, f64, f64, f64);

/// The square every transform of `tools/oracle/fraction-draw.ts` draws:
/// its source and destination.
const TRANSFORM_SQUARE: (Rectangle, Rectangle) =
    ((200.5, 300.5, 300.0, 300.0), (10.25, 20.5, 300.0, 300.0));

/// The largest difference of a premultiplied channel between the app's
/// and the browser's drawing of an image under a transform: the PNG
/// round trip's 1. Before the run blitter's flush snapped its alphas,
/// the square turned by 30 degrees was 3 apart on an edge pixel (252
/// where the browser has 255) and the one turned by 3.6 degrees 6 apart
/// on two corner pixels (5 and 6 where the browser has 0).
const TRANSFORM_TOLERANCE: u8 = 1;

/// A sheet drawable drawn scaled, mirrored, shrunk, enlarged and turned
/// equals the pinned browser's drawing (`target/screens/fraction`,
/// `tools/oracle/fraction-draw.ts`) within [`TRANSFORM_TOLERANCE`].
/// Ignored: it needs the browser's drawings.
#[test]
#[ignore = "needs the browser's drawings under target/"]
fn the_transformed_draws_match_the_browsers() -> Result<(), String> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens");
    let drawable = Pixmap::load_png(folder.join("sheets/decorations.png"))
        .map_err(|error| error.to_string())?;
    let textures = [Some(drawable)];
    let mut failures = Vec::new();
    for (index, [scale_x, skew_y, skew_x, scale_y, translate_x, translate_y]) in
        TRANSFORMS.iter().enumerate()
    {
        let browser = Pixmap::load_png(folder.join(format!("fraction/transform-{index}.png")))
            .map_err(|error| error.to_string())?;
        let mut canvas = Pixmap::new(1600, 800).ok_or("no canvas")?;
        let clip = Clip {
            graphics: Some(vec![Operation::Image(DrawImage {
                texture: 0,
                source: TRANSFORM_SQUARE.0,
                destination: TRANSFORM_SQUARE.1,
            })]),
            ..Clip::default()
        };
        let context = Context {
            matrix: Matrix {
                scale_x: *scale_x,
                skew_y: *skew_y,
                skew_x: *skew_x,
                scale_y: *scale_y,
                translate_x: *translate_x,
                translate_y: *translate_y,
            },
            ..Context::default()
        };
        let _ = render_recursively(&clip, context, &mut canvas, &textures);
        let _ = canvas.save_png(folder.join(format!("fraction/app-transform-{index}.png")));
        let mut largest = 0_u8;
        let mut above = [0_u64; 4];
        for (place, (one, other)) in canvas.pixels().iter().zip(browser.pixels()).enumerate() {
            for difference in [
                one.red().abs_diff(other.red()),
                one.green().abs_diff(other.green()),
                one.blue().abs_diff(other.blue()),
                one.alpha().abs_diff(other.alpha()),
            ] {
                if difference > TRANSFORM_TOLERANCE {
                    eprintln!(
                        "transform {index}: pixel ({}, {}): app {one:?}, browser {other:?}",
                        place % 1600,
                        place / 1600
                    );
                }
                largest = largest.max(difference);
                for (limit, counted) in [0_u8, 2, 4, 8].iter().zip(above.iter_mut()) {
                    if difference > *limit {
                        *counted += 1;
                    }
                }
            }
        }
        eprintln!("transform {index}: largest difference {largest}, above 0, 2, 4, 8: {above:?}");
        if largest > TRANSFORM_TOLERANCE {
            failures.push(format!("transform {index}: {largest}"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

/// Rounded rectangles leave their cut corners transparent while filling
/// their interior, and polygons fill their enclosed triangle.
#[test]
fn round_rect_and_polygon_fill_inside_their_shapes() -> Result<(), String> {
    use crate::desktop::game::display::{ShapePolygon, ShapeRoundRect};
    use tiny_skia::PremultipliedColorU8;
    const TRIANGLE: [(f64, f64); 3] = [(10.0, 20.0), (20.0, 20.0), (15.0, 28.0)];
    let mut canvas = Pixmap::new(32, 32).ok_or("no canvas")?;
    let clip = Clip {
        graphics: Some(vec![
            Operation::RoundRect(ShapeRoundRect {
                rectangle: (4.0, 4.0, 20.0, 14.0),
                radius: 5.0,
                fill: [0x20, 0x40, 0x80, 0xFF],
            }),
            Operation::Polygon(ShapePolygon {
                points: &TRIANGLE,
                fill: [0xFF, 0x10, 0x20, 0xFF],
            }),
        ]),
        ..Clip::default()
    };
    let _ = render_recursively(&clip, Context::default(), &mut canvas, &[]);
    assert_eq!(
        canvas.pixel(14, 10).map(PremultipliedColorU8::alpha),
        Some(0xFF)
    );
    assert_eq!(canvas.pixel(4, 4).map(PremultipliedColorU8::alpha), Some(0));
    assert_eq!(
        canvas.pixel(15, 22).map(PremultipliedColorU8::red),
        Some(0xFF)
    );
    assert_eq!(
        canvas.pixel(10, 27).map(PremultipliedColorU8::alpha),
        Some(0)
    );
    Ok(())
}

/// Precached snow drifts and falling snow flakes take their original
/// layer order: back flakes reversed at the bottom of `graphics_3d`,
/// drifts at the top of `graphics_3d`, front flakes in
/// `graphics_3d_front`.
#[test]
fn snow_drifts_and_flakes_take_their_layers() -> Result<(), String> {
    use crate::desktop::game::display::backgrounds::{BackgroundPlaces, backgrounds};
    use crate::desktop::game::display::precache::precache_snow;
    use crate::desktop::game::display::walls::{SNOW_COLOR, layers};
    let precached = precache_snow(&[(10.0, -5.0, 10.0)], SNOW_COLOR).ok_or("no snow drift")?;
    assert!(
        precached
            .canvas
            .pixels()
            .iter()
            .any(|pixel| pixel.alpha() > 0)
    );
    let drift_image = DrawImage {
        texture: 0,
        source: (0.0, 0.0, 10.0, 10.0),
        destination: (10.0, -5.0, 10.0, 10.0),
    };
    let mut game = pb2_game::page::Game::default();
    game.state.flakes.flakes.push(pb2_game::flakes::Flake {
        front: false,
        position_horizontal: 11.0,
        visible: true,
        alpha: 0.5,
        ..pb2_game::flakes::Flake::default()
    });
    game.state.flakes.flakes.push(pb2_game::flakes::Flake {
        front: false,
        position_horizontal: 22.0,
        visible: true,
        alpha: 0.5,
        ..pb2_game::flakes::Flake::default()
    });
    game.state.flakes.flakes.push(pb2_game::flakes::Flake {
        front: true,
        position_horizontal: 33.0,
        visible: true,
        alpha: 0.5,
        ..pb2_game::flakes::Flake::default()
    });
    let none = |_: &pb2_game::map_load::level::BackgroundFill| None;
    let made = backgrounds(
        &game.level,
        (&BackgroundPlaces::default(), (None, None)),
        ((0.0, 0.0), 1.0),
        &none,
    );
    let no_decors = crate::desktop::game::display::decors::DecorClips {
        game_layer: Vec::new(),
        waters: Vec::new(),
        front: (Vec::new(), Vec::new()),
    };
    let no_links = crate::desktop::game::display::decors::water::SurfaceLinkSamples::default();
    let built = layers(
        &game,
        ((0.0, 0.0), 0.0),
        (None, no_decors, &no_links),
        (made, None),
        (&[drift_image], None),
    );
    assert_eq!(
        built.back.children.first().map(|clip| clip.horizontal),
        Some(22.0)
    );
    assert_eq!(
        built.back.children.get(1).map(|clip| clip.horizontal),
        Some(11.0)
    );
    let last_back = built
        .back
        .children
        .last()
        .ok_or("no snow drift container")?;
    assert_eq!(last_back.children.len(), 1);
    assert_eq!(
        built.front.children.last().map(|clip| clip.horizontal),
        Some(33.0)
    );
    Ok(())
}

/// Colored `htmlText` precaches green and white spans and sizes a
/// `SpawnText` bubble around its right bound.
#[test]
fn html_text_parses_font_color_and_bounds() -> Result<(), String> {
    use crate::desktop::game::display::text::Font;
    use crate::desktop::game::display::text::field::{Align, HtmlField, precache_html};
    let root = crate::desktop::settings::default_assets();
    let bytes =
        std::fs::read(root.join("fonts").join("Roboto.ttf")).map_err(|error| error.to_string())?;
    let mut font = Font::from_bytes(bytes).ok_or("no font")?;
    let field = HtmlField {
        html: "<font color='#00FF00'>Hi</font> there",
        size: 33.0,
        align: Align::Left,
        color: [0xFF, 0xFF, 0xFF, 0xFF],
        shadows: &[],
        letter_spacing: 0.0,
        scale: 1.0 / 3.0,
        custom_antialias: false,
    };
    let precached = precache_html(&mut font, &field).ok_or("no precache")?;
    assert!(precached.bounds.2 > 0.0);
    let (canvas, _) = precached.canvas.ok_or("empty canvas")?;
    let has_green = canvas
        .pixels()
        .iter()
        .any(|pixel| pixel.green() > 150 && pixel.red() < 20);
    let has_white = canvas
        .pixels()
        .iter()
        .any(|pixel| pixel.red() > 150 && pixel.green() > 150 && pixel.blue() > 150);
    assert!(has_green && has_white);
    Ok(())
}

/// A custom-image background draws the missing-image placeholder until
/// its custom image loads, then swaps to the loaded bitmap (tinted by
/// `c` when present) and re-precaches the shared background sprite.
#[test]
fn a_custom_image_background_swaps_from_missing_and_tints() -> Result<(), String> {
    use crate::desktop::game::display::backgrounds::BackgroundPlaces;
    use crate::desktop::game::display::characters::CharacterLook;
    use crate::desktop::game::display::decors::DecorLook;
    use crate::desktop::game::display::decors::custom_images::write_test_cache_file;
    use crate::desktop::game::display::hud::HudLook;
    use crate::desktop::game::display::lights::LightMapLook;
    use crate::desktop::game::display::sky::SkyLook;
    use crate::desktop::game::display::stage::{Stage, StageView};
    use pb2_game::contact::{Event, Events};
    use pb2_game::map_load::events::MapEvent;
    use pb2_game::map_load::level::{BackgroundFill, BackgroundImage};
    use std::path::Path;

    let cache_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/test-custom-bg-unit");
    let _ = std::fs::remove_dir_all(&cache_dir);
    let assets_root = crate::desktop::settings::default_assets();
    let image_bytes =
        std::fs::read(assets_root.join("images/white.jpg")).map_err(|error| error.to_string())?;

    let mut game = pb2_game::page::Game::default();
    game.state.game_scale = 1.0;
    game.level.background_fills = vec![
        BackgroundFill {
            index: 0.0,
            foreground: false,
            sprite: None,
            offset: (0.0, 0.0),
            image: BackgroundImage::Missing,
            tint: None,
            rectangle: (0.0, 0.0, 60.0, 60.0),
            is_far: false,
        },
        BackgroundFill {
            index: 1.0,
            foreground: false,
            sprite: None,
            offset: (0.0, 0.0),
            image: BackgroundImage::Missing,
            tint: None,
            rectangle: (80.0, 0.0, 60.0, 60.0),
            is_far: false,
        },
    ];
    let mut places = BackgroundPlaces::default();
    places.follow(&Events(vec![Event::LoadMap(vec![
        MapEvent::BackgroundShapesMade,
        MapEvent::BackgroundCustomImage {
            index: 0.0,
            image: 7001.0,
            tint: None,
        },
        MapEvent::BackgroundCustomImage {
            index: 1.0,
            image: 7001.0,
            tint: Some(f64::from(0x00_80_40)),
        },
    ])]));

    let mut decors = DecorLook::default();
    decors
        .custom_images_mut()
        .configure(Some(cache_dir.clone()), false);
    decors.follow(&Events(vec![Event::LoadMap(vec![
        MapEvent::CustomImageRequested {
            id: 7001.0,
            width: 32.0,
            height: 32.0,
            url: String::from("https://www.plazmaburst2.com/mimage_cache.php?image_id=7001"),
            approval_url: String::new(),
            fits_bitmap: false,
        },
    ])]));

    let mut stage = Stage::new(&assets_root).ok_or("no stage")?;
    let sky = SkyLook::default();
    let lights = LightMapLook::default();
    let characters = CharacterLook::default();
    let hud = HudLook::default();
    let draw_once = |stage: &mut Stage, decors: &DecorLook| -> Result<Pixmap, String> {
        let mut frame = Pixmap::new(200, 100).ok_or("no frame")?;
        frame.fill(tiny_skia::Color::BLACK);
        let view = StageView {
            game: &game,
            camera: (0.0, 0.0),
            sky: &sky,
            backgrounds: &places,
            lights: &lights,
            decors,
            characters: &characters,
            hud: &hud,
            time: 0.0,
            moment: 0.0,
        };
        let _ = stage.draw(&mut frame, tiny_skia::Transform::identity(), &view);
        Ok(frame)
    };

    let before = draw_once(&mut stage, &decors)?;
    let missing_pixel = before.pixel(30, 30).ok_or("no pixel")?;
    assert!(
        missing_pixel.red() > 80 && missing_pixel.green() == 0 && missing_pixel.blue() == 0,
        "expected red missing placeholder, got {missing_pixel:?}"
    );

    write_test_cache_file(&cache_dir, 7001, &image_bytes)?;
    decors.custom_images_mut().clear();
    decors.follow(&Events(vec![Event::LoadMap(vec![
        MapEvent::CustomImageRequested {
            id: 7001.0,
            width: 32.0,
            height: 32.0,
            url: String::from("https://www.plazmaburst2.com/mimage_cache.php?image_id=7001"),
            approval_url: String::new(),
            fits_bitmap: false,
        },
    ])]));

    let after = draw_once(&mut stage, &decors)?;
    let untinted = after.pixel(30, 30).ok_or("no pixel")?;
    assert!(
        untinted.red() > 240 && untinted.green() > 240 && untinted.blue() > 240,
        "expected white untinted custom bg, got {untinted:?}"
    );
    let tinted = after.pixel(110, 30).ok_or("no pixel")?;
    assert!(
        tinted.red() < 10 && tinted.green() > 240 && tinted.blue() > 110 && tinted.blue() < 150,
        "expected #008040*2 tinted custom bg, got {tinted:?}"
    );

    let _ = std::fs::remove_dir_all(&cache_dir);
    Ok(())
}
