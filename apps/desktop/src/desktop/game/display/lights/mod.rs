//! The light map the loader draws and `shadowbmp` shows over the walls
//! ([`pb2_game::map_load::lighting::LightEvent`]): a bitmap of one pixel
//! per `step_size` units over the map's bounds, black with an alpha.
//!
//! The light map is made filled with `#00000001`; the shadow sprite fills
//! each casting background's rectangle black through `lightmap_ma`; the
//! map's alphas become `255 - 0.85*alpha`, and that is `light_base`. Each
//! update starts from a copy of `light_base`, draws the lamps' sprites
//! through the same matrix (a radial gradient of black over the outline
//! the lamp's rays trace), turns each alpha into `255 - alpha` and shows
//! the result; the loader caches it for the map text and a later load of
//! the same text takes the cache's pixels instead. A sprite's blur filter
//! is not drawn: the page draws a sprite's graphics without its filters.
//!
//! An alpha change reads the pixels as `getImageData` gives them, alpha
//! not premultiplied, and writes `alpha*multiplier+offset` through a
//! clamped byte array: rounded half to even, clamped to 0 to 255.
//!
//! `shadowbmp` is the first child of `graphics_3d_front`, at the light
//! map's place (the bounds' top left corner, widened by two steps) and
//! scaled by the step; the stage's drawing enlarges it with smoothing.
use crate::desktop::game::display::{Clip, DrawImage, Matrix, Operation};
use num_traits::ToPrimitive;
use pb2_game::contact::{Event, Events};
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::lighting::{LampSprite, LightEvent, LightmapMatrix, ShadowBitmap};
use tiny_skia::{
    Color, ColorU8, FillRule, GradientStop, Paint, PathBuilder, Pixmap, Point, RadialGradient,
    SpreadMode, Transform,
};

/// The light map's color when it is made, `#00000001`.
const MADE_COLOR: [u8; 4] = [0, 0, 0, 1];

/// The shadow sprite's fill, `#000000FF`.
const SHADOW_COLOR: [u8; 4] = [0, 0, 0, 255];

/// The alpha change after the shadows: `ColorTransform(1,1,1,-1*0.85,0,0,0,255)`.
const SHADOW_ALPHA: (f64, f64) = (-0.85, 255.0);

/// The alpha change after the lamps: `ColorTransform(1,1,1,-1,0,0,0,255)`.
const SHOWN_ALPHA: (f64, f64) = (-1.0, 255.0);

/// The largest byte of a clamped byte array.
const BYTE_MAX: f64 = 255.0;

/// What `shadowbmp` shows.
#[derive(Debug, Clone, Default)]
enum Shown {
    /// No `shadowbmp` yet.
    #[default]
    Nothing,
    /// The light map `light_bitmap` holds now.
    LightBitmap,
    /// A light map `light_bitmap` no longer holds, as it was when it was
    /// replaced.
    Replaced(Pixmap),
}

/// The light map's bitmaps and `shadowbmp`, followed from the loader's
/// and the lamps' events.
#[derive(Debug, Clone, Default)]
pub(crate) struct LightMapLook {
    /// `lightmap_ma`.
    matrix: Option<LightmapMatrix>,
    /// `light_bitmap`.
    bitmap: Option<Pixmap>,
    /// `light_base`.
    base: Option<Pixmap>,
    /// The cached light map.
    cache: Option<Pixmap>,
    /// The shadow sprite's rectangles.
    shadows: Vec<[f64; 4]>,
    /// What `shadowbmp` shows.
    shown: Shown,
    /// `shadowbmp`'s properties once it is on screen.
    clip: Option<ShadowBitmap>,
    /// Counts the changes of what `shadowbmp` shows.
    version: u64,
}

