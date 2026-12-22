//! The light block of `LoadMap` (frame2.js:13818–14251): ambient lamps
//! where backgrounds end, the bounds widened around the light map, the
//! light map's matrix and bitmaps, the shadows backgrounds cast and the
//! lamps' sprites; and [`Lighting`], the loader globals of the blocks
//! from frame2.js:13377 to the end that [`crate::contact::State`] does not
//! hold. The pixels of the bitmaps are screen output, [`LightEvent`]s;
//! every global and loop variable the block writes is kept.
#![expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original's nested tests and its exact comparisons"
)]
use crate::atom::slot;
use crate::contact::{State, js_max};
use crate::map_load::LoadError;
use crate::map_load::events::MapEvent;
use crate::map_load::level::Level;
use crate::map_load::prologue::check_deadline;
use crate::map_load::stop_address;
use crate::projectile::put;
use alloc::string::String;
use alloc::vec::Vec;

/// Loader globals of the blocks from frame2.js:13377 to the end of
/// `LoadMap` that [`State`] and [`crate::atom::World`] do not hold, and
/// the properties the loader writes on the screen objects it makes there.
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent globals of the original"
)]
pub struct Lighting {
    /// `flakes_letitsnow` (`$1сpAe`): snow falls and lies on the boxes.
    pub flakes_letitsnow: bool,
    /// `lightmap_ma` (`$НcсрТО`); `None` while it is `undefined`.
    pub lightmap_ma: Option<LightmapMatrix>,
    /// `bg_cast` (`$cОpOО`) was set to `null` (13947). The first pass's
    /// write of `bg_cast[i]` (11068) would then throw on a later load; the
    /// translated first pass does not read this flag.
    pub bg_cast_released: bool,
    /// `$lAрНрH` holds a bitmap: the light map being drawn.
    pub light_bitmap: bool,
    /// `$lорМ1` holds a bitmap: the light map with only the shadows, the
    /// base each update starts from.
    pub light_base: bool,
    /// `$ее1оАТ` holds a bitmap: the finished light map kept for the map
    /// text in [`Lighting::lightmap_cache_key`].
    pub lightmap_cache: bool,
    /// `$01clp1`: the map text the cached light map belongs to; `None`
    /// for `null`.
    pub lightmap_cache_key: Option<String>,
    /// `lamps_sprites` (`$ОАcIp`): the lamps' light sprites by lamp index;
    /// `None` for a hole or `null`.
    pub lamps_sprites: Vec<Option<LampSprite>>,
    /// `shadowbmp` (`$ОoIoА`): the bitmap that shows the light map, once
    /// made.
    pub shadow_bitmap: Option<ShadowBitmap>,
    /// `$МАHре` (Flash `startatotal`): `atotal` when the map started,
    /// which a restart restores (frame2.js:15841).
    pub start_atotal: f64,
    /// `$оTМрH` (Flash `startchtotal`): `chtotal` when the map started
    /// (frame2.js:15842).
    pub start_chtotal: f64,
    /// `$ТMТlр0` (Flash `MP_start_guns_total`): `gunstotal` when the map
    /// started (frame2.js:16112, 16195).
    pub mp_start_guns_total: f64,
    /// `$1IHOН`: the client told the server it is ready for the first
    /// synchronization (frame2.js:14374); cleared by frame18.js:1779.
    pub ready_for_first_sync: bool,
}

/// `lightmap_ma`, a `Matrix(a, b, c, d, tx, ty)` (13884).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightmapMatrix {
    /// `a`: the horizontal scale.
    pub scale_x: f64,
    /// `b`: the vertical skew.
    pub skew_y: f64,
    /// `c`: the horizontal skew.
    pub skew_x: f64,
    /// `d`: the vertical scale.
    pub scale_y: f64,
    /// `tx`: the horizontal translation.
    pub translate_x: f64,
    /// `ty`: the vertical translation.
    pub translate_y: f64,
}

