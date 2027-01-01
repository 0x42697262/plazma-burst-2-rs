//! The decorations' clips as the page assembles and draws them
//! (`AssembleDecorMovieClip`): each a clip of the part `decor copy` at
//! the frame its label names, at its place, turn, scale, opacity and
//! visibility, through the tint case 232 gave it, behind its occlusion
//! test.
//!
//! The loader adds a decoration of depth 0 at the bottom of `game`, one
//! of depth 1 at its top and one of depth 2 at the top of
//! `graphics_3d_front`. The frame logic of some frames adds sprites to the
//! top of `graphics_3d_front` (the rays of `antigravity` and its kin, the
//! glow of the `ray_` frames, drawn additively through
//! `ColorTransform(200/255,100/255,100/255)`), and an `on_move` that
//! places them from the decoration's place, turn and scale when it runs;
//! an animation on the stage's frame listener advances their frames by
//! twice `gspeed` a tick while the decoration is visible and the game
//! runs, and shows the new frame only where the decoration's last
//! occlusion test passed. A frame change removes the sprites and the
//! animation first.
//!
//! The occlusion test (`SpriteSheets.occlusion_test`) gives the clip a
//! radius: the farthest corner of its graphics' bounds from its origin,
//! and of each child's (its custom image bitmap, a 30 by 30 bitmap where
//! no image is set), times its larger scale, doubled where it is turned;
//! the clip draws where its place is within the screen widened by that
//! radius. The result is kept as `last_occlusion_result`, which only a
//! drawing that reaches the clip writes. The radius before the clip's
//! scale and turn is kept from the first test a drawing reaches until
//! `forget_occlusion` clears it: at the end of each frame change (after
//! the frame logic) and when case 34 shows a frame or a custom image.
//!
//! Frame 15 (`ship_noir`) adds a falkok ship decoration at the top of
//! `game` (frame 71, its rays in `graphics_3d_front`) that flies in along
//! its path while its counter is below 60, and an explosion sprite as a
//! child, shown once the game explodes the ship
//! ([`pb2_game::decor_listeners`]), when the ship goes to `null` and
//! hides.
//!
//! A decoration case 408 gives a color matrix filter is drawn through it
//! after its tint; one a trigger asks to interpolate (case 300) takes the
//! samples `SetMCInterpolationData` keeps and is drawn between them while
//! the refresh rate is unlimited and the game runs.
//!
//! The text frames (`text`, `text2`, `text3`) make a text field `txt` as
//! a child each time the clip goes to one of them: 11 units in
//! `EuropeExt`, `DejaVuSansMono` or `Roboto` at `text_quality_scale` 3,
//! centered, scaled to a third. It draws once its text is set (by the
//! loader or case 231), in its color (white, or what case 232 gives); the
//! tint case 232 also gives the clip's children changes nothing on it, as
//! a graphics draws only its images through its color transform, not its
//! text. A frame change removes it. Its bounds as `measureText` gives them,
//! times a third, widen the occlusion test.
//!
//! Custom-image decorations (`custom_bitmap`, the clip's first child)
//! draw the decoded bitmap from [`custom_images`] at `(bitmap_horizontal,
//! bitmap_vertical)` while `bitmap_visible` is set, tinted by case 232;
//! their occlusion radius uses the loaded bitmap's dimensions, the
//! declared `<image>` dimensions while loading, or 30 by 30 for a
//! library decoration.
pub(crate) mod barrels;
pub(crate) mod custom_images;
pub(crate) mod effects;
pub(crate) mod flares;
pub(crate) mod guns;
pub(crate) mod projectiles;
pub(crate) mod switches;
pub(crate) mod vehicles;
pub(crate) mod water;
use crate::desktop::game::display::color::ColorTransform;
use crate::desktop::game::display::sheet::Part;
use crate::desktop::game::display::{Blending, Clip, DrawImage, Operation, bounds};
use pb2_game::bullet_logic::events::BulletEvent;
use pb2_game::contact::{Event, Events, State};
use pb2_game::level_variables::VariableValue;
use pb2_game::main_timeline::events::ScreenEvent;
use pb2_game::map_load::decor::{DecorPlacement, DecorRecord, TEXT_FRAMES, frame_of};
use pb2_game::map_load::events::MapEvent;
use pb2_game::map_load::level::ClipRef;
use pb2_game::page::Game;
use pb2_game::trigger::events::TriggerEvent;
use pb2_game::trigger::filters::ColorFilter;
use std::cell::RefCell;
use std::collections::BTreeMap;

/// The part a decoration clip shows.
pub(crate) const DECOR_PART: &str = "decor copy";

/// The text field's scale, `1 / SpriteSheets.text_quality_scale`.
const TEXT_SCALE: f64 = 1.0 / 3.0;

/// A decoration's text field clip and its share of the occlusion radius,
/// `None` while it has no graphics.
type TextChild = (Clip, Option<f64>);

/// What a text frame's field draws: the frame (which picks the font),
/// the text and the color.
pub(crate) type DecorTextKey = (usize, String, [u8; 4]);

/// A text field's precached canvas as the field draws it, and its
/// graphics' bounds as `writeText` widened them, `(x1, y1, x2, y2)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct DecorTextImage {
    /// The canvas.
    pub(crate) image: DrawImage,
    /// The bounds before `UpdateBitmapIfNeeded` floors and ceils them.
    pub(crate) bounds: (f64, f64, f64, f64),
    /// The bounds once a drawing floored and ceiled them.
    pub(crate) drawn_bounds: (f64, f64, f64, f64),
}

/// The part of the rays, `ag_rays`.
pub(crate) const RAYS_PART: &str = "rays";

/// The part of the second rays, `ag_rays2`.
pub(crate) const RAYS2_PART: &str = "rays2";

/// The part of the glow of the `ray_` frames.
pub(crate) const GLOW_PART: &str = "Symbol 67";

/// The part of `ship_noir`'s explosion.
pub(crate) const EXPLOSION_PART: &str = "Symbol 72";

/// The clip keys of the falkok ships frame 15 adds start here: the ship
/// of decoration `at` is `SHIP_KEY_OFFSET + at`.
const SHIP_KEY_OFFSET: usize = usize::MAX / 2;

/// The frame of `ship_noir`.
const SHIP_NOIR_FRAME: usize = 15;

/// The frame the falkok ship shows, `falkok_ship3`.
const SHIP_FRAME: usize = 71;

/// The frame `null` the ship goes to as it explodes.
const NULL_FRAME: usize = 12;

/// The ship's turn when it is made.
const SHIP_ROTATION: f64 = 75.0;

/// The ship's place relative to the decoration at the start and the end
/// of its flight, `(-145.85, -774.8)` and `(-5.95, -117.95)`.
const SHIP_FLIGHT: ((f64, f64), (f64, f64)) = ((-145.85, -774.8), (-5.95, -117.95));

/// The counter values the flight starts and ends at, 35 and 59.
const SHIP_TIMES: (f64, f64) = (35.0, 59.0);

/// What the flight takes off the ship's counter, 1.5.
const SHIP_DELAY: f64 = 1.5;

/// The counter below which the ship flies.
const SHIP_FLIES_BELOW: f64 = 60.0;

/// A falkok ship `ship_noir` adds to `game`, and its explosion, a child
/// of the decoration.
#[derive(Debug, Clone, PartialEq)]
struct Ship {
    /// The ship's place, turn and scale.
    placement: DecorPlacement,
    /// The ship's frame label.
    label: &'static str,
    /// The ship's `visible`.
    visible: bool,
    /// The explosion's `currentFrame`.
    explosion_frame: f64,
    /// The explosion's `visible`.
    explosion_visible: bool,
    /// The explosion's tint, which case 232 gives the decoration's
    /// children.
    explosion_tint: Option<ColorTransform>,
    /// The ship exploded on the screen.
    exploded: bool,
}

/// The multipliers of the glow's color transform.
const GLOW_TINT: [f64; 3] = [200.0 / 255.0, 100.0 / 255.0, 100.0 / 255.0];

/// The frame from which the rays loop back.
const RAYS_LOOP_END: f64 = 21.0;

/// How far the rays loop back, `21-16`.
const RAYS_LOOP_BACK: f64 = 21.0 - 16.0;

/// How many frames the animation advances per `gspeed`.
const ANIMATION_SPEED: f64 = 2.0;

/// The side of the bitmap a new `Bitmap` holds, `BitmapData(30,30)`.
const DEFAULT_BITMAP_SIDE: f64 = 30.0;

/// Degrees in half a turn.
const HALF_TURN: f64 = 180.0;

/// The depth of a decoration at the bottom of `game`.
const BACK_DEPTH: f64 = 0.0;

