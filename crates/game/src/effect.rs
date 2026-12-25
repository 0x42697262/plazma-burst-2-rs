//! `effect` (`$р00Ap`, frame2.js:6101–6672): a visual effect at a point.
//! It sets the global `ok2` to whether the point lies within 150 units of
//! the screen, takes the next effect slot `nextef` of `ef`, releasing the
//! clip there, and fills a new clip; a shown effect draws random numbers
//! for its clip and speed, and some kinds play a sound or alert bots
//! whether shown or not. The slots and the clip's numbers are state:
//! `effect` reads the slots back and the effect loop `$роIсАА`
//! (frame2.js:33002) moves the clips. The display receives each new clip
//! as it is added ([`crate::contact::Event::EffectPlaced`]), what `effect`
//! set on it at the end ([`crate::contact::Event::Effect`]) and each
//! released one as [`crate::contact::Event::RemoveEffect`]. Where a callee
//! throws between the two, the clip stays in its slot half made: no
//! place, kind or life (`undefined`), and `nextef` not moved on.
use crate::alert::p_alert;
use crate::atom::{World, slot};
use crate::contact::{Event, Events, Sound, State, StrValue, js_max, js_min};
use crate::physics::math_abs;
use crate::sprite_sheet::{DEFAULT_TOTAL_FRAMES, part_frames, resource_part};
use alloc::{boxed::Box, string::String};
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin, js_sqrt, parse_int_of_number};

/// Margin around the screen within which an effect is shown.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6104–6104
const SCREEN_MARGIN: f64 = 150.0;

/// `$p1TоА`, a debug switch declared `false` (frame2.js:8) and never
/// assigned; under it `effect` tests its arguments for NaN and does
/// nothing with the result (6107–6111).
///
/// Original: `$p1TоА`, game/scripts/frame2.js:8–8
const DEBUG_CHECKS: bool = false;

/// Most slots `effect` steps over to find one it may reuse.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6117–6117
const SLOT_SEARCH_STEPS: f64 = 10.0;

/// Kinds whose clip `effect` does not take over while another slot is
/// near: the keys of `$peM1Т` (frame2.js:6083–6098), the spawn text,
/// the explosions and the rails.
///
/// Original: `$peM1Т`, game/scripts/frame2.js:6083–6098
const KEPT_KINDS: [f64; 13] = [
    20.0, 4.0, 11.0, 15.0, 16.0, 18.0, 5.0, 6.0, 17.0, 21.0, 22.0, 23.0, 24.0,
];

/// `$OеМIo`: frames of a clip per unit of its `life`.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6144–6144
const FRAME_RATE: f64 = 2.0;

/// Effect kind of blood (`eff_blood`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6146–6146
pub(crate) const BLOOD_EFFECT: f64 = 0.0;

/// Effect kind of a spark (`eff_iskra`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6176–6176
pub(crate) const SPARK_EFFECT: f64 = 1.0;

/// Effect kind of a bubble (`eff_bubble`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6202–6202
pub(crate) const BUBBLE_EFFECT: f64 = 2.0;

/// Effect kind of a water splash (`eff_splash`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6215–6215
pub(crate) const SPLASH_EFFECT: f64 = 3.0;

/// Effect kind of a fire explosion (`explosion_fire`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6243–6243
const FIRE_EXPLOSION_EFFECT: f64 = 4.0;

/// Effect kind of a rail beam (`rail`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6258–6258
const RAIL_EFFECT: f64 = 5.0;

/// Effect kind of a rail's target (`rail_target`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6272–6272
const RAIL_TARGET_EFFECT: f64 = 6.0;

/// Effect kind of a fire spark (`eff_firespark`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6284–6284
const FIRE_SPARK_EFFECT: f64 = 7.0;

/// Effect kind of a metal spark (`eff_metal`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6298–6298
pub(crate) const METAL_EFFECT: f64 = 8.0;

/// Effect kind with no clip.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6312–6312
const EMPTY_EFFECT: f64 = 9.0;

/// Effect kind of a blood sprite (`eff_blood_sprite`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6317–6317
const BLOOD_SPRITE_EFFECT: f64 = 10.0;

/// Effect kind of a BFG explosion (`explosion_bfg`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6347–6347
const BFG_EXPLOSION_EFFECT: f64 = 11.0;

/// Effect kind that throws "Obsolete effect".
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6363–6363
const OBSOLETE_EFFECT: f64 = 12.0;

/// Effect kind of the kinetic spark (`eff_cinetic`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6384–6384
pub(crate) const CINETIC_EFFECT: f64 = 13.0;

/// Effect kind of a teleport (`eff_teleport`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6399–6399
const TELEPORT_EFFECT: f64 = 14.0;

/// Effect kind of an underwater explosion (`explosion_underwater`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6413–6413
const UNDERWATER_EXPLOSION_EFFECT: f64 = 15.0;

/// Effect kind of a plasma explosion (`explosion_plasma`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6428–6428
const PLASMA_EXPLOSION_EFFECT: f64 = 16.0;

