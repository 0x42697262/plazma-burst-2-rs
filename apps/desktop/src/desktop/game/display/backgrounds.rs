//! The sprites the loader draws the backgrounds into
//! ([`pb2_game::map_load::level::Level::background_fills`]).
//!
//! A background without a sprite of its own fills its rectangle in the
//! shared background sprite of its side, added to `graphics_3d` (or
//! `graphics_3d_front` in front) after the doors. The loader gives the
//! shared sprites a graphics that does not precache only where its flag
//! (always `true`) is off, so they keep a `Sprite`'s graphics, which
//! precaches ([`crate::desktop::game::display::precache`]): their fills
//! are drawn once into a canvas at one pixel a unit, which the sprite
//! draws, and the stage's resolution enlarges. The sprites of their own
//! get `new Graphics(false)` and draw their fill as it is each frame. A
//! background attached
//! to a door gets a sprite of its own, added to its layer with the
//! attachments after the shared sprites, which follows the door
//! ([`BackgroundPlaces`]). A far background without an attachment gets a
//! sprite of its own at once, before anything else of its layer; a far
//! background's sprite fills its rectangle in a prerender callback
//! ([`crate::desktop::game::display::FarFill`]), not in its graphics.
//!
//! A library bitmap under a color `c` is drawn through the color
//! transform's filter first, as the sky is
//! ([`crate::desktop::game::display::color`]).
//!
//! # Incomplete
//! A clip that follows a door is interpolated between frames at an
//! unlimited refresh rate; here it takes its place at each frame.
use crate::desktop::game::display::decors::custom_images::image_key;
use crate::desktop::game::display::{BitmapFill, Clip, DrawImage, FarFill, Operation};
use num_traits::ToPrimitive;
use pb2_game::bullet_logic::events::BulletEvent;
use pb2_game::contact::{Event, Events};
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::level::{AttachmentChild, BackgroundFill, BackgroundImage, ClipRef, Level};
use std::collections::BTreeMap;

/// Bit modulus for `ToInt32` channel extraction (`2^32`).
const INT32_MODULUS: f64 = 4_294_967_296.0;

/// Bitmask for one 8-bit RGB channel.
const CHANNEL_MASK: u32 = 0xFF;

/// Bit shifts for red and green channels in a 24-bit hex color.
const CHANNEL_SHIFTS: (u32, u32) = (16, 8);

/// Maximum 8-bit channel value and tint multiplier scale (`value / 255 * 2`).
const TINT_SCALE: (f64, f64) = (255.0, 2.0);

/// Custom image and optional RGB color-transform multipliers attached to
/// one background (`MapEvent::BackgroundCustomImage`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CustomBackground {
    /// Numeric custom-image id.
    pub(crate) image: u64,
    /// Multipliers `[r, g, b]` when the background carried a 7-unit `#rrggbb` tint.
    pub(crate) tint: Option<[f64; 3]>,
}

/// Convert `parseInt(c.substr(1), 16)` to RGB color-transform multipliers
/// `((bits >> shift) & 0xFF) / 255 * 2`.
fn custom_tint_multipliers(value: f64) -> [f64; 3] {
    let bits = if value.is_finite() && value != 0.0 {
        value
            .trunc()
            .rem_euclid(INT32_MODULUS)
            .to_u32()
            .unwrap_or(0)
    } else {
        0
    };
    let (red_shift, green_shift) = CHANNEL_SHIFTS;
    let (channel_max, scale) = TINT_SCALE;
    let channel = |shift: u32| f64::from((bits >> shift) & CHANNEL_MASK) / channel_max * scale;
    [channel(red_shift), channel(green_shift), channel(0)]
}

/// Where the background sprites that follow doors are and which
/// backgrounds wait on custom images: the place each attachment of a
/// background sprite last took, by the attachment's index in
/// `attachments`, and each custom-image background by its index in `bgx`.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct BackgroundPlaces {
    /// `x` and `y` of each moved attachment's sprite.
    places: BTreeMap<usize, (f64, f64)>,
    /// Custom image binding per background index (`bgx`).
    custom_images: BTreeMap<usize, CustomBackground>,
}

impl BackgroundPlaces {
    /// Follow a frame handler's events in order: a new load makes new
    /// sprites at the origin and records custom-image backgrounds; a
    /// sprite that follows its door takes its new place.
    pub(crate) fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            match event {
                Event::LoadMap(made) => {
                    let is_new = made
                        .iter()
                        .any(|found| matches!(found, MapEvent::BackgroundShapesMade));
                    if is_new {
                        self.places.clear();
                        self.custom_images.clear();
                    }
                    for step in made {
                        if let MapEvent::BackgroundCustomImage { index, image, tint } = step
                            && let Some(slot) = pb2_game::atom::slot(*index)
                            && let Some(key) = image_key(*image)
                        {
                            self.custom_images.insert(
                                slot,
                                CustomBackground {
                                    image: key,
                                    tint: tint.map(custom_tint_multipliers),
                                },
                            );
                        }
                    }
                }
                Event::Bullet(BulletEvent::AttachmentClipFollows(at, horizontal, vertical, _)) => {
                    if let Some(index) = pb2_game::atom::slot(*at) {
                        self.places.insert(index, (*horizontal, *vertical));
                    }
                }
                _ => {}
            }
        }
    }

    /// Custom image binding for background `index`, if any.
    pub(crate) fn custom_image(&self, index: f64) -> Option<CustomBackground> {
        let slot = pb2_game::atom::slot(index)?;
        self.custom_images.get(&slot).copied()
    }

    /// The place of the attachment `index`'s sprite: the origin until it
    /// moves.
    fn place(&self, index: usize) -> (f64, f64) {
        self.places.get(&index).copied().unwrap_or_default()
    }
}