/// A lamp's light sprite (13998–14193): a radial gradient filled over
/// the outline its rays trace to the boxes they hit, blurred.
#[derive(Debug, Clone, PartialEq)]
pub struct LampSprite {
    /// The gradient's center, `lamps_x[i4]` and `lamps_y[i4]`.
    pub center: (f64, f64),
    /// The gradient's radius.
    pub radius: f64,
    /// The gradient's ratios, `poss`.
    pub ratios: Vec<f64>,
    /// The gradient's alphas, `alphas`.
    pub alphas: Vec<f64>,
    /// The outline's points in drawing order.
    pub outline: Vec<(f64, f64)>,
}

/// `shadowbmp` and the display object `addChildAt` returns for it,
/// `temp` (14201–14241).
#[derive(Debug, Clone, Copy, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent properties of the original object"
)]
pub struct ShadowBitmap {
    /// `smoothing`.
    pub smoothing: bool,
    /// It is on screen in `graphics_3d_front`.
    pub shown: bool,
    /// `visible`.
    pub visible: bool,
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
    /// `bitmapData` was replaced by an update of the light map.
    pub updated: bool,
}

/// What the blocks of `LoadMap` from frame2.js:13377 to its end do on
/// screen, in the user interface, on the network and in sound.
#[derive(Debug, Clone, PartialEq)]
pub enum LightEvent {
    /// `temp=graphics_3d.addChildAt(m_shape,…)` (13811): the shape with
    /// the box edges is added to the screen.
    EdgeShapeAdded,
    /// A snow sprite of round rectangles, each its left, top and size, is
    /// precached and added to the front edge shape `$oАpеeМ`
    /// (13778–13802).
    Snow(Vec<(f64, f64, f64)>),
    /// The light map `$lAрНрH` is made with this width and height (13898).
    LightBitmapMade(f64, f64),
    /// A background's shadow rectangle, its left, top, width and height,
    /// is drawn into the shadow sprite (13929–13938).
    ShadowRect([f64; 4]),
    /// The shadow sprite is drawn into the light map, which is inverted
    /// and copied to `$lорМ1` (13952–13965).
    ShadowsDrawn,
    /// The light map starts again from `$lорМ1` (10168).
    LightMapCleared,
    /// The sprite of lamp `i4` is drawn into the light map (10179–10183).
    LampDrawn(f64),
    /// The light map is inverted and shown by `shadowbmp` (10187–10190).
    LightMapShown,
    /// The light map is copied to the cache `$ее1оАТ` (10195).
    LightMapCached,
    /// The light map takes the cached one's pixels (10208).
    LightMapRestored,
    /// `trace("Gave up updating lightmap, calculation took …")` with the
    /// milliseconds, and `$lорМ1` disposed (10220–10222).
    LightMapAbandoned(f64),
    /// `shadowbmp` is made and added to `graphics_3d_front` (14201–14241).
    ShadowBitmapShown(ShadowBitmap),
    /// The front edge shape `$oАpеeМ` with the snow is added to
    /// `graphics_3d` (14301).
    SnowShapeAdded,
    /// Snowflake `index` is made, in front of the characters or behind
    /// them (5777–5779), with its mouse events off (5838).
    FlakeMade {
        /// Its index in `flakes`.
        index: f64,
        /// It is added to `graphics_3d_front`.
        front: bool,
    },
    /// `StartGameTimer` (`$НОHAM`, frame2.js:1028–1041): the frame loop
    /// `on_enter_frame` and the right mouse button listener start.
    GameTimerStarted,
    /// The queue of network messages is emptied (14368) and the server is
    /// told `RELIABLE_CLIENT_READY_FOR_FIRST_SYNC` (14370–14371).
    ReadyForFirstSync,
    /// `ShowNoAch` (`$ОlcТе`, frame2.js:3624–3631): two chat lines warn
    /// that cheats disable achievements.
    CheatWarning,
    /// `play_sound_full(s_chat)` (`$Аоео0`, frame2.js:3723–3765): the chat
    /// sound on the next sound channel.
    ChatSound,
    /// `$oIeeol` (game/scripts/libs/tools.js:140–155) copies the protected
    /// arrays for the integrity check.
    ProtectedArraysCopied,
    /// The `catch` (14455–14551): the error is traced and reported, and
    /// `LAST_ERROR` composed for the alert screen
    /// ([`crate::map_load::finish::compose_last_error`]) from the map's
    /// name, the error's code and message, the stop address, the map
    /// text's length and the engine's name, broken into lines of 78
    /// characters.
    LoadFailed {
        /// The line that threw.
        line: u32,
        /// `root.$НМcрТр.length`, in UTF-16 code units.
        map_length: usize,
        /// The stop address `$Мe0ТIp` as text, which the `catch` puts
        /// into `LAST_ERROR` (frame2.js:14487, 14489).
        stop_address: String,
    },
}