/// Effect kind of the second rail beam (`rail2`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6449–6449
const RAIL2_EFFECT: f64 = 17.0;

/// Effect kind of a plasma bar explosion (`explosion_plasma_bar`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6463–6463
const PLASMA_BAR_EXPLOSION_EFFECT: f64 = 18.0;

/// Effect kind of the blood shown without violence (`altblood`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6479–6479
const ALT_BLOOD_EFFECT: f64 = 19.0;

/// Effect kind of a trigger's text over a character.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6493–6493
const SPAWN_TEXT_EFFECT: f64 = 20.0;

/// Effect kind of the third rail beam (`rail3`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6544–6544
const RAIL3_EFFECT: f64 = 21.0;

/// Effect kind of the fourth rail beam (`rail4`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6558–6558
const RAIL4_EFFECT: f64 = 22.0;

/// Effect kind of the fifth rail beam (`rail5`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6572–6572
const RAIL5_EFFECT: f64 = 23.0;

/// Effect kind of the sixth rail beam (`rail6`).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6586–6586
const RAIL6_EFFECT: f64 = 24.0;

/// `typ` of a clip that only plays.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6183–6183
const PLAYING: f64 = 0.0;

/// `typ` of a blood drop.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6153–6153
const BLOOD_DROP: f64 = 1.0;

/// `typ` of a rising bubble.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6209–6209
const RISING: f64 = 2.0;

/// `typ` of a flying fire spark.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6292–6292
const FLYING: f64 = 3.0;

/// `typ` of a flying metal spark.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6306–6306
const METAL_SPARK: f64 = 4.0;

/// `typ` of a blood sprite drop.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6324–6324
const SPRITE_DROP: f64 = 5.0;

/// `typ` of a text that follows a character.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6513–6513
const FOLLOWING_TEXT: f64 = 6.0;

/// Frames a blood clip may start at.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6154–6154
const BLOOD_FRAMES: f64 = 10.0;

/// A full turn in degrees.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6155–6155
const FULL_TURN: f64 = 360.0;

/// Tint of blood without a bleeding character (`effcolor` below 0).
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6159–6159
const GREEN_BLOOD: [f64; 3] = [1.5, 2.0, 0.0];

/// Scale of blood outside Plazma Burst 2 itself.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6167–6167
const SMALL_BLOOD: f64 = 0.5;

/// Frame speed of a blood clip.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6173–6173
const BLOOD_FRAME_SPEED: f64 = 0.7;

/// Growth of a spark's size argument.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6188–6188
const SPARK_GROWTH: f64 = 1.25;

/// Largest scale of a spark.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6190–6190
const SPARK_MAX_SCALE: f64 = 2.0;

/// Lowest alpha of a small spark.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6193–6193
const SPARK_MIN_ALPHA: f64 = 0.5;

/// Half the spread of a bubble's position.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6211–6211
const BUBBLE_OFFSET: f64 = 10.0;

/// Spread of a bubble's position.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6211–6211
const BUBBLE_SPREAD: f64 = 20.0;

/// Vertical speed below which a splash tilts.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6224–6224
const SPLASH_TILT_SPEED: f64 = 5.0;

/// Half the spread of a splash's tilt in degrees.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6225–6225
const SPLASH_TILT: f64 = 20.0;

/// Spread of a splash's tilt in degrees.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6225–6225
const SPLASH_TILT_SPREAD: f64 = 40.0;

/// Draw above which a splash is mirrored, and above which the second
/// splash sound plays rather than the third.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6227–6227
const HALF: f64 = 0.5;

/// Height a splash gains per unit of vertical speed and draw.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6230–6230
const SPLASH_HEIGHT: f64 = 0.1;

/// Draw below which the first splash sound plays.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6233–6233
const FIRST_SPLASH_CHANCE: f64 = 0.333;

/// Frame speed of an explosion.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6254–6254
const EXPLOSION_FRAME_SPEED: f64 = 2.0;

/// Scale of the plasma explosion clip to its drawn size.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6444–6444
const PLASMA_CLIP_SCALE: f64 = 43.0 / 133.0;

/// Scale of the bloodless blood per unit of speed.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6487–6487
const ALT_BLOOD_SCALE: f64 = 0.05;

/// `$oepМ1` entry and argument that mean "none".
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6497–6497
const NONE: f64 = -1.0;

/// Frames of a spawn text clip.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6507–6507
const SPAWN_TEXT_FRAMES: f64 = 90.0;

/// Alpha of the text over a dead character.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6523–6523
const DEAD_TEXT_ALPHA: f64 = 0.5;

/// Lowest share of the given speed a blood drop keeps.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6620–6620
const DROP_SHARE_LOW: f64 = 0.125;

/// Spread of the share of the given speed a drop keeps.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6620–6620
const DROP_SHARE_SPREAD: f64 = 0.45;

/// Largest random speed of a drop.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6623–6623
const DROP_SPEED: f64 = 1.5;

