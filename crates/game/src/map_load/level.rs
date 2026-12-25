//! Globals and objects the map loader writes that [`crate::contact::State`]
//! and [`crate::atom::World`] do not hold. Each field names the original
//! global it is; objects that exist only on screen are reduced to the
//! properties the loader writes on them.
use crate::map_xml::XmlValue;
use crate::region::UseTarget;
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;

/// A value the loader copies from the map text: the attribute's text,
/// `undefined` where the element has no such attribute, or one of the
/// element's methods.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum MapText {
    /// `undefined`.
    #[default]
    Undefined,
    /// A string.
    Text(String),
    /// A function of the element object.
    Method,
}

impl MapText {
    /// The value of an attribute as the element holds it.
    #[must_use]
    pub fn from_attribute(value: Option<&XmlValue>) -> Self {
        match value {
            None => Self::Undefined,
            Some(XmlValue::Text(text)) => Self::Text(text.clone()),
            Some(XmlValue::NameMethod | XmlValue::AttributesMethod) => Self::Method,
        }
    }
}

/// An object the global `mc` or an attachment can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipRef {
    /// `undefined`, the value of `mc` before anything is assigned.
    #[default]
    Undefined,
    /// `mens[index]`, a character clip.
    Character(usize),
    /// `doors[index]`.
    Door(usize),
    /// The switch clip of `regions[index]`.
    Switch(usize),
    /// `barrels[index]`.
    Barrel(usize),
    /// A sprite a background draws into: `bg_sprites[index]`.
    BackgroundSprite(usize),
    /// `regions[index]`.
    Region(usize),
    /// The water clip `water_clips[index]`.
    WaterClip(usize),
    /// `vehicles[index]`.
    Vehicle(usize),
    /// `guns[index]`.
    Gun(usize),
    /// `decors[index]`.
    Decor(usize),
    /// `flares[index]`, which the flare loop names (frame2.js:41204).
    Flare(usize),
    /// `null`, what the gun constructor returns for a model no class
    /// test matches (frame2.js:8578, 9133).
    Null,
    /// A gun clip a trigger replaced (`make_gun_by_class` with its third
    /// argument, frame2.js:9087–9114): in no list and off the display,
    /// the object [`crate::contact::State::former_gun`].
    FormerGun,
    /// A gun clip `make_gun_by_class` made for no element of `guns`
    /// (frame2.js:8578–8849): added to the display and in no list, for an
    /// element that does not exist, where the call throws right after
    /// (8993), or for the plain object a thrown grenade leaves, where it
    /// goes to `guns.undefined` (9103).
    UnlistedGun,
}

impl ClipRef {
    /// The character index where this names `mens[index]`.
    #[must_use]
    pub fn character(self) -> Option<usize> {
        if let Self::Character(index) = self {
            Some(index)
        } else {
            None
        }
    }

    /// The vehicle index where this names `vehicles[index]`.
    #[must_use]
    pub fn vehicle(self) -> Option<usize> {
        if let Self::Vehicle(index) = self {
            Some(index)
        } else {
            None
        }
    }

    /// The gun index where this names `guns[index]`.
    #[must_use]
    pub fn gun(self) -> Option<usize> {
        if let Self::Gun(index) = self {
            Some(index)
        } else {
            None
        }
    }

    /// The barrel index where this names `barrels[index]`.
    #[must_use]
    pub fn barrel(self) -> Option<usize> {
        if let Self::Barrel(index) = self {
            Some(index)
        } else {
            None
        }
    }

    /// The flare index where this names `flares[index]`.
    #[must_use]
    pub fn flare(self) -> Option<usize> {
        if let Self::Flare(index) = self {
            Some(index)
        } else {
            None
        }
    }
}

/// What an attachment moves with its parent door, `attachments[i]`
/// (frame2.js:10874, 11091, 11100, 11178, 11255, 11259).
#[derive(Debug, Clone, PartialEq)]
pub enum AttachmentChild {
    /// An object: a door, a background sprite, a region, a switch clip or
    /// a water clip.
    Clip(ClipRef),
    /// A pusher index.
    Pusher(f64),
}

/// One element of `attachments`.
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    /// `parent`: the `#attach` (or `#a`) text, the door it follows.
    pub parent: MapText,
    /// `child`.
    pub child: AttachmentChild,
    /// The property `type`: 0 door, 1 background, 2 clip, 3 pusher,
    /// 4 region, 5 water.
    pub kind: f64,
    /// `id` of a water attachment, its water index.
    pub id: Option<f64>,
    /// The background's `foreground` flag of a background attachment.
    pub foreground: Option<bool>,
    /// What the loader writes once the doors exist (frame2.js:12967–12986).
    pub resolved: AttachmentResolved,
}

