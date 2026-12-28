//! The canvas's bilinear filter and its analytic antialiasing.
use crate::desktop::game::display::sampling::coverage::coverage;
use crate::desktop::game::display::sampling::drawn_at_size;
use tiny_skia::{Color, Pixmap};

/// A square turned by 45 degrees covers its middle fully and nothing at
/// the corners of its bounds; its edge pixels are partly covered.
#[test]
fn a_turned_square_covers_its_middle() -> Result<(), String> {
    let corners = [(20.0, 10.0), (30.0, 20.0), (20.0, 30.0), (10.0, 20.0)];
    let alphas = coverage(corners, (0, 0, 64, 64), None).ok_or("no alphas")?;
    let at = |column: i32, row: i32| {
        let index =
            usize::try_from((row - alphas.top) * alphas.width + column - alphas.left).ok()?;
        alphas.values.get(index).copied()
    };
    assert_eq!(at(20, 20), Some(255));
    assert_eq!(at(10, 10), Some(0));
    let edge = at(15, 14).ok_or("no edge pixel")?;
    assert!(edge > 0 && edge < 255, "{edge}");
    Ok(())
}

/// A quadrilateral partly outside the clip keeps the alphas inside it
/// only.
#[test]
fn a_clipped_quadrilateral_keeps_the_inside() -> Result<(), String> {
    let corners = [(-10.0, 2.5), (8.5, 2.5), (8.5, 6.0), (-10.0, 6.0)];
    let alphas = coverage(corners, (0, 0, 16, 16), None).ok_or("no alphas")?;
    assert_eq!((alphas.left, alphas.top), (0, 2));
    assert_eq!(alphas.width, 9);
    Ok(())
}

/// An image drawn at twice its size keeps its color where it is one
/// color.
#[test]
fn an_enlarged_image_keeps_its_color() -> Result<(), String> {
    let mut image = Pixmap::new(4, 4).ok_or("no image")?;
    image.fill(Color::from_rgba8(10, 200, 30, 255));
    let drawn = drawn_at_size(&image, (8, 8)).ok_or("no drawable")?;
    let pixel = drawn.pixel(3, 3).ok_or("no pixel")?;
    assert_eq!(
        (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()),
        (10, 200, 30, 255)
    );
    Ok(())
}
