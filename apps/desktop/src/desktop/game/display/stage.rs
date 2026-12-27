//! The stage the page draws into its game canvas: the canvas is the
//! stage's 800 by 400 units at the render resolution (2), drawn with the
//! context scaled by it, and the page shows it scaled to the window.
//!
//! The stage's first child is the sky, a clip of the part of separate
//! files `sky` at the frame the level gives (`sky.currentFrame`); the
//! clips after it (the layers, the HUD and the cursor) are drawn by
//! [`crate::desktop::game::draw`] in shapes.
//!
//! The sky takes the color transform and visibility the frame handler's
//! events give it ([`SkyLook`]).
use crate::desktop::game::display::sheet::{Part, drawable_of, part_of_files};
use crate::desktop::game::display::sky::SkyLook;
use crate::desktop::game::display::{Clip, Context, Matrix, render_recursively};
use num_traits::ToPrimitive;
use std::path::{Path, PathBuf};
use tiny_skia::{Color, FilterQuality, Pixmap, PixmapPaint, Transform};

/// The render resolution, `RENDER_RESOLUTION`'s default.
pub(crate) const RENDER_RESOLUTION: f64 = 2.0;

/// The stage's size in stage units.
pub(crate) const STAGE_SIZE: (u32, u32) = (800, 400);

/// The number of files of the sky.
const SKY_FRAMES: usize = 18;

/// The sky's file of a frame, from 1.
fn sky_file(root: &Path, frame: usize) -> PathBuf {
    root.join("sky").join(format!("frame{frame:04}.jpg"))
}

/// The stage's textures and parts, loaded as the frames are first drawn.
pub(crate) struct Stage {
    /// `assets/`.
    root: PathBuf,
    /// Each texture, `None` until it is loaded.
    textures: Vec<Option<Pixmap>>,
    /// The part `sky`, its frames the textures from 0.
    sky: Part,
    /// The game canvas.
    canvas: Pixmap,
}

impl std::fmt::Debug for Stage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Stage")
    }
}

impl Stage {
    /// A stage whose files are under `root`, `assets/`; `None` where the
    /// canvas cannot be made.
    pub(crate) fn new(root: &Path) -> Option<Self> {
        let canvas_size = |units: u32| (f64::from(units) * RENDER_RESOLUTION).to_u32();
        let canvas = Pixmap::new(canvas_size(STAGE_SIZE.0)?, canvas_size(STAGE_SIZE.1)?)?;
        let placeholder_frames = vec![Pixmap::new(1, 1)?; SKY_FRAMES];
        let mut sky = part_of_files(&placeholder_frames, 0);
        for frame in &mut sky.frames {
            frame.width = 0.0;
            frame.height = 0.0;
        }
        Some(Self {
            root: root.to_path_buf(),
            textures: vec![None; SKY_FRAMES],
            sky,
            canvas,
        })
    }

    /// Load the sky's file of `frame` (from 1) once: its drawable and the
    /// frame's size. A file that does not load keeps the frame at no
    /// size, which draws nothing.
    fn load_sky_frame(&mut self, frame: usize) {
        let Some(index) = frame.checked_sub(1) else {
            return;
        };
        if self.textures.get(index).is_none_or(Option::is_some) {
            return;
        }
        let decoded = crate::desktop::media::decode_image(&sky_file(&self.root, frame)).ok();
        let Some(drawable) = decoded.as_ref().and_then(drawable_of) else {
            return;
        };
        if let Some(part_frame) = self.sky.frames.get_mut(index) {
            part_frame.width = f64::from(drawable.width());
            part_frame.height = f64::from(drawable.height());
        }
        if let Some(slot) = self.textures.get_mut(index) {
            *slot = Some(drawable);
        }
    }

    /// The display list at `sky_frame`: the stage with the sky, as `look`
    /// shows it.
    fn stage_clip(&self, sky_frame: f64, look: &SkyLook) -> Clip {
        let sky = Clip {
            graphics: self.sky.frame_graphics(sky_frame, 1.0),
            color_transform: look.color_transform,
            visible: look.visible,
            ..Clip::default()
        };
        Clip {
            children: vec![sky],
            ..Clip::default()
        }
    }

    /// Draw the stage into the game canvas, cleared, with the context
    /// scaled by the render resolution, then the canvas onto `frame`
    /// with `stage`, the transform of stage units to the frame's pixels;
    /// the sky at its frame and look.
    pub(crate) fn draw(
        &mut self,
        frame: &mut Pixmap,
        stage: Transform,
        (sky_frame, look): (f64, &SkyLook),
    ) {
        if let Some(whole) = sky_frame.to_usize() {
            self.load_sky_frame(whole);
        }
        self.canvas.fill(Color::TRANSPARENT);
        let context = Context {
            matrix: Matrix::IDENTITY.scale(RENDER_RESOLUTION, RENDER_RESOLUTION),
            ..Context::default()
        };
        render_recursively(
            &self.stage_clip(sky_frame, look),
            context,
            &mut self.canvas,
            &self.textures,
        );
        let Some(shrink) = (1.0 / RENDER_RESOLUTION).to_f32() else {
            return;
        };
        let paint = PixmapPaint {
            quality: FilterQuality::Bilinear,
            ..PixmapPaint::default()
        };
        frame.draw_pixmap(
            0,
            0,
            self.canvas.as_ref(),
            &paint,
            stage.pre_scale(shrink, shrink),
            None,
        );
    }
}
