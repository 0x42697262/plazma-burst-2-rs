//! The stage the page draws into its game canvas: the canvas is the
//! stage's 800 by 400 units at the render resolution (2), drawn with the
//! context scaled by it, and the page shows it scaled to the window.
//!
//! The stage's first child is the sky, a clip of the part of separate
//! files `sky` at the frame the level gives (`sky.currentFrame`); then
//! `graphics_3d` and `graphics_3d_front` with the backgrounds
//! ([`crate::desktop::game::display::backgrounds`]), the walls
//! ([`crate::desktop::game::display::walls`]) and the light map
//! ([`crate::desktop::game::display::lights`]), and the `game` layer
//! between them with the decorations
//! ([`crate::desktop::game::display::decors`]), whose parts come from the
//! sprite sheets ([`crate::desktop::game::display::sheets`]). The rest of
//! the `game` layer, the HUD and the cursor are drawn by
//! [`crate::desktop::game::draw`] in shapes, over the stage, but the
//! HUD's bars, the stage's last children
//! ([`crate::desktop::game::display::hud`]).
//!
//! The sky takes the color transform and visibility the frame handler's
//! events give it ([`SkyLook`]).
use crate::desktop::game::display::backgrounds::BackgroundPlaces;
use crate::desktop::game::display::characters::{
    CHARACTER_PARTS, CharacterLook, CharacterParts, LabelKey,
};
use crate::desktop::game::display::color::ColorTransform;
use crate::desktop::game::display::decors::{
    DECOR_PART, DecorLook, DecorParts, DecorTextImage, DecorTextKey, EXPLOSION_PART, GLOW_PART,
    RAYS_PART, RAYS2_PART,
};
use crate::desktop::game::display::filter_cache::FilterCache;
use crate::desktop::game::display::lights::LightMapLook;
use crate::desktop::game::display::precache::{Fill, Precached, precache, precache_fills};
use crate::desktop::game::display::sheet::{Part, drawable_of, part_of_files};
use crate::desktop::game::display::sheets::SpriteSheets;
use crate::desktop::game::display::sky::SkyLook;
use crate::desktop::game::display::{Clip, Context, DrawImage, Matrix, Surface, render_recording};
use num_traits::ToPrimitive;
use pb2_game::map_load::level::{BackgroundFill, BackgroundImage, EdgePanel};
use pb2_game::page::Game;
use std::collections::BTreeMap;
use std::ops::ControlFlow;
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

/// The textures of the back and the front shared background sprites'
/// precached canvases, after the box edge sprite's.
const SHARED_BACKGROUND_TEXTURES: (usize, usize) = (EDGES_TEXTURE + 1, EDGES_TEXTURE + 2);

/// The texture of the light map `shadowbmp` shows, after the shared
/// background sprites'.
const LIGHT_TEXTURE: usize = EDGES_TEXTURE + 3;

/// The texture of the characters' health bar frame, after the light
/// map's.
const GUI_OUTLINE_TEXTURE: usize = LIGHT_TEXTURE + 1;

/// The texture of the vehicles' health bar frame, after the characters'.
const VEHICLE_GUI_OUTLINE_TEXTURE: usize = GUI_OUTLINE_TEXTURE + 1;

/// The textures the stage makes before the backgrounds' images.
const FIXED_TEXTURES: usize = VEHICLE_GUI_OUTLINE_TEXTURE + 1;

/// The font of the characters' and vehicles' labels, `px EuropeExt`.
const LABEL_FONT: &str = "EuropeExtNonBold.otf";

/// The character labels' font size: 10 units at `text_quality_scale` 3.
const LABEL_SIZE: f64 = 30.0;

/// The vehicle labels' font size: 16 units at `text_quality_scale` 3.
const VEHICLE_LABEL_SIZE: f64 = 48.0;

/// The vehicle labels' shadows: `DropShadowFilter(0, 0, 2*2, '#0000007f')`
/// and `DropShadowFilter(1*2, 1*2, 0, '#000000')`.
const VEHICLE_LABEL_SHADOWS: [crate::desktop::game::display::text::field::Shadow; 2] = [
    crate::desktop::game::display::text::field::Shadow {
        offset: (0.0, 0.0),
        blur: 4.0,
        color: [0, 0, 0, 0x7F],
    },
    crate::desktop::game::display::text::field::Shadow {
        offset: (2.0, 2.0),
        blur: 0.0,
        color: [0, 0, 0, 0xFF],
    },
];

/// The fonts of the decorations' text frames 41, 42 and 43: `px
/// EuropeExt`, `px DejaVuSansMono` and `px Roboto`.
const DECOR_TEXT_FONTS: [(usize, &str); 3] = [
    (41, "EuropeExtNonBold.otf"),
    (42, "DejaVuSansMono.ttf"),
    (43, "Roboto.ttf"),
];

/// The decorations' text size: 11 units at `text_quality_scale` 3.
const DECOR_TEXT_SIZE: f64 = 33.0;

/// Spawn text font size: 11 units at `text_quality_scale` 3.
const SPAWN_TEXT_SIZE: f64 = 33.0;

/// Spawn text default color, white (`#ffffff`).
const SPAWN_TEXT_COLOR: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];

/// Scale of a spawn text field (`1 / text_quality_scale`).
const SPAWN_TEXT_SCALE: f64 = 1.0 / 3.0;

/// Candidate paths for the Linux system font matching `Arial`, falling
/// back to the bundled Roboto web font when absent.
const ARIAL_FONT_PATHS: [&str; 3] = [
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    "/usr/share/fonts/gsfonts/NimbusSans-Regular.otf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
];

/// Candidate paths for the Linux system font matching `bold Tahoma`,
/// falling back to the bundled Roboto web font when absent.
const TAHOMA_BOLD_FONT_PATHS: [&str; 2] = [
    "/usr/share/fonts/noto/NotoSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
];

/// Fallback web font for `Arial` and `bold Tahoma` when no system match
/// is installed.
const SYSTEM_FONT_FALLBACK: &str = "Roboto.ttf";

/// Monospace web font for the hint bar and pause panel.
const MONO_FONT: &str = "DejaVuSansMono.ttf";

/// Font sizes of rich HUD text kinds (`size * text_quality_scale`).
const HUD_RICH_SIZES: (f64, f64, f64) = (30.0, 36.0, 24.0);