/// The depth of a decoration at the top of `game`.
const GAME_DEPTH: f64 = 1.0;

/// What a sprite of the frame logic is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpriteKind {
    /// `new ag_rays`, of part `rays`.
    Rays,
    /// `new ag_rays2`, of part `rays2`.
    Rays2,
    /// `new MovieClip` of part `Symbol 67`, additive and tinted.
    Glow,
}

impl SpriteKind {
    /// The part the sprite shows.
    pub(crate) const fn part(self) -> &'static str {
        match self {
            Self::Rays => RAYS_PART,
            Self::Rays2 => RAYS2_PART,
            Self::Glow => GLOW_PART,
        }
    }
}

/// The place, turn and scale of the rays relative to the decoration,
/// `mc.rays` and `mc.rays2`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Offset {
    /// `x`.
    pub(crate) horizontal: f64,
    /// `y`.
    pub(crate) vertical: f64,
    /// `rotation`.
    pub(crate) rotation: f64,
    /// `scaleX`.
    pub(crate) scale_x: f64,
    /// `scaleY`.
    pub(crate) scale_y: f64,
}

/// `mc.rays` as the frame logic resets it before each frame.
const RAYS: Offset = Offset {
    horizontal: -0.15,
    vertical: -9.35,
    rotation: 0.0,
    scale_x: 1.0,
    scale_y: 1.0,
};

/// `mc.rays2` as the frame logic resets it before each frame.
const RAYS2: Offset = Offset {
    horizontal: 0.0,
    vertical: -5.55,
    rotation: 0.0,
    scale_x: 1.0,
    scale_y: 1.0,
};

/// One step of a decoration's `on_move`: the sprite it places and how.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// The rays: turned by their own rotation too where `turned`.
    Rays {
        sprite: usize,
        offset: Offset,
        turned: bool,
    },
    /// The second rays.
    Rays2 { sprite: usize, offset: Offset },
    /// The glow, turned by `rotation` more.
    Glow { sprite: usize, rotation: f64 },
}

/// A sprite of the frame logic in `graphics_3d_front`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sprite {
    /// What it is.
    pub(crate) kind: SpriteKind,
    /// `x`.
    pub(crate) horizontal: f64,
    /// `y`.
    pub(crate) vertical: f64,
    /// `rotation`, which `+` may have made a text.
    pub(crate) rotation: VariableValue,
    /// `scaleX`.
    pub(crate) scale_x: f64,
    /// `scaleY`.
    pub(crate) scale_y: f64,
    /// `currentFrame`.
    pub(crate) current_frame: f64,
    /// The animation's frame counter, `undefined` until it first runs.
    pub(crate) progress: Option<f64>,
}

impl Sprite {
    /// A new sprite at frame 1, at the origin.
    fn new(kind: SpriteKind) -> Self {
        Self {
            kind,
            horizontal: 0.0,
            vertical: 0.0,
            rotation: VariableValue::Number(0.0),
            scale_x: 1.0,
            scale_y: 1.0,
            current_frame: 1.0,
            progress: None,
        }
    }
}

/// What a decoration's frame logic holds.
#[derive(Debug, Clone, Default, PartialEq)]
struct FrameLogic {
    /// `on_move`'s steps, `None` for `null`.
    on_move: Option<Vec<Step>>,
    /// The sprites it added, by id.
    sprites: Vec<usize>,
    /// The animation listens to the stage's frames.
    animated: bool,
}

/// A child of `graphics_3d_front` the decorations add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrontChild {
    /// A decoration of depth 2.
    Decor(usize),
    /// A sprite of the frame logic.
    Sprite(usize),
    /// A lens flare clip added during level load.
    Flare(usize),
    /// What the loader adds after the decorations: the shared and attached
    /// front backgrounds, the textures around the map.
    LoadEnd,
    /// The clip of effect slot `at`.
    Effect(usize),
    /// The clip of projectile slot `at`.
    Projectile(usize),
    /// The glow of projectile slot `at`.
    ProjectileGlow(usize),
    /// The base of projectile slot `at`, which its frame 21 adds.
    ProjectileBase(usize),
}

/// A child of the `game` layer this look orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GameChild {
    /// The clip of decoration `at`.
    Decor(usize),
    /// The falkok ship of decoration `at`.
    Ship(usize),
    /// The switch clip of region `at`.
    Switch(usize),
    /// The clip of barrel `at`.
    Barrel(usize),
    /// The clip of vehicle `at`.
    Vehicle(usize),
    /// The clip of character `at`, which the loader adds at the top.
    Character(usize),
    /// The clip of effect slot `at`
    /// ([`crate::desktop::game::display::decors::effects`]).
    Effect(usize),
    /// The clip of gun `at`
    /// ([`crate::desktop::game::display::decors::guns`]).
    Gun(usize),
    /// The clip of projectile slot `at`
    /// ([`crate::desktop::game::display::decors::projectiles`]).
    Projectile(usize),
}

/// The decorations' clips and their sprites, as the page's events make
/// them, and the order of the children of `game`.
#[derive(Debug, Default)]
pub(crate) struct DecorLook {
    /// The decorations, their ships, switches, barrels, vehicles,
    /// characters, guns, effects and projectiles in `game`, bottom first.
    game_layer: Vec<GameChild>,
    /// The effects' clips' interpolation samples.
    effect_samples: crate::desktop::game::display::decors::effects::EffectSamples,
    /// What the events set of the projectiles' clips.
    projectiles: crate::desktop::game::display::decors::projectiles::ProjectileLooks,
    /// What the events set of the guns' children, by gun.
    gun_children: BTreeMap<usize, crate::desktop::game::display::decors::guns::GunChildren>,
    /// What the events set of the barrel clips.
    barrels: crate::desktop::game::display::decors::barrels::BarrelLooks,
    /// What the events set of the vehicle clips.
    vehicles: crate::desktop::game::display::decors::vehicles::VehicleLooks,
    /// What the events set of the region switch clips.
    switches: crate::desktop::game::display::decors::switches::SwitchLooks,
    /// What the events set of the lens flare clips.
    flares: crate::desktop::game::display::decors::flares::FlareLooks,
    /// Shown water clips in `graphics_3d_front` order (after `shadowbmp`).
    waters: Vec<usize>,
    /// Snow drift sprites added to the snow layer at the top of
    /// `graphics_3d`: each entry is one drift's `(left, top, radius)`
    /// circles.
    snow_drifts: Vec<Vec<(f64, f64, f64)>>,
    /// Per-level custom images backed by the local disk cache.
    custom_images: crate::desktop::game::display::decors::custom_images::CustomImageStore,
    /// Interpolation samples of the visible doors' surface links.
    surface_links: crate::desktop::game::display::decors::water::SurfaceLinkSamples,
    /// `fps_now` when the last frame handler started, for vehicle `gui`.
    fps_now: f64,
    /// The children of `graphics_3d_front` the decorations add, bottom
    /// first.
    front_layer: Vec<FrontChild>,
    /// The level's load is due to end its part of `graphics_3d_front`.
    load_pending: bool,
    /// Each decoration's frame logic.
    logic: BTreeMap<usize, FrameLogic>,
    /// Each sprite, by id; `None` once removed.
    sprites: Vec<Option<Sprite>>,
    /// Each decoration's tint.
    tints: BTreeMap<usize, ColorTransform>,
    /// The text frame of each decoration whose text field is its child.
    text_fields: BTreeMap<usize, usize>,
    /// Each decoration's color matrix filter (case 408).
    filters: BTreeMap<usize, ColorFilter>,
    /// `last_occlusion_result` of each decoration, true until a drawing
    /// tests it.
    occlusion: RefCell<BTreeMap<usize, bool>>,
    /// The occlusion radius of each clip (before its scale and turn) as
    /// its first test after `forget_occlusion` found it.
    radii: RefCell<BTreeMap<usize, f64>>,
    /// The radius each clip's test of the last built display list found,
    /// kept where the drawing reaches the test.
    found_radii: RefCell<BTreeMap<usize, f64>>,
    /// What each decoration's text field held, and its count of
    /// `UpdateGraphics` runs, when a drawing last drew it: its graphics'
    /// bounds stay floored and ceiled until the count moves.
    drawn_texts: RefCell<BTreeMap<usize, (DecorTextKey, u32)>>,
    /// What each decoration's text field holds in the last built display
    /// list, and its count of `UpdateGraphics` runs.
    found_texts: RefCell<BTreeMap<usize, (DecorTextKey, u32)>>,
    /// The falkok ship of each decoration at `ship_noir`.
    ships: BTreeMap<usize, Ship>,
    /// The interpolation samples of each decoration a trigger asked to
    /// interpolate (`interpolation_data`, newest first), the decorations in
    /// `MovieClip.interpolated_mcs`.
    interpolation: BTreeMap<usize, Vec<InterpolationSample>>,
}