/// Upward speed of a drop.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6626–6626
const DROP_LIFT: f64 = 0.5;

/// Draw above which a drop gets a second push.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6628–6628
const SECOND_PUSH_CHANCE: f64 = 0.9;

/// Largest speed of a second push, and of a metal spark's random speed.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6631–6631
const PUSH_SPEED: f64 = 4.0;

/// Spread of a drop's spin in degrees per frame.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6636–6636
const SPIN_SPREAD: f64 = 30.0;

/// Half the spread of a drop's spin.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6636–6636
const SPIN_HALF: f64 = 15.0;

/// Upward speed of a metal spark.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6644–6644
const METAL_LIFT: f64 = 2.0;

/// Lowest share of the given speed a sprite drop keeps.
///
/// Original: literal in `$р00Ap`, game/scripts/frame2.js:6652–6652
const SPRITE_SHARE_LOW: f64 = 0.2;

/// The clip class of an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectClass {
    /// `eff_blood`, kind 0, in `game`.
    Blood,
    /// `eff_iskra`, kind 1, in `graphics_3d_front`.
    Spark,
    /// `eff_bubble`, kind 2, in `game`.
    Bubble,
    /// `eff_splash`, kind 3, in `game`.
    Splash,
    /// `explosion_fire`, kind 4, in `graphics_3d_front`.
    FireExplosion,
    /// `rail`, kind 5, in `graphics_3d_front`.
    Rail,
    /// `rail_target`, kind 6, in `graphics_3d_front`.
    RailTarget,
    /// `eff_firespark`, kind 7, in `graphics_3d_front`.
    FireSpark,
    /// `eff_metal`, kind 8, in `graphics_3d_front`.
    Metal,
    /// `eff_blood_sprite`, kind 10, in `game`.
    BloodSprite,
    /// `explosion_bfg`, kind 11, in `graphics_3d_front`.
    BfgExplosion,
    /// `eff_cinetic`, kind 13, in `graphics_3d_front`.
    Cinetic,
    /// `eff_teleport`, kind 14, in `graphics_3d_front`.
    Teleport,
    /// `explosion_underwater`, kind 15, in `graphics_3d_front`.
    UnderwaterExplosion,
    /// `explosion_plasma`, kind 16, in `graphics_3d_front`.
    PlasmaExplosion,
    /// `rail2`, kind 17, in `graphics_3d_front`.
    Rail2,
    /// `explosion_plasma_bar`, kind 18, in `graphics_3d_front`.
    PlasmaBarExplosion,
    /// `altblood`, kind 19, in `graphics_3d_front`.
    AltBlood,
    /// An empty `MovieClip` holding a text and a rounded box with a
    /// pointer (frame2.js:6504–6536), kind 20, in `game`.
    SpawnText,
    /// `rail3`, kind 21, in `graphics_3d_front`.
    Rail3,
    /// `rail4`, kind 22, in `graphics_3d_front`.
    Rail4,
    /// `rail5`, kind 23, in `graphics_3d_front`.
    Rail5,
    /// `rail6`, kind 24, in `graphics_3d_front`.
    Rail6,
}

/// How a new clip starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameStart {
    /// `gotoAndStop(1)`.
    Stop,
    /// `gotoAndPlay(1)`.
    Play,
}

/// The clip of an effect slot: what `effect` sets on it. `None` marks a
/// property `effect` leaves `undefined`; the clip's own frames are the
/// display's.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectClip {
    /// Clip class and display layer.
    pub class: EffectClass,
    /// Motion kind `typ` (`$eрlсe`) the effect loop reads.
    pub typ: f64,
    /// Frame of a blood clip, `float_frame` (`$OееTA`).
    pub float_frame: Option<f64>,
    /// Rotation in degrees; 0 for a new clip.
    pub rotation: f64,
    /// Horizontal scale; 1 for a new clip.
    pub scale_x: f64,
    /// Vertical scale; 1 for a new clip.
    pub scale_y: f64,
    /// Alpha; 1 for a new clip.
    pub alpha: f64,
    /// Blend mode: `Blending.NORMAL` 1 (game/scripts/flash.js:545) for a
    /// new clip, `Blending.ADDITIVE` 2 for the kinetic spark.
    pub blending: f64,
    /// Red, green and blue factors of the color transform, when set.
    pub tint: Option<[f64; 3]>,
    /// Start of the clip's frames, when set.
    pub start: Option<FrameStart>,
    /// Frames per tick, `framespeed` (`$HТIIT`).
    pub framespeed: Option<f64>,
    /// Ticks since the effect started, `life` (`$еlАlM`); `None` while
    /// it is `undefined`, on a clip whose `effect` threw before setting it
    /// (frame2.js:6602).
    pub life: Option<f64>,
    /// Horizontal position.
    pub position_horizontal: f64,
    /// Vertical position.
    pub position_vertical: f64,
    /// Effect kind, `$1еp1А`, which `effect` reads to keep a slot; `None`
    /// while it is `undefined` (frame2.js:6606).
    pub kind: Option<f64>,
    /// Frames per unit of life, `$OеМIo`; `None` while it is `undefined`
    /// (frame2.js:6608).
    pub frame_rate: Option<f64>,
    /// Horizontal speed, `tox`.
    pub tox: Option<f64>,
    /// Vertical speed, `toy`.
    pub toy: Option<f64>,
    /// Spin in degrees per tick, `toang`.
    pub toang: Option<f64>,
    /// `totalFrames`: the frame count of the clip's sprite sheet part
    /// ([`assembled_total_frames`]), and 90 for the spawn text, which
    /// `effect` sets.
    pub total_frames: f64,
    /// Character a spawn text follows, `attached` (`$TAесс`).
    pub attached: Option<f64>,
    /// Text of a spawn text, `msgtext.htmlText`.
    pub text: Option<String>,
    /// Alpha of a spawn text's text.
    pub text_alpha: f64,
    /// `visible`: `true` for a new clip; only `$АAp0O` (frame2.js:32994)
    /// hides it, as the slot is emptied.
    pub visible: bool,
    /// `currentFrame`: 1 for a new clip and after `gotoAndStop(1)` or
    /// `gotoAndPlay(1)` (game/scripts/flash.js:676, 990–1011).
    pub current_frame: f64,
    /// The child clip `expl` (`$pOТоАp`) exists inside the clip: no code
    /// sets `expl`, so `false`.
    pub has_expl: bool,
}