/// What the loader writes on an attachment once the doors exist
/// (frame2.js:12967–12986); `None` where it has not written it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AttachmentResolved {
    /// `parent` replaced by `doors[decode_uid(parent)]`: a door, or
    /// [`ClipRef::Undefined`].
    pub parent: Option<ClipRef>,
    /// `dx`: the child's offset from the door.
    pub dx: Option<f64>,
    /// `dy`.
    pub dy: Option<f64>,
    /// `$АрAеoН`: a pusher's right edge offset from the door's left.
    pub width_offset: Option<f64>,
    /// `$Ap0АА`: a pusher's bottom edge offset from the door's top.
    pub height_offset: Option<f64>,
}

/// A door clip as the loader leaves it (frame2.js:11122–11183).
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent flags of the original object"
)]
pub struct DoorClip {
    /// `visible`, set false at 11130.
    pub visible: bool,
    /// `mouseEnabled` and `mouseChildren`, false after `no_mouse`.
    pub mouse_enabled: bool,
    /// `vis`.
    pub vis: bool,
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `$MМАНcН`: the starting `x`.
    pub start_horizontal: f64,
    /// `$pIАlМ`: the starting `y`.
    pub start_vertical: f64,
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
    /// `w`.
    pub width: f64,
    /// `h`.
    pub height: f64,
    /// `tox`.
    pub tox: f64,
    /// `toy`.
    pub toy: f64,
    /// `moving`.
    pub moving: bool,
    /// `$1НOМAM`: the starting `moving`.
    pub start_moving: bool,
    /// `tarx`.
    pub tarx: f64,
    /// `tary`.
    pub tary: f64,
    /// `$IlHlH`: the starting `tarx`.
    pub start_tarx: f64,
    /// `$еТрcО`: the starting `tary`.
    pub start_tary: f64,
    /// `use_target`.
    pub use_target: f64,
    /// `use_on`.
    pub use_on: f64,
    /// `maxspeed`.
    pub maxspeed: f64,
    /// `$0еТНl1`: the starting `maxspeed`.
    pub start_maxspeed: f64,
    /// `onshot`.
    pub onshot: f64,
    /// `playsounds`.
    pub playsounds: bool,
}

/// The switch clip of a region (frame2.js:11210–11230).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SwitchClip {
    /// The library symbol: `use_on` 1 `switchh`, 9 `switchh_red`, 10
    /// `switchh_blue`.
    pub use_on: f64,
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `float_frame`, set by the redraw (37851).
    pub float_frame: f64,
    /// `$plс1Ac`, the state the redraw received (37852).
    pub switch_state: f64,
    /// The frame the redraw stopped at (37855, 37857).
    pub frame: f64,
}

/// What the loader writes on a region besides [`crate::region::Region`]
/// (frame2.js:11184–11264).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RegionRecord {
    /// `use_target` as the map gives it.
    pub use_target: UseTarget,
    /// The switch clip `mc`.
    pub switch: Option<SwitchClip>,
}

/// A trigger action's target: the map text, until `decode_uid` reads it
/// (frame2.js:12732–12734).
#[derive(Debug, Clone, PartialEq)]
pub enum ActionTarget {
    /// The value the map gave.
    Text(MapText),
    /// The value `decode_uid` returned.
    Decoded(UseTarget),
}

/// A trigger as the loader makes it (frame2.js:11265–11295), besides
/// `enabledd` and `maxcalls`, which are [`crate::region::Trigger`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TriggerRecord {
    /// `$1lTcТе`: run once when the map starts (14434–14438).
    pub execute: bool,
    /// `s_enabledd`: the starting `enabledd`.
    pub s_enabledd: bool,
    /// `$оpMМ0`: the starting `maxcalls`.
    pub start_maxcalls: f64,
    /// `actions_total`.
    pub actions_total: f64,
    /// `actions_target_a`.
    pub actions_target_a: Vec<ActionTarget>,
    /// `actions_target_b`.
    pub actions_target_b: Vec<ActionTarget>,
    /// `$НT0еM`: the action types, `parseInt` of the map text.
    pub actions_type: Vec<f64>,
    /// `uid`.
    pub uid: MapText,
}