/// The ambient light of each sky frame; frames not listed keep
/// [`DEFAULT_AMBIENT`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:13826–13839
const SKY_AMBIENT: [(f64, f64); 11] = [
    (1.0, 0.52),
    (2.0, 0.8),
    (3.0, 1.0),
    (4.0, 0.0),
    (5.0, 0.25),
    (6.0, 0.36),
    (7.0, 0.87),
    (8.0, 0.34),
    (9.0, 0.83),
    (10.0, 0.8),
    (11.0, 0.18),
];

/// The ambient light before the sky's frame is tested.
///
/// Original: `$ТTАоoр` in `$ееААT`, game/scripts/frame2.js:13824–13824
const DEFAULT_AMBIENT: f64 = 0.85;

/// How far beyond the bounds ambient lamps are tried, and the falloff
/// distance of the outer background test (`$НpоТ0`).
///
/// Original: `$НpоТ0` in `$ееААT`, game/scripts/frame2.js:13845–13845
const AMBIENT_REACH: f64 = 100.0;

/// The grid step of the ambient lamps (`$TМHМсT`), and the falloff of
/// the inner background test.
///
/// Original: `$TМHМсT` in `$ееААT`, game/scripts/frame2.js:13846–13857
const AMBIENT_STEP: f64 = 50.0;

/// An ambient lamp's power is this times the ambient light.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13863–13863
const AMBIENT_POWER: f64 = 0.8;

/// `lamps_power2` of an ambient lamp: no flare.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:13865–13865
const NO_FLARE: f64 = -1.0;

/// The light map's margin in steps: the left and top edges move out by
/// the first, the right and bottom edges by the second.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13875–13878
const MARGIN_STEPS: (f64, f64) = (2.0, 4.0);

/// The smallest width and height of the light map.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13891–13892
const MIN_BITMAP_SIZE: f64 = 1.0;

/// Half a pixel of the light map, in its matrix's scale: added to each
/// shadow rectangle's size.
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:13916–13917
const HALF_PIXEL: f64 = 0.5;

/// The light block: unless the graphics are low, ambient lamps where
/// backgrounds end, the bounds widened by the light map's margin, its
/// matrix and bitmaps with the backgrounds' shadows, a sprite per lamp,
/// the light map drawn and shown, and the bounds narrowed back. The clock
/// read `$сpМAoО` (13820) is never read again; the local `$0oAH0р`
/// (13848) neither.
///
/// # Errors
/// [`LoadError::Thrown`] where the deadline passed or a callee throws;
/// [`LoadError::Unrepresentable`] where an index is not one.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13818–14251
pub(crate) fn light(
    state: &mut State,
    level: &mut Level,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    stop_address::note("L-map 13");
    let _started = date_now();
    if !state.hq {
        return Ok(());
    }
    let mut ambient = DEFAULT_AMBIENT;
    for (frame, value) in SKY_AMBIENT {
        if level.sky_frame == frame {
            ambient = value;
        }
    }
    stop_address::set(&mut level.stop_address, 1301.0);
    stop_address::note("L-map 1301");
    #[expect(
        clippy::no_effect_underscore_binding,
        reason = "The original's local `$0oAH0р` is assigned and never read"
    )]
    let _lamps_before = level.lampstotal;
    add_ambient_lamps(state, level, ambient, (deadline, &mut *date_now), events)?;
    stop_address::set(&mut level.stop_address, 1302.0);
    stop_address::note("L-map 1302");
    let (near, far) = MARGIN_STEPS;
    state.g_minx -= level.step_size * near;
    state.g_miny -= level.step_size * near;
    state.g_maxx += level.step_size * far;
    state.g_maxy += level.step_size * far;
    stop_address::set(&mut level.stop_address, 1303.0);
    stop_address::note("L-map 1303");
    make_light_map(state, level, events)?;
    stop_address::set(&mut level.stop_address, 1315.0);
    stop_address::note("L-map 1315");
    crate::map_load::light_sprites::make_lamp_sprites(state, level)?;
    crate::map_load::lightmap::show_light_map(state, level, (deadline, date_now), events)?;
    stop_address::set(&mut level.stop_address, 1340.0);
    stop_address::note("L-map 1340");
    state.g_minx += level.step_size * near;
    state.g_miny += level.step_size * near;
    state.g_maxx -= level.step_size * far;
    state.g_maxy -= level.step_size * far;
    Ok(())
}