impl EffectClip {
    /// A new clip of `class`, with every property `effect` reads from it
    /// before setting it at its defaults; `None` where its sprite sheet
    /// part is not loaded, on which the original throws.
    fn new(class: EffectClass) -> Option<Self> {
        Some(Self {
            class,
            typ: PLAYING,
            float_frame: None,
            rotation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            alpha: 1.0,
            blending: initial_blending(class),
            tint: None,
            start: None,
            framespeed: None,
            life: None,
            position_horizontal: 0.0,
            position_vertical: 0.0,
            kind: None,
            frame_rate: None,
            tox: None,
            toy: None,
            toang: None,
            total_frames: assembled_total_frames(class)?,
            attached: None,
            text: None,
            text_alpha: 1.0,
            visible: true,
            current_frame: 1.0,
            has_expl: false,
        })
    }
}

/// The resource each class is made from (`new eff_blood`… in `effect`,
/// frame2.js:6146–6597); the spawn text is a plain `new MovieClip()`
/// (6504), which no assembly runs on.
fn resource_name(class: EffectClass) -> Option<&'static str> {
    let name = match class {
        EffectClass::Blood => "eff_blood",
        EffectClass::Spark => "eff_iskra",
        EffectClass::Bubble => "eff_bubble",
        EffectClass::Splash => "eff_splash",
        EffectClass::FireExplosion => FIRE_EXPLOSION_RESOURCE,
        EffectClass::Rail => "rail",
        EffectClass::RailTarget => "rail_target",
        EffectClass::FireSpark => "eff_firespark",
        EffectClass::Metal => "eff_metal",
        EffectClass::BloodSprite => "eff_blood_sprite",
        EffectClass::BfgExplosion => "explosion_bfg",
        EffectClass::Cinetic => "eff_cinetic",
        EffectClass::Teleport => "eff_teleport",
        EffectClass::UnderwaterExplosion => UNDERWATER_EXPLOSION_RESOURCE,
        EffectClass::PlasmaExplosion => "explosion_plasma",
        EffectClass::Rail2 => "rail2",
        EffectClass::PlasmaBarExplosion => "explosion_plasma_bar",
        EffectClass::AltBlood => ALT_BLOOD_RESOURCE,
        EffectClass::SpawnText => return None,
        EffectClass::Rail3 => "rail3",
        EffectClass::Rail4 => "rail4",
        EffectClass::Rail5 => "rail5",
        EffectClass::Rail6 => "rail6",
    };
    Some(name)
}

/// The resource `AssembleEffectMovieClip` draws by its own lines (`$сeоHе`).
///
/// Original: literal in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:468–468
const ALT_BLOOD_RESOURCE: &str = "altblood";

/// `totalFrames` the bloodless blood's assembly sets.
///
/// Original: literal in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:485–485
const ALT_BLOOD_FRAMES: f64 = 10.0;

/// The underwater explosion, which keeps its own part (`$оАНер`).
///
/// Original: literal in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:498–498
const UNDERWATER_EXPLOSION_RESOURCE: &str = "explosion_underwater";

/// Prefix of the explosions that show the fire explosion's part (`$еHocp`).
///
/// Original: literal in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:503–503
const EXPLOSION_PREFIX: &str = "explosion_";

/// The fire explosion, whose part every other explosion shows (`$оlAeH`).
///
/// Original: literal in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:535–535
const FIRE_EXPLOSION_RESOURCE: &str = "explosion_fire";

