//! The bilinear filter of the pinned browser's canvas, which `drawImage`
//! uses with image smoothing on (Skia's raster backend): each pixel of
//! the canvas the drawn rectangle covers takes the image at its center
//! mapped back into the image, between the four nearest pixels' centers,
//! the edges of the image clamped. The point is mapped back through the
//! inverse transform in single precision. Where the transform only moves
//! and scales the image, the weights are taken in sixteenths of a pixel,
//! rounded down; where it turns or skews it, in full precision.
//! Measured with `tools/oracle/fraction-draw.ts`: images moved by 0.1,
//! 0.2, 0.4 and 0.9 of a pixel, scaled by 1.5, -1.5, 0.8, 2, 0.5 and 1.25
//! down, and turned by 30 degrees agree with this filter to 1
//! (`the_fractional_draws_match_the_browsers`,
//! `the_transformed_draws_match_the_browsers`). tiny-skia's own filter
//! weighs in full precision and samples an image it only moves nearest.
//!
//! The pixels a rectangle covers: without smoothing, those between its
//! edges each rounded to `floor(edge + 0.5)`, as Skia rounds them; with
//! smoothing, each pixel by the alpha Skia's analytic antialiasing gives
//! it ([`coverage`]).
pub(crate) mod coverage;

use crate::desktop::game::display::Matrix;
use crate::desktop::game::display::sampling::coverage::coverage;
use num_traits::ToPrimitive;
use tiny_skia::{BlendMode, FilterQuality, Pixmap, PixmapPaint, PremultipliedColorU8, Transform};

/// The steps of a pixel the browser's filter weighs in.
#[cfg(test)]
const WEIGHT_STEPS: f64 = 16.0;

/// The integer weight steps of `S32_alpha_D32_filter_DX` (4-bit fixed
/// point, 0 to 16).
const STEP_SCALE: u32 = 16;

/// The bit shift of the 4-bit by 4-bit bilinear sum (`16 * 16 = 256`).
const STEP_SHIFT: u32 = 8;

/// The largest value of a channel.
const CHANNEL_TOP: f32 = 255.0;

/// Which pixels of the canvas a drawn rectangle covers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Coverage {
    /// Whole pixels: `(left, top, right, bottom)` in the canvas's pixels,
    /// the edges rounded.
    Snapped((f64, f64, f64, f64)),
    /// The corners of the rectangle in the canvas's pixels, its edges
    /// smoothed, and the rectangle `(left, top, right, bottom)` where it
    /// stays upright.
    Smoothed([(f64, f64); 4], Option<(f64, f64, f64, f64)>),
}

/// How the drawn pixels mix with the canvas's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mixing {
    /// `globalAlpha`.
    pub(crate) opacity: f32,
    /// `globalCompositeOperation`.
    pub(crate) blend_mode: BlendMode,
}

/// The weight of the pixel after a sample `fraction` past a pixel's
/// center: the fraction in sixteenths, rounded down.
#[cfg(test)]
pub(crate) fn weight(fraction: f64) -> f64 {
    (fraction * WEIGHT_STEPS).floor() / WEIGHT_STEPS
}

/// The inverse of `matrix`, `None` where it has none.
fn inverse(matrix: Matrix) -> Option<Matrix> {
    let determinant = matrix.scale_x * matrix.scale_y - matrix.skew_y * matrix.skew_x;
    if determinant == 0.0 || !determinant.is_finite() {
        return None;
    }
    Some(Matrix {
        scale_x: matrix.scale_y / determinant,
        skew_y: -matrix.skew_y / determinant,
        skew_x: -matrix.skew_x / determinant,
        scale_y: matrix.scale_x / determinant,
        translate_x: (matrix.skew_x * matrix.translate_y - matrix.scale_y * matrix.translate_x)
            / determinant,
        translate_y: (matrix.skew_y * matrix.translate_x - matrix.scale_x * matrix.translate_y)
            / determinant,
    })
}

/// How a sample outside the image's bounds wraps or clamps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TileMode {
    /// Clamp to the image's edge (`drawImage`).
    Clamp,
    /// Wrap modulo the image's size (`createPattern(..., "repeat")`).
    Repeat,
}

