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
    /// `flares[index]`, which the flare loop names.
    Flare(usize),
    /// `null`, what the gun constructor returns for a model no class
    /// test matches.
    Null,
    /// A gun clip a trigger replaced (`make_gun_by_class` with its third
    /// argument): in no list and off the display, the object
    /// [`crate::contact::State::former_gun`].
    FormerGun,
    /// A gun clip `make_gun_by_class` made for no element of `guns`:
    /// added to the display and in no list, for an element that does not
    /// exist, where the call throws right after, or for the plain object
    /// a thrown grenade leaves, where it goes to `guns.undefined`.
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

/// What an attachment moves with its parent door,
/// `attachments[i]`.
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
    /// What the loader writes once the doors exist.
    pub resolved: AttachmentResolved,
}

/// What the loader writes on an attachment once the doors
/// exist; `None` where it has not written it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AttachmentResolved {
    /// `parent` replaced by `doors[decode_uid(parent)]`: a door, or
    /// [`ClipRef::Undefined`].
    pub parent: Option<ClipRef>,
    /// `dx`: the child's offset from the door.
    pub dx: Option<f64>,
    /// `dy`.
    pub dy: Option<f64>,
    /// `right_offset`: a pusher's right edge offset from the door's
    /// left.
    pub width_offset: Option<f64>,
    /// `bottom_offset`: a pusher's bottom edge offset from the
    /// door's top.
    pub height_offset: Option<f64>,
}

/// A door clip as the loader leaves it.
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
    /// `door_start_horizontal`: the starting `x`.
    pub start_horizontal: f64,
    /// `door_start_vertical`: the starting `y`.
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
    /// `start_moving`: the starting `moving`.
    pub start_moving: bool,
    /// `tarx`.
    pub tarx: f64,
    /// `tary`.
    pub tary: f64,
    /// `start_tarx`: the starting `tarx`.
    pub start_tarx: f64,
    /// `start_tary`: the starting `tary`.
    pub start_tary: f64,
    /// `use_target`.
    pub use_target: f64,
    /// `use_on`.
    pub use_on: f64,
    /// `maxspeed`.
    pub maxspeed: f64,
    /// `start_maxspeed`: the starting `maxspeed`.
    pub start_maxspeed: f64,
    /// `onshot`.
    pub onshot: f64,
    /// `playsounds`.
    pub playsounds: bool,
}

/// The switch clip of a region.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SwitchClip {
    /// The library symbol: `use_on` 1 `switchh`, 9 `switchh_red`, 10
    /// `switchh_blue`.
    pub use_on: f64,
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `float_frame`, set by the redraw.
    pub float_frame: f64,
    /// `switch_state`, the state the redraw received.
    pub switch_state: f64,
    /// The frame the redraw stopped at.
    pub frame: f64,
}

/// What the loader writes on a region besides
/// [`crate::region::Region`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RegionRecord {
    /// `use_target` as the map gives it.
    pub use_target: UseTarget,
    /// The switch clip `mc`.
    pub switch: Option<SwitchClip>,
}

/// A trigger action's target: the map text, until `decode_uid` reads
/// it.
#[derive(Debug, Clone, PartialEq)]
pub enum ActionTarget {
    /// The value the map gave.
    Text(MapText),
    /// The value `decode_uid` returned.
    Decoded(UseTarget),
}

/// A trigger as the loader makes it, besides `enabledd` and
/// `maxcalls`, which are [`crate::region::Trigger`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TriggerRecord {
    /// `execute`: run once when the map starts.
    pub execute: bool,
    /// `s_enabledd`: the starting `enabledd`.
    pub s_enabledd: bool,
    /// `start_maxcalls`: the starting `maxcalls`.
    pub start_maxcalls: f64,
    /// `actions_total`.
    pub actions_total: f64,
    /// `actions_target_a`.
    pub actions_target_a: Vec<ActionTarget>,
    /// `actions_target_b`.
    pub actions_target_b: Vec<ActionTarget>,
    /// `action_types`: the action types, `parseInt` of the map
    /// text.
    pub actions_type: Vec<f64>,
    /// `uid`.
    pub uid: MapText,
}

/// What the loader writes on a timer besides
/// [`crate::region::Timer`]: the starting values a restart restores.
#[derive(Debug, Clone, PartialEq)]
pub struct TimerRecord {
    /// `s_enabledd`.
    pub s_enabledd: bool,
    /// `start_maxcalls`: the starting `maxcalls`.
    pub start_maxcalls: f64,
    /// `start_delay`: the starting `ddelay`.
    pub start_delay: f64,
}

