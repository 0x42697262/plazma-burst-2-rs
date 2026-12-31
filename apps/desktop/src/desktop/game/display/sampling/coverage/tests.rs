//! The edge clipper against the pinned browser's fills of curved paths
//! that cross their canvas (`tools/oracle/curve-draw.ts`).
use crate::desktop::game::display::sampling::coverage::segments_coverage;
use crate::desktop::game::display::text::glyphs::{convexity, segments};
use pb2_text::outline::{Verb, points};
use std::path::Path;

/// The canvas of `tools/oracle/curve-draw.ts`.
const CANVAS: (i32, i32) = (64, 48);

/// The verbs of one path of `shapes.json`.
fn verbs_of(shape: &serde_json::Value) -> Result<Vec<Verb>, String> {
    let mut verbs = Vec::new();
    for command in shape.as_array().ok_or("not a path")? {
        let parts = command.as_array().ok_or("not a command")?;
        let letter = parts
            .first()
            .and_then(serde_json::Value::as_str)
            .ok_or("letter")?;
        let values: Vec<f32> = parts
            .iter()
            .skip(1)
            .filter_map(serde_json::Value::as_f64)
            .filter_map(|value| num_traits::ToPrimitive::to_f32(&value))
            .collect();
        let point = |at: usize| -> Result<(f32, f32), String> {
            Ok((
                *values.get(at).ok_or("value")?,
                *values.get(at + 1).ok_or("value")?,
            ))
        };
        verbs.push(match letter {
            "M" => Verb::Move(point(0)?),
            "L" => Verb::Line(point(0)?),
            "Q" => Verb::Quadratic(point(0)?, point(2)?),
            "C" => Verb::Cubic(point(0)?, point(2)?, point(4)?),
            "Z" => Verb::Close,
            other => return Err(format!("unknown command {other}")),
        });
    }
    Ok(verbs)
}

/// Each path of `tools/oracle/curve-draw.ts`, filled black, covers each
/// pixel of its canvas as the pinned browser's fill does: the alpha of a
/// black fill on a transparent canvas is the coverage, and the colors
/// stay black. Ignored: it needs the browser's drawings.
#[test]
#[ignore = "needs the browser's drawings under target/"]
fn the_clipped_curves_match_the_browsers() -> Result<(), String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/screens/curves");
    let shapes: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(folder.join("shapes.json")).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let mut failures = Vec::new();
    for (index, shape) in shapes.as_array().ok_or("not a list")?.iter().enumerate() {
        let verbs = verbs_of(shape)?;
        let all = points(&verbs);
        let bounds = all.iter().fold(
            (
                f32::INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::NEG_INFINITY,
            ),
            |(left, top, right, bottom), (horizontal, vertical)| {
                (
                    left.min(*horizontal),
                    top.min(*vertical),
                    right.max(*horizontal),
                    bottom.max(*vertical),
                )
            },
        );
        let coverage = segments_coverage(
            &segments(&verbs, (0.0, 0.0)),
            (all.len(), bounds),
            ((0, 0, CANVAS.0, CANVAS.1), None),
            convexity(&verbs),
        );
        let browser = tiny_skia::Pixmap::load_png(folder.join(format!("curve-{index}.png")))
            .map_err(|error| error.to_string())?;
        let mut largest = 0_u8;
        let mut differing = 0_u32;
        for row in 0..CANVAS.1 {
            for column in 0..CANVAS.0 {
                let app = coverage.as_ref().map_or(0, |alphas| alphas.at(column, row));
                let at =
                    usize::try_from(row * CANVAS.0 + column).map_err(|error| error.to_string())?;
                let pixel = browser.pixels().get(at).ok_or("pixel")?;
                let difference = app
                    .abs_diff(pixel.alpha())
                    .max(pixel.red())
                    .max(pixel.green());
                if difference > 0 {
                    differing += 1;
                }
                largest = largest.max(difference);
            }
        }
        eprintln!(
            "{index} {:?}: largest {largest}, {differing} pixels",
            convexity(&verbs)
        );
        if largest > 0 {
            failures.push(format!("{index}: {largest}"));
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
    Ok(())
}