/// Cursor tooltip drop shadow, `DropShadowFilter(3, 3, 5, '#000000')`.
const CURSOR_TOOLTIP_SHADOW: [crate::desktop::game::display::text::field::Shadow; 1] =
    [crate::desktop::game::display::text::field::Shadow {
        offset: (3.0, 3.0),
        blur: 5.0,
        color: [0, 0, 0, 0xFF],
    }];

/// The labels' shadows: `DropShadowFilter(0, 0, 2*1.5, '#0000007f')` and
/// `DropShadowFilter(1*1.5, 1*1.5, 0, '#000000')`.
const LABEL_SHADOWS: [crate::desktop::game::display::text::field::Shadow; 2] = [
    crate::desktop::game::display::text::field::Shadow {
        offset: (0.0, 0.0),
        blur: 3.0,
        color: [0, 0, 0, 0x7F],
    },
    crate::desktop::game::display::text::field::Shadow {
        offset: (1.5, 1.5),
        blur: 0.0,
        color: [0, 0, 0, 0xFF],
    },
];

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
    /// The places of the background sprites that follow doors.
    pub(crate) backgrounds: &'game BackgroundPlaces,
    /// The light map and `shadowbmp`.
    pub(crate) lights: &'game LightMapLook,
    /// The decorations' clips and sprites.
    pub(crate) decors: &'game DecorLook,
    /// The characters' clips.
    pub(crate) characters: &'game CharacterLook,
    /// The HUD's bars.
    pub(crate) hud: &'game crate::desktop::game::display::hud::HudLook,
    /// `Date.now()` of the drawing, which the cache of filtered images
    /// keeps.
    pub(crate) time: f64,
    /// The moment the moving clips are drawn at.
    pub(crate) moment: f64,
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
    /// The backgrounds' images by their bitmap and tint (its multipliers'
    /// bits): their place in `textures` and their size.
    background_images: Vec<(BackgroundKey, LoadedImage)>,
    /// The backgrounds the shared sprites were precached from.
    background_fills: Vec<BackgroundFill>,
    /// Where the precached canvases of the back and the front shared
    /// background sprites go, `None` where one draws nothing.
    shared_origins: [Option<(f64, f64)>; 2],
    /// The change of the light map its texture was copied at.
    light_version: Option<u64>,
    /// The sprite sheets, whose drawables are added to `textures` as they
    /// load.
    sheets: SpriteSheets,
    /// The images drawn through filters.
    filtered: FilterCache,
    /// Where the health bar's frame is drawn in its clip, `None` where it
    /// could not be made.
    gui_origin: Option<(f64, f64)>,
    /// Where the vehicle health bar's frame is drawn in its clip.
    vehicle_gui_origin: Option<(f64, f64)>,
    /// The labels' font, `None` where it does not load.
    label_font: Option<crate::desktop::game::display::text::Font>,
    /// The character labels' precached canvases as their clips draw them.
    labels: BTreeMap<LabelKey, DrawImage>,
    /// The vehicle labels' precached canvases as their clips draw them.
    vehicle_labels: BTreeMap<LabelKey, DrawImage>,
    /// The six loaded lens flare library images `flare_1` to `flare_6`.
    flare_textures: [Option<crate::desktop::game::display::decors::flares::FlareTexture>; 6],
    /// The fonts of the decorations' text frames, by frame; `None` where
    /// one does not load.
    decor_fonts: BTreeMap<usize, Option<crate::desktop::game::display::text::Font>>,
    /// The decorations' text fields' precached canvases.
    decor_texts: BTreeMap<DecorTextKey, DecorTextImage>,
    /// The HUD's text fields, each precached once.
    hud_texts: BTreeMap<crate::desktop::game::display::hud::HudText, DrawImage>,
    /// Rich `htmlText` HUD fields (chat, hints, pause, tooltip).
    hud_rich_texts: BTreeMap<
        crate::desktop::game::display::hud::HudRichText,
        crate::desktop::game::display::hud::HudRichImage,
    >,
    /// Shared UI text fields (scoreboard, logs, menus).
    ui_texts: BTreeMap<crate::desktop::game::display::ui_widgets::UiText, DrawImage>,
    /// System Arial font (or bundled fallback) for spawn text effects.
    arial_font: Option<crate::desktop::game::display::text::Font>,
    /// System bold Tahoma font (or bundled fallback) for chat lines.
    tahoma_bold_font: Option<crate::desktop::game::display::text::Font>,
    /// `DejaVuSansMono` web font for the hint bar and pause panel.
    mono_font: Option<crate::desktop::game::display::text::Font>,
    /// Precached spawn text effects (`EffectClass::SpawnText`).
    spawn_texts: BTreeMap<String, crate::desktop::game::display::decors::effects::SpawnTextImage>,
    /// Snow drifts already precached into [`Stage::snow_images`].
    snow_drifts: Vec<Vec<(f64, f64, f64)>>,
    /// Precached snow drift canvases (`snow_front` children).
    snow_images: Vec<DrawImage>,
    /// Last custom-image store version uploaded into [`Stage::custom_images`].
    custom_images_version: u64,
    /// Uploaded custom-image decoration bitmaps keyed by numeric id.
    custom_images: BTreeMap<u64, DrawImage>,
    /// Uploaded custom-image background textures keyed by `(id, tint bits)`.
    custom_background_images: BTreeMap<CustomBackgroundKey, LoadedImage>,
    /// Last custom-image store version used to precache shared backgrounds.
    background_custom_version: u64,
    /// Uploaded menu screen library bitmaps (`mmenu_blur`, `logo`).
    menu_bitmaps: BTreeMap<&'static str, DrawImage>,
    /// Precached filtered equipment weapon icons keyed by `(class_name, owned)`.
    equipment_gun_icons: BTreeMap<(String, bool), DrawImage>,
}

/// A loaded image's place in the stage's textures and its width and
/// height.
type LoadedImage = (usize, (f64, f64));

/// A background's bitmap and the bits of its tint's multipliers.
type BackgroundKey = (BackgroundImage, Option<[u64; 3]>);

/// A custom-image background's numeric id and the bits of its tint's
/// multipliers.
type CustomBackgroundKey = (u64, Option<[u64; 3]>);

/// The missing image's side, `BitmapData(2,2,true,'#FF000066')`.
const MISSING_SIDE: u32 = 2;