/// `totalFrames` of a new clip of `class` once its assembly has run:
/// the bloodless blood sets 10; every other explosion than the underwater
/// one takes the fire explosion's part; a resource with a part installs
/// its frame logic, whose first run sets `totalFrames` to the part's
/// frame count (spritesheets.js:343–353 through the `onFrameChanged`
/// setter, flash.js:930–944); without a part, or for the spawn text, the
/// clip keeps a new clip's 30. `None` where the part is not loaded, on
/// which `part.frames` throws. The colors, blending and scale it also
/// sets are the display's.
///
/// Original: block in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:464–468, 485, 495–503, 535 and 540–544
/// Original: block in `InstallFrameChangeLogic`, game/scripts/spritesheets.js:343–345 and 353
#[must_use]
pub fn assembled_total_frames(class: EffectClass) -> Option<f64> {
    let Some(mut resource) = resource_name(class) else {
        return Some(DEFAULT_TOTAL_FRAMES);
    };
    if resource == ALT_BLOOD_RESOURCE {
        return Some(ALT_BLOOD_FRAMES);
    } else if resource == UNDERWATER_EXPLOSION_RESOURCE {
    } else if resource.starts_with(EXPLOSION_PREFIX) {
        resource = FIRE_EXPLOSION_RESOURCE;
    }
    match resource_part(resource) {
        Some(part) => part_frames(part),
        None => Some(DEFAULT_TOTAL_FRAMES),
    }
}

/// `Blending.NORMAL` and `Blending.ADDITIVE`.
///
/// Original: `Blending`, game/scripts/flash.js:545–546
const BLENDINGS: (f64, f64) = (1.0, 2.0);

/// The blending a new clip of `class` starts with: `AssembleEffectMovieClip`
/// makes every class whose name starts with `explosion_` additive, except
/// `explosion_underwater`, which an earlier branch takes.
///
/// Original: block in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:457–505
fn initial_blending(class: EffectClass) -> f64 {
    let (normal, additive) = BLENDINGS;
    match class {
        EffectClass::FireExplosion
        | EffectClass::BfgExplosion
        | EffectClass::PlasmaExplosion
        | EffectClass::PlasmaBarExplosion => additive,
        EffectClass::Blood
        | EffectClass::Spark
        | EffectClass::Bubble
        | EffectClass::Splash
        | EffectClass::Rail
        | EffectClass::RailTarget
        | EffectClass::FireSpark
        | EffectClass::Metal
        | EffectClass::BloodSprite
        | EffectClass::Cinetic
        | EffectClass::Teleport
        | EffectClass::UnderwaterExplosion
        | EffectClass::Rail2
        | EffectClass::AltBlood
        | EffectClass::SpawnText
        | EffectClass::Rail3
        | EffectClass::Rail4
        | EffectClass::Rail5
        | EffectClass::Rail6 => normal,
    }
}

/// `ef[nextef]!=null`: the slot holds a clip.
fn is_taken(state: &State) -> bool {
    slot(state.nextef)
        .and_then(|index| state.ef.get(index))
        .is_some_and(Option::is_some)
}

/// `$peM1Т[ef[nextef].$1еp1А]!==undefined`: the clip in the slot is of a
/// kind `effect` keeps. A clip whose kind is `undefined` reads the key
/// `"undefined"`, which the table does not hold.
fn is_kept(state: &State) -> bool {
    slot(state.nextef)
        .and_then(|index| state.ef.get(index))
        .and_then(Option::as_ref)
        .and_then(|clip| clip.kind)
        .is_some_and(|kind| KEPT_KINDS.contains(&kind))
}

/// `$рНе01(i)`: hide the clip of slot `index` and empty the slot. `None`
/// where the slot holds no clip, on which the original throws.
///
/// Original: `$рНе01`, game/scripts/frame2.js:32986–32993
pub(crate) fn release_effect(state: &mut State, events: &mut Events, index: f64) -> Option<()> {
    let taken = state.ef.get_mut(slot(index)?)?;
    taken.take()?;
    events.push(Event::RemoveEffect(index));
    Some(())
}

/// `ef[nextef]=…addChild(new class)`: put a new clip in slot `nextef`,
/// growing the slots as a script array grows, and add it to its layer
/// ([`Event::EffectPlaced`]).
fn place(state: &mut State, events: &mut Events, class: EffectClass) -> Option<()> {
    let index = slot(state.nextef)?;
    if index >= state.ef.len() {
        state.ef.resize(index.checked_add(1)?, None);
    }
    *state.ef.get_mut(index)? = Some(EffectClip::new(class)?);
    events.push(Event::EffectPlaced(state.nextef, class));
    Some(())
}

/// The clip in slot `nextef`; `None` where the slot is empty, on which the
/// original throws.
fn clip(state: &mut State) -> Option<&mut EffectClip> {
    let index = slot(state.nextef)?;
    state.ef.get_mut(index)?.as_mut()
}

