//! The stage the page draws into its game canvas: the canvas is the
//! stage's 800 by 400 units at the render resolution (2), drawn with the
//! context scaled by it, and the page shows it scaled to the window.
//!
//! The stage's first child is the sky, a clip of the part of separate
//! files `sky` at the frame the level gives (`sky.currentFrame`); then
//! `graphics_3d` and `graphics_3d_front` with the walls
//! ([`crate::desktop::game::display::walls`]). The `game` layer between
//! them, the HUD and the cursor are drawn by
//! [`crate::desktop::game::draw`] in shapes, over the stage.
//!
//! The sky takes the color transform and visibility the frame handler's
//! events give it ([`SkyLook`]).
use crate::desktop::game::display::precache::{Precached, precache};
use crate::desktop::game::display::sheet::{Part, drawable_of, part_of_files};
use crate::desktop::game::display::sky::SkyLook;
use crate::desktop::game::display::{Clip, Context, DrawImage, Matrix, render_recursively};
use num_traits::ToPrimitive;
use pb2_game::map_load::level::EdgePanel;
use pb2_game::page::Game;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use tiny_skia::{Color, FilterQuality, Pixmap, PixmapPaint, Transform};

/// The render resolution, `RENDER_RESOLUTION`'s default.
pub(crate) const RENDER_RESOLUTION: f64 = 2.0;

/// The stage's size in stage units.
pub(crate) const STAGE_SIZE: (u32, u32) = (800, 400);

/// The number of files of the sky.
const SKY_FRAMES: usize = 18;

/// The texture of the box edge sprite's precached canvas, after the
/// sky's.
const EDGES_TEXTURE: usize = SKY_FRAMES;

/// The extensions a library bitmap's file has, tried in order.
const IMAGE_EXTENSIONS: [&str; 2] = ["png", "jpg"];

/// What the stage draws of a game at a moment.
#[derive(Debug, Clone, Copy)]
pub(crate) struct StageView<'game> {
    /// The game.
    pub(crate) game: &'game Game,
    /// The `game` clip's position at that moment.
    pub(crate) camera: (f64, f64),
    /// The sky clip's color transform and visibility.
    pub(crate) sky: &'game SkyLook,
}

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
    /// The library bitmaps by name, `None` for one that does not load.
    images: BTreeMap<&'static str, Option<Pixmap>>,
    /// The box edge fills the precached canvas was drawn from.
    edge_panels: Vec<EdgePanel>,
    /// Where the precached canvas of the box edge sprite goes, `None`
    /// where it draws nothing.
    edges_origin: Option<(f64, f64)>,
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
            textures: vec![None; SKY_FRAMES + 1],
            sky,
            canvas,
            images: BTreeMap::new(),
            edge_panels: Vec::new(),
            edges_origin: None,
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

    /// The library bitmap `name`, `images/<name>.png` or `.jpg`, loaded
    /// once.
    fn load_image(&mut self, name: &'static str) {
        if self.images.contains_key(name) {
            return;
        }
        let decoded = IMAGE_EXTENSIONS.iter().find_map(|extension| {
            let file = self.root.join("images").join(format!("{name}.{extension}"));
            if !file.exists() {
                return None;
            }
            crate::desktop::media::decode_image(&file).ok()
        });
        self.images.insert(name, decoded);
    }

    /// Precache the box edge sprite of `panels` where they changed.
    fn update_edges(&mut self, panels: &[EdgePanel]) {
        if self.edge_panels == panels {
            return;
        }
        for panel in panels {
            self.load_image(panel.texture);
        }
        let images = &self.images;
        let made: Option<Precached> =
            precache(panels, &|name| images.get(name).and_then(Option::as_ref));
        self.edges_origin = made.as_ref().map(|found| found.origin);
        if let Some(slot) = self.textures.get_mut(EDGES_TEXTURE) {
            *slot = made.map(|found| found.canvas);
        }
        self.edge_panels = panels.to_vec();
    }

    /// The box edge sprite's canvas as its clip draws it.
    fn edges_image(&self) -> Option<DrawImage> {
        let (left, top) = self.edges_origin?;
        let canvas = self.textures.get(EDGES_TEXTURE)?.as_ref()?;
        let size = (f64::from(canvas.width()), f64::from(canvas.height()));
        Some(DrawImage {
            texture: EDGES_TEXTURE,
            source: (0.0, 0.0, size.0, size.1),
            destination: (left, top, size.0, size.1),
        })
    }

    /// The display list of `view`: the stage with the sky, as its look
    /// shows it, and the walls' layers.
    fn stage_clip(&self, view: &StageView<'_>) -> Clip {
        let sky = Clip {
            graphics: self.sky.frame_graphics(view.game.level.sky_frame, 1.0),
            color_transform: view.sky.color_transform,
            visible: view.sky.visible,
            ..Clip::default()
        };
        let (back, front) = crate::desktop::game::display::walls::layers(
            view.game,
            view.camera,
            self.edges_image(),
        );
        Clip {
            children: vec![sky, back, front],
            ..Clip::default()
        }
    }

    /// Draw the stage into the game canvas, cleared, with the context
    /// scaled by the render resolution, then the canvas onto `frame`
    /// with `stage`, the transform of stage units to the frame's pixels;
    /// what it draws is `view`.
    pub(crate) fn draw(&mut self, frame: &mut Pixmap, stage: Transform, view: &StageView<'_>) {
        if let Some(whole) = view.game.level.sky_frame.to_usize() {
            self.load_sky_frame(whole);
        }
        self.update_edges(&view.game.level.edge_panels);
        self.canvas.fill(Color::TRANSPARENT);
        let context = Context {
            matrix: Matrix::IDENTITY.scale(RENDER_RESOLUTION, RENDER_RESOLUTION),
            ..Context::default()
        };
        render_recursively(
            &self.stage_clip(view),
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