impl LightMapLook {
    /// Follow a frame handler's events in order: a new load takes the
    /// light map away until its light block makes one.
    pub(crate) fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            if let Event::LoadMap(made) = event {
                for found in made {
                    match found {
                        MapEvent::BackgroundShapesMade => self.clip = None,
                        MapEvent::Light(light) => self.apply(light),
                        _ => {}
                    }
                }
            }
        }
    }

    /// One step of the light map.
    fn apply(&mut self, event: &LightEvent) {
        match event {
            LightEvent::MatrixMade(matrix) => self.matrix = Some(*matrix),
            LightEvent::LightBitmapMade(width, height) => {
                self.replace_bitmap(made_bitmap(*width, *height));
                self.shadows.clear();
            }
            LightEvent::ShadowRect(rectangle) => self.shadows.push(*rectangle),
            LightEvent::ShadowsDrawn => {
                let matrix = self.drawing_matrix();
                if let Some(bitmap) = &mut self.bitmap {
                    draw_shadows(bitmap, matrix, &self.shadows);
                    transform_alpha(bitmap, SHADOW_ALPHA);
                }
                self.base.clone_from(&self.bitmap);
            }
            LightEvent::LightMapCleared => {
                let copy = self.base.clone();
                self.replace_bitmap(copy);
            }
            LightEvent::LampDrawn(_, sprite) => {
                let matrix = self.drawing_matrix();
                if let Some(bitmap) = &mut self.bitmap {
                    draw_lamp(bitmap, matrix, sprite);
                }
            }
            LightEvent::LightMapShown => {
                if let Some(bitmap) = &mut self.bitmap {
                    transform_alpha(bitmap, SHOWN_ALPHA);
                }
                self.shown = Shown::LightBitmap;
                self.changed();
            }
            LightEvent::LightMapCached => self.cache.clone_from(&self.bitmap),
            LightEvent::LightMapRestored => {
                if let Some(cache) = &self.cache {
                    self.bitmap = Some(cache.clone());
                }
                self.changed();
            }
            LightEvent::LightMapAbandoned(_) => self.base = None,
            LightEvent::ShadowBitmapMade => {
                self.shown = Shown::LightBitmap;
                self.changed();
            }
            LightEvent::ShadowBitmapShown(properties) => self.clip = Some(*properties),
            LightEvent::EdgeShapeAdded
            | LightEvent::Snow(_)
            | LightEvent::SnowShapeAdded
            | LightEvent::FlakeMade { .. }
            | LightEvent::ReadyForFirstSync
            | LightEvent::CheatWarning
            | LightEvent::ChatSound
            | LightEvent::ProtectedArraysCopied
            | LightEvent::LoadFailed { .. } => {}
        }
    }

    /// `light_bitmap` becomes a new bitmap: `shadowbmp` keeps the one it
    /// showed.
    fn replace_bitmap(&mut self, bitmap: Option<Pixmap>) {
        let previous = std::mem::replace(&mut self.bitmap, bitmap);
        if matches!(self.shown, Shown::LightBitmap) {
            self.shown = previous.map_or(Shown::Nothing, Shown::Replaced);
        }
    }

    /// What `shadowbmp` shows changed.
    fn changed(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    /// `lightmap_ma` as the context's transform, the identity before the
    /// loader makes it.
    fn drawing_matrix(&self) -> Matrix {
        self.matrix.map_or(Matrix::IDENTITY, |matrix| Matrix {
            scale_x: matrix.scale_x,
            skew_y: matrix.skew_y,
            skew_x: matrix.skew_x,
            scale_y: matrix.scale_y,
            translate_x: matrix.translate_x,
            translate_y: matrix.translate_y,
        })
    }

    /// The pixels `shadowbmp` shows, and how many times they changed.
    pub(crate) fn pixels(&self) -> (Option<&Pixmap>, u64) {
        let pixels = match &self.shown {
            Shown::Nothing => None,
            Shown::LightBitmap => self.bitmap.as_ref(),
            Shown::Replaced(pixels) => Some(pixels),
        };
        (pixels, self.version)
    }

    /// `shadowbmp` as a clip that draws its pixels from `texture` of the
    /// stage's textures, `size` pixels wide and high; `None` before it is
    /// on screen.
    pub(crate) fn clip(&self, texture: usize, size: (f64, f64)) -> Option<Clip> {
        let properties = self.clip?;
        Some(Clip {
            horizontal: properties.position_horizontal,
            vertical: properties.position_vertical,
            scale_x: properties.scale_x,
            scale_y: properties.scale_y,
            visible: properties.visible,
            graphics: Some(vec![Operation::Image(DrawImage {
                texture,
                source: (0.0, 0.0, size.0, size.1),
                destination: (0.0, 0.0, size.0, size.1),
            })]),
            ..Clip::default()
        })
    }
}

/// `new BitmapData(width, height, true, '#00000001')`: the canvas's size
/// is each number cut to a whole one.
fn made_bitmap(width: f64, height: f64) -> Option<Pixmap> {
    let mut bitmap = Pixmap::new(width.trunc().to_u32()?, height.trunc().to_u32()?)?;
    let [red, green, blue, alpha] = MADE_COLOR;
    bitmap.fill(Color::from_rgba8(red, green, blue, alpha));
    Some(bitmap)
}