/// The color transform of blood: the bleeding character's (`effcolor`)
/// blood color, or green without one. `None` where `effcolor` names no
/// character, on which the original throws.
fn blood_tint(state: &State, world: &World) -> Option<[f64; 3]> {
    let bleeding = state.effcolor.filter(|character| *character >= 0.0);
    match bleeding {
        Some(character) => {
            let player = world.mens.get(slot(character)?)?;
            Some([player.blood_red, player.blood_green, player.blood_blue])
        }
        None => Some(GREEN_BLOOD),
    }
}

/// Show effect `kind` at a point with the two kind-specific arguments
/// `first` and `second` (a size, an angle or a speed). `None` where the
/// original throws: kind 12, a kind without a clip shown on screen, a
/// missing character for the blood color or the spawn text, the teleport
/// sound where `play_sound` throws
/// ([`crate::positioned_sound::place_sound`]), or a missing draw. A clip
/// added before the throw stays in its slot half made.
///
/// Original: `$р00Ap`, game/scripts/frame2.js:6101–6672
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn effect(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    horizontal: f64,
    vertical: f64,
    kind: f64,
    first: f64,
    second: f64,
) -> Option<()> {
    let mut horizontal = horizontal;
    let mut vertical = vertical;
    let mut first = first;
    let left = -state.game_horizontal / state.game_scale;
    let top = -state.game_vertical / state.game_scale;
    state.ok2 = false;
    if horizontal > left - SCREEN_MARGIN
        && horizontal < left + state.screen_x / state.game_scale + SCREEN_MARGIN
        && vertical > top - SCREEN_MARGIN
        && vertical < top + state.screen_y / state.game_scale + SCREEN_MARGIN
    {
        state.ok2 = true;
    }
    if DEBUG_CHECKS {
        if horizontal.is_nan() || vertical.is_nan() || first.is_nan() || second.is_nan() {}
    }
    if state.ok2 {
        if is_taken(state) {
            let mut loops = SLOT_SEARCH_STEPS;
            while {
                let is_left = loops > 0.0;
                loops -= 1.0;
                is_left
            } && is_taken(state)
                && is_kept(state)
            {
                state.nextef += 1.0;
                if state.nextef >= state.maxef {
                    state.nextef = 0.0;
                }
            }
            if is_taken(state) {
                release_effect(state, events, state.nextef)?;
            }
        }
    }
    if kind == BLOOD_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::Blood)?;
            let tint = blood_tint(state, world);
            let float_frame = parse_int_of_number(state.random()? * BLOOD_FRAMES);
            let rotation = state.random()? * FULL_TURN;
            let is_small = !state.plazma_game;
            let shown = clip(state)?;
            shown.typ = BLOOD_DROP;
            shown.float_frame = Some(float_frame);
            shown.rotation = rotation;
            shown.tint = Some(tint?);
            if is_small {
                shown.scale_x = SMALL_BLOOD;
                shown.scale_y = SMALL_BLOOD;
            }
            shown.start = Some(FrameStart::Stop);
            shown.framespeed = Some(BLOOD_FRAME_SPEED);
        }
    } else if kind == SPARK_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::Spark)?;
            let rotation = state.random()? * FULL_TURN;
            let shown = clip(state)?;
            shown.typ = PLAYING;
            shown.rotation = rotation;
            first *= SPARK_GROWTH;
            let scale = js_max(1.0, js_min(first, SPARK_MAX_SCALE));
            shown.scale_x = scale;
            shown.scale_y = scale;
            if first < 1.0 {
                shown.alpha = js_max(SPARK_MIN_ALPHA, first);
            }
        }
        p_alert(state, world, horizontal, vertical)?;
        crate::positioned_sound::play_sound(state, events, Sound::FailShot, horizontal, vertical)?;
    } else if kind == BUBBLE_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::Bubble)?;
            clip(state)?.typ = RISING;
            horizontal += -BUBBLE_OFFSET + state.random()? * BUBBLE_SPREAD;
            vertical += -BUBBLE_OFFSET + state.random()? * BUBBLE_SPREAD;
        }
    } else if kind == SPLASH_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::Splash)?;
            clip(state)?.typ = PLAYING;
            if math_abs(second) < SPLASH_TILT_SPEED {
                clip(state)?.rotation = -SPLASH_TILT + state.random()? * SPLASH_TILT_SPREAD;
            }
            if state.random()? > HALF {
                clip(state)?.scale_x = -1.0;
            }
            clip(state)?.scale_y = 1.0 + math_abs(second) * state.random()? * SPLASH_HEIGHT;
        }
        if state.random()? < FIRST_SPLASH_CHANCE {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::WaterSplash1,
                horizontal,
                vertical,
            )?;
        } else if state.random()? < HALF {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::WaterSplash2,
                horizontal,
                vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::WaterSplash3,
                horizontal,
                vertical,
            )?;
        }
    } else if kind == FIRE_EXPLOSION_EFFECT {
        if state.ok2 {
            show_explosion(state, events, EffectClass::FireExplosion, first)?;
        }
    } else if kind == RAIL_EFFECT {
        if state.ok2 {
            first = show_rail(state, events, EffectClass::Rail, first)?;
        }
    } else if kind == RAIL_TARGET_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::RailTarget)?;
            clip(state)?.typ = PLAYING;
        }
    } else if kind == FIRE_SPARK_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::FireSpark)?;
            clip(state)?.typ = FLYING;
        }
    } else if kind == METAL_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::Metal)?;
            let rotation = state.random()? * FULL_TURN;
            let shown = clip(state)?;
            shown.typ = METAL_SPARK;
            shown.rotation = rotation;
            shown.start = Some(FrameStart::Play);
        }
    } else if kind == EMPTY_EFFECT {
    } else if kind == BLOOD_SPRITE_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::BloodSprite)?;
            let rotation = state.random()? * FULL_TURN;
            let tint = blood_tint(state, world);
            let is_small = !state.plazma_game;
            let shown = clip(state)?;
            shown.typ = SPRITE_DROP;
            shown.rotation = rotation;
            shown.start = Some(FrameStart::Stop);
            shown.float_frame = Some(1.0);
            shown.framespeed = Some(BLOOD_FRAME_SPEED);
            shown.tint = Some(tint?);
            if is_small {
                shown.scale_x = SMALL_BLOOD;
                shown.scale_y = SMALL_BLOOD;
            }
        }
    } else if kind == BFG_EXPLOSION_EFFECT {
        if state.ok2 {
            show_explosion(state, events, EffectClass::BfgExplosion, first)?;
        }
    } else if kind == OBSOLETE_EFFECT {
        return None;
    } else if kind == CINETIC_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::Cinetic)?;
            let rotation = state.random()? * FULL_TURN;
            let shown = clip(state)?;
            shown.typ = PLAYING;
            shown.blending = 2.0;
            shown.rotation = rotation;
        }
    } else if kind == TELEPORT_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::Teleport)?;
            clip(state)?.typ = PLAYING;
        }
        if first == 0.0 {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::TeleportSpawn,
                horizontal,
                vertical,
            )?;
        }
    } else if kind == UNDERWATER_EXPLOSION_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::UnderwaterExplosion)?;
            let shown = clip(state)?;
            shown.typ = PLAYING;
            shown.scale_x = first;
            shown.scale_y = first;
        }
    } else if kind == PLASMA_EXPLOSION_EFFECT {
        if state.ok2 {
            show_explosion(state, events, EffectClass::PlasmaExplosion, first)?;
            let shown = clip(state)?;
            shown.scale_x *= PLASMA_CLIP_SCALE;
            shown.scale_y *= PLASMA_CLIP_SCALE;
        }
    } else if kind == RAIL2_EFFECT {
        if state.ok2 {
            first = show_rail(state, events, EffectClass::Rail2, first)?;
        }
    } else if kind == PLASMA_BAR_EXPLOSION_EFFECT {
        if state.ok2 {
            show_explosion(state, events, EffectClass::PlasmaBarExplosion, first)?;
        }
    } else if kind == ALT_BLOOD_EFFECT {
        if state.ok2 {
            place(state, events, EffectClass::AltBlood)?;
            let shown = clip(state)?;
            let scale = js_sqrt(first * first + second * second) * ALT_BLOOD_SCALE;
            shown.scale_x = scale;
            shown.scale_y = scale;
            shown.typ = PLAYING;
        }
    } else if kind == SPAWN_TEXT_EFFECT {
        if state.ok2 {
            show_spawn_text(state, events, world)?;
        }
    } else if kind == RAIL3_EFFECT {
        if state.ok2 {
            first = show_rail(state, events, EffectClass::Rail3, first)?;
        }
    } else if kind == RAIL4_EFFECT {
        if state.ok2 {
            first = show_rail(state, events, EffectClass::Rail4, first)?;
        }
    } else if kind == RAIL5_EFFECT {
        if state.ok2 {
            first = show_rail(state, events, EffectClass::Rail5, first)?;
        }
    } else if kind == RAIL6_EFFECT {
        if state.ok2 {
            first = show_rail(state, events, EffectClass::Rail6, first)?;
        }
    }
    if state.ok2 {
        let shown = clip(state)?;
        shown.life = Some(0.0);
        shown.position_horizontal = horizontal;
        shown.position_vertical = vertical;
        shown.kind = Some(kind);
        shown.frame_rate = Some(FRAME_RATE);
        set_speed(state, first, second)?;
        let shown = clip(state)?.clone();
        events.push(Event::Effect(state.nextef, Box::new(shown)));
        state.nextef += 1.0;
        if state.nextef >= state.maxef {
            state.nextef = 0.0;
        }
    }
    Some(())
}