/// The background clips of one layer, in the order the loader adds them.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct LayerBackgrounds {
    /// The far backgrounds' own sprites, added as the first pass meets
    /// them.
    pub(crate) far: Vec<Clip>,
    /// The shared background sprite.
    pub(crate) shared: Clip,
    /// The attached backgrounds' own sprites, in the order of
    /// `attachments`.
    pub(crate) attached: Vec<Clip>,
}

/// What the stage needs to draw a background's image: its place in the
/// stage's textures and its size, `None` where it is not loaded.
pub(crate) type TextureOf<'stage> = &'stage dyn Fn(&BackgroundFill) -> Option<(usize, (f64, f64))>;

/// The fill of `fill` as its graphics draw it, `None` where its image is
/// not loaded.
fn bitmap_fill(fill: &BackgroundFill, texture_of: TextureOf<'_>) -> Option<Operation> {
    let (texture, _) = texture_of(fill)?;
    let (left, top, width, height) = fill.rectangle;
    Some(Operation::Bitmap(BitmapFill {
        texture,
        translate: fill.offset,
        corners: [
            (left, top),
            (left + width, top),
            (left + width, top + height),
            (left, top + height),
        ],
    }))
}

/// The own sprite of `fill`: its graphics (empty for a far background,
/// whose callback fills it) at `place`.
fn own_sprite(
    fill: &BackgroundFill,
    place: (f64, f64),
    (camera, zoom): ((f64, f64), f64),
    texture_of: TextureOf<'_>,
) -> Clip {
    if fill.is_far {
        let found = texture_of(fill);
        let texture = match fill.image {
            BackgroundImage::Missing => found.map(|(texture, _)| texture),
            BackgroundImage::Library(_) => None,
        };
        return Clip {
            horizontal: place.0,
            vertical: place.1,
            graphics: Some(Vec::new()),
            prerender: Some(FarFill {
                texture,
                size: found.map_or((0.0, 0.0), |(_, size)| size),
                rectangle: fill.rectangle,
                camera,
                zoom,
            }),
            ..Clip::default()
        };
    }
    Clip {
        horizontal: place.0,
        vertical: place.1,
        graphics: Some(bitmap_fill(fill, texture_of).into_iter().collect()),
        ..Clip::default()
    }
}

/// The attachment index whose child is the background sprite `sprite`.
fn attachment_of(level: &Level, sprite: ClipRef) -> Option<usize> {
    level
        .attachments
        .iter()
        .position(|attachment| attachment.child == AttachmentChild::Clip(sprite))
}

/// The fills of the shared background sprite of one side, `foreground`
/// or not, in order.
pub(crate) fn shared_fills(level: &Level, foreground: bool) -> Vec<&BackgroundFill> {
    level
        .background_fills
        .iter()
        .filter(|fill| fill.sprite.is_none() && fill.foreground == foreground)
        .collect()
}

/// A shared background sprite drawing its precached canvas `canvas`
/// (none where it draws nothing).
fn shared_sprite(canvas: Option<DrawImage>) -> Clip {
    Clip {
        graphics: Some(canvas.map(Operation::Image).into_iter().collect()),
        ..Clip::default()
    }
}

/// The background clips of `graphics_3d` and `graphics_3d_front` of
/// `level`, with the `game` clip at `camera` and the zoom `zoom`; `shared`
/// the precached canvases of the back and front shared sprites.
pub(crate) fn backgrounds(
    level: &Level,
    (places, shared): (&BackgroundPlaces, (Option<DrawImage>, Option<DrawImage>)),
    view: ((f64, f64), f64),
    texture_of: TextureOf<'_>,
) -> (LayerBackgrounds, LayerBackgrounds) {
    let mut back = LayerBackgrounds {
        shared: shared_sprite(shared.0),
        ..LayerBackgrounds::default()
    };
    let mut front = LayerBackgrounds {
        shared: shared_sprite(shared.1),
        ..LayerBackgrounds::default()
    };
    let mut attached: Vec<(usize, bool, Clip)> = Vec::new();
    for fill in &level.background_fills {
        let layer = if fill.foreground {
            &mut front
        } else {
            &mut back
        };
        let Some(sprite) = fill.sprite else {
            continue;
        };
        match attachment_of(level, sprite) {
            Some(index) => {
                let clip = own_sprite(fill, places.place(index), view, texture_of);
                attached.push((index, fill.foreground, clip));
            }
            None => layer
                .far
                .push(own_sprite(fill, (0.0, 0.0), view, texture_of)),
        }
    }
    attached.sort_by_key(|(index, _, _)| *index);
    for (_, foreground, clip) in attached {
        if foreground {
            front.attached.push(clip);
        } else {
            back.attached.push(clip);
        }
    }
    (back, front)
}