/// The image's pixel at `(column, row)`, clamped or wrapped by `tile`.
fn texel(image: &Pixmap, column: i64, row: i64, tile: TileMode) -> Option<PremultipliedColorU8> {
    let width = i64::from(image.width());
    let height = i64::from(image.height());
    let (column, row) = match tile {
        TileMode::Clamp => (column.clamp(0, width - 1), row.clamp(0, height - 1)),
        TileMode::Repeat => (column.rem_euclid(width), row.rem_euclid(height)),
    };
    let index = usize::try_from(row * width + column).ok()?;
    image.pixels().get(index).copied()
}

/// The filtered color of `image` at `(horizontal, vertical)` in its pixel
/// space, in single precision (`bilerp_clamp_8888`, rounded ties to even),
/// times `cover`.
fn sample_rotated(
    image: &Pixmap,
    (horizontal, vertical): (f32, f32),
    tile: TileMode,
    cover: f32,
) -> Option<PremultipliedColorU8> {
    let (column_place, row_place) = (f64::from(horizontal) - 0.5, f64::from(vertical) - 0.5);
    let (column_floor, row_floor) = (column_place.floor(), row_place.floor());
    let (column, row) = (column_floor.to_i64()?, row_floor.to_i64()?);
    let texels = [
        texel(image, column, row, tile)?,
        texel(image, column + 1, row, tile)?,
        texel(image, column, row + 1, tile)?,
        texel(image, column + 1, row + 1, tile)?,
    ];
    let fractions = (column_place - column_floor, row_place - row_floor);
    let (red, green, blue, alpha) = sample_linear(texels, fractions, cover)?;
    PremultipliedColorU8::from_rgba(red.min(alpha), green.min(alpha), blue.min(alpha), alpha)
}

/// Skia's single-precision bilinear filter (`bilerp_clamp_8888`), times
/// `cover`, rounded ties to even.
fn sample_linear(
    texels: [PremultipliedColorU8; 4],
    (fraction_x, fraction_y): (f64, f64),
    cover: f32,
) -> Option<(u8, u8, u8, u8)> {
    let weight_x = fraction_x.to_f32()?;
    let weight_y = fraction_y.to_f32()?;
    let weights = [
        (1.0 - weight_x) * (1.0 - weight_y),
        weight_x * (1.0 - weight_y),
        (1.0 - weight_x) * weight_y,
        weight_x * weight_y,
    ];
    let channel = |read: fn(PremultipliedColorU8) -> u8| {
        let sum: f32 = texels
            .iter()
            .zip(weights)
            .map(|(color, share)| f32::from(read(*color)) * share)
            .sum();
        (sum * cover)
            .round_ties_even()
            .clamp(0.0, CHANNEL_TOP)
            .to_u8()
    };
    Some((
        channel(PremultipliedColorU8::red)?,
        channel(PremultipliedColorU8::green)?,
        channel(PremultipliedColorU8::blue)?,
        channel(PremultipliedColorU8::alpha)?,
    ))
}

/// The pixels a smoothed rectangle may touch and their alphas, or a
/// snapped one's pixels, within a canvas of `size`.
fn alphas_of(coverage_kind: Coverage, size: (u32, u32)) -> Option<coverage::Alphas> {
    let clip = (
        0,
        0,
        i32::try_from(size.0).ok()?,
        i32::try_from(size.1).ok()?,
    );
    match coverage_kind {
        Coverage::Smoothed(corners, rectangle) => {
            let mut single = [(0.0_f32, 0.0_f32); 4];
            for (slot, (horizontal, vertical)) in single.iter_mut().zip(corners) {
                *slot = (horizontal.to_f32()?, vertical.to_f32()?);
            }
            let upright = match rectangle {
                Some((left, top, right, bottom)) => Some((
                    left.to_f32()?,
                    top.to_f32()?,
                    right.to_f32()?,
                    bottom.to_f32()?,
                )),
                None => None,
            };
            coverage(single, clip, upright)
        }
        Coverage::Snapped((left, top, right, bottom)) => {
            let edges = (
                left.max(0.0).to_i32()?,
                top.max(0.0).to_i32()?,
                right.min(f64::from(size.0)).to_i32()?,
                bottom.min(f64::from(size.1)).to_i32()?,
            );
            if edges.0 >= edges.2 || edges.1 >= edges.3 {
                return None;
            }
            let count = usize::try_from((edges.2 - edges.0) * (edges.3 - edges.1)).ok()?;
            Some(coverage::Alphas::full(edges, count))
        }
    }
}