/// An explosion of `class` scaled by `size` with a random rotation that
/// plays at 2 frames per tick, frame2.js:6247–6254 and the same lines of
/// kinds 11, 16 and 18.
fn show_explosion(
    state: &mut State,
    events: &mut Events,
    class: EffectClass,
    size: f64,
) -> Option<()> {
    place(state, events, class)?;
    let shown = clip(state)?;
    shown.typ = PLAYING;
    shown.scale_x = size;
    shown.scale_y = size;
    let rotation = state.random()? * FULL_TURN;
    let shown = clip(state)?;
    shown.rotation = rotation;
    shown.framespeed = Some(EXPLOSION_FRAME_SPEED);
    Some(())
}

/// A rail beam of `class` turned by `angle`, frame2.js:6262–6268 and the
/// same lines of kinds 17 and 21–24; returns the argument's new value 0.
fn show_rail(
    state: &mut State,
    events: &mut Events,
    class: EffectClass,
    angle: f64,
) -> Option<f64> {
    place(state, events, class)?;
    let shown = clip(state)?;
    shown.typ = PLAYING;
    shown.rotation = angle;
    Some(0.0)
}

/// A trigger's text over a character, frame2.js:6497–6540: the pending
/// text and character of `$oepМ1` are taken, the clip follows the
/// character and its text is dimmed over a dead one. `None` where the
/// character does not exist, on which the original throws.
fn show_spawn_text(state: &mut State, events: &mut Events, world: &World) -> Option<()> {
    if let Some(text) = &state.spawn_text {
        state.str_value = Some(StrValue::Text(text.clone()));
    }
    if state.spawn_text_target != NONE {
        state.spawn_text_for = state.spawn_text_target;
    }
    place(state, events, EffectClass::SpawnText)?;
    let text = state.str_value.as_ref().map(StrValue::to_text);
    let attached = state.spawn_text_for;
    let shown = clip(state)?;
    shown.total_frames = SPAWN_TEXT_FRAMES;
    shown.typ = FOLLOWING_TEXT;
    shown.text = text;
    shown.attached = Some(attached);
    if world.mens.get(slot(attached)?)?.dead {
        clip(state)?.text_alpha = DEAD_TEXT_ALPHA;
    }
    state.spawn_text = None;
    state.spawn_text_target = NONE;
    Some(())
}