/// The missing image's color, red, green, blue and alpha.
const MISSING_COLOR: [u8; 4] = [0xFF, 0x00, 0x00, 0x66];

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
        let mut textures = vec![None; FIXED_TEXTURES];
        let outline = crate::desktop::game::display::paths::gui::outline(
            crate::desktop::game::display::paths::gui::GuiKind::Character,
        );
        let gui_origin = outline.as_ref().map(|(_, origin)| *origin);
        if let Some(slot) = textures.get_mut(GUI_OUTLINE_TEXTURE) {
            *slot = outline.map(|(canvas, _)| canvas);
        }
        let vehicle_outline = crate::desktop::game::display::paths::gui::outline(
            crate::desktop::game::display::paths::gui::GuiKind::Vehicle,
        );
        let vehicle_gui_origin = vehicle_outline.as_ref().map(|(_, origin)| *origin);
        if let Some(slot) = textures.get_mut(VEHICLE_GUI_OUTLINE_TEXTURE) {
            *slot = vehicle_outline.map(|(canvas, _)| canvas);
        }
        Some(Self {
            root: root.to_path_buf(),
            textures,
            sky,
            canvas,
            images: BTreeMap::new(),
            edge_panels: Vec::new(),
            edges_origin: None,
            background_images: Vec::new(),
            background_fills: Vec::new(),
            shared_origins: [None, None],
            light_version: None,
            sheets: SpriteSheets::new(root),
            filtered: FilterCache::default(),
            gui_origin,
            vehicle_gui_origin,
            label_font: std::fs::read(root.join("fonts").join(LABEL_FONT))
                .ok()
                .and_then(crate::desktop::game::display::text::Font::from_bytes),
            labels: BTreeMap::new(),
            vehicle_labels: BTreeMap::new(),
            flare_textures: [None; 6],
            decor_fonts: DECOR_TEXT_FONTS
                .iter()
                .map(|(frame, file)| {
                    let font = std::fs::read(root.join("fonts").join(file))
                        .ok()
                        .and_then(crate::desktop::game::display::text::Font::from_bytes);
                    (*frame, font)
                })
                .collect(),
            decor_texts: BTreeMap::new(),
            hud_texts: BTreeMap::new(),
            hud_rich_texts: BTreeMap::new(),
            ui_texts: BTreeMap::new(),
            arial_font: load_system_or_bundled_font(&ARIAL_FONT_PATHS, root, SYSTEM_FONT_FALLBACK),
            tahoma_bold_font: load_system_or_bundled_font(
                &TAHOMA_BOLD_FONT_PATHS,
                root,
                SYSTEM_FONT_FALLBACK,
            ),
            mono_font: std::fs::read(root.join("fonts").join(MONO_FONT))
                .ok()
                .and_then(crate::desktop::game::display::text::Font::from_bytes),
            spawn_texts: BTreeMap::new(),
            snow_drifts: Vec::new(),
            snow_images: Vec::new(),
            custom_images_version: 0,
            custom_images: BTreeMap::new(),
            custom_background_images: BTreeMap::new(),
            background_custom_version: 0,
            menu_bitmaps: BTreeMap::new(),
            equipment_gun_icons: BTreeMap::new(),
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

    /// The library bitmap `name`, checking `bitmap_overrides/<name>` first
    /// then `images/<name>.png` or `.jpg`, loaded once.
    fn load_image(&mut self, name: &'static str) {
        if self.images.contains_key(name) {
            return;
        }
        let decoded = ["bitmap_overrides", "images"].iter().find_map(|folder| {
            IMAGE_EXTENSIONS.iter().find_map(|extension| {
                let file = self.root.join(folder).join(format!("{name}.{extension}"));
                if !file.exists() {
                    return None;
                }
                crate::desktop::media::decode_image(&file).ok()
            })
        });
        self.images.insert(name, decoded);
    }

    /// Cached UI text map for screen hit-testing.
    pub(crate) const fn ui_texts(
        &self,
    ) -> &BTreeMap<crate::desktop::game::display::ui_widgets::UiText, DrawImage> {
        &self.ui_texts
    }

    /// Upload and return the library bitmap `name` as a [`DrawImage`].
    fn menu_bitmap_image(&mut self, name: &'static str) -> Option<DrawImage> {
        if let Some(image) = self.menu_bitmaps.get(name) {
            return Some(*image);
        }
        self.load_image(name);
        let pixmap = self.images.get(name).cloned().flatten()?;
        let size = (f64::from(pixmap.width()), f64::from(pixmap.height()));
        self.textures.push(Some(pixmap));
        let texture = self.textures.len() - 1;
        let image = DrawImage {
            texture,
            source: (0.0, 0.0, size.0, size.1),
            destination: (0.0, 0.0, size.0, size.1),
        };
        self.menu_bitmaps.insert(name, image);
        Some(image)
    }

    /// Precache the filtered owned/unowned equipment weapon icons for the
    /// active hero's catalog.
    fn update_equipment_gun_icons(&mut self, game: &Game) {
        let hero = game.state.main_timeline.active_equipment_hero;
        let catalog = pb2_game::main_timeline::menu_screens::equipment_catalog(&game.state, hero);
        for item in catalog {
            let class_name =
                pb2_game::main_timeline::menu_screens::gun_class_for_model(&item.model);
            let key = (String::from(class_name), item.owned);
            if self.equipment_gun_icons.contains_key(&key) {
                continue;
            }
            let Some(part_name) = pb2_game::sprite_sheet::resource_part(class_name) else {
                continue;
            };
            let _ = self.sheets.part(part_name, &mut self.textures);
            let Some(draw_image) = self
                .sheets
                .loaded(part_name)
                .and_then(|part| part.frame_graphics(1.0, 1.0))
                .and_then(|ops| {
                    ops.into_iter().find_map(|op| match op {
                        crate::desktop::game::display::Operation::Image(img) => Some(img),
                        _ => None,
                    })
                })
            else {
                continue;
            };
            let Some(source_pixmap) = self
                .textures
                .get(draw_image.texture)
                .and_then(Option::as_ref)
                .cloned()
            else {
                continue;
            };
            let Some((filtered, destination)) =
                crate::desktop::game::display::screens::build_filtered_gun_icon(
                    &source_pixmap,
                    draw_image.destination,
                    item.owned,
                )
            else {
                continue;
            };
            let size = (f64::from(filtered.width()), f64::from(filtered.height()));
            self.textures.push(Some(filtered));
            let texture = self.textures.len() - 1;
            self.equipment_gun_icons.insert(
                key,
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination,
                },
            );
        }
    }

    /// Draw any non-gaming menu screen into the stage canvas and blit onto `frame`.
    pub(crate) fn draw_screen(
        &mut self,
        frame: &mut Pixmap,
        stage: Transform,
        game: &Game,
        settings: &pb2_game::page::settings::PageSettings,
        screen: &crate::desktop::game::display::screens::MenuScreenState,
        cursor: (f64, f64),
        time: f64,
    ) {
        use pb2_game::main_timeline::FrameLabel;
        let label = FrameLabel::from_frame(game.state.main_timeline_frame);
        let mmenu_blur = self.menu_bitmap_image("mmenu_blur");
        let logo = self.menu_bitmap_image("logo");
        if label == Some(FrameLabel::Menu) {
            self.load_image("mmenu");
        }
        if label == Some(FrameLabel::Campaign) {
            for part in CHARACTER_PARTS {
                let _ = self.sheets.part(part, &mut self.textures);
            }
        }
        if label == Some(FrameLabel::Equipment) || label == Some(FrameLabel::SecondEquipment) {
            self.update_equipment_gun_icons(game);
        }
        if label == Some(FrameLabel::Loading) {
            let _ = self.sheets.part(
                crate::desktop::game::display::screens::other::LOADING_LOGO_PART,
                &mut self.textures,
            );
        }
        if screen.show_cursor {
            let _ = self.sheets.part("myCursor", &mut self.textures);
        }
        let text_keys =
            crate::desktop::game::display::screens::collect_screen_texts(game, settings, screen);
        self.update_ui_texts(text_keys);
        self.canvas.fill(Color::BLACK);
        if label == Some(FrameLabel::Menu)
            && let Some(mmenu_pixmap) = self.images.get("mmenu").cloned().flatten()
            && let Some(mono_font) = self.mono_font.as_mut()
        {
            crate::desktop::game::display::screens::draw_menu_dom_layer(
                &mut self.canvas,
                RENDER_RESOLUTION,
                &mmenu_pixmap,
                mono_font,
                game,
                screen,
            );
        }
        let assets = crate::desktop::game::display::screens::ScreenAssets {
            mmenu_blur,
            logo,
            texts: &self.ui_texts,
            sheets: &self.sheets,
            gun_icons: &self.equipment_gun_icons,
        };
        let clip = crate::desktop::game::display::screens::build_screen_clip(
            game, settings, screen, cursor, &assets,
        );
        let context = Context {
            matrix: Matrix::IDENTITY.scale(RENDER_RESOLUTION, RENDER_RESOLUTION),
            ..Context::default()
        };
        let mut occlusions = Vec::new();
        let mut surface = Surface {
            canvas: &mut self.canvas,
            textures: &self.textures,
            arrays: &game.state.level_variables.arrays,
            cache: &mut self.filtered,
            time,
        };
        let _ = render_recording(&clip, context, &mut surface, &mut occlusions);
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

    /// Load each background's image once: the library bitmap, drawn
    /// through its tint where it has one, a loaded custom image (tinted
    /// when requested), or the missing image placeholder.
    fn load_backgrounds(
        &mut self,
        fills: &[BackgroundFill],
        places: &BackgroundPlaces,
        store: &crate::desktop::game::display::decors::custom_images::CustomImageStore,
    ) {
        for fill in fills {
            if let Some(custom) = places.custom_image(fill.index)
                && let Some(pixmap) = store.loaded_pixmap(custom.image)
            {
                let key = custom_background_key(custom.image, custom.tint);
                if !self.custom_background_images.contains_key(&key) {
                    let image = match custom.tint {
                        Some(multipliers) => ColorTransform::of_numbers(multipliers).apply(pixmap),
                        None => pixmap.clone(),
                    };
                    let size = (f64::from(image.width()), f64::from(image.height()));
                    self.textures.push(Some(image));
                    let index = self.textures.len() - 1;
                    self.custom_background_images.insert(key, (index, size));
                }
                continue;
            }
            let key = background_key(fill.image, fill.tint);
            if self
                .background_images
                .iter()
                .any(|(found, _)| *found == key)
            {
                continue;
            }
            let image = match fill.image {
                BackgroundImage::Library(name) => {
                    self.load_image(name);
                    self.images
                        .get(name)
                        .cloned()
                        .flatten()
                        .map(|loaded| match fill.tint {
                            Some(multipliers) => {
                                ColorTransform::of_numbers(multipliers).apply(&loaded)
                            }
                            None => loaded,
                        })
                }
                BackgroundImage::Missing => missing_image(),
            };
            let Some(image) = image else {
                continue;
            };
            let size = (f64::from(image.width()), f64::from(image.height()));
            self.textures.push(Some(image));
            let index = self.textures.len() - 1;
            self.background_images.push((key, (index, size)));
        }
    }

    /// Precache the shared background sprites of `level` where its
    /// backgrounds or loaded custom images changed.
    fn update_shared_backgrounds(
        &mut self,
        level: &pb2_game::map_load::level::Level,
        places: &BackgroundPlaces,
        custom_version: u64,
    ) {
        if self.background_fills == level.background_fills
            && self.background_custom_version == custom_version
        {
            return;
        }
        let mut made = Vec::new();
        for foreground in [false, true] {
            let fills: Vec<Fill<'_>> =
                crate::desktop::game::display::backgrounds::shared_fills(level, foreground)
                    .into_iter()
                    .map(|fill| {
                        let (left, top, width, height) = fill.rectangle;
                        Fill {
                            texture: self.image_of(fill, places),
                            translate: fill.offset,
                            corners: [
                                (left, top),
                                (left + width, top),
                                (left + width, top + height),
                                (left, top + height),
                            ],
                        }
                    })
                    .collect();
            made.push(precache_fills(&fills));
        }
        let mut made = made.into_iter();
        let (back, front) = (made.next().flatten(), made.next().flatten());
        self.shared_origins = [
            back.as_ref().map(|found| found.origin),
            front.as_ref().map(|found| found.origin),
        ];
        if let Some(slot) = self.textures.get_mut(SHARED_BACKGROUND_TEXTURES.0) {
            *slot = back.map(|found| found.canvas);
        }
        if let Some(slot) = self.textures.get_mut(SHARED_BACKGROUND_TEXTURES.1) {
            *slot = front.map(|found| found.canvas);
        }
        self.background_fills.clone_from(&level.background_fills);
        self.background_custom_version = custom_version;
    }

    /// Loaded texture slot and size for `fill`: its custom image if
    /// loaded, otherwise its library or missing-image texture.
    fn background_texture(
        &self,
        fill: &BackgroundFill,
        places: &BackgroundPlaces,
    ) -> Option<LoadedImage> {
        if let Some(custom) = places.custom_image(fill.index) {
            let key = custom_background_key(custom.image, custom.tint);
            if let Some(loaded) = self.custom_background_images.get(&key).copied() {
                return Some(loaded);
            }
        }
        let key = background_key(fill.image, fill.tint);
        self.background_images
            .iter()
            .find(|(found, _)| *found == key)
            .map(|(_, place)| *place)
    }

    /// A background's loaded image.
    fn image_of(&self, fill: &BackgroundFill, places: &BackgroundPlaces) -> Option<&Pixmap> {
        let (index, _) = self.background_texture(fill, places)?;
        self.textures.get(index)?.as_ref()
    }

    /// A precached canvas `texture` as its clip draws it at `origin`.
    fn precached_image(&self, texture: usize, origin: Option<(f64, f64)>) -> Option<DrawImage> {
        let (left, top) = origin?;
        let canvas = self.textures.get(texture)?.as_ref()?;
        let size = (f64::from(canvas.width()), f64::from(canvas.height()));
        Some(DrawImage {
            texture,
            source: (0.0, 0.0, size.0, size.1),
            destination: (left, top, size.0, size.1),
        })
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

    /// Copy the light map `shadowbmp` shows where it changed.
    fn update_light_map(&mut self, lights: &LightMapLook) {
        let (pixels, version) = lights.pixels();
        if self.light_version == Some(version) {
            return;
        }
        if let Some(slot) = self.textures.get_mut(LIGHT_TEXTURE) {
            *slot = pixels.cloned();
        }
        self.light_version = Some(version);
    }

    /// Precache each label the characters draw once: the text field of
    /// `HUD.CreateGUI`'s `txt1`, centered, with its two shadows.
    fn update_labels(&mut self, keys: Vec<LabelKey>) {
        use crate::desktop::game::display::text::field::{Align, Field, precache};
        for key in keys {
            if self.labels.contains_key(&key) {
                continue;
            }
            let Some(font) = self.label_font.as_mut() else {
                return;
            };
            let (text, color) = &key;
            let field = Field {
                text: &text.text,
                is_truthy: text.is_truthy,
                size: LABEL_SIZE,
                align: Align::Center,
                color: *color,
                shadows: &LABEL_SHADOWS,
                letter_spacing: 0.0,
            };
            let Some((canvas, (left, top))) = precache(font, &field) else {
                continue;
            };
            let size = (f64::from(canvas.width()), f64::from(canvas.height()));
            self.textures.push(Some(canvas));
            let texture = self.textures.len() - 1;
            self.labels.insert(
                key,
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (left, top, size.0, size.1),
                },
            );
        }
    }

    /// Precache each label the vehicles draw once: `HUD.CreateGUI(..., true)`.
    fn update_vehicle_labels(&mut self, keys: Vec<LabelKey>) {
        use crate::desktop::game::display::text::field::{Align, Field, precache};
        for key in keys {
            if self.vehicle_labels.contains_key(&key) {
                continue;
            }
            let Some(font) = self.label_font.as_mut() else {
                return;
            };
            let (text, color) = &key;
            let field = Field {
                text: &text.text,
                is_truthy: text.is_truthy,
                size: VEHICLE_LABEL_SIZE,
                align: Align::Center,
                color: *color,
                shadows: &VEHICLE_LABEL_SHADOWS,
                letter_spacing: 0.0,
            };
            let Some((canvas, (left, top))) = precache(font, &field) else {
                continue;
            };
            let size = (f64::from(canvas.width()), f64::from(canvas.height()));
            self.textures.push(Some(canvas));
            let texture = self.textures.len() - 1;
            self.vehicle_labels.insert(
                key,
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (left, top, size.0, size.1),
                },
            );
        }
    }

    /// Load the six lens flare library bitmaps once when the level has
    /// flares.
    fn load_flares(&mut self) {
        for (index, name) in crate::desktop::game::display::decors::flares::FLARE_IMAGES
            .iter()
            .enumerate()
        {
            if self.flare_textures.get(index).is_some_and(Option::is_some) {
                continue;
            }
            self.load_image(name);
            let Some(Some(image)) = self.images.get(name).cloned() else {
                continue;
            };
            let size = (f64::from(image.width()), f64::from(image.height()));
            self.textures.push(Some(image));
            let texture = self.textures.len() - 1;
            if let Some(slot) = self.flare_textures.get_mut(index) {
                *slot = Some((texture, size));
            }
        }
    }

    /// Precache each of the HUD's plain `EuropeExt` text fields once
    /// ([`crate::desktop::game::display::hud::HudText`]), without
    /// filters.
    fn update_hud_texts(&mut self, keys: Vec<crate::desktop::game::display::hud::HudText>) {
        use crate::desktop::game::display::hud::HudTextKind;
        use crate::desktop::game::display::text::field::{Align, Field, precache};
        for key in keys {
            if self.hud_texts.contains_key(&key) {
                continue;
            }
            let Some(font) = self.label_font.as_mut() else {
                return;
            };
            let align = match key.kind {
                HudTextKind::Caption | HudTextKind::LagLabel => Align::Left,
                HudTextKind::Value
                | HudTextKind::ButtonTight
                | HudTextKind::ButtonSpaced
                | HudTextKind::WeaponSlot => Align::Center,
            };
            let field = Field {
                text: &key.text,
                is_truthy: !key.text.is_empty(),
                size: key.kind.size(),
                align,
                color: key.color,
                shadows: &[],
                letter_spacing: key.kind.letter_spacing(),
            };
            let Some((canvas, (left, top))) = precache(font, &field) else {
                continue;
            };
            let size = (f64::from(canvas.width()), f64::from(canvas.height()));
            self.textures.push(Some(canvas));
            let texture = self.textures.len() - 1;
            self.hud_texts.insert(
                key,
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (left, top, size.0, size.1),
                },
            );
        }
    }

    /// Precache each rich `htmlText` HUD field once (chat lines, hints,
    /// chat input, pause text and cursor tooltip).
    fn update_hud_rich_texts(
        &mut self,
        keys: Vec<crate::desktop::game::display::hud::HudRichText>,
    ) {
        use crate::desktop::game::display::hud::{HudRichImage, HudRichKind};
        use crate::desktop::game::display::text::field::{Align, HtmlField, precache_html};
        let (chat_size, mono_size, tooltip_size) = HUD_RICH_SIZES;
        for key in keys {
            if self.hud_rich_texts.contains_key(&key) {
                continue;
            }
            let (font, size, align, shadows, custom_antialias) = match key.kind {
                HudRichKind::ChatLine => (
                    self.tahoma_bold_font.as_mut(),
                    chat_size,
                    Align::Left,
                    &[][..],
                    true,
                ),
                HudRichKind::ChatPrompt => (
                    self.tahoma_bold_font.as_mut(),
                    chat_size,
                    Align::Left,
                    &[][..],
                    false,
                ),
                HudRichKind::MonoCentered => (
                    self.mono_font.as_mut(),
                    mono_size,
                    Align::Center,
                    &[][..],
                    false,
                ),
                HudRichKind::CursorTooltip => (
                    self.label_font.as_mut(),
                    tooltip_size,
                    Align::Center,
                    &CURSOR_TOOLTIP_SHADOW[..],
                    false,
                ),
            };
            let Some(font) = font else {
                continue;
            };
            let field = HtmlField {
                html: &key.html,
                size,
                align,
                color: key.color,
                shadows,
                letter_spacing: 0.0,
                scale: SPAWN_TEXT_SCALE,
                custom_antialias,
            };
            let Some(precached) = precache_html(font, &field) else {
                continue;
            };
            let image = precached.canvas.map(|(canvas, (left, top))| {
                let size = (f64::from(canvas.width()), f64::from(canvas.height()));
                self.textures.push(Some(canvas));
                let texture = self.textures.len() - 1;
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (left, top, size.0, size.1),
                }
            });
            self.hud_rich_texts.insert(
                key,
                HudRichImage {
                    image,
                    stickers: precached.stickers,
                },
            );
        }
    }

    /// Precache shared UI text fields (scoreboard, logs, menus) once.
    fn update_ui_texts(&mut self, keys: Vec<crate::desktop::game::display::ui_widgets::UiText>) {
        use crate::desktop::game::display::text::field::{
            Field, HtmlField, precache, precache_html,
        };
        use crate::desktop::game::display::ui_widgets::{TEXT_QUALITY_SCALE, TEXT_SCALE, UiFont};
        for key in keys {
            if self.ui_texts.contains_key(&key) {
                continue;
            }
            let font = match key.font {
                UiFont::EuropeExt => self.label_font.as_mut(),
                UiFont::Mono => self.mono_font.as_mut(),
                UiFont::Arial => self.arial_font.as_mut(),
            };
            let Some(font) = font else {
                continue;
            };
            let pixel_size = key.size() * TEXT_QUALITY_SCALE;
            let pixel_spacing = key.letter_spacing() * TEXT_QUALITY_SCALE;
            let canvas_and_origin = if key.is_html {
                let field = HtmlField {
                    html: &key.text,
                    size: pixel_size,
                    align: key.align,
                    color: key.color,
                    shadows: &[],
                    letter_spacing: pixel_spacing,
                    scale: TEXT_SCALE,
                    custom_antialias: false,
                };
                precache_html(font, &field).and_then(|found| found.canvas)
            } else {
                let field = Field {
                    text: &key.text,
                    is_truthy: !key.text.is_empty(),
                    size: pixel_size,
                    align: key.align,
                    color: key.color,
                    shadows: &[],
                    letter_spacing: pixel_spacing,
                };
                precache(font, &field)
            };
            let Some((canvas, (left, top))) = canvas_and_origin else {
                continue;
            };
            let size = (f64::from(canvas.width()), f64::from(canvas.height()));
            self.textures.push(Some(canvas));
            let texture = self.textures.len() - 1;
            self.ui_texts.insert(
                key,
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (left, top, size.0, size.1),
                },
            );
        }
    }

    /// Precache each text field the decorations draw once: the field of
    /// the text frame, centered, without filters.
    fn update_decor_texts(&mut self, keys: Vec<DecorTextKey>) {
        use crate::desktop::game::display::text::field::{Align, Field, precache};
        for key in keys {
            if self.decor_texts.contains_key(&key) {
                continue;
            }
            let (frame, text, color) = &key;
            let Some(Some(font)) = self.decor_fonts.get_mut(frame) else {
                continue;
            };
            let field = Field {
                text,
                is_truthy: !text.is_empty(),
                size: DECOR_TEXT_SIZE,
                align: Align::Center,
                color: *color,
                shadows: &[],
                letter_spacing: 0.0,
            };
            let Some(size) = DECOR_TEXT_SIZE.to_f32() else {
                continue;
            };
            let measured = font.measure(text, (size, 0.0));
            let Some((canvas, (left, top))) = precache(font, &field) else {
                continue;
            };
            let bounds = text_bounds(measured);
            let size = (f64::from(canvas.width()), f64::from(canvas.height()));
            self.textures.push(Some(canvas));
            let texture = self.textures.len() - 1;
            self.decor_texts.insert(
                key,
                DecorTextImage {
                    image: DrawImage {
                        texture,
                        source: (0.0, 0.0, size.0, size.1),
                        destination: (left, top, size.0, size.1),
                    },
                    bounds,
                    drawn_bounds: (
                        bounds.0.floor(),
                        bounds.1.floor(),
                        bounds.2.ceil(),
                        bounds.3.ceil(),
                    ),
                },
            );
        }
    }

    /// Upload newly loaded custom-image bitmaps from `store` into the
    /// stage's texture table.
    fn update_custom_images(
        &mut self,
        store: &crate::desktop::game::display::decors::custom_images::CustomImageStore,
    ) {
        if self.custom_images_version == store.version() {
            return;
        }
        self.custom_images.clear();
        self.custom_background_images.clear();
        for (key, pixmap) in store.loaded_bitmaps() {
            let size = (f64::from(pixmap.width()), f64::from(pixmap.height()));
            self.textures.push(Some(pixmap.clone()));
            let texture = self.textures.len() - 1;
            self.custom_images.insert(
                key,
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (0.0, 0.0, size.0, size.1),
                },
            );
        }
        self.custom_images_version = store.version();
    }

    /// Precache the snow drift sprites where they changed.
    fn update_snow_drifts(&mut self, drifts: &[Vec<(f64, f64, f64)>]) {
        if self.snow_drifts == drifts {
            return;
        }
        self.snow_images.clear();
        for rects in drifts {
            let Some(made) = crate::desktop::game::display::precache::precache_snow(
                rects,
                crate::desktop::game::display::walls::SNOW_COLOR,
            ) else {
                continue;
            };
            let size = (
                f64::from(made.canvas.width()),
                f64::from(made.canvas.height()),
            );
            self.textures.push(Some(made.canvas));
            let texture = self.textures.len() - 1;
            self.snow_images.push(DrawImage {
                texture,
                source: (0.0, 0.0, size.0, size.1),
                destination: (made.origin.0, made.origin.1, size.0, size.1),
            });
        }
        self.snow_drifts = drifts.to_vec();
    }

    /// Precache each spawn text effect (`EffectClass::SpawnText`) once.
    fn update_spawn_texts(&mut self, texts: Vec<String>) {
        use crate::desktop::game::display::decors::effects::SpawnTextImage;
        use crate::desktop::game::display::text::field::{Align, HtmlField, precache_html};
        for text in texts {
            if self.spawn_texts.contains_key(&text) {
                continue;
            }
            let Some(font) = self.arial_font.as_mut() else {
                return;
            };
            let field = HtmlField {
                html: &text,
                size: SPAWN_TEXT_SIZE,
                align: Align::Left,
                color: SPAWN_TEXT_COLOR,
                shadows: &[],
                letter_spacing: 0.0,
                scale: SPAWN_TEXT_SCALE,
                custom_antialias: false,
            };
            let Some(precached) = precache_html(font, &field) else {
                continue;
            };
            let image = precached.canvas.map(|(canvas, (left, top))| {
                let size = (f64::from(canvas.width()), f64::from(canvas.height()));
                self.textures.push(Some(canvas));
                let texture = self.textures.len() - 1;
                DrawImage {
                    texture,
                    source: (0.0, 0.0, size.0, size.1),
                    destination: (left, top, size.0, size.1),
                }
            });
            self.spawn_texts.insert(
                text,
                SpawnTextImage {
                    image,
                    bounds_right: precached.bounds.2,
                },
            );
        }
    }

    /// The box edge sprite's canvas as its clip draws it.
    fn edges_image(&self) -> Option<DrawImage> {
        self.precached_image(EDGES_TEXTURE, self.edges_origin)
    }

    /// The display list of `view`: the stage with the sky, as its look
    /// shows it, and the walls' layers.
    fn stage_clip(&self, view: &StageView<'_>) -> Clip {
        let sky = Clip {
            graphics: self.sky.frame_graphics(view.game.level.sky_frame, 1.0),
            color_transform: view.sky.color_transform.clone(),
            visible: view.sky.visible,
            ..Clip::default()
        };
        let texture_of = |fill: &BackgroundFill| self.background_texture(fill, view.backgrounds);
        let shared = (
            self.precached_image(SHARED_BACKGROUND_TEXTURES.0, self.shared_origins[0]),
            self.precached_image(SHARED_BACKGROUND_TEXTURES.1, self.shared_origins[1]),
        );
        let backgrounds = crate::desktop::game::display::backgrounds::backgrounds(
            &view.game.level,
            (view.backgrounds, shared),
            (view.camera, view.game.state.game_scale),
            &texture_of,
        );
        let light_map = self
            .textures
            .get(LIGHT_TEXTURE)
            .and_then(Option::as_ref)
            .and_then(|pixels| {
                let size = (f64::from(pixels.width()), f64::from(pixels.height()));
                view.lights.clip(LIGHT_TEXTURE, size)
            });
        let parts = DecorParts {
            decor: self.sheets.loaded(DECOR_PART),
            rays: self.sheets.loaded(RAYS_PART),
            rays2: self.sheets.loaded(RAYS2_PART),
            glow: self.sheets.loaded(GLOW_PART),
            explosion: self.sheets.loaded(EXPLOSION_PART),
            texts: Some(&self.decor_texts),
            sheets: Some(&self.sheets),
            vehicle_gui: crate::desktop::game::display::decors::vehicles::VehicleGuiAssets {
                outline: self.precached_image(VEHICLE_GUI_OUTLINE_TEXTURE, self.vehicle_gui_origin),
                labels: Some(&self.vehicle_labels),
            },
            flares: self.flare_textures,
            spawn_texts: Some(&self.spawn_texts),
            custom_images: Some(&self.custom_images),
        };
        let mut character_parts = CharacterParts {
            gui_outline: self.precached_image(GUI_OUTLINE_TEXTURE, self.gui_origin),
            labels: Some(&self.labels),
            ..CharacterParts::default()
        };
        for (slot, name) in character_parts.parts.iter_mut().zip(CHARACTER_PARTS) {
            *slot = self.sheets.loaded(name);
        }
        let character_clip = |at: usize| view.characters.clip(view.game, at, &character_parts);
        let decors = view
            .decors
            .clips(view.game, (&parts, &character_clip), view.moment);
        let layers = crate::desktop::game::display::walls::layers(
            view.game,
            (view.camera, view.moment),
            (self.edges_image(), decors, view.decors.surface_links()),
            (backgrounds, light_map),
            (
                &self.snow_images,
                self.sheets
                    .loaded(crate::desktop::game::display::walls::FLAKE_PART),
            ),
        );
        let mut children = vec![
            sky,
            layers.back,
            layers.game,
            layers.front,
            view.hud.darkness(view.game),
            crate::desktop::game::display::hud::HudLook::whitness(view.game),
        ];
        let hud_parts = crate::desktop::game::display::hud::HudParts {
            plain_texts: &self.hud_texts,
            rich_texts: &self.hud_rich_texts,
            ui_texts: &self.ui_texts,
            sheets: &self.sheets,
            time: view.time,
        };
        children.extend(view.hud.clips(view.game, &hud_parts));
        Clip {
            children,
            ..Clip::default()
        }
    }

    /// The game canvas as the last drawing left it.
    #[cfg(test)]
    pub(crate) const fn canvas(&self) -> &Pixmap {
        &self.canvas
    }

    /// Draw the stage into the game canvas, cleared, with the context
    /// scaled by the render resolution, then the canvas onto `frame`
    /// with `stage`, the transform of stage units to the frame's pixels;
    /// what it draws is `view`. [`ControlFlow::Break`] where the page's
    /// drawing threw (a far background of a library image): what the
    /// canvas holds by then is shown, and the page draws nothing more.
    pub(crate) fn draw(
        &mut self,
        frame: &mut Pixmap,
        stage: Transform,
        view: &StageView<'_>,
    ) -> ControlFlow<()> {
        if let Some(whole) = view.game.level.sky_frame.to_usize() {
            self.load_sky_frame(whole);
        }
        self.update_edges(&view.game.level.edge_panels);
        self.update_snow_drifts(view.decors.snow_drifts());
        self.update_custom_images(view.decors.custom_images());
        self.load_backgrounds(
            &view.game.level.background_fills,
            view.backgrounds,
            view.decors.custom_images(),
        );
        self.update_shared_backgrounds(
            &view.game.level,
            view.backgrounds,
            view.decors.custom_images().version(),
        );
        self.update_light_map(view.lights);
        for part in view.decors.parts() {
            let _ = self.sheets.part(part, &mut self.textures);
        }
        for part in view.characters.parts() {
            let _ = self.sheets.part(part, &mut self.textures);
        }
        for part in crate::desktop::game::display::decors::projectiles::projectile_parts() {
            let _ = self.sheets.part(&part, &mut self.textures);
        }
        for record in &view.game.level.guns {
            if let Some(part) = pb2_game::sprite_sheet::resource_part(record.class) {
                let _ = self.sheets.part(part, &mut self.textures);
            }
            for part in record.rifle_status_parts.iter().chain(record.ray_parts) {
                let _ = self.sheets.part(part, &mut self.textures);
            }
        }
        let mut spawn_texts = Vec::new();
        for clip in view.game.state.ef.iter().flatten() {
            if let Some((part, _)) = pb2_game::effect::assembled_part(clip.class) {
                let _ = self.sheets.part(part, &mut self.textures);
            }
            if clip.class == pb2_game::effect::EffectClass::SpawnText
                && let Some(text) = &clip.text
            {
                spawn_texts.push(text.clone());
            }
        }
        if !view.game.state.flakes.flakes.is_empty() {
            let _ = self.sheets.part(
                crate::desktop::game::display::walls::FLAKE_PART,
                &mut self.textures,
            );
        }
        if !view.game.world.barrels.is_empty() {
            for part in crate::desktop::game::display::decors::barrels::BARREL_PARTS {
                let _ = self.sheets.part(part, &mut self.textures);
            }
        }
        if crate::desktop::game::display::decors::vehicles::has_vehicles(&view.game.world.vehicles)
        {
            for part in crate::desktop::game::display::decors::vehicles::VEHICLE_PARTS {
                let _ = self.sheets.part(part, &mut self.textures);
            }
        }
        if view
            .game
            .level
            .regions
            .iter()
            .any(|region| region.switch.is_some())
        {
            for part in crate::desktop::game::display::decors::switches::SWITCH_PARTS {
                let _ = self.sheets.part(part, &mut self.textures);
            }
        }
        if !view.game.world.flares.flare.is_empty() {
            self.load_flares();
        }
        for part in crate::desktop::game::display::hud::HUD_PARTS {
            let _ = self.sheets.part(part, &mut self.textures);
        }
        if view.hud.has_visible_chat(view.game) {
            let _ = self.sheets.part(
                crate::desktop::game::display::hud::STICKERS_PART,
                &mut self.textures,
            );
        }
        if view.game.state.frame_close.panel_shown {
            let _ = self.sheets.part(
                crate::desktop::game::display::mp_panels::HEROLIST_ICONS_PART,
                &mut self.textures,
            );
        }
        self.update_labels(view.characters.labels(view.game));
        self.update_vehicle_labels(view.decors.vehicle_labels(view.game));
        self.update_hud_texts(view.hud.texts(view.game));
        self.update_hud_rich_texts(view.hud.rich_texts(view.game));
        self.update_ui_texts(view.hud.ui_texts(view.game, view.time));
        self.update_decor_texts(view.decors.texts(view.game));
        self.update_spawn_texts(spawn_texts);
        self.canvas.fill(Color::TRANSPARENT);
        let context = Context {
            matrix: Matrix::IDENTITY.scale(RENDER_RESOLUTION, RENDER_RESOLUTION),
            ..Context::default()
        };
        let mut occlusions = Vec::new();
        let clip = self.stage_clip(view);
        let mut surface = Surface {
            canvas: &mut self.canvas,
            textures: &self.textures,
            arrays: &view.game.state.level_variables.arrays,
            cache: &mut self.filtered,
            time: view.time,
        };
        let flow = render_recording(&clip, context, &mut surface, &mut occlusions);
        view.decors.record_occlusion(&occlusions);
        let Some(shrink) = (1.0 / RENDER_RESOLUTION).to_f32() else {
            return flow;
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
        flow
    }
}

