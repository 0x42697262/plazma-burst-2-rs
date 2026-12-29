//! The sprite sheets as the page loads them.
use crate::desktop::game::display::sheet::SHEET_RESOLUTION;
use crate::desktop::game::display::sheets::{
    SpriteSheets, frames_of, part_name, read_sheet, sheet_drawable,
};
use std::path::Path;

/// A symbol's part name loses its instance and its underscores.
#[test]
fn a_symbol_names_its_part() {
    assert_eq!(part_name("decor_copy_instance_1"), "decor copy");
    assert_eq!(part_name("Symbol_67_instance_1"), "Symbol 67");
    assert_eq!(part_name("rays"), "rays");
    assert_eq!(part_name("Toe_copy_2_instance_1"), "Toe copy 2");
}

/// A frame's numbers are halved: the pictures are made at scale 4, the
/// drawables kept at 2.
#[test]
fn frames_are_kept_at_the_sheets_resolution() {
    let frames = frames_of(&[[1.0, 1606.0, 464.0, 389.0, 0.0, 231.8, 193.6]], 7);
    let frame = frames.first().copied();
    assert_eq!(
        frame.map(|found| (
            found.texture,
            found.left,
            found.top,
            found.width,
            found.height
        )),
        Some((7, 0.5, 803.0, 232.0, 194.5))
    );
    assert_eq!(
        frame.map(|found| (found.registration_x, found.registration_y)),
        Some((115.9, 96.8))
    );
}

/// A drawable is the picture at half its size, rounded.
#[test]
fn a_drawable_is_half_the_picture() {
    let Some(picture) = tiny_skia::Pixmap::new(5, 4) else {
        return;
    };
    let drawable = sheet_drawable(&picture);
    assert_eq!(
        drawable.map(|found| (found.width(), found.height())),
        Some((3, 2))
    );
}

/// The decorations' parts load from `assets/` as the page loads them:
/// `decor copy` of 88 frames, `rays` of 35, `Symbol 67` of 2, all at
/// the sheets' resolution, the drawables added to the textures.
#[test]
fn the_decorations_parts_load() {
    let root = crate::desktop::settings::default_assets();
    let mut textures = Vec::new();
    let mut sheets = SpriteSheets::new(&root);
    let counts: Vec<Option<(usize, f64)>> = ["decor copy", "rays", "Symbol 67", "no such part"]
        .iter()
        .map(|name| {
            sheets
                .part(name, &mut textures)
                .map(|part| (part.frames.len(), part.scale))
        })
        .collect();
    assert_eq!(
        counts,
        vec![
            Some((88, SHEET_RESOLUTION)),
            Some((35, SHEET_RESOLUTION)),
            Some((2, SHEET_RESOLUTION)),
            None
        ]
    );
    assert_eq!(textures.len(), 2);
    let data = read_sheet(&root, "decorations");
    assert_eq!(
        data.map(|found| found.image),
        Ok(String::from("decorations.png"))
    );
}

/// The largest difference of a premultiplied channel between the app's
/// drawable of a sheet and the browser's: the browser's canvas is
/// written as a PNG (`toDataURL`, its pixels divided by their alpha) and
/// read back here (multiplied again), each rounding once.
const DRAWABLE_TOLERANCE: u8 = 1;

/// The drawables the app makes of the decorations' sheets and the
/// characters' `skins` sheet equal the pinned browser's (`target/screens/sheets`, written by
/// `tools/oracle/sheet-drawable.ts`) within [`DRAWABLE_TOLERANCE`].
/// Ignored: it needs the local drawables.
#[test]
#[ignore = "needs the browser's drawables under target/"]
fn the_sheet_drawables_match_the_browsers() -> Result<(), String> {
    let root = crate::desktop::settings::default_assets();
    let written = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens/sheets");
    for name in ["decorations.png", "decorations_animations.png", "skins.png"] {
        let picture = crate::desktop::media::decode_image(&root.join(name))?;
        let app = sheet_drawable(&picture).ok_or("no drawable")?;
        let browser =
            tiny_skia::Pixmap::load_png(written.join(name)).map_err(|error| error.to_string())?;
        assert_eq!(
            (app.width(), app.height()),
            (browser.width(), browser.height())
        );
        let mut largest = 0_u8;
        let mut above = [0_u64; 4];
        for (one, other) in app.pixels().iter().zip(browser.pixels()) {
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
        eprintln!("{name}: largest difference {largest}, above 0, 2, 4, 8: {above:?}");
        assert!(largest <= DRAWABLE_TOLERANCE, "{name}: largest {largest}");
    }
    Ok(())
}