/// A sample `SetMCInterpolationData` keeps.
#[derive(Debug, Clone, Copy, PartialEq)]
struct InterpolationSample {
    /// `x`.
    horizontal: f64,
    /// `y`.
    vertical: f64,
    /// `rot`, in radians.
    rotation: f64,
    /// `rot_sin`.
    sine: f64,
    /// `rot_cos`.
    cosine: f64,
    /// `t`.
    time: f64,
}

/// `MAX_INTERPOLATION_SAMPLES`.
const INTERPOLATION_SAMPLES: usize = 2;

/// `MAX_INTERPOLATION_MORPH`.
const MAX_MORPH: f64 = 2.0;

/// `SetMCInterpolationData(time)` of a clip at `(horizontal, vertical)`
/// turned by `rotation` degrees, onto its samples `data`.
#[expect(clippy::float_cmp, reason = "The page compares exactly")]
fn add_sample(
    data: &mut Vec<InterpolationSample>,
    time: f64,
    ((horizontal, vertical), rotation): ((f64, f64), f64),
) {
    let angle = rotation * DEGREES_TO_RADIANS;
    if let Some(first) = data.first_mut().filter(|first| first.time == time) {
        *first = InterpolationSample {
            horizontal,
            vertical,
            rotation: angle,
            sine: angle.sin(),
            cosine: angle.cos(),
            time,
        };
        return;
    }
    if data.len() == INTERPOLATION_SAMPLES {
        let Some(added) = data.first().copied() else {
            return;
        };
        let mut newest = InterpolationSample {
            horizontal,
            vertical,
            time,
            ..added
        };
        if added.rotation != angle {
            newest.rotation = angle;
            newest.sine = angle.sin();
            newest.cosine = angle.cos();
        }
        *data = vec![newest, added];
        return;
    }
    data.insert(
        0,
        InterpolationSample {
            horizontal,
            vertical,
            rotation: angle,
            sine: angle.sin(),
            cosine: angle.cos(),
            time,
        },
    );
    data.truncate(INTERPOLATION_SAMPLES);
}

/// `Math.PI/180`.
const DEGREES_TO_RADIANS: f64 = core::f64::consts::PI / 180.0;

/// `SetEnabledInterpolatedPosition(true, time)` of a clip at `place`
/// turned by `rotation`: between its last two samples, its turn from
/// their sines and cosines where it is not the newest sample's.
fn interpolated(
    data: &[InterpolationSample],
    time: f64,
    (place, rotation): ((f64, f64), &VariableValue),
) -> ((f64, f64), Option<f64>) {
    let (Some(last), Some(previous)) = (data.first(), data.get(1)) else {
        return (place, None);
    };
    let mut morph = (time - last.time) / (last.time - previous.time);
    if morph > MAX_MORPH {
        morph = MAX_MORPH;
    }
    let morph_inverse = 1.0 - morph;
    let moved = (
        last.horizontal * morph + previous.horizontal * morph_inverse,
        last.vertical * morph + previous.vertical * morph_inverse,
    );
    if rotation.strictly_equals_number(last.rotation) {
        return (moved, None);
    }
    let sine = last.sine * morph + previous.sine * morph_inverse;
    let cosine = last.cosine * morph + previous.cosine * morph_inverse;
    (moved, Some(sine.atan2(cosine) / DEGREES_TO_RADIANS))
}

impl DecorLook {
    /// Follow the events of the page in order, made while `fps_now` held
    /// `fps_now`.
    pub(crate) fn follow_at(&mut self, events: &Events, fps_now: f64) {
        self.fps_now = fps_now;
        self.follow(events);
    }

    /// Follow the events of the page in order.
    pub(crate) fn follow(&mut self, events: &Events) {
        for event in &events.0 {
            self.follow_event(event);
        }
    }