/// What the loader writes on a timer besides [`crate::region::Timer`]
/// (frame2.js:11296–11322): the starting values a restart restores.
#[derive(Debug, Clone, PartialEq)]
pub struct TimerRecord {
    /// `s_enabledd`.
    pub s_enabledd: bool,
    /// `$оpMМ0`: the starting `maxcalls`.
    pub start_maxcalls: f64,
    /// `$pAopоH`: the starting `ddelay`.
    pub start_delay: f64,
}

/// What the loader writes on a barrel clip besides
/// [`crate::atom::Barrel`] (frame2.js:11325–11350, 15127–15157).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarrelRecord {
    /// `tox`.
    pub tox: f64,
    /// `toy`.
    pub toy: f64,
    /// `$сIeоеО`: the top edge constraint.
    pub ch_top: f64,
    /// `$соoIMО`: the bottom edge constraint.
    pub ch_bottom: f64,
    /// The frame `gotoAndStop(2)` shows (frame2.js:15130).
    pub frame: f64,
}

/// What `create_vehicle` writes on a vehicle clip besides
/// [`crate::atom::Vehicle`] (frame2.js:15158–15578).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleRecord {
    /// `nick`.
    pub nickname: String,
    /// `voice_channel` is `null`.
    pub voice_channel_null: bool,
    /// A hand holder's methods `$AeA1Оe`, `$oАOТТI` and `$НоH0lM`
    /// (15509–15558) are set.
    pub holder_methods: bool,
    /// `tox`, which the first pass sets on its vehicle clips
    /// (frame2.js:11409); `None` while `undefined`, as on a hand holder.
    pub tox: Option<f64>,
    /// `toy` (frame2.js:11410), as [`VehicleRecord::tox`].
    pub toy: Option<f64>,
    /// The frames the wooden pieces `g0` to `g9` of a crate clip,
    /// `veh_crate`, asked for (game/scripts/spritesheets.js:1912), as
    /// [`CratePiece::frame`]; their places, turns and visibility are
    /// [`crate::atom::Vehicle::debris`]. Empty for other kinds.
    pub crate_piece_frames: Vec<f64>,
    /// The named part clips the clip's assembly adds after its label
    /// `gui`, in `addChild` order (game/scripts/spritesheets.js:1859–2025);
    /// empty for a hand holder of the box and door corners.
    pub parts: Vec<VehiclePart>,
}

/// A named part clip of a vehicle clip, such as `carbody` or a jeep's
/// wheel `w1`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VehiclePart {
    /// The property that holds it, by its readable name.
    pub name: &'static str,
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
}

/// One wooden piece `g0` to `g9` of a crate clip, placed by its assembly
/// from four random draws (game/scripts/spritesheets.js:1907–1912).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CratePiece {
    /// `x`: `(Math.random()-0.5)*240/4`.
    pub position_horizontal: f64,
    /// `y`: `(Math.random()-0.5)*240/4`.
    pub position_vertical: f64,
    /// `rotation`: `~~(Math.random()*4)*90`.
    pub rotation: f64,
    /// The frame `gotoAndStop(1+~~(Math.random()*3))` asked for, before
    /// the clip limits it to its frame count (game/scripts/flash.js:1011).
    pub frame: f64,
    /// `visible`, which the crate's frame logic sets: hidden on frame 1,
    /// shown on frame 2 (spritesheets.js:1889–1900).
    pub visible: bool,
}

/// A water clip, `new water()` (frame2.js:11098): at 0, 0 when made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterClipState {
    /// `x`: where the loader shows it, or case 392 moves it.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// What the loader writes on a clip it shows (frame2.js:13007–13051);
    /// `None` for one it does not show.
    pub look: Option<WaterClipLook>,
}

/// What the loader writes on a water clip it shows besides its place.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterClipLook {
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
    /// The frame: 1 acid, 2 water, 3 a recolored one.
    pub frame: f64,
    /// The color written into its drawing, a `#` and six digits.
    pub color: Option<String>,
}

/// A `texture_front0` clip the loader adds over a door, a box or the
/// map's edges (frame2.js:13068–13133).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextureClip {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
}

/// A barrel of a multiplayer map, kept for the server's start
/// (frame2.js:11353).
#[derive(Debug, Clone, PartialEq)]
pub struct StartBarrel {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `tox`.
    pub tox: f64,
    /// `toy`.
    pub toy: f64,
    /// `mdl`.
    pub mdl: MapText,
}