/// The speed of a moving clip by its `typ`, frame2.js:6610–6664: a fire
/// spark keeps the given speed; blood and sprite drops keep a random
/// share of it with a random push (`eftemp`, `ef_xx`, `ef_yy`) and
/// sometimes a second one; a metal spark adds a random push.
fn set_speed(state: &mut State, first: f64, second: f64) -> Option<()> {
    let typ = clip(state)?.typ;
    if typ == FLYING {
        let shown = clip(state)?;
        shown.tox = Some(first);
        shown.toy = Some(second);
        shown.toang = Some(0.0);
    } else if typ == BLOOD_DROP {
        state.eftemp = state.random()? * DROP_SHARE_SPREAD - DROP_SHARE_LOW;
        state.ef_xx = state.random()? * PI * 2.0;
        state.ef_yy = state.random()? * DROP_SPEED;
        push_drop(state, first, second)?;
        let toang = state.random()? * SPIN_SPREAD - SPIN_HALF;
        clip(state)?.toang = Some(toang);
    } else if typ == METAL_SPARK {
        state.ef_xx = state.random()? * PI * 2.0;
        state.ef_yy = state.random()? * PUSH_SPEED;
        let (push_horizontal, push_vertical) = (js_sin(state.ef_xx), js_cos(state.ef_xx));
        let ef_yy = state.ef_yy;
        let shown = clip(state)?;
        shown.tox = Some(first + push_horizontal * ef_yy);
        shown.toy = Some(second + push_vertical * ef_yy - METAL_LIFT);
    } else if typ == SPRITE_DROP {
        state.ef_xx = state.random()? * PI * 2.0;
        state.ef_yy = state.random()? * DROP_SPEED;
        state.eftemp = state.random()? * DROP_SHARE_SPREAD - SPRITE_SHARE_LOW;
        push_drop(state, first, second)?;
    }
    Some(())
}

/// A drop's speed: the share `eftemp` of the given speed and the push
/// `ef_yy` at angle `ef_xx`, then on a draw above 0.9 a second push of up
/// to 4, frame2.js:6625–6635 and 6653–6663.
fn push_drop(state: &mut State, first: f64, second: f64) -> Option<()> {
    let (eftemp, angle, push) = (state.eftemp, state.ef_xx, state.ef_yy);
    let shown = clip(state)?;
    shown.tox = Some(first * eftemp + js_sin(angle) * push);
    shown.toy = Some(second * eftemp + js_cos(angle) * push - DROP_LIFT);
    if state.random()? > SECOND_PUSH_CHANCE {
        state.ef_xx = state.random()? * PI * 2.0;
        state.ef_yy = state.random()? * PUSH_SPEED;
        let (angle, push) = (state.ef_xx, state.ef_yy);
        let shown = clip(state)?;
        shown.tox = Some(shown.tox? + js_sin(angle) * push);
        shown.toy = Some(shown.toy? + (js_cos(angle) * push - DROP_LIFT));
    }
    Some(())
}