    /// Follow one event of the page.
    fn follow_event(&mut self, event: &Event) {
        match event {
            Event::Screen(ScreenEvent::CreateGameHud) => {
                let mut custom_images = std::mem::take(&mut self.custom_images);
                custom_images.clear();
                *self = Self {
                    load_pending: true,
                    fps_now: self.fps_now,
                    custom_images,
                    ..Self::default()
                };
            }
            Event::LoadMap(made) => {
                for step in made {
                    self.follow_load(step);
                }
                if self.load_pending {
                    self.front_layer.push(FrontChild::LoadEnd);
                    self.load_pending = false;
                }
            }
            Event::Trigger(TriggerEvent::DecorFrame(index, label, placement)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.change_frame(at, frame_of(label), placement);
                }
            }
            Event::Trigger(TriggerEvent::DecorOnMove(index, placement)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.run_on_move(at, placement);
                }
            }
            Event::DecorInterpolation(time, samples) => {
                for (index, place, rotation) in samples {
                    if let Some(at) = pb2_game::atom::slot(*index) {
                        let data = self.interpolation.entry(at).or_default();
                        add_sample(data, *time, (*place, *rotation));
                    }
                }
            }
            Event::EffectPlaced(index, class) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.place_effect(at, *class);
                }
            }
            Event::RemoveEffect(index) | Event::EffectEndReached(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.remove_effect(at);
                }
            }
            Event::AddProjectileClip(index, layer, place) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.add_projectile(at, (*layer, *place));
                }
            }
            Event::HideProjectileClip(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.hide_projectile(at, true);
                }
            }
            Event::RemoveProjectileClip(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.remove_projectile(at);
                }
            }
            Event::ProjectileFrameChanged(index, frame) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.change_projectile_frame(at, *frame);
                }
            }
            Event::PlaceProjectileGlow(index, place, scales) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.place_projectile_glow(at, (*place, *scales));
                }
            }
            Event::Bullet(BulletEvent::ShowClip(index)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.hide_projectile(at, false);
                }
            }
            Event::Bullet(BulletEvent::SampleClip(index, time)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.sample_projectile(at, *time);
                }
            }
            Event::Bullet(BulletEvent::ClearClipInterpolation(index)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.clear_projectile_samples(at);
                }
            }
            Event::Bullet(BulletEvent::HideFlare(index)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.flares.set_scale_x(at, 0.0);
                }
            }
            Event::Bullet(BulletEvent::ShowFlare(index)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.flares.set_scale_x(at, 1.0);
                }
            }
            Event::FlareInterpolation(index, time) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.flares.sample(at, *time);
                }
            }
            Event::Trigger(TriggerEvent::FlareColor(index, red, green, blue)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.flares.set_tint(at, [*red, *green, *blue]);
                }
            }
            Event::BarrelFrame(index, frame, _) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.barrels.set_frame(at, *frame);
                }
            }
            Event::RemoveBarrelClip(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.game_layer
                        .retain(|child| *child != GameChild::Barrel(at));
                    self.barrels.remove(at);
                }
            }
            Event::SampleBarrelClips(index, time) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.barrels.sample(at, *time);
                }
            }
            Event::VehicleFrame(index, frame) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_frame(at, *frame);
                }
            }
            Event::VehicleRotation(index, rotation) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_rotation(at, *rotation);
                }
            }
            Event::VehicleBodyScale(index, scale) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_body_scale(at, *scale);
                }
            }
            Event::VehicleBodyTurn(index, rotation) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_body_turn(at, *rotation);
                }
            }
            Event::VehicleBodyLift(index, vertical) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_body_lift(at, *vertical);
                }
            }
            Event::PlaceCarWheels(index, wheels) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.place_wheels(at, *wheels);
                }
            }
            Event::WalkerLegsSide(index, side) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_walker_side(at, *side);
                }
            }
            Event::PlaceWalkerLegs(index, legs) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.place_walker_legs(at, *legs);
                }
            }
            Event::PlaceCapsuleCaps(index, caps) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.place_caps(at, *caps);
                }
            }
            Event::PlaceRopeSegment(index, segment, values) => {
                if let (Some(at), Some(seg)) =
                    (pb2_game::atom::slot(*index), pb2_game::atom::slot(*segment))
                {
                    self.vehicles.place_rope_segment(at, seg, *values);
                }
            }
            Event::VehicleNameColor(index, color) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_label_color(at, *color);
                }
            }
            Event::Trigger(TriggerEvent::VehicleLabel(index, value)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_label(at, value.clone());
                }
            }
            Event::UpdateVehicleHealthBar(index, hea, hmax, gspeed) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles
                        .update_health_bar(at, (*hea, *hmax), *gspeed, self.fps_now);
                }
            }
            Event::SampleVehicleClips(index, time) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.sample(at, *time);
                }
            }
            Event::VehicleVisible(index, visible) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.vehicles.set_visible(at, *visible);
                }
            }
            Event::RegionButton(index, state)
            | Event::Trigger(TriggerEvent::RegionButton(index, state)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.switches.set_state(at, *state);
                    self.forget_occlusion(
                        crate::desktop::game::display::decors::switches::SWITCH_KEY_OFFSET + at,
                    );
                }
            }
            Event::AnimateRegionButton(index, gspeed) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    let key =
                        crate::desktop::game::display::decors::switches::SWITCH_KEY_OFFSET + at;
                    let is_on_screen = self.last_occlusion_result(key);
                    if self.switches.animate(at, *gspeed, is_on_screen) {
                        self.forget_occlusion(key);
                    }
                }
            }
            Event::PlaceSurfaceLink(index, horizontal, vertical, time) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.surface_links
                        .queue(at, (*horizontal, *vertical), *time);
                }
            }
            Event::RemoveGunClip(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.game_layer.retain(|child| *child != GameChild::Gun(at));
                    self.gun_children.remove(&at);
                }
            }
            Event::RifleStatusFrame(index, frame) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.gun_children
                        .entry(at)
                        .or_default()
                        .set_status_frame(*frame);
                }
            }
            Event::RifleStatusVisible(index, visible) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.gun_children
                        .entry(at)
                        .or_default()
                        .set_status_visible(*visible);
                }
            }
            Event::ShowGunRay(index, place, scale, turn) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.gun_children
                        .entry(at)
                        .or_default()
                        .show_ray((*place, *scale, *turn));
                }
            }
            Event::HideGunRay(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.gun_children.entry(at).or_default().hide_ray();
                }
            }
            Event::InterpolateEffect(index, time) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.sample_effect(at, *time);
                }
            }
            Event::RemoveCharacterClip(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.game_layer
                        .retain(|child| *child != GameChild::Character(at));
                }
            }
            Event::ClearInterpolatedClips => {
                for data in self.interpolation.values_mut() {
                    data.clear();
                }
                self.barrels.clear_samples();
                self.vehicles.clear_samples();
                self.flares.clear_samples();
                self.surface_links.clear();
            }
            Event::Trigger(TriggerEvent::DecorShapes(index)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.forget_occlusion(at);
                }
            }
            Event::Trigger(TriggerEvent::DecorColorFilter(index, filter)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.filters.insert(at, filter.clone());
                }
            }
            Event::Trigger(TriggerEvent::DecorTint(index, red, green, blue)) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    let tint = ColorTransform::of_numbers([*red, *green, *blue]);
                    self.tints.insert(at, tint.clone());
                    if let Some(ship) = self.ships.get_mut(&at) {
                        ship.explosion_tint = Some(tint);
                    }
                }
            }
            _ => {}
        }
    }

    /// Follow one step of the loader.
    fn follow_load(&mut self, step: &MapEvent) {
        match step {
            MapEvent::DecorMade { index, depth } => {
                let Some(at) = pb2_game::atom::slot(*index) else {
                    return;
                };
                let is_back = *depth == BACK_DEPTH;
                let is_game = *depth == GAME_DEPTH;
                if is_back {
                    self.game_layer.insert(0, GameChild::Decor(at));
                } else if is_game {
                    self.game_layer.push(GameChild::Decor(at));
                } else {
                    self.front_layer.push(FrontChild::Decor(at));
                }
                self.logic.insert(at, FrameLogic::default());
            }
            MapEvent::DecorFrame {
                index,
                label,
                placement,
            } => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.change_frame(at, frame_of(label), placement);
                }
            }
            MapEvent::DecorMoved(index, placement) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.run_on_move(at, placement);
                }
            }
            MapEvent::ClipMade(ClipRef::Switch(at)) => {
                self.game_layer.insert(0, GameChild::Switch(*at));
                self.switches.insert(*at);
            }
            MapEvent::ClipMade(ClipRef::Barrel(at)) => {
                if !self.game_layer.contains(&GameChild::Barrel(*at)) {
                    self.game_layer.push(GameChild::Barrel(*at));
                }
                self.barrels.insert(*at);
            }
            MapEvent::BarrelGlass { barrel, .. } => {
                if let Some(at) = pb2_game::atom::slot(*barrel) {
                    if !self.game_layer.contains(&GameChild::Barrel(at)) {
                        self.game_layer.push(GameChild::Barrel(at));
                    }
                    self.barrels.insert(at);
                }
            }
            MapEvent::ClipMade(ClipRef::Vehicle(at)) => {
                self.game_layer.push(GameChild::Vehicle(*at));
                self.vehicles.insert(*at);
            }
            MapEvent::VehicleOriginHidden(ClipRef::Vehicle(at)) => {
                self.vehicles.hide_origin(*at);
            }
            MapEvent::VehicleGuiHidden(ClipRef::Vehicle(at)) => {
                self.vehicles.hide_gui(*at);
            }
            MapEvent::VehicleLabel {
                vehicle: ClipRef::Vehicle(at),
                text,
            } => {
                self.vehicles
                    .set_label(*at, VariableValue::Text(text.clone()));
            }
            MapEvent::VehicleBodyScaled {
                vehicle: ClipRef::Vehicle(at),
                scale,
            } => {
                self.vehicles.set_body_scale(*at, *scale);
            }
            MapEvent::WalkerLegsPlaced {
                vehicle: ClipRef::Vehicle(at),
                side,
            } => {
                self.vehicles.set_walker_side(*at, *side);
            }
            MapEvent::WaterShown(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.waters.insert(0, at);
                }
            }
            MapEvent::FlareMade(index) => {
                if let Some(at) = pb2_game::atom::slot(*index) {
                    self.front_layer.push(FrontChild::Flare(at));
                    self.flares.insert(at);
                }
            }
            MapEvent::ClipMade(ClipRef::Character(at)) => {
                self.game_layer.push(GameChild::Character(*at));
            }
            MapEvent::ClipMade(ClipRef::Gun(at)) => {
                self.game_layer.push(GameChild::Gun(*at));
                self.gun_children.remove(at);
            }
            MapEvent::Light(pb2_game::map_load::lighting::LightEvent::Snow(rects)) => {
                self.snow_drifts.push(rects.clone());
            }
            MapEvent::CustomImageRequested {
                id,
                width,
                height,
                url,
                ..
            } => {
                self.custom_images.request(*id, (*width, *height), url);
            }
            MapEvent::Simulation(event) => self.follow_event(event),
            _ => {}
        }
    }

    /// Snow drift circles collected during `LoadMap`.
    pub(crate) fn snow_drifts(&self) -> &[Vec<(f64, f64, f64)>] {
        &self.snow_drifts
    }

    /// Per-level custom images backed by the local disk cache.
    pub(crate) const fn custom_images(
        &self,
    ) -> &crate::desktop::game::display::decors::custom_images::CustomImageStore {
        &self.custom_images
    }

    /// Mutable access to the custom-image store for tests.
    #[cfg(test)]
    pub(crate) const fn custom_images_mut(
        &mut self,
    ) -> &mut crate::desktop::game::display::decors::custom_images::CustomImageStore {
        &mut self.custom_images
    }

    /// Enable remote custom-image cache fills on cache miss.
    pub(crate) const fn enable_custom_image_network(&mut self) {
        self.custom_images.enable_network();
    }

    /// Configure the custom-image cache folder and network policy for
    /// tests.
    #[cfg(test)]
    pub(crate) fn configure_custom_image_cache(
        &mut self,
        cache_dir: Option<std::path::PathBuf>,
        allow_network: bool,
    ) {
        self.custom_images.configure(cache_dir, allow_network);
    }

    /// Poll finished background custom-image fetches.
    pub(crate) fn poll_custom_images(&mut self) {
        self.custom_images.poll();
    }

    /// Read all pending barrel, vehicle, flare and surface link
    /// interpolation samples from `game`.
    pub(crate) fn read_world_samples(&mut self, game: &Game) {
        self.barrels.read_samples(game);
        self.vehicles.read_samples(game);
        self.flares.read_samples(game);
        self.surface_links
            .read_samples(game.state.unlimited_screen_refresh_rate);
    }

    /// Vehicle name labels to precache for `game`.
    pub(crate) fn vehicle_labels(
        &self,
        game: &Game,
    ) -> Vec<crate::desktop::game::display::characters::LabelKey> {
        self.vehicles.labels(game)
    }

    /// The surface link interpolation samples.
    pub(crate) const fn surface_links(
        &self,
    ) -> &crate::desktop::game::display::decors::water::SurfaceLinkSamples {
        &self.surface_links
    }

    /// The frame change logic of decoration `at` going to `frame`:
    /// `beforeFrameChange` removes the sprites and the animation, the
    /// frame's logic adds its own, and `afterFrameChange` runs the new
    /// `on_move`.
    fn change_frame(&mut self, at: usize, frame: Option<usize>, placement: &DecorPlacement) {
        if at < SHIP_KEY_OFFSET && self.ships.remove(&at).is_some() {
            let key = SHIP_KEY_OFFSET + at;
            self.game_layer
                .retain(|child| *child != GameChild::Ship(at));
            self.remove_sprites(key);
        }
        self.remove_sprites(at);
        match frame.filter(|number| TEXT_FRAMES.contains(number)) {
            Some(text_frame) => self.text_fields.insert(at, text_frame),
            None => self.text_fields.remove(&at),
        };
        let mut steps = Vec::new();
        for (kind, offset, turned, glow_rotation) in frame_sprites(frame) {
            let sprite = self.sprites.len();
            self.sprites.push(Some(Sprite::new(kind)));
            self.front_layer.push(FrontChild::Sprite(sprite));
            steps.push(match kind {
                SpriteKind::Rays => Step::Rays {
                    sprite,
                    offset,
                    turned,
                },
                SpriteKind::Rays2 => Step::Rays2 { sprite, offset },
                SpriteKind::Glow => Step::Glow {
                    sprite,
                    rotation: glow_rotation,
                },
            });
        }
        let logic = self.logic.entry(at).or_default();
        if !steps.is_empty() {
            logic.sprites = steps.iter().map(step_sprite).collect();
            logic.on_move = Some(steps);
            logic.animated = true;
        }
        if at < SHIP_KEY_OFFSET && frame == Some(SHIP_NOIR_FRAME) {
            self.make_ship(at);
        }
        self.run_on_move(at, placement);
        self.drawn_texts.get_mut().remove(&at);
        self.forget_occlusion(at);
    }

    /// Frame 15's ship: a new decoration clip at the top of `game` at
    /// frame 71, its rays placed as it is made, then scaled to nothing,
    /// turned by 75 degrees and placed again; and the explosion, hidden.
    fn make_ship(&mut self, at: usize) {
        let key = SHIP_KEY_OFFSET + at;
        self.game_layer.push(GameChild::Ship(at));
        let made = DecorPlacement {
            position_horizontal: 0.0,
            position_vertical: 0.0,
            rotation: VariableValue::Number(0.0),
            scale_x: 1.0,
            scale_y: 1.0,
        };
        self.ships.insert(
            at,
            Ship {
                placement: made.clone(),
                label: SHIP_LABEL,
                visible: true,
                explosion_frame: 1.0,
                explosion_visible: false,
                explosion_tint: None,
                exploded: false,
            },
        );
        self.change_frame(key, Some(SHIP_FRAME), &made);
        let turned = DecorPlacement {
            rotation: VariableValue::Number(SHIP_ROTATION),
            scale_x: 0.0,
            scale_y: 0.0,
            ..made
        };
        if let Some(ship) = self.ships.get_mut(&at) {
            ship.placement = turned.clone();
        }
        self.run_on_move(key, &turned);
    }

    /// `beforeFrameChange` of clip `key`: its sprites removed, its
    /// `on_move` and animation gone.
    fn remove_sprites(&mut self, key: usize) {
        let logic = self.logic.entry(key).or_default();
        let removed = std::mem::take(&mut logic.sprites);
        logic.on_move = None;
        logic.animated = false;
        for sprite in removed {
            if let Some(slot) = self.sprites.get_mut(sprite) {
                *slot = None;
            }
            self.front_layer
                .retain(|child| *child != FrontChild::Sprite(sprite));
        }
    }

    /// `if(mc.on_move) mc.on_move()` of decoration `at`, reading
    /// `placement`.
    fn run_on_move(&mut self, at: usize, placement: &DecorPlacement) {
        let Some(steps) = self.logic.get(&at).and_then(|logic| logic.on_move.clone()) else {
            return;
        };
        for step in steps {
            let Some(Some(sprite)) = self.sprites.get_mut(step_sprite(&step)) else {
                continue;
            };
            place(sprite, &step, placement);
        }
    }

    /// The stage frame listeners of the display that run after the
    /// game's frame handler: the projectiles' glows follow their clips
    /// ([`DecorLook::follow_projectile_glows`]); then the decorations'
    /// animation: each visible decoration's
    /// sprites advance by twice `gspeed` while the game runs, the rays
    /// looping from frame 21 back to 16 and the others to their first
    /// frame; a sprite shows its new frame where its decoration's last
    /// occlusion test passed.
    pub(crate) fn animate(&mut self, game: &Game) {
        let state = &game.state;
        self.follow_projectile_glows(game);
        self.fly_ships(game);
        self.vehicles.animate(game);
        for (at, logic) in &self.logic {
            if !logic.animated {
                continue;
            }
            let is_visible = if *at >= SHIP_KEY_OFFSET {
                self.ships
                    .get(&(*at - SHIP_KEY_OFFSET))
                    .is_some_and(|ship| ship.visible)
            } else {
                game.level
                    .decors
                    .get(*at)
                    .is_some_and(|record| record.visible)
            };
            if !is_visible {
                continue;
            }
            if !state.system_non_stop {
                continue;
            }
            let speed = state.gspeed * ANIMATION_SPEED;
            let is_on_screen = self.last_occlusion_result(*at);
            for id in &logic.sprites {
                let Some(Some(sprite)) = self.sprites.get_mut(*id) else {
                    continue;
                };
                advance(sprite, speed, is_on_screen);
            }
        }
    }

    /// Frame 15's part of the decorations' listener after the game's: the
    /// ship flies along its path while its counter is below 60, scaled as
    /// the decoration, its rays following; the explosion shows the frame of
    /// its counter where the decoration's last occlusion test passed; once
    /// the game exploded the ship, the explosion shows and the ship goes to
    /// `null`, losing its rays, and hides.
    fn fly_ships(&mut self, game: &Game) {
        let state = &game.state;
        let total =
            pb2_game::sprite_sheet::part_frames(EXPLOSION_PART).unwrap_or(DEFAULT_TOTAL_FRAMES);
        let decorations: Vec<usize> = self.ships.keys().copied().collect();
        for at in decorations {
            let Some(record) = game.level.decors.get(at) else {
                continue;
            };
            if !record.listening || !record.visible || !state.system_non_stop {
                continue;
            }
            let arrays = &state.level_variables.arrays;
            let [ship_counter, explosion_counter] = record.ship_sprites.unwrap_or([None, None]);
            let is_on_screen = self.last_occlusion_result(at);
            let key = SHIP_KEY_OFFSET + at;
            let mut flown = None;
            let flying = ship_counter.filter(|counter| *counter < SHIP_FLIES_BELOW);
            if let (Some(counter), Some(ship)) = (flying, self.ships.get_mut(&at)) {
                {
                    let time = counter - SHIP_DELAY;
                    let morph = (time - SHIP_TIMES.0) / (SHIP_TIMES.1 - SHIP_TIMES.0);
                    let ((start_x, start_y), (end_x, end_y)) = SHIP_FLIGHT;
                    ship.placement.position_horizontal =
                        record.position_horizontal + end_x * morph + start_x * (1.0 - morph);
                    ship.placement.position_vertical =
                        record.position_vertical + end_y * morph + start_y * (1.0 - morph);
                    ship.placement.scale_x = record.scale_x.to_number(arrays);
                    ship.placement.scale_y = record.scale_y.to_number(arrays);
                    flown = Some(ship.placement.clone());
                }
            }
            if let Some(placement) = flown {
                self.run_on_move(key, &placement);
            }
            if let (Some(counter), Some(ship)) = (explosion_counter, self.ships.get_mut(&at)) {
                let frame = to_int32(counter).min(total);
                #[expect(clippy::float_cmp, reason = "The page compares exactly")]
                let is_changed = ship.explosion_frame != frame;
                if is_on_screen && is_changed {
                    ship.explosion_frame = frame.min(total).max(1.0);
                }
            }
            let is_exploding = record.ship_exploded == Some(true)
                && self.ships.get(&at).is_some_and(|ship| !ship.exploded);
            if is_exploding {
                let Some(placement) = self.ships.get(&at).map(|ship| ship.placement.clone()) else {
                    continue;
                };
                if let Some(ship) = self.ships.get_mut(&at) {
                    ship.exploded = true;
                    ship.explosion_visible = true;
                    ship.label = NULL_LABEL;
                }
                self.change_frame(key, Some(NULL_FRAME), &placement);
                if let Some(ship) = self.ships.get_mut(&at) {
                    ship.visible = false;
                }
            }
        }
    }

    /// The parts the decorations and their sprites draw.
    pub(crate) fn parts(&self) -> Vec<&'static str> {
        let mut parts = Vec::new();
        if !self.logic.is_empty() {
            parts.push(DECOR_PART);
        }
        if !self.ships.is_empty() {
            parts.push(EXPLOSION_PART);
        }
        for sprite in self.sprites.iter().flatten() {
            let part = sprite.kind.part();
            if !parts.contains(&part) {
                parts.push(part);
            }
        }
        parts
    }

    /// What the decorations' text fields draw in `game`.
    pub(crate) fn texts(&self, game: &Game) -> Vec<DecorTextKey> {
        self.text_fields
            .iter()
            .filter_map(|(at, frame)| text_key(game.level.decors.get(*at)?, *frame))
            .collect()
    }

    /// `last_occlusion_result` of decoration `at`.
    fn last_occlusion_result(&self, at: usize) -> bool {
        self.occlusion.borrow().get(&at).copied().unwrap_or(true)
    }

    /// Keep the results of the occlusion tests a drawing reached, and the
    /// radius of each first test since its clip's radius was forgotten.
    pub(crate) fn record_occlusion(&self, results: &[(usize, bool)]) {
        let mut kept = self.occlusion.borrow_mut();
        let found = self.found_radii.borrow();
        let mut radii = self.radii.borrow_mut();
        let texts = self.found_texts.borrow();
        let mut drawn = self.drawn_texts.borrow_mut();
        for (at, result) in results {
            kept.insert(*at, *result);
            if let (None, Some(radius)) = (radii.get(at), found.get(at)) {
                radii.insert(*at, *radius);
            }
            if let (true, Some(text)) = (*result, texts.get(at)) {
                drawn.insert(*at, text.clone());
            }
        }
    }

    /// `SpriteSheets.forget_occlusion` of clip `at`: its kept radius is
    /// cleared (its children's with it, which this radius holds).
    fn forget_occlusion(&mut self, at: usize) {
        self.radii.get_mut().remove(&at);
    }

    /// The clips of `game`'s decorations and the children of
    /// `graphics_3d_front` the decorations add, split where the loader's
    /// later children go: those before it and those after.
    pub(crate) fn clips(
        &self,
        game: &Game,
        (parts, character_clip): (&DecorParts<'_>, &dyn Fn(usize) -> Option<Clip>),
        moment: f64,
    ) -> DecorClips {
        let state = &game.state;
        let is_interpolated = state.unlimited_screen_refresh_rate && state.system_non_stop;
        let part_of = |name: &str| parts.sheets.and_then(|sheets| sheets.loaded(name));
        let effect_child = |at: usize| {
            self.effect_clip(
                game,
                at,
                (&part_of, parts.spawn_texts),
                (moment, is_interpolated),
            )
        };
        let decor_child = |at: usize| {
            let stored = game.level.decors.get(at)?;
            let mut moved = None;
            if let (true, Some(data)) = (is_interpolated, self.interpolation.get(&at)) {
                let (place, rotation) = interpolated(
                    data,
                    moment,
                    (
                        (stored.position_horizontal, stored.position_vertical),
                        &stored.rotation,
                    ),
                );
                let mut copy = stored.clone();
                (copy.position_horizontal, copy.position_vertical) = place;
                if let Some(turned) = rotation {
                    copy.rotation = VariableValue::Number(turned);
                }
                moved = Some(copy);
            }
            let record = moved.as_ref().unwrap_or(stored);
            let explosion = self.ships.get(&at).map(|ship| Clip {
                visible: ship.explosion_visible,
                color_transform: ship.explosion_tint.clone(),
                graphics: parts
                    .explosion
                    .and_then(|part| part.frame_graphics(ship.explosion_frame, 1.0)),
                ..Clip::default()
            });
            let text = self.text_fields.get(&at).map(|frame| {
                let key = text_key(record, *frame);
                let image = key
                    .as_ref()
                    .and_then(|found| parts.texts?.get(found).copied());
                let held = key.map(|found| (found, record.field_updates));
                let is_drawn =
                    held.is_some() && self.drawn_texts.borrow().get(&at) == held.as_ref();
                if let Some(found) = held {
                    self.found_texts.borrow_mut().insert(at, found);
                }
                (
                    Clip {
                        scale_x: TEXT_SCALE,
                        scale_y: TEXT_SCALE,
                        graphics: image.map(|found| vec![Operation::Image(found.image)]),
                        ..Clip::default()
                    },
                    image.map(|found| {
                        let bounds = if is_drawn {
                            found.drawn_bounds
                        } else {
                            found.bounds
                        };
                        corner_radius(bounds, (0.0, 0.0)) * TEXT_SCALE
                    }),
                )
            });
            let kept = self.radii.borrow().get(&at).copied();
            let active_image = record.bitmap_image.or(record.custom_image);
            let bitmap_image = active_image
                .and_then(crate::desktop::game::display::decors::custom_images::image_key)
                .and_then(|key| parts.custom_images?.get(&key).copied());
            let bitmap_size = match active_image {
                Some(id) => bitmap_image
                    .map(|image| (image.source.2, image.source.3))
                    .or_else(|| self.custom_images.bitmap_size(id))
                    .or_else(|| declared_custom_image_size(&game.level, id))
                    .unwrap_or((DEFAULT_BITMAP_SIDE, DEFAULT_BITMAP_SIDE)),
                None => (DEFAULT_BITMAP_SIDE, DEFAULT_BITMAP_SIDE),
            };
            let custom_bitmap = if record.bitmap_visible {
                bitmap_image.map(|image| Clip {
                    horizontal: record.bitmap_horizontal,
                    vertical: record.bitmap_vertical,
                    visible: true,
                    color_transform: self.tints.get(&at).cloned(),
                    graphics: Some(vec![Operation::Image(image)]),
                    ..Clip::default()
                })
            } else {
                None
            };
            let (mut clip, radius) = decor_clip(
                at,
                record,
                DecorClipChildren {
                    custom_bitmap,
                    bitmap_size,
                    explosion,
                    text,
                },
                (state, parts.decor),
                (self.tints.get(&at), kept),
            );
            self.found_radii.borrow_mut().insert(at, radius);
            clip.color_filter = self.filters.get(&at).cloned();
            Some(clip)
        };
        let ship_clip = |at: usize| {
            let key = SHIP_KEY_OFFSET + at;
            let ship = self.ships.get(&at)?;
            let record = DecorRecord {
                position_horizontal: ship.placement.position_horizontal,
                position_vertical: ship.placement.position_vertical,
                rotation: ship.placement.rotation.clone(),
                scale_x: VariableValue::Number(ship.placement.scale_x),
                scale_y: VariableValue::Number(ship.placement.scale_y),
                label: String::from(ship.label),
                alpha: 1.0,
                visible: ship.visible,
                ..DecorRecord::default()
            };
            let kept = self.radii.borrow().get(&key).copied();
            let (clip, radius) = decor_clip(
                key,
                &record,
                DecorClipChildren {
                    custom_bitmap: None,
                    bitmap_size: (DEFAULT_BITMAP_SIDE, DEFAULT_BITMAP_SIDE),
                    explosion: None,
                    text: None,
                },
                (state, parts.decor),
                (None, kept),
            );
            self.found_radii.borrow_mut().insert(key, radius);
            Some(clip)
        };
        let switch_clip = |at: usize| {
            let key = crate::desktop::game::display::decors::switches::SWITCH_KEY_OFFSET + at;
            let kept = self.radii.borrow().get(&key).copied();
            let (clip, radius) = self.switches.clip(game, at, &part_of, kept)?;
            self.found_radii.borrow_mut().insert(key, radius);
            Some(clip)
        };
        let game_layer = self
            .game_layer
            .iter()
            .filter_map(|child| match child {
                GameChild::Decor(at) => decor_child(*at),
                GameChild::Ship(at) => ship_clip(*at),
                GameChild::Switch(at) => switch_clip(*at),
                GameChild::Barrel(at) => {
                    self.barrels
                        .clip(game, *at, (&part_of, moment, is_interpolated))
                }
                GameChild::Vehicle(at) => self.vehicles.clip(
                    game,
                    *at,
                    (&part_of, parts.vehicle_gui),
                    (moment, is_interpolated),
                ),
                GameChild::Character(at) => character_clip(*at),
                GameChild::Effect(at) => effect_child(*at),
                GameChild::Gun(at) => crate::desktop::game::display::decors::guns::gun_clip(
                    game,
                    *at,
                    &part_of,
                    self.gun_children.get(at),
                ),
                GameChild::Projectile(at) => {
                    self.projectile_clip(game, *at, (&part_of, moment, is_interpolated))
                }
            })
            .collect();
        let waters = self
            .waters
            .iter()
            .filter_map(|at| {
                let record = game.level.water_clips.get(*at)?;
                crate::desktop::game::display::decors::water::water_clip(record)
            })
            .collect();
        let mut front = (Vec::new(), Vec::new());
        let mut is_after_load = false;
        for child in &self.front_layer {
            let clip = match child {
                FrontChild::LoadEnd => {
                    is_after_load = true;
                    continue;
                }
                FrontChild::Decor(at) => decor_child(*at),
                FrontChild::Flare(at) => {
                    self.flares
                        .clip(game, *at, (&parts.flares, moment, is_interpolated))
                }
                FrontChild::Effect(at) => effect_child(*at),
                FrontChild::Projectile(at) => {
                    self.projectile_clip(game, *at, (&part_of, moment, is_interpolated))
                }
                FrontChild::ProjectileGlow(at) => self.projectile_glow(game, *at, &part_of),
                FrontChild::ProjectileBase(at) => self.projectile_base(*at, &part_of),
                FrontChild::Sprite(id) => self
                    .sprites
                    .get(*id)
                    .and_then(Option::as_ref)
                    .map(|sprite| sprite_clip(sprite, parts)),
            };
            let Some(clip) = clip else {
                continue;
            };
            if is_after_load {
                front.1.push(clip);
            } else {
                front.0.push(clip);
            }
        }
        DecorClips {
            game_layer,
            waters,
            front,
        }
    }
}