/// Draw `image` onto `canvas` through `device`, the transform from the
/// image's pixels to the canvas's, filling the pixels `coverage` gives,
/// mixed by `mixing`, clamping at the image's edges. Nothing where the
/// transform has no inverse.
pub(crate) fn draw_filtered(
    canvas: &mut Pixmap,
    image: &Pixmap,
    (device, coverage_kind): (Matrix, Coverage),
    mixing: Mixing,
) -> Option<()> {
    draw_tiled(
        canvas,
        image,
        (device, coverage_kind),
        TileMode::Clamp,
        mixing,
    )
}

/// Scale factor of Skia's 32.32 fixed-point `SkFractionalInt` (`2^32`).
const FRACTIONAL_SCALE: f64 = 4_294_967_296.0;

/// Bit shift from 32.32 `SkFractionalInt` to integer texel coordinate.
const FRACTIONAL_INT_SHIFT: u32 = 32;

/// Bit shift from 32.32 `SkFractionalInt` to 4-bit bilinear weight (`0..15`).
const FRACTIONAL_WEIGHT_SHIFT: u32 = 28;

/// Bitmask for a 4-bit bilinear weight (`0..15`).
const WEIGHT_MASK: u32 = 0xF;

/// Pixels shaded per scanline chunk in Skia's `SkBitmapProcShader::shadeSpan`
/// (`BUF_MAX = 128` `uint32_t` slots: 1 for the packed Y coordinate, leaving
/// `127` X entries per chunk from `maxCountForBufferSize`).
const SHADE_SPAN_CHUNK: i32 = 127;

/// Convert a single-precision coordinate or step to Skia's 32.32 fixed-point
/// `SkFractionalInt` (`SkScalarToFractionalInt`: `trunc(x * 2^32)`).
fn scalar_to_fractional(value: f32) -> Option<i64> {
    (f64::from(value) * FRACTIONAL_SCALE).trunc().to_i64()
}

/// Sample `image` at 32.32 fixed-point coordinates `(fx, fy)` (already offset
/// by `-0.5`) using Skia's 4-bit fixed-point bilinear filter
/// (`S32_alpha_D32_filter_DX`), times `cover`.
fn sample_fractional(
    image: &Pixmap,
    (fx, fy): (i64, i64),
    tile: TileMode,
    cover: f32,
) -> Option<PremultipliedColorU8> {
    let column = fx >> FRACTIONAL_INT_SHIFT;
    let row = fy >> FRACTIONAL_INT_SHIFT;
    let weight_x = u32::try_from((fx >> FRACTIONAL_WEIGHT_SHIFT) & i64::from(WEIGHT_MASK)).ok()?;
    let weight_y = u32::try_from((fy >> FRACTIONAL_WEIGHT_SHIFT) & i64::from(WEIGHT_MASK)).ok()?;
    let texels = [
        texel(image, column, row, tile)?,
        texel(image, column + 1, row, tile)?,
        texel(image, column, row + 1, tile)?,
        texel(image, column + 1, row + 1, tile)?,
    ];
    let weights = [
        (STEP_SCALE - weight_x) * (STEP_SCALE - weight_y),
        weight_x * (STEP_SCALE - weight_y),
        (STEP_SCALE - weight_x) * weight_y,
        weight_x * weight_y,
    ];
    let channel = |read: fn(PremultipliedColorU8) -> u8| {
        let sum: u32 = texels
            .iter()
            .zip(weights)
            .map(|(color, share)| u32::from(read(*color)) * share)
            .sum();
        let filtered = sum >> STEP_SHIFT;
        if cover >= 1.0 {
            return u8::try_from(filtered).ok();
        }
        (filtered.to_f32()? * cover)
            .round_ties_even()
            .clamp(0.0, CHANNEL_TOP)
            .to_u8()
    };
    let (red, green, blue, alpha) = (
        channel(PremultipliedColorU8::red)?,
        channel(PremultipliedColorU8::green)?,
        channel(PremultipliedColorU8::blue)?,
        channel(PremultipliedColorU8::alpha)?,
    );
    PremultipliedColorU8::from_rgba(red.min(alpha), green.min(alpha), blue.min(alpha), alpha)
}