/// The bounds a centered `writeText` at the origin widens a graphics'
/// `(0, 0, 0, 0)` bounds by: the ink box `measured` gives, moved by half
/// the width (`actualBoundingBox*` of a centered text).
fn text_bounds(measured: crate::desktop::game::display::text::Measured) -> (f64, f64, f64, f64) {
    let width = f64::from(measured.width);
    let Some((left, top, right, bottom)) = measured.ink else {
        return (0.0, 0.0, 0.0, 0.0);
    };
    (
        0.0_f64.min(f64::from(left) - width / 2.0),
        0.0_f64.min(f64::from(top)),
        0.0_f64.max(f64::from(right) - width / 2.0),
        0.0_f64.max(f64::from(bottom)),
    )
}

/// The key of a background's image.
fn background_key(image: BackgroundImage, tint: Option<[f64; 3]>) -> BackgroundKey {
    (image, tint.map(|multipliers| multipliers.map(f64::to_bits)))
}

/// The key of a custom-image background's texture.
fn custom_background_key(image: u64, tint: Option<[f64; 3]>) -> CustomBackgroundKey {
    (image, tint.map(|multipliers| multipliers.map(f64::to_bits)))
}

/// Load the first existing system font from `candidates`, falling back
/// to `assets/fonts/<fallback>`.
fn load_system_or_bundled_font(
    candidates: &[&str],
    root: &Path,
    fallback: &str,
) -> Option<crate::desktop::game::display::text::Font> {
    for candidate in candidates {
        if let Ok(bytes) = std::fs::read(candidate)
            && let Some(font) = crate::desktop::game::display::text::Font::from_bytes(bytes)
        {
            return Some(font);
        }
    }
    std::fs::read(root.join("fonts").join(fallback))
        .ok()
        .and_then(crate::desktop::game::display::text::Font::from_bytes)
}

/// `BitmapData.GetMissingImageBitmapData()`: two by two pixels of
/// `#FF000066`.
fn missing_image() -> Option<Pixmap> {
    let mut image = Pixmap::new(MISSING_SIDE, MISSING_SIDE)?;
    let [red, green, blue, alpha] = MISSING_COLOR;
    image.fill(Color::from_rgba8(red, green, blue, alpha));
    Some(image)
}