/// The clips [`DecorLook::clips`] gives.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DecorClips {
    /// The decorations, switches, barrels, vehicles, characters, guns,
    /// effects and projectiles of `game`, bottom first.
    pub(crate) game_layer: Vec<Clip>,
    /// The shown water clips of `graphics_3d_front`, after `shadowbmp`.
    pub(crate) waters: Vec<Clip>,
    /// The children of `graphics_3d_front` the decorations add before the
    /// loader's later children, and after them.
    pub(crate) front: (Vec<Clip>, Vec<Clip>),
}

/// The parts the decorations draw, `None` where one is not loaded.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct DecorParts<'parts> {
    /// `decor copy`.
    pub(crate) decor: Option<&'parts Part>,
    /// `rays`.
    pub(crate) rays: Option<&'parts Part>,
    /// `rays2`.
    pub(crate) rays2: Option<&'parts Part>,
    /// `Symbol 67`.
    pub(crate) glow: Option<&'parts Part>,
    /// `Symbol 72`.
    pub(crate) explosion: Option<&'parts Part>,
    /// The text fields' precached canvases.
    pub(crate) texts: Option<&'parts BTreeMap<DecorTextKey, DecorTextImage>>,
    /// The sprite sheets, whose parts the effects, barrels, vehicles and
    /// switches show.
    pub(crate) sheets: Option<&'parts crate::desktop::game::display::sheets::SpriteSheets>,
    /// The vehicle `gui` outline and labels.
    pub(crate) vehicle_gui:
        crate::desktop::game::display::decors::vehicles::VehicleGuiAssets<'parts>,
    /// The six lens flare textures `flare_1` to `flare_6`.
    pub(crate) flares: [Option<crate::desktop::game::display::decors::flares::FlareTexture>; 6],
    /// Precached spawn text fields (`EffectClass::SpawnText`).
    pub(crate) spawn_texts: Option<
        &'parts BTreeMap<String, crate::desktop::game::display::decors::effects::SpawnTextImage>,
    >,
    /// Loaded custom image bitmaps keyed by numeric id.
    pub(crate) custom_images: Option<&'parts BTreeMap<u64, DrawImage>>,
}