/// Draw `image` onto `canvas` through `device` with tile mode `tile`
/// (`Clamp` or `Repeat`), filling the pixels `coverage` gives, mixed by
/// `mixing`. Nothing where the transform has no inverse.
pub(crate) fn draw_tiled(
    canvas: &mut Pixmap,
    image: &Pixmap,
    (device, coverage_kind): (Matrix, Coverage),
    tile: TileMode,
    mixing: Mixing,
) -> Option<()> {
    let back = inverse(device)?;
    let single = [
        back.scale_x.to_f32()?,
        back.skew_y.to_f32()?,
        back.skew_x.to_f32()?,
        back.scale_y.to_f32()?,
        back.translate_x.to_f32()?,
        back.translate_y.to_f32()?,
    ];
    let [scale_x, skew_y, skew_x, scale_y, translate_x, translate_y] = single;
    let is_stepped = device.skew_x == 0.0 && device.skew_y == 0.0;
    let alphas = alphas_of(coverage_kind, (canvas.width(), canvas.height()))?;
    let width = u32::try_from(alphas.width).ok()?;
    let mut drawn = Pixmap::new(width, u32::try_from(alphas.height).ok()?)?;
    if is_stepped {
        let dx = scalar_to_fractional(scale_x)?;
        for (index, pixel) in drawn.pixels_mut().iter_mut().enumerate() {
            let alpha = alphas.values.get(index).copied().unwrap_or(0);
            if alpha == 0 {
                continue;
            }
            let offset = i32::try_from(index).ok()?;
            let col_offset = offset % alphas.width;
            let chunk_start = alphas.left + (col_offset / SHADE_SPAN_CHUNK) * SHADE_SPAN_CHUNK;
            let col_in_chunk = i64::from(col_offset % SHADE_SPAN_CHUNK);
            let row = alphas.top + offset / alphas.width;
            let start_fx =
                scalar_to_fractional(scale_x * (chunk_start.to_f32()? + 0.5) + translate_x - 0.5)?;
            let fx = start_fx.wrapping_add(col_in_chunk.wrapping_mul(dx));
            let fy = scalar_to_fractional(scale_y * (row.to_f32()? + 0.5) + translate_y - 0.5)?;
            *pixel = sample_fractional(image, (fx, fy), tile, f32::from(alpha) / CHANNEL_TOP)?;
        }
    } else {
        for (index, pixel) in drawn.pixels_mut().iter_mut().enumerate() {
            let alpha = alphas.values.get(index).copied().unwrap_or(0);
            if alpha == 0 {
                continue;
            }
            let offset = i32::try_from(index).ok()?;
            let column = alphas.left + offset % alphas.width;
            let row = alphas.top + offset / alphas.width;
            let center = (column.to_f32()? + 0.5, row.to_f32()? + 0.5);
            let place = (
                scale_x * center.0 + skew_x * center.1 + translate_x,
                skew_y * center.0 + scale_y * center.1 + translate_y,
            );
            *pixel = sample_rotated(image, place, tile, f32::from(alpha) / CHANNEL_TOP)?;
        }
    }
    let paint = PixmapPaint {
        opacity: mixing.opacity,
        blend_mode: mixing.blend_mode,
        quality: FilterQuality::Nearest,
    };
    canvas.draw_pixmap(
        alphas.left,
        alphas.top,
        drawn.as_ref(),
        &paint,
        Transform::identity(),
        None,
    );
    Some(())
}

/// `image` drawn with `drawImage(image, 0, 0, width, height)` into a new
/// canvas of `(width, height)`: the drawables the page makes of its
/// pictures. `None` where the canvas cannot be made.
pub(crate) fn drawn_at_size(image: &Pixmap, (width, height): (u32, u32)) -> Option<Pixmap> {
    let mut canvas = Pixmap::new(width, height)?;
    let device = Matrix::IDENTITY.scale(
        f64::from(width) / f64::from(image.width()),
        f64::from(height) / f64::from(image.height()),
    );
    let coverage_kind = Coverage::Snapped((0.0, 0.0, f64::from(width), f64::from(height)));
    let mixing = Mixing {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
    };
    draw_filtered(&mut canvas, image, (device, coverage_kind), mixing)?;
    Some(canvas)
}

#[cfg(test)]
mod tests;