/// Whether a graphics whose drawing reaches `points` (its bounds grown
/// from the origin) draws: one whose bounds are a point does not.
#[expect(clippy::float_cmp, reason = "The page compares exactly")]
fn draws_anything(points: impl Iterator<Item = (f64, f64)>) -> bool {
    let (left, top, right, bottom) = points.fold(
        (0.0, 0.0, 0.0, 0.0),
        |(left, top, right, bottom): (f64, f64, f64, f64), (horizontal, vertical)| {
            (
                left.min(horizontal),
                top.min(vertical),
                right.max(horizontal),
                bottom.max(vertical),
            )
        },
    );
    !(left == right && top == bottom)
}

/// The shadow sprite drawn into `bitmap` through `matrix`: each rectangle
/// filled with [`SHADOW_COLOR`], smoothed at the edges.
fn draw_shadows(bitmap: &mut Pixmap, matrix: Matrix, rectangles: &[[f64; 4]]) {
    let corners = rectangles
        .iter()
        .flat_map(|[left, top, width, height]| [(*left, *top), (left + width, top + height)]);
    if !draws_anything(corners) {
        return;
    }
    let Some(transform) = matrix.to_transform() else {
        return;
    };
    let [red, green, blue, alpha] = SHADOW_COLOR;
    let mut paint = Paint::default();
    paint.set_color_rgba8(red, green, blue, alpha);
    paint.anti_alias = true;
    for [left, top, width, height] in rectangles {
        let points = [
            (*left, *top),
            (left + width, *top),
            (left + width, top + height),
            (*left, top + height),
        ];
        if let Some(path) = closed_path(&points) {
            bitmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
        }
    }
}

/// A lamp's sprite drawn into `bitmap` through `matrix`: its radial
/// gradient of black (each alpha as `rgba(0,0,0,alpha)` reads it, within
/// 0 and 1) over its outline, smoothed at the edges. A gradient of no
/// radius paints nothing.
fn draw_lamp(bitmap: &mut Pixmap, matrix: Matrix, sprite: &LampSprite) {
    if !draws_anything(sprite.outline.iter().copied()) {
        return;
    }
    let Some(transform) = matrix.to_transform() else {
        return;
    };
    let Some(path) = closed_path(&sprite.outline) else {
        return;
    };
    let stops: Option<Vec<GradientStop>> = sprite
        .ratios
        .iter()
        .zip(&sprite.alphas)
        .map(|(ratio, alpha)| {
            let alpha = alpha.clamp(0.0, 1.0).to_f32()?;
            Some(GradientStop::new(
                ratio.to_f32()?,
                Color::from_rgba(0.0, 0.0, 0.0, alpha)?,
            ))
        })
        .collect();
    let (Some(stops), Some(horizontal), Some(vertical), Some(radius)) = (
        stops,
        sprite.center.0.to_f32(),
        sprite.center.1.to_f32(),
        sprite.radius.to_f32(),
    ) else {
        return;
    };
    let center = Point::from_xy(horizontal, vertical);
    let Some(shader) = RadialGradient::new(
        center,
        center,
        radius,
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    bitmap.fill_path(&path, &paint, FillRule::Winding, transform, None);
}

/// The closed path through `points`.
fn closed_path(points: &[(f64, f64)]) -> Option<tiny_skia::Path> {
    let mut path = PathBuilder::new();
    for (index, (horizontal, vertical)) in points.iter().enumerate() {
        let (horizontal, vertical) = (horizontal.to_f32()?, vertical.to_f32()?);
        if index == 0 {
            path.move_to(horizontal, vertical);
        } else {
            path.line_to(horizontal, vertical);
        }
    }
    path.close();
    path.finish()
}

/// `colorTransform(rect, ColorTransform(1,1,1,multiplier,0,0,0,offset))`:
/// each alpha, not premultiplied, becomes `alpha*multiplier+offset`
/// through a clamped byte array.
fn transform_alpha(bitmap: &mut Pixmap, (multiplier, offset): (f64, f64)) {
    for pixel in bitmap.pixels_mut() {
        let color = pixel.demultiply();
        let alpha = clamped_byte(f64::from(color.alpha()) * multiplier + offset);
        *pixel = ColorU8::from_rgba(color.red(), color.green(), color.blue(), alpha).premultiply();
    }
}

/// A number stored in a clamped byte array: `NaN` is 0, others are
/// clamped to 0 to 255 and rounded half to even.
fn clamped_byte(value: f64) -> u8 {
    if value.is_nan() {
        return 0;
    }
    value
        .clamp(0.0, BYTE_MAX)
        .round_ties_even()
        .to_u8()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