/// What the text field of a decoration at text frame `frame` draws: its
/// text once set, in its color; `None` while its text is not set (the
/// field has no graphics).
fn text_key(record: &DecorRecord, frame: usize) -> Option<DecorTextKey> {
    let text = record.text.clone()?;
    let color = crate::desktop::game::display::text::field::fill_color(&record.text_color);
    Some((frame, text, color))
}

/// The sprite a step places.
fn step_sprite(step: &Step) -> usize {
    match step {
        Step::Rays { sprite, .. } | Step::Rays2 { sprite, .. } | Step::Glow { sprite, .. } => {
            *sprite
        }
    }
}

/// The sprites the frame logic of `frame` adds, in order: their kind,
/// their offset, whether the rays turn by their own rotation too, and the
/// glow's added turn.
fn frame_sprites(frame: Option<usize>) -> Vec<(SpriteKind, Offset, bool, f64)> {
    let rays = |rotation: f64| Offset { rotation, ..RAYS };
    let side_rays = |rotation: f64, horizontal: f64, vertical: f64| Offset {
        horizontal,
        vertical,
        rotation,
        scale_x: 0.3,
        scale_y: 3.0,
    };
    let glow = |rotation: f64| (SpriteKind::Glow, RAYS, false, rotation);
    match frame {
        Some(5) => vec![(SpriteKind::Rays, rays(0.0), true, 0.0)],
        Some(6) => vec![(SpriteKind::Rays2, RAYS2, false, 0.0)],
        Some(7) => vec![(
            SpriteKind::Rays2,
            Offset {
                rotation: 180.0,
                ..RAYS2
            },
            false,
            0.0,
        )],
        Some(8) => vec![glow(0.0)],
        Some(9) => vec![glow(180.0)],
        Some(10) => vec![glow(90.0)],
        Some(11) => vec![glow(-90.0)],
        Some(17) => vec![(
            SpriteKind::Rays2,
            Offset {
                scale_x: 6.705,
                scale_y: 1.611,
                ..RAYS2
            },
            false,
            0.0,
        )],
        Some(33) => vec![(SpriteKind::Rays, rays(90.0), true, 0.0)],
        Some(34) => vec![(SpriteKind::Rays, rays(-90.0), true, 0.0)],
        Some(71) => [(-112.25, -12.9), (-102.2, 11.05), (-2.7, 13.8)]
            .map(|(horizontal, vertical)| {
                (
                    SpriteKind::Rays,
                    side_rays(-90.0, horizontal, vertical),
                    false,
                    0.0,
                )
            })
            .to_vec(),
        Some(74) => [(112.25, -12.9), (102.2, 11.05), (2.7, 13.8)]
            .map(|(horizontal, vertical)| {
                (
                    SpriteKind::Rays,
                    side_rays(90.0, horizontal, vertical),
                    false,
                    0.0,
                )
            })
            .to_vec(),
        _ => Vec::new(),
    }
}