/// What the loader writes on a barrel clip besides
/// [`crate::atom::Barrel`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BarrelRecord {
    /// `tox`.
    pub tox: f64,
    /// `toy`.
    pub toy: f64,
    /// `ch_top`: the top edge constraint.
    pub ch_top: f64,
    /// `ch_bottom`: the bottom edge constraint.
    pub ch_bottom: f64,
    /// The frame `gotoAndStop(2)` shows.
    pub frame: f64,
}

/// What `create_vehicle` writes on a vehicle clip besides
/// [`crate::atom::Vehicle`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VehicleRecord {
    /// `nick`.
    pub nickname: String,
    /// `chat_name`, as a trigger action gave it; `None` until one writes
    /// it.
    pub chat_name: Option<crate::level_variables::VariableValue>,
    /// `destroyed_trigger`, the trigger a trigger action names to call
    /// when the vehicle is destroyed, which nothing reads; `None` until
    /// one writes it.
    pub destroyed_trigger: Option<crate::level_variables::VariableValue>,
    /// `voice_channel` is `null`.
    pub voice_channel_null: bool,
    /// A hand holder's methods `hold_player`, `release_player` and
    /// `release_all` are set.
    pub holder_methods: bool,
    /// `tox`, which the first pass sets on its vehicle clips; `None`
    /// while `undefined`, as on a hand holder.
    pub tox: Option<f64>,
    /// `toy`, as [`VehicleRecord::tox`].
    pub toy: Option<f64>,
    /// The frames the wooden pieces `g0` to `g9` of a crate clip,
    /// `veh_crate`, asked for, as [`CratePiece::frame`]; their
    /// places, turns and visibility are
    /// [`crate::atom::Vehicle::debris`]. Empty for other kinds.
    pub crate_piece_frames: Vec<f64>,
    /// The named part clips the clip's assembly adds after its label `gui`,
    /// in `addChild` order; empty for a hand holder of the box and door
    /// corners.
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
/// from four random draws.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CratePiece {
    /// `x`: `(Math.random()-0.5)*240/4`.
    pub position_horizontal: f64,
    /// `y`: `(Math.random()-0.5)*240/4`.
    pub position_vertical: f64,
    /// `rotation`: `~~(Math.random()*4)*90`.
    pub rotation: f64,
    /// The frame `gotoAndStop(1+~~(Math.random()*3))` asked for, before
    /// the clip limits it to its frame count.
    pub frame: f64,
    /// `visible`, which the crate's frame logic sets: hidden on frame 1,
    /// shown on frame 2.
    pub visible: bool,
}

/// A water clip, `new water()`: at 0, 0 when made.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WaterClipState {
    /// `x`: where the loader shows it, or case 392 moves it.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// What the loader writes on a clip it shows; `None` for one it does
    /// not show.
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
/// map's edges.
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

/// A barrel of a multiplayer map, kept for the server's start.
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
/// `bg_cast`.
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

/// The bitmap a background tiles its rectangle with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundImage {
    /// A library bitmap, by its name: the material `"0"` to `"16"`.
    Library(&'static str),
    /// `BitmapData.GetMissingImageBitmapData()`, two by two pixels of
    /// `#FF000066`, which a custom image's material draws until its image
    /// loads.
    Missing,
}

/// A background as the loader draws it ([`crate::map_load::events::MapEvent::Background`]):
/// a bitmap fill of its rectangle in the shared background sprite of its
/// side (`graphics_3d`, or `graphics_3d_front` in front) or in a sprite of
/// its own (an attachment's, or a far background's).
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundFill {
    /// The background's index in `bgx`.
    pub index: f64,
    /// It is drawn in front of the characters.
    pub foreground: bool,
    /// Its own sprite, `None` for the shared sprite of its side.
    pub sprite: Option<ClipRef>,
    /// The fill matrix's translation, `u` and `v`.
    pub offset: (f64, f64),
    /// The bitmap.
    pub image: BackgroundImage,
    /// The color transform's multipliers it is drawn through.
    pub tint: Option<[f64; 3]>,
    /// `x`, `y`, `w`, `h`.
    pub rectangle: (f64, f64, f64, f64),
    /// A far background: its sprite's prerender callback fills it.
    pub is_far: bool,
}

/// A `Sprite` a trigger made or draws into: its display properties the
/// trigger actions set. What it draws is display
/// ([`crate::trigger::events::TriggerEvent::SpriteDrawn`]).
#[derive(Debug, Clone, PartialEq)]
pub struct TriggerSprite {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `rotation`.
    pub rotation: f64,
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
    /// `alpha`.
    pub alpha: f64,
    /// `parent`: the layer case 383 added the sprite to, `None` for
    /// `null`.
    pub parent: Option<crate::trigger::events::SpriteLayer>,
}