/// A lamp at each point of a grid over the bounds that is near a
/// background (within [`AMBIENT_REACH`]) but not close to one (within
/// [`AMBIENT_STEP`]) and outside every box. The locals `$HОpcl` and
/// `$llМTO` (`xx`, `yy`) are the grid's coordinates.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13850–13870
fn add_ambient_lamps(
    state: &mut State,
    level: &mut Level,
    ambient: f64,
    (deadline, date_now): (f64, &mut dyn FnMut() -> f64),
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut horizontal = state.g_minx - AMBIENT_REACH;
    while horizontal <= state.g_maxx + AMBIENT_REACH {
        let mut vertical = state.g_miny - AMBIENT_REACH;
        while vertical <= state.g_maxy + AMBIENT_REACH {
            check_deadline(state, deadline, date_now, events)?;
            if trace_bg_falloff(state, level, horizontal, vertical, AMBIENT_REACH) {
                if !trace_bg_falloff(state, level, horizontal, vertical, AMBIENT_STEP) {
                    let mut tracep = state.tracep;
                    let is_free = state
                        .spatial
                        .trace_point_only_boxes(horizontal, vertical, &mut tracep)
                        .ok_or(LoadError::Unrepresentable(13858))?;
                    state.tracep = tracep;
                    if is_free {
                        let at = slot(level.lampstotal).ok_or(LoadError::Unrepresentable(13860))?;
                        store(&mut state.lamps_x, at, horizontal)?;
                        store(&mut state.lamps_y, at, vertical)?;
                        store(&mut level.lamps_power, at, AMBIENT_POWER * ambient)?;
                        store(&mut state.lamps_power2, at, NO_FLARE)?;
                        level.lampstotal += 1.0;
                    }
                }
            }
            vertical += AMBIENT_STEP;
        }
        horizontal += AMBIENT_STEP;
    }
    Ok(())
}

/// `list[index]=value`, growing the list with holes as an array does.
fn store(list: &mut Vec<f64>, index: usize, value: f64) -> Result<(), LoadError> {
    put(list, index, f64::NAN, value).ok_or(LoadError::Unrepresentable(13860))
}

/// Whether the point is within `falloff` of a background, edges
/// included; the global loop variable `i3` is left at the background
/// found, or at the count. A background past the end of the lists reads
/// `undefined`, which no test passes.
///
/// Original: `$НoОIoс`, game/scripts/frame2.js:9158–9169
pub(crate) fn trace_bg_falloff(
    state: &mut State,
    level: &Level,
    horizontal: f64,
    vertical: f64,
    falloff: f64,
) -> bool {
    state.i3 = 0.0;
    while state.i3 < level.backgrounds_total {
        let found = slot(state.i3).and_then(|at| level.backgrounds.get(at));
        if let Some(background) = found {
            if horizontal >= background.horizontal - falloff {
                if horizontal <= background.horizontal + background.width + falloff {
                    if vertical >= background.vertical - falloff {
                        if vertical <= background.vertical + background.height + falloff {
                            return true;
                        }
                    }
                }
            }
        }
        state.i3 += 1.0;
    }
    false
}