/// One step of `on_move` on its sprite.
fn place(sprite: &mut Sprite, step: &Step, placement: &DecorPlacement) {
    let rotation = &placement.rotation;
    match *step {
        Step::Rays { offset, turned, .. } => {
            sprite.scale_x = placement.scale_x * offset.scale_x;
            sprite.scale_y = placement.scale_y * offset.scale_y;
            sprite.rotation = rotation.plus_number(offset.rotation, &[]);
            let turn = if turned {
                rotation.plus_number(offset.rotation, &[]).to_number(&[])
            } else {
                rotation.to_number(&[])
            };
            let angle = turn / HALF_TURN * core::f64::consts::PI;
            let (sine, cosine) = angle.sin_cos();
            sprite.horizontal =
                placement.position_horizontal + offset.horizontal * cosine - offset.vertical * sine;
            sprite.vertical =
                placement.position_vertical + offset.horizontal * sine + offset.vertical * cosine;
        }
        Step::Rays2 { offset, .. } => {
            sprite.scale_x = placement.scale_x * offset.scale_x;
            sprite.scale_y = placement.scale_y * offset.scale_y;
            sprite.rotation = rotation.plus_number(offset.rotation, &[]);
            let angle = rotation.plus_number(offset.rotation, &[]).to_number(&[]) / HALF_TURN
                * core::f64::consts::PI;
            let (sine, cosine) = angle.sin_cos();
            sprite.horizontal =
                placement.position_horizontal + offset.horizontal * cosine - offset.vertical * sine;
            sprite.vertical =
                placement.position_vertical - offset.horizontal * sine + offset.vertical * cosine;
        }
        Step::Glow {
            rotation: added, ..
        } => {
            sprite.scale_x = placement.scale_x;
            sprite.scale_y = placement.scale_y;
            sprite.rotation = rotation.plus_number(added, &[]);
            sprite.horizontal = placement.position_horizontal;
            sprite.vertical = placement.position_vertical;
        }
    }
}

/// The label of the falkok ship's frame.
const SHIP_LABEL: &str = "falkok_ship3";

/// The label `null`.
const NULL_LABEL: &str = "null";