impl Default for TriggerSprite {
    /// A new `Sprite`: at the origin, unturned, at scale 1, opaque and in
    /// no layer.
    fn default() -> Self {
        Self {
            position_horizontal: 0.0,
            position_vertical: 0.0,
            rotation: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            alpha: 1.0,
            parent: None,
        }
    }
}

/// One bitmap fill of the box edge sprite: `beginBitmapFill` of a
/// library bitmap with a matrix that only translates, `moveTo` and three
/// `lineTo` to the four corners, and `endFill`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgePanel {
    /// The library bitmap.
    pub texture: &'static str,
    /// The fill matrix's translation, `tx` and `ty`.
    pub translate: (f64, f64),
    /// The four corners in drawing order.
    pub corners: [(f64, f64); 4],
}

/// Loader globals.
#[derive(Debug, Clone, PartialEq, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent flags of the original"
)]
pub struct Level {
    /// `protected_arrays_open`: the protected arrays may change; set by
    /// `open_protected_arrays` and cleared by `close_protected_arrays`.
    /// A top-level `let` of the original, which the debugger's
    /// evaluation in the loader's frame does not reach, so no capture
    /// holds it.
    pub protected_arrays_open: bool,
    /// `QuickSave.quick_save_ready`, a flag of the quicksave class, set.
    pub quicksave_flag: bool,
    /// `character_text`, set to `[-1,-1]` at 10522; triggers write
    /// it.
    pub trigger_pair: Vec<f64>,
    /// `trigger_flag`, set at 10523; a trigger sets it.
    pub trigger_flag: bool,
    /// `reflect_distance`.
    pub reflect_distance: f64,
    /// `trigger_sprites`, a new empty object at 10531: the sprites
    /// triggers make by name, each key with its sprite in
    /// [`Level::sprites`], in the order the keys were added.
    pub trigger_sprites: Vec<(String, usize)>,
    /// The prototype of `trigger_sprites`: `None` for `Object.prototype`,
    /// else the sprite case 383 made under the key `__proto__` last, in
    /// [`Level::sprites`].
    pub trigger_sprites_prototype: Option<usize>,
    /// The own property `frame_to_label` of `trigger_sprites` where the
    /// prototype sprite's frame label getter made it: a plain object that
    /// maps the text of each value of the sprite `label_to_frame` held to
    /// the name of its last property of that value. `None` where the
    /// object has no such own plain object.
    pub trigger_sprites_labels: Option<Vec<(String, String)>>,
    /// The sprites `trigger_sprites` and `overlay_sprite_made` hold, by
    /// identity: a sprite a later one replaced under its key stays here.
    pub sprites: Vec<TriggerSprite>,
    /// `frame_guard`, set false at 10535; a guard of `respawn`.
    pub frame_guard: bool,
    /// `timed_entries`, a new empty array at a level start: the respawn
    /// points of the model `"v2"`, newest last.
    pub timed_entries: Vec<TimedEntry>,
    /// `error_log`, a new empty array at 10537: the error log.
    pub error_log: Vec<ScriptValue>,
    /// `overlay_sprite_made`, the sprite the drawing cases draw into: a
    /// new sprite at the level start, or the one case 384 picks; its index
    /// in [`Level::sprites`]. `None` for `undefined`, and for any other
    /// value with no `graphics` case 384 can pick through the prototype
    /// (a number, a method, an object of the prototype sprite): every
    /// reader draws into it, which throws for each of them alike.
    pub overlay_sprite_made: Option<usize>,
    /// `load_count`: maps loaded, incremented at 10538.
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
    /// `dm_slots_on_spawn`: the weapon numbers the loader parses, or the
    /// texts case 380 splits a level variable into, which no gun's
    /// weapon number strictly equals.
    pub dm_slots_on_spawn: Vec<crate::level_variables::VariableValue>,
    /// `dm_max_guns_on_spawn`.
    pub dm_max_guns_on_spawn: f64,
    /// `user_says_trigger`.
    pub user_says_trigger: f64,
    /// `on_user_connected_trigger`.
    pub on_user_connected_trigger: crate::level_variables::VariableValue,
    /// `multiplayer_repsawn_timer_speed`.
    pub multiplayer_repsawn_timer_speed: f64,
    /// `enable_level_logic_errors`.
    pub enable_level_logic_errors: bool,
    /// `root.packed_text`: the map text, unpacked by the loader.
    pub map_text: String,
    /// `stop_address`, `LoadMap`'s local stop address, which its `catch`
    /// puts into the error text; a local, so no capture holds it.
    pub stop_address: crate::map_load::stop_address::StopAddress,
    /// The global `i` the unpacking leaves; `None` while the loader
    /// has not unpacked.
    pub unpack_index: Option<f64>,
    /// `backgrounds_total`: the background count.
    pub backgrounds_total: f64,
    /// `bgx`, `bgy`, `bgw`, `bgh`, `bg_cast`.
    pub backgrounds: Vec<Background>,
    /// Sprites a background with an attachment or far texture made.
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
    /// `water_clips`: the water clips, one per water element
    /// (`new water()`), emptied at a level load.
    pub water_clips: Vec<WaterClipState>,
    /// `surf_lnk`: the door texture clips.
    pub surf_lnk: Vec<TextureClip>,
    /// The texture clips `texture_front0` the loader adds to
    /// `graphics_3d_front` around the map, in order; only the display
    /// reads them.
    pub front_textures: Vec<TextureClip>,
    /// The texture clips `texture_front0` the loader adds to `graphics_3d`
    /// over the boxes, in order, after the doors' ([`Level::surf_lnk`]);
    /// only the display reads them.
    pub box_textures: Vec<TextureClip>,
    /// The bitmap fills of the box edge sprite the loader makes for the
    /// panels under and on the boxes, in drawing order: its
    /// `graphics.draw_operations`, which only the display reads.
    pub edge_panels: Vec<EdgePanel>,
    /// The backgrounds the last load drew, in order
    /// ([`crate::map_load::events::MapEvent::Background`]); only the display reads
    /// them.
    pub background_fills: Vec<BackgroundFill>,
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
    pub barrels: crate::barrel_slots::Slots<BarrelRecord>,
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
    /// `door_order`: the door indices in order.
    pub door_order: Vec<f64>,
    /// `near_box_bsp`'s grid was made: `near_box_bsp_stepsize` and the
    /// cell counts are in [`crate::spatial::SpatialIndex`].
    pub grid_made: bool,
    /// `step_size`, set by `shadowmap_size`.
    pub step_size: f64,
    /// `sky.currentFrame`: the sky's frame, which a `sky` setting sets
    /// and the snow and light blocks read.
    pub sky_frame: f64,
    /// `quick_save`: quick saves are allowed; `no_quick_save`
    /// clears it.
    pub quick_save: bool,
    /// `force_snow`.
    pub force_snow: bool,
    /// `allow_var_sync`.
    pub allow_var_sync: bool,
    /// `inventory_gun`: the last gun a hero setting made.
    pub inventory_gun: ClipRef,
    /// `lamps_power`.
    pub lamps_power: Vec<f64>,
    /// `decors`.
    pub decors: Vec<crate::map_load::decor::DecorRecord>,
    /// The gravitator decorations `gravitator_decors`, by slot in
    /// [`Level::decors`] in the order they joined: a Set of the clips
    /// whose frame is a gravitator's
    /// ([`crate::gravitator_sound::follow_gravitator_frame`]), cleared at
    /// a level start, whose places
    /// [`crate::gravitator_sound::update_gravitator_vol`] reads each tick.
    pub gravitator_decors: Vec<usize>,
    /// The decorations whose frame listener the stage holds, in the order
    /// it first got each ([`crate::decor_listeners`]), cleared at a level
    /// start.
    pub decor_listener_order: Vec<usize>,
    /// `decorstotal`.
    pub decorstotal: f64,
    /// `custom_songs`, whose length the music mix reads.
    pub custom_songs: Vec<crate::map_load::song::CustomSong>,
    /// The ids of `custom_images`, which `image` elements fill.
    pub custom_images: Vec<f64>,
    /// `width` and `height` of each element of `custom_images`, beside
    /// [`Level::custom_images`].
    pub custom_image_sizes: Vec<(f64, f64)>,
    /// `custom_images_requested`: custom images requested, counted by
    /// each `image` element and compared with the loaded ones by the
    /// loading screen.
    pub custom_images_requested: f64,
    /// `multiplayer.connection_user.uid`: the connection's user id;
    /// `None` where `multiplayer.connection_user` is not set,
    /// [`MapText::Undefined`] for a user without one.
    pub connection_user_uid: Option<MapText>,
    /// The globals of the blocks to the end of the loader: snow, the
    /// light map and the counts a restart restores.
    pub lighting: crate::map_load::lighting::Lighting,
}

/// A respawn point of the model `"v2"` in [`Level::timed_entries`],
/// `{x, y, respawn_expiry}`.
///
/// # Quirk
/// The search of a respawn point drops an entry once `Date.now()` passes
/// its property `time`, which no entry has (the expiry is stored under
/// another key): `undefined`, which no time passes, so an entry stays for
/// the whole level.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TimedEntry {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `Date.now()` seven seconds after the respawn.
    pub respawn_expiry: f64,
}
