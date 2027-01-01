use crate::desktop::game::display::paths::gui::{GuiKind, draw_bar, outline};
use crate::desktop::game::display::{
    BarFill, Clip, Context, DrawImage, Matrix, Operation, render_recursively,
};
use tiny_skia::Pixmap;

/// The transforms of `tools/oracle/path-draw.ts`: `a` to `f` of each.
const TRANSFORMS: [[f64; 6]; 5] = [
    [2.0, 0.0, 0.0, 2.0, 100.37, 50.81],
    [2.0, 0.0, 0.0, 2.0, 300.5, 120.25],
    [1.7, 0.0, 0.0, 1.7, 500.13, 200.6],
    [1.9, 0.6, -0.6, 1.9, 700.3, 300.45],
    [-2.0, 0.0, 0.0, 2.0, 1000.81, 400.33],
];

/// The shares of `tools/oracle/path-draw.ts`.
const SHARES: [f64; 5] = [1.0, 0.537, 0.12, 1.1, f64::NAN];

/// The largest difference of a premultiplied channel between the app's
/// and the browser's drawing of a health bar: the PNG round trip's 1.
const BAR_TOLERANCE: u8 = 1;

/// The largest difference of `app` and `browser` over every channel,
/// with each pixel above `BAR_TOLERANCE` listed.
fn largest_difference(name: &str, app: &Pixmap, browser: &Pixmap) -> u8 {
    let mut largest = 0_u8;
    let width = usize::try_from(app.width()).unwrap_or(1);
    for (place, (one, other)) in app.pixels().iter().zip(browser.pixels()).enumerate() {
        let difference = [
            one.red().abs_diff(other.red()),
            one.green().abs_diff(other.green()),
            one.blue().abs_diff(other.blue()),
            one.alpha().abs_diff(other.alpha()),
        ]
        .into_iter()
        .max()
        .unwrap_or(0);
        if difference > BAR_TOLERANCE {
            eprintln!(
                "{name}: pixel ({}, {}): app {one:?}, browser {other:?}",
                place % width,
                place / width
            );
        }
        largest = largest.max(difference);
    }
    largest
}

/// The frame's canvas and each health bar drawn under the transforms and
/// shares of `tools/oracle/path-draw.ts` equal the pinned browser's
/// drawings (`target/screens/paths`) within [`BAR_TOLERANCE`]: the frame
/// alone, the fill alone, and the frame's canvas drawn at (-31, -2)
/// under the fill. Ignored: it needs the browser's drawings.
#[test]
#[ignore = "needs the browser's drawings under target/"]
fn the_health_bars_match_the_browsers() -> Result<(), String> {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens/paths");
    let load = |name: &str| {
        Pixmap::load_png(folder.join(name)).map_err(|error| format!("{name}: {error}"))
    };
    let mut failures = Vec::new();
    let (frame, origin) = outline(GuiKind::Character).ok_or("no frame")?;
    let _ = frame.save_png(folder.join("app-outline.png"));
    let largest = largest_difference("outline", &frame, &load("outline.png")?);
    eprintln!("outline: largest difference {largest}");
    if largest > BAR_TOLERANCE {
        failures.push(format!("outline: {largest}"));
    }
    let size = (f64::from(frame.width()), f64::from(frame.height()));
    let textures = [Some(frame)];
    let mut index = 0;
    for [scale_x, skew_y, skew_x, scale_y, translate_x, translate_y] in TRANSFORMS {
        let matrix = Matrix {
            scale_x,
            skew_y,
            skew_x,
            scale_y,
            translate_x,
            translate_y,
        };
        let context = Context {
            matrix,
            ..Context::default()
        };
        for share in SHARES {
            let mut bar = Pixmap::new(1600, 800).ok_or("no canvas")?;
            draw_bar(
                &mut bar,
                context,
                (GuiKind::Character, share, [[0xFF, 0, 0], [0x99, 0, 0]]),
            )
            .ok_or("no bar")?;
            let mut gui = Pixmap::new(1600, 800).ok_or("no canvas")?;
            let clip = Clip {
                graphics: Some(vec![Operation::Image(DrawImage {
                    texture: 0,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (origin.0, origin.1, size.0, size.1),
                })]),
                children: vec![Clip {
                    graphics: Some(vec![Operation::Bar(BarFill {
                        kind: GuiKind::Character,
                        share,
                        colors: [[0xFF, 0, 0], [0x99, 0, 0]],
                    })]),
                    ..Clip::default()
                }],
                ..Clip::default()
            };
            let _ = render_recursively(&clip, context, &mut gui, &textures);
            for (kind, drawn) in [("bar", &bar), ("gui", &gui)] {
                let name = format!("{kind}-{index}");
                let _ = drawn.save_png(folder.join(format!("app-{name}.png")));
                let largest = largest_difference(&name, drawn, &load(&format!("{name}.png"))?);
                eprintln!("{name}: largest difference {largest}");
                if largest > BAR_TOLERANCE {
                    failures.push(format!("{name}: {largest}"));
                }
            }
            index += 1;
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}

/// `SkBlitRow::Color32` of `#000000d9` over an opaque gray: each channel
/// times `256 - 217` over 256, plus the color's (its alpha 217).
#[test]
fn a_translucent_color_blends_as_the_legacy_blitter() {
    let blended =
        crate::desktop::game::display::paths::color32([100, 100, 100, 255], [0, 0, 0, 217]);
    assert_eq!(blended, [15, 15, 15, 255]);
}

/// A color's paint under `globalAlpha`: opaque black is the black
/// blitter's, another opaque color the opaque blitter's, a half opacity
/// rounds its alpha half up, and none is left at 0.
#[test]
fn a_color_paint_follows_its_alpha() {
    use crate::desktop::game::display::paths::{Paint, color_paint};
    assert_eq!(color_paint([0, 0, 0, 255], 1.0), Some(Paint::Black));
    assert_eq!(
        color_paint([0x99, 0, 0, 255], 1.0),
        Some(Paint::Solid([0x99, 0, 0]))
    );
    assert_eq!(
        color_paint([0, 0, 0, 0xD9], 1.0),
        Some(Paint::Translucent([0, 0, 0, 0xD9]))
    );
    assert_eq!(
        color_paint([0xFF, 0, 0, 255], 0.5),
        Some(Paint::Translucent([0xFF, 0, 0, 128]))
    );
    assert_eq!(color_paint([0xFF, 0, 0, 255], 0.0), None);
}