/// The frame count of a sprite's part, 30 where the part has none.
fn total_frames(kind: SpriteKind) -> f64 {
    pb2_game::sprite_sheet::part_frames(kind.part()).unwrap_or(DEFAULT_TOTAL_FRAMES)
}

/// `totalFrames` of a new clip.
const DEFAULT_TOTAL_FRAMES: f64 = 30.0;

/// `~~value`, ECMAScript's `ToInt32`: the value truncated and wrapped
/// to 32 bits, 0 where it is not finite.
pub(crate) fn to_int32(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let wrapped = value.trunc().rem_euclid(INT32_RANGE);
    if wrapped >= INT32_RANGE / 2.0 {
        wrapped - INT32_RANGE
    } else {
        wrapped
    }
}

/// The count of 32-bit integers.
const INT32_RANGE: f64 = 4_294_967_296.0;

/// One run of the animation on `sprite`.
#[expect(clippy::float_cmp, reason = "The page compares exactly")]
fn advance(sprite: &mut Sprite, speed: f64, is_on_screen: bool) {
    let total = total_frames(sprite.kind);
    let mut progress = sprite.progress.unwrap_or(0.0) + speed;
    let mut frame = to_int32(progress).min(total);
    match sprite.kind {
        SpriteKind::Rays => {
            while frame >= RAYS_LOOP_END {
                frame -= RAYS_LOOP_BACK;
                progress -= RAYS_LOOP_BACK;
            }
        }
        SpriteKind::Rays2 | SpriteKind::Glow => {
            while progress >= total + 1.0 {
                progress -= total;
                frame = to_int32(progress).min(total);
            }
        }
    }
    sprite.progress = Some(progress);
    if is_on_screen && sprite.current_frame != frame {
        sprite.current_frame = frame.min(total).max(1.0);
    }
}

/// The clip of a sprite: its part's frame, the glow additive and tinted.
fn sprite_clip(sprite: &Sprite, parts: &DecorParts<'_>) -> Clip {
    let part = match sprite.kind {
        SpriteKind::Rays => parts.rays,
        SpriteKind::Rays2 => parts.rays2,
        SpriteKind::Glow => parts.glow,
    };
    let (blending, color_transform) = match sprite.kind {
        SpriteKind::Rays | SpriteKind::Rays2 => (Blending::Normal, None),
        SpriteKind::Glow => (
            Blending::Additive,
            Some(ColorTransform::of_numbers(GLOW_TINT)),
        ),
    };
    Clip {
        horizontal: sprite.horizontal,
        vertical: sprite.vertical,
        rotation: sprite.rotation.to_number(&[]),
        scale_x: sprite.scale_x,
        scale_y: sprite.scale_y,
        blending,
        color_transform,
        graphics: part.and_then(|found| found.frame_graphics(sprite.current_frame, 1.0)),
        ..Clip::default()
    }
}

/// Declared `(width, height)` of custom image `id` in `level`.
#[expect(clippy::float_cmp, reason = "The page compares ids strictly")]
fn declared_custom_image_size(
    level: &pb2_game::map_load::level::Level,
    id: f64,
) -> Option<(f64, f64)> {
    let position = level.custom_images.iter().position(|known| *known == id)?;
    level.custom_image_sizes.get(position).copied()
}

/// Child clips and custom bitmap dimensions assembled for one decoration.
struct DecorClipChildren {
    /// Visible `custom_bitmap` child, if loaded.
    custom_bitmap: Option<Clip>,
    /// Dimensions of `custom_bitmap`'s `BitmapData` for occlusion.
    bitmap_size: (f64, f64),
    /// Frame 15 explosion child, if present.
    explosion: Option<Clip>,
    /// Text frame child and its occlusion radius, if present.
    text: Option<TextChild>,
}

/// The clip of decoration `at`, from its record: its frame of `part`,
/// its tint, its occlusion test (from the `kept` radius where there is
/// one); its children the custom bitmap, the explosion and the text
/// field (with its share of the occlusion radius). The radius the test
/// used comes with it.
fn decor_clip(
    at: usize,
    record: &DecorRecord,
    clip_children: DecorClipChildren,
    (state, part): (&State, Option<&Part>),
    (tint, kept): (Option<&ColorTransform>, Option<f64>),
) -> (Clip, f64) {
    let DecorClipChildren {
        custom_bitmap,
        bitmap_size,
        explosion,
        text,
    } = clip_children;
    let arrays = &state.level_variables.arrays;
    let frame = frame_of(&record.label).and_then(|frame| u32::try_from(frame).ok());
    let graphics = frame.and_then(|frame| part?.frame_graphics(f64::from(frame), 1.0));
    let mut children: Vec<Clip> = custom_bitmap.into_iter().collect();
    let explosion_operations: Vec<&[Operation]> = explosion
        .iter()
        .map(|child| child.graphics.as_deref().unwrap_or_default())
        .collect();
    let text_radius = text.as_ref().and_then(|(_, radius)| *radius);
    let radius = kept.unwrap_or_else(|| {
        occlusion_radius(
            record,
            bitmap_size,
            (
                graphics.as_deref().unwrap_or_default(),
                &explosion_operations,
            ),
            text_radius,
        )
    });
    let is_on_screen = occlusion_test(record, state, radius);
    children.extend(explosion);
    children.extend(text.map(|(clip, _)| clip));
    let clip = Clip {
        horizontal: record.position_horizontal,
        vertical: record.position_vertical,
        rotation: record.rotation.to_number(arrays),
        scale_x: record.scale_x.to_number(arrays),
        scale_y: record.scale_y.to_number(arrays),
        alpha: record.alpha,
        visible: record.visible,
        graphics,
        color_transform: tint.cloned(),
        occlusion: Some((at, is_on_screen)),
        children,
        ..Clip::default()
    };
    (clip, radius)
}

/// The distance of `(horizontal, vertical)` from the origin.
fn distance(horizontal: f64, vertical: f64) -> f64 {
    (horizontal * horizontal + vertical * vertical).sqrt()
}

/// The farthest corner of `(left, top, right, bottom)` moved by
/// `(horizontal, vertical)` from the origin.
fn corner_radius(
    (left, top, right, bottom): (f64, f64, f64, f64),
    (horizontal, vertical): (f64, f64),
) -> f64 {
    let corners = [
        distance(horizontal + left, vertical + top),
        distance(horizontal + right, vertical + top),
        distance(horizontal + right, vertical + bottom),
        distance(horizontal + left, vertical + bottom),
    ];
    corners.into_iter().fold(f64::NEG_INFINITY, js_max)
}

/// `Math.max(a, b)`: NaN where either is.
pub(crate) fn js_max(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        f64::NAN
    } else {
        first.max(second)
    }
}

/// `Math.min(a, b)`: NaN where either is.
pub(crate) fn js_min(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        f64::NAN
    } else {
        first.min(second)
    }
}

/// The radius `SpriteSheets.occlusion_test(mc)` computes for a
/// decoration whose graphics draw `operations`: its custom image bitmap
/// (at `bitmap_size`), its children, its text field's `text_radius`
/// (where it has graphics) and its graphics.
fn occlusion_radius(
    record: &DecorRecord,
    bitmap_size: (f64, f64),
    (operations, children): (&[Operation], &[&[Operation]]),
    text_radius: Option<f64>,
) -> f64 {
    let bitmap = (0.0, 0.0, bitmap_size.0, bitmap_size.1);
    let mut radius = js_max(
        0.0,
        corner_radius(bitmap, (record.bitmap_horizontal, record.bitmap_vertical)),
    );
    for child in children {
        radius = js_max(radius, corner_radius(bounds(child), (0.0, 0.0)));
    }
    if let Some(text) = text_radius {
        radius = js_max(radius, text);
    }
    js_max(radius, corner_radius(bounds(operations), (0.0, 0.0)))
}

/// `SpriteSheets.occlusion_test(mc)` with the clip's `radius`: times its
/// larger scale, doubled where it is turned; the clip's place within the
/// screen widened by it.
fn occlusion_test(record: &DecorRecord, state: &State, radius: f64) -> bool {
    let arrays = &state.level_variables.arrays;
    let mut radius = radius;
    radius *= js_max(
        record.scale_x.to_number(arrays),
        record.scale_y.to_number(arrays),
    );
    if !record.rotation.strictly_equals_number(0.0) {
        radius *= 2.0;
    }
    let (horizontal, vertical) = (record.position_horizontal, record.position_vertical);
    horizontal > state.screen_min_x - radius
        && horizontal < state.screen_max_x + radius
        && vertical > state.screen_min_y - radius
        && vertical < state.screen_max_y + radius
}

#[cfg(test)]
mod tests;
