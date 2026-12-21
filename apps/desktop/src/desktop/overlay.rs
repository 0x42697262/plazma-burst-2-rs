use crate::desktop::WIDTH;
use font8x8::{BASIC_FONTS, UnicodeFonts};
use tiny_skia::{Color, Pixmap};

const CELL: usize = 8;
pub(crate) fn label(frame: &mut Pixmap, text: &str, top: usize, alert: bool) {
    let ink = if alert {
        Color::from_rgba8(255, 85, 75, 255)
    } else {
        Color::WHITE
    };
    let width = usize::try_from(WIDTH).unwrap_or_default();
    for (column, letter) in text.chars().take(width / CELL).enumerate() {
        let glyph = BASIC_FONTS.get(letter).unwrap_or_default();
        for (row, bits) in glyph.iter().enumerate() {
            let start = (top + row) * width + column * CELL;
            let Some(line) = frame.pixels_mut().get_mut(start..start + CELL) else {
                return;
            };
            for (offset, pixel) in line.iter_mut().enumerate() {
                let color = if bits & (1 << offset) != 0 {
                    ink.premultiply().to_color_u8()
                } else {
                    Color::BLACK.premultiply().to_color_u8()
                };
                *pixel = color;
            }
        }
    }
}