/// A background's placement in `bgx`, `bgy`, `bgw`, `bgh` and
/// `bg_cast` (frame2.js:11064–11068).
#[derive(Debug, Clone, PartialEq)]
pub struct Background {
    /// `bgx`.
    pub horizontal: f64,
    /// `bgy`.
    pub vertical: f64,
    /// `bgw`.
    pub width: f64,
    /// `bgh`.
    pub height: f64,
    /// `bg_cast`: casts shadows.
    pub cast: bool,
}

/// Loader globals.
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent flags of the original"
)]
pub struct Level {
    /// `$0АсАMM`: the protected arrays may change; set by `$oITOo`
    /// (libs/tools.js:117–126) and cleared by `$oIeeol` (140–155). A
    /// top-level `let` of libs/tools.js (112–114), which the debugger's
    /// evaluation in the loader's frame does not reach, so no capture
    /// holds it.
    pub protected_arrays_open: bool,
    /// `$ОcHесl.$ppс0сО`, a flag of the quicksave class (quicksave.js:11),
    /// set at frame2.js:10519.
    pub quicksave_flag: bool,
    /// `$oepМ1`, set to `[-1,-1]` at 10522; triggers write it
    /// (actions.js:5279–5280).
    pub trigger_pair: Vec<f64>,
    /// `$THАMТ`, set at 10523; a trigger sets it (actions.js:5284).
    pub trigger_flag: bool,
    /// `reflect_distance`.
    pub reflect_distance: f64,
    /// `$НсAОМ`, a new empty object at 10531: sprites triggers make by
    /// name (actions.js:4611–4617); its keys.
    pub trigger_sprites: Vec<String>,
    /// `$0рAОТ1`, set false at 10535; a guard of frame2.js:42263–42290.
    pub frame_guard: bool,
    /// `$рp1cAс`, a new empty array at 10536; timed entries
    /// (frame2.js:42322–42326).
    pub timed_entries: Vec<ScriptValue>,
    /// `$pТоAеА`, a new empty array at 10537: the error log
    /// (frame2.js:14838–14844).
    pub error_log: Vec<ScriptValue>,
    /// `$1c10О`, a new sprite at frame2.js:10533.
    pub overlay_sprite_made: bool,
    /// `$pcОсlH`: maps loaded, incremented at 10538.
    pub load_count: f64,
    /// `tnds`.
    pub tnds: f64,
    /// `mxnds1`.
    pub mxnds1: f64,
    /// `mxnds2`.
    pub mxnds2: f64,
    /// `mxnds3`.
    pub mxnds3: f64,
    /// `cur_music_volume`.
    pub cur_music_volume: f64,
    /// `music_colddown`.
    pub music_colddown: f64,
    /// `show_frag_messages`.
    pub show_frag_messages: bool,
    /// `dm_slots_on_spawn`.
    pub dm_slots_on_spawn: Vec<f64>,
    /// `dm_max_guns_on_spawn`.
    pub dm_max_guns_on_spawn: f64,
    /// `user_says_trigger`.
    pub user_says_trigger: f64,
    /// `on_user_connected_trigger`.
    pub on_user_connected_trigger: f64,
    /// `multiplayer_repsawn_timer_speed`.
    pub multiplayer_repsawn_timer_speed: f64,
    /// `enable_level_logic_errors`.
    pub enable_level_logic_errors: bool,
    /// `root.$НМcрТр`: the map text, unpacked by the loader.
    pub map_text: String,
    /// `$Мe0ТIp`, `LoadMap`'s local stop address, which its `catch` puts
    /// into the error text; a local, so no capture holds it.
    pub stop_address: crate::map_load::stop_address::StopAddress,
    /// The global `i` the unpacking leaves (libs/xml.js:173); `None`
    /// while the loader has not unpacked.
    pub unpack_index: Option<f64>,
    /// `$о01lc`: the background count.
    pub backgrounds_total: f64,
    /// `bgx`, `bgy`, `bgw`, `bgh`, `bg_cast`.
    pub backgrounds: Vec<Background>,
    /// Sprites a background with an attachment or far texture made
    /// (10870, 10882).
    pub background_sprites: Vec<bool>,
    /// `boxmat`: box materials by box index.
    pub boxmat: Vec<f64>,
    /// `near_box_bsp_right`: the right edge of the boxes.
    pub near_box_bsp_right: f64,
    /// `near_box_bsp_bottom`: the bottom edge of the boxes.
    pub near_box_bsp_bottom: f64,
    /// `synonym_uid`.
    pub synonym_uid: Vec<String>,
    /// `synonym_id`.
    pub synonym_id: Vec<f64>,
    /// `attachments`.
    pub attachments: Vec<Attachment>,
    /// `water_clips` (`$НсОТе`): the water clips, one per water element
    /// (`new water()`, frame2.js:11098), emptied at a level load (10521).
    pub water_clips: Vec<WaterClipState>,
    /// `surf_lnk` (`$1МIОc`): the door texture clips.
    pub surf_lnk: Vec<TextureClip>,
    /// Door clips by door index.
    pub doors: Vec<DoorClip>,
    /// Region records by region index.
    pub regions: Vec<RegionRecord>,
    /// Triggers by trigger index.
    pub triggers: Vec<TriggerRecord>,
    /// `triggerstotal`.
    pub triggerstotal: f64,
    /// Timers by timer index; `None` for a hole.
    pub timers: Vec<Option<TimerRecord>>,
    /// Barrel records by barrel index.
    pub barrels: Vec<BarrelRecord>,
    /// `mp_startbarrels`.
    pub mp_startbarrels: Vec<StartBarrel>,
    /// Vehicle records by vehicle index.
    pub vehicles: Vec<VehicleRecord>,
    /// Character records by player index, beside [`crate::atom::World::mens`].
    pub characters: Vec<crate::map_load::character::CharacterRecord>,
    /// Gun records by gun index, beside [`crate::atom::World::guns`].
    pub guns: Vec<crate::map_load::gun::GunRecord>,
    /// The record of [`crate::atom::World::gun_at_undefined`], `None`
    /// while there is none.
    pub gun_record_at_undefined: Option<crate::map_load::gun::GunRecord>,
    /// `$MММA0l`: the door indices in order (frame2.js:11585–11588).
    pub door_order: Vec<f64>,
    /// `near_box_bsp`'s grid was made: `near_box_bsp_stepsize` and the
    /// cell counts are in [`crate::spatial::SpatialIndex`].
    pub grid_made: bool,
    /// `step_size` (`$1Hсcр`), set by `shadowmap_size` (11976).
    pub step_size: f64,
    /// `sky.currentFrame`: the sky's frame, which a `sky` setting sets
    /// (11972) and the snow and light blocks read (13387, 13826).
    pub sky_frame: f64,
    /// `$HHMНe`: quick saves are allowed; `no_quick_save` clears it
    /// (12076).
    pub quick_save: bool,
    /// `force_snow` (`$АeTAO`, 12053).
    pub force_snow: bool,
    /// `allow_var_sync` (`$eАeОl`, 12062).
    pub allow_var_sync: bool,
    /// `$оОpeeМ`: the last gun a hero setting made (12092–12175).
    pub inventory_gun: ClipRef,
    /// `lamps_power` (`$elррo`).
    pub lamps_power: Vec<f64>,
    /// `decors` (`$AAрlТ`).
    pub decors: Vec<crate::map_load::decor::DecorRecord>,
    /// The gravitator decorations `$ТeНMl` (frame2.js:43212), by slot in
    /// [`Level::decors`] in the order they joined: a Set of the clips
    /// whose frame is a gravitator's
    /// ([`crate::gravitator_sound::follow_gravitator_frame`]), cleared at
    /// a level start (frame18.js:63), whose places
    /// [`crate::gravitator_sound::update_gravitator_vol`] reads each tick.
    pub gravitator_decors: Vec<usize>,
    /// `decorstotal` (`$OОоНo`).
    pub decorstotal: f64,
    /// `custom_songs` (`$peс1e`), whose length the music mix reads
    /// (frame2.js:43344).
    pub custom_songs: Vec<crate::map_load::song::CustomSong>,
    /// The ids of `custom_images` (`$роeАе`), which `image` elements
    /// fill.
    pub custom_images: Vec<f64>,
    /// `width` and `height` of each element of `custom_images`, beside
    /// [`Level::custom_images`] (frame2.js:579–580).
    pub custom_image_sizes: Vec<(f64, f64)>,
    /// `$HTрМp`: custom images requested, counted by each `image`
    /// element (frame2.js:423) and compared with the loaded ones by the
    /// loading screen (frame18.js:1499).
    pub custom_images_requested: f64,
    /// `$ММ.$ppO0l.uid`: the connection's user id (frame2.js:9193);
    /// `None` where `$ММ.$ppO0l` is not set, [`MapText::Undefined`] for a
    /// user without one.
    pub connection_user_uid: Option<MapText>,
    /// The globals of the blocks from frame2.js:13377 to the end of the
    /// loader: snow, the light map and the counts a restart restores.
    pub lighting: crate::map_load::lighting::Lighting,
}