/// The test of `bg_cast[i3]`, which throws once `bg_cast` is `null`.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13923–13923
const BG_CAST_LINE: u32 = 13923;

/// The light map's matrix and bitmap, the shadows of the backgrounds that
/// cast them (with `i3` as the loop variable), `bg_cast` released, and the
/// counters the lamp sprites use: `i5` the lamp count, `i7` the door
/// count, with `doorstotal` 0 until the light map is shown, and `cx`,
/// `cy` the light map's size. The shadow sprite's `Graphics(false)` is
/// made because the local `$сleТe` is a `let` that is always `false`
/// (10546). The local `$НOIHA` (13972) is declared and never assigned.
/// `bg_cast` released by an earlier load is `null`, whose element the
/// test reads and throws.
///
/// Original: `$ееААT`, game/scripts/frame2.js:13884–13980
fn make_light_map(
    state: &mut State,
    level: &mut Level,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let step = level.step_size;
    let matrix = LightmapMatrix {
        scale_x: 1.0 / step,
        skew_y: 0.0,
        skew_x: 0.0,
        scale_y: 1.0 / step,
        translate_x: -state.g_minx / step,
        translate_y: -state.g_miny / step,
    };
    level.lighting.lightmap_ma = Some(matrix);
    stop_address::set(&mut level.stop_address, 1304.0);
    stop_address::note("L-map 1304");
    let width = js_max((state.g_maxx - state.g_minx) / step, MIN_BITMAP_SIZE);
    let height = js_max((state.g_maxy - state.g_miny) / step, MIN_BITMAP_SIZE);
    stop_address::set(&mut level.stop_address, 1305.0);
    stop_address::note("L-map 1305");
    level.lighting.light_bitmap = true;
    events.push(MapEvent::Light(LightEvent::LightBitmapMade(width, height)));
    stop_address::set(&mut level.stop_address, 1306.0);
    stop_address::note("L-map 1306");
    let half_width = HALF_PIXEL / matrix.scale_x;
    let half_height = HALF_PIXEL / matrix.scale_y;
    stop_address::set(&mut level.stop_address, 1307.0);
    stop_address::note("L-map 1307");
    state.i3 = 0.0;
    while state.i3 < level.backgrounds_total {
        if level.lighting.bg_cast_released {
            return Err(LoadError::Thrown(BG_CAST_LINE));
        }
        let at = slot(state.i3).ok_or(LoadError::Unrepresentable(BG_CAST_LINE))?;
        let background = level.backgrounds.get(at);
        if background.is_some_and(|found| found.cast) {
            stop_address::set(&mut level.stop_address, 1308.0);
            stop_address::note("L-map 1308");
            stop_address::set(&mut level.stop_address, 1309.0);
            stop_address::note("L-map 1309");
            let read = |value: fn(&crate::map_load::level::Background) -> f64| {
                background.map_or(f64::NAN, value)
            };
            let rect = [
                read(|found| found.horizontal),
                read(|found| found.vertical),
                read(|found| found.width) + half_width,
                read(|found| found.height) + half_height,
            ];
            events.push(MapEvent::Light(LightEvent::ShadowRect(rect)));
            stop_address::set(&mut level.stop_address, 1310.0);
            stop_address::note("L-map 1310");
        }
        state.i3 += 1.0;
    }
    level.lighting.bg_cast_released = true;
    stop_address::set(&mut level.stop_address, 1311.0);
    stop_address::note("L-map 1311");
    events.push(MapEvent::Light(LightEvent::ShadowsDrawn));
    stop_address::set(&mut level.stop_address, 1312.0);
    stop_address::note("L-map 1312");
    stop_address::set(&mut level.stop_address, 1313.0);
    stop_address::note("L-map 1313");
    level.lighting.light_base = true;
    stop_address::set(&mut level.stop_address, 1314.0);
    stop_address::note("L-map 1314");
    state.i5 = level.lampstotal;
    level.i7 = state.doorstotal;
    state.doorstotal = 0.0;
    state.cx = (state.g_maxx - state.g_minx) / step;
    state.cy = (state.g_maxy - state.g_miny) / step;
    Ok(())
}
