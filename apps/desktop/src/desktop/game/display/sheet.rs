//! A part of the sprite sheets and the frame logic a clip of it runs: on
//! each frame change the clip's graphics are cleared and frame
//! `currentFrame` of the part drawn, its source rectangle at its
//! registration point, at the part's resolution.
//!
//! A part of frames that are files of their own (the sky) is loaded into
//! drawables at the sheets' resolution, 2: each file is drawn, smoothed,
//! into a canvas of its size times 2 over the resolution it was made at
//! (1), rounded; the frame's size becomes the canvas's, and the part's
//! resolution 2.
use crate::desktop::game::display::{DrawImage, Operation};
use num_traits::ToPrimitive;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// The resolution the sprite sheets are kept at.
pub(crate) const SHEET_RESOLUTION: f64 = 2.0;

/// The resolution the frames of a part of separate files were made at.
const FILE_RESOLUTION: f64 = 1.0;

/// One frame of a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Frame {
    /// The drawable the frame is in, by its place in the stage's
    /// textures.
    pub(crate) texture: usize,
    /// The source rectangle's left edge.
    pub(crate) left: f64,
    /// The source rectangle's top edge.
    pub(crate) top: f64,
    /// The source rectangle's width.
    pub(crate) width: f64,
    /// The source rectangle's height.
    pub(crate) height: f64,
    /// The registration point, horizontally.
    pub(crate) registration_x: f64,
    /// The registration point, vertically.
    pub(crate) registration_y: f64,
}

/// A part: its frames and the resolution they are kept at.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Part {
    /// The frames.
    pub(crate) frames: Vec<Frame>,
    /// `scale`.
    pub(crate) scale: f64,
}

impl Part {
    /// The graphics' draw operations at frame `current_frame` (from 1)
    /// for a clip drawn at resolution `resolution`: the frame
    /// `frames[currentFrame-1]` at minus its registration point times
    /// `resolution / scale`, nothing for a frame of no width or height;
    /// `None` where the frame does not exist, on which the original
    /// throws.
    pub(crate) fn frame_graphics(
        &self,
        current_frame: f64,
        resolution: f64,
    ) -> Option<Vec<Operation>> {
        let scale = resolution / self.scale;
        let index = (current_frame - 1.0).to_usize()?;
        let frame = self.frames.get(index)?;
        if !(frame.width > 0.0 && frame.height > 0.0) {
            return Some(Vec::new());
        }
        Some(vec![Operation::Image(DrawImage {
            texture: frame.texture,
            source: (frame.left, frame.top, frame.width, frame.height),
            destination: (
                -frame.registration_x * scale,
                -frame.registration_y * scale,
                frame.width * scale,
                frame.height * scale,
            ),
        })])
    }
}

/// A file of a part of separate files in a drawable at the sheets'
/// resolution: a canvas of `round(width * 2)` by `round(height * 2)` the
/// file is drawn into, smoothed. `None` where the canvas cannot be made.
pub(crate) fn drawable_of(file: &Pixmap) -> Option<Pixmap> {
    let ratio = SHEET_RESOLUTION / FILE_RESOLUTION;
    let width = (f64::from(file.width()) * ratio).round().to_u32()?;
    let height = (f64::from(file.height()) * ratio).round().to_u32()?;
    let mut drawable = Pixmap::new(width, height)?;
    let transform = Transform::from_scale(
        (f64::from(width) / f64::from(file.width())).to_f32()?,
        (f64::from(height) / f64::from(file.height())).to_f32()?,
    );
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    drawable.draw_pixmap(0, 0, file.as_ref(), &paint, transform, None);
    Some(drawable)
}

/// A part of separate files whose drawables are the textures from
/// `first_texture` on, one a frame: each frame is its whole drawable at
/// the origin.
pub(crate) fn part_of_files(drawables: &[Pixmap], first_texture: usize) -> Part {
    Part {
        frames: drawables
            .iter()
            .enumerate()
            .map(|(offset, drawable)| Frame {
                texture: first_texture + offset,
                left: 0.0,
                top: 0.0,
                width: f64::from(drawable.width()),
                height: f64::from(drawable.height()),
                registration_x: 0.0,
                registration_y: 0.0,
            })
            .collect(),
        scale: SHEET_RESOLUTION,
    }
}
