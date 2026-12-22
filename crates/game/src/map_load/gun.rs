//! The second pass's `gun` element and `make_gun_by_class`, the gun
//! constructor it calls, with what the constructor writes on a gun that
//! [`Gun`] does not hold.
#![expect(
    clippy::collapsible_if,
    reason = "Keep the original's nested tests as written"
)]
use crate::atom::{World, slot};
use crate::constraint::{Link, connect};
use crate::contact::{Events, State};
use crate::gun_pickup::set_picken_by;
use crate::integration::Gun;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::gun_class::{CLASS_TESTS, ItemCount, cet, class_frames};
use crate::map_load::gun_onmade::onmade;
use crate::map_load::level::{ClipRef, Level, MapText};
use crate::map_load::{LoadError, LoadInput};
use crate::physics::math_abs;
use crate::projectile::{PointShape, create_point, put};
use crate::region::UseTarget;
use crate::script_text::trim;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::parse_int_of_number;

/// What `make_gun_by_class` and the `onmade` script of its class write on
/// a gun that [`Gun`] does not hold.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GunRecord {
    /// The class of the clip (`new gun_pistol`…, frame2.js:8581–8847),
    /// which can differ from the model: `gun_raygun` makes a
    /// `gun_plasmacannon` (8637–8638).
    pub class: &'static str,
    /// `mouseEnabled` and `mouseChildren`, false after `no_mouse` (8855).
    pub mouse_enabled: bool,
    /// `startx` (`$Тссес`, 9027 or 9032).
    pub startx: f64,
    /// `starty` (`$I0IНA`, 9028 or 9033).
    pub starty: f64,
    /// `len1` (`$ТHoМс`): the front atom's offset along the gun.
    pub len1: f64,
    /// `len2` (`$eHоНс`): the rear atom's offset.
    pub len2: f64,
    /// `size1` (Flash name, `$cMооTc`): the front atom's radius.
    pub size1: f64,
    /// `size2` (Flash name, `$р0еТIТ`): the rear atom's radius.
    pub size2: f64,
    /// `stat_cursor` (`$OMоlН`): the cursor of the gun.
    pub stat_cursor: f64,
    /// `cost` (Flash name, `$IТpAо`): the gun's price in the shop.
    pub cost: f64,
    /// `costupg` (Flash name, `$MoOMрo`): the price of an upgrade.
    pub costupg: f64,
    /// `sou` (`$оТlс0`): the class of the firing sound (game/scripts/sounds.js).
    pub sou: &'static str,
    /// Horizontal position, `x`, of the `riflestatus` child clip that an
    /// `onmade` script adds (`this.riflestatus=this.addChild(new
    /// MovieClip())`, for example guns.js:2182–2183); see
    /// [`crate::integration::GunClip::has_rifle_status`].
    pub rifle_status_horizontal: f64,
    /// Vertical position, `y`, of the `riflestatus` child clip (for
    /// example guns.js:2184).
    pub rifle_status_vertical: f64,
    /// The sprite sheet parts `SpriteSheets.recognized_parts[…]` the
    /// script installs on the `riflestatus` clip with
    /// `InstallFrameChangeLogic`, the first one present being used (for
    /// example guns.js:2185); empty without the clip.
    pub rifle_status_parts: &'static [&'static str],
    /// The frame `riflestatus.gotoAndStop` shows (for example
    /// guns.js:2191); `None` where the script does not call it.
    pub rifle_status_frame: Option<f64>,
    /// Horizontal position, `x`, of the laser `ray` child clip that an
    /// `onmade` script adds (for example guns.js:2186–2187); see
    /// [`crate::integration::GunClip::has_ray`].
    pub ray_horizontal: f64,
    /// Vertical position, `y`, of the `ray` child clip (for example
    /// guns.js:2188).
    pub ray_vertical: f64,
    /// The sprite sheet parts installed on the `ray` clip, the first one
    /// present being used (`recognized_parts[a]||recognized_parts[b]`,
    /// for example guns.js:2189); empty without the clip.
    pub ray_parts: &'static [&'static str],
    /// The script cleared the clip's vector drawing: `gun_invisgun`'s
    /// `$HОeoll.visible=false;` (guns.js:512), which `$АpННAA` rewrites to
    /// `this.graphics.clear();` (guns.js:6849).
    pub is_graphics_cleared: bool,
}

/// The object `params` of `make_gun_by_class`: the properties it reads,
/// `None` for one that is `undefined`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GunParams {
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
    /// `upg`.
    pub upg: f64,
    /// `command`.
    pub command: f64,
    /// `onshot`.
    pub onshot: Option<UseTarget>,
    /// `speed_multiplier`.
    pub speed_multiplier: Option<f64>,
    /// `recoil_multiplier`.
    pub recoil_multiplier: Option<f64>,
    /// `knockback_multiplier`.
    pub knockback_multiplier: Option<f64>,
    /// `projectile_scale`.
    pub projectile_scale: Option<f64>,
    /// `startx` and `starty`.
    pub start: Option<(f64, f64)>,
}

/// With low health on, a `gun_railgun2` (`$МНpМ`) of a team on an
/// upgrade above 1 becomes a `gun_sniper` (`$IeТIс`).
///
/// Original: literals in `$ееААT`, game/scripts/frame2.js:11900–11905
const LOW_HEALTH_SNIPER: (&str, &str) = ("gun_railgun2", "gun_sniper");

/// With low health on, a `gun_bfg` (`$eНОp`) of a team on an upgrade
/// above 0 becomes a [`SHOTGUN_SPECIAL`].
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11908–11908
const BFG: &str = "gun_bfg";

/// `gun_sp_sh`, `$1eAеА`.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:11912–11912
const SHOTGUN_SPECIAL: &str = "gun_sp_sh";

/// The level whose `gun_railgun2` keeps its model with low health on,
/// `$OIATА`.
///
/// Original: literal in `$OIATА`, game/scripts/frame2.js:11903–11903
const RAILGUN_LEVEL: &str = "c41a";

/// The separators of the match settings `$М1оAО`: entries, then key
/// and value.
///
/// Original: literals in `$eерН` and `$ТМcA`, game/scripts/frame2.js:11859–11862
const SETTING_SEPARATORS: (&str, &str) = (",", "=");

/// The models a match setting cannot give a gun (11869–11882).
///
/// Original: `$ееААT`, game/scripts/frame2.js:11867–11886
const KEPT_MODELS: [&str; 14] = [
    "gun_invisgun",
    "gun_sharkgun",
    "gun_pixel_rifle",
    "gun_pixel_rl",
    "gun_vehminigun",
    "gun_vehminigl",
    "gun_glock",
    "gun_m4a1",
    "gun_vehcannon",
    "gun_sp_sh",
    "item_grenade",
    "item_port",
    "item_shield",
    "gun_vgun",
];

/// Material of a gun's atoms.
///
/// Original: literal in `$еАеО1`, game/scripts/frame2.js:9125–9125
const GUN_ATOM_MATERIAL: f64 = 2.0;

/// A `gun` element: its model, team and upgrade; in a server's match the
/// model a match setting gives it; its uid; with low health on in single
/// player on a campaign map, two model swaps; then `make_gun_by_class`,
/// whose result is the global `mc`.
///
/// The stop address `$Мe0ТIp` (11851, 11892) is only read by the
/// untranslated `catch`; it is not kept.
///
/// # Errors
/// As `push_synonym` and [`make_gun_by_class`].
///
/// Original: `$ееААT`, game/scripts/frame2.js:11849–11942
pub(crate) fn add_gun(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    input: &LoadInput,
    attributes: &Attributes,
    events: &mut Vec<MapEvent>,
) -> Result<(), LoadError> {
    let mut model = attributes.get("model");
    let command = attributes.int("command");
    let upgrade = attributes.int("upg");
    if state.mp_app {
        replace_model(&mut model, &input.match_settings);
    }
    push_synonym(level, &attributes.get("uid"), state.gunstotal)?;
    if state.low_hps {
        if !state.mp_mode {
            if !state.force_custom_map {
                let (railgun, sniper) = LOW_HEALTH_SNIPER;
                if model.is(railgun) {
                    if command != 0.0 {
                        if upgrade > 1.0 {
                            if input.cur_loading != RAILGUN_LEVEL {
                                model = MapText::Text(String::from(sniper));
                            }
                        }
                    }
                }
                if model.is(BFG) {
                    if command != 0.0 {
                        if upgrade > 0.0 {
                            model = MapText::Text(String::from(SHOTGUN_SPECIAL));
                        }
                    }
                }
            }
        }
    }
    let params = GunParams {
        position_horizontal: attributes.float("x"),
        position_vertical: attributes.float("y"),
        upg: parse_int_of_number(upgrade),
        command: parse_int_of_number(command),
        onshot: None,
        speed_multiplier: None,
        recoil_multiplier: None,
        knockback_multiplier: None,
        projectile_scale: None,
        start: None,
    };
    let made = make_gun_by_class(state, world, level, &model, &params, events)?;
    level.mc = match made {
        Some(at) => ClipRef::Gun(at),
        None => ClipRef::Null,
    };
    Ok(())
}

/// The match settings' `key=value` entries whose key is the model: the
/// last one whose value is not a kept model gives the model.
///
/// Original: `$ееААT`, game/scripts/frame2.js:11857–11890
fn replace_model(model: &mut MapText, settings: &str) {
    let (entries, pair) = SETTING_SEPARATORS;
    for entry in settings.split(entries) {
        let parts: Vec<&str> = trim(entry).split(pair).collect();
        if let [key, value] = parts.as_slice() {
            if model.is(key) {
                if !KEPT_MODELS.contains(value) {
                    *model = MapText::Text(String::from(*value));
                }
            }
        }
    }
}

/// Make a gun of the class `model` names with the properties of
/// `params`, as `guns[gunstotal]`, and count it; `None` (the original's
/// `null`) when no class test matches.
///
/// The clip is a `MovieClip` (game/scripts/flash.js:654–712): shown,
/// opaque, unscaled and unturned at 0, 0, at frame 1 of the frame count
/// of its class's sprite sheet. It is kept at `guns[gunstotal]` from the
/// moment it is made, where 9121 stores it; nothing between reads that
/// element. The setter of `picken_by` (8863–8982) is
/// [`set_picken_by`]; its closure variables are [`Gun::picken_by`] and
/// the owner fields of [`crate::integration::GunClip`]. The methods
/// `place_from_atoms` (9062–9075) and `finish_reload` (9077–9085) are
/// [`crate::gun_pickup::place_from_atoms`] and
/// [`crate::gun_pickup::finish_reload`]; the two points they reuse
/// (9060–9061) are scratch values.
///
/// # Incomplete
/// Only the form with `$THcАОp` false, which the loader calls, is
/// translated: the branch that rebuilds an existing gun passed as
/// `params` (9088–9114) is not, and this function has no way to request
/// it. A class whose clip and `onmade` script are not translated stops
/// with [`LoadError::Untranslated`] at 9039 (see
/// [`crate::map_load::gun_class`]).
///
/// # Errors
/// [`LoadError::Untranslated`] as above; [`LoadError::Unrepresentable`]
/// where an atom, a constraint or a slot cannot be made.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8574–9087
/// Original: `$еАеО1`, game/scripts/frame2.js:9115–9134
/// Flash: `MakeGunByClass`, `flash/pb2_re34_fla/MainTimeline.as:10313`
pub(crate) fn make_gun_by_class(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    model: &MapText,
    params: &GunParams,
    events: &mut Vec<MapEvent>,
) -> Result<Option<usize>, LoadError> {
    let mut made = None;
    for (models, class, count) in CLASS_TESTS {
        let is_class = models.iter().any(|name| model.is(cet(name)));
        if is_class {
            made = Some(make_clip(state, world, level, class, events)?);
            match count {
                ItemCount::Nothing => {}
                ItemCount::Grenades => level.mxnds1 += 1.0,
                ItemCount::PortalGrenades => level.mxnds2 += 1.0,
                ItemCount::ShieldGrenades => level.mxnds3 += 1.0,
            }
        }
    }
    let Some(at) = made else {
        return Ok(None);
    };
    let MapText::Text(model) = model else {
        return Err(LoadError::Unrepresentable(9017));
    };
    let (gun, record) = gun_at(world, level, at, 8855)?;
    record.mouse_enabled = false;
    gun.picken_by = -1.0;
    gun.clip.owner = None;
    gun.clip.owner_slot = -1.0;
    gun.custom_life = -1.0;
    gun.custom_speed = -1.0;
    gun.onshot = params.onshot.clone().unwrap_or(UseTarget::Index(-1.0));
    gun.clip.onreload = UseTarget::Index(-1.0);
    gun.speed_multiplier = params.speed_multiplier.unwrap_or(1.0);
    gun.recoil_multiplier = params.recoil_multiplier.unwrap_or(1.0);
    gun.knockback_multiplier = params.knockback_multiplier.unwrap_or(1.0);
    gun.projectile_scale = params.projectile_scale.unwrap_or(1.0);
    gun.model.clone_from(model);
    gun.position_horizontal = params.position_horizontal;
    gun.position_vertical = params.position_vertical;
    gun.clip.atom_horizontal = gun.position_horizontal;
    gun.clip.atom_vertical = gun.position_vertical;
    match params.start {
        None => {
            record.startx = gun.position_horizontal;
            record.starty = gun.position_vertical;
        }
        Some((start_horizontal, start_vertical)) => {
            record.startx = start_horizontal;
            record.starty = start_vertical;
        }
    }
    gun.clip.upg = params.upg;
    gun.command = params.command;
    let mut called = Events(Vec::new());
    onmade(state, world, level, at, &mut called)?;
    let (gun, _) = gun_at(world, level, at, 9041)?;
    if !state.force_custom_map {
        if !state.mp_mode {
            if state.low_hps {
                lower_shotgun_power(gun);
            }
        }
    }
    gun.floatframe = 2.0;
    gun.io = true;
    gun.clip.deadtim = 0.0;
    gun.av = gun.clip.stat_averange_min;
    set_picken_by(state, world, &mut called, at, -1.0).ok_or(LoadError::Unrepresentable(9119))?;
    events.extend(called.0.into_iter().map(MapEvent::Simulation));
    place_atoms(state, world, level, at)?;
    state.gunstotal += 1.0;
    Ok(Some(at))
}

/// With low health on, a shotgun's power drops by its upgrade.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:9045–9051
#[expect(clippy::float_cmp, reason = "The original compares loosely")]
fn lower_shotgun_power(gun: &mut Gun) {
    if gun.stat_class == 2.0 {
        if gun.clip.upg == 0.0 {
            gun.stat_power *= 0.4;
        }
        if gun.clip.upg == 1.0 {
            gun.stat_power *= 0.6;
        }
    }
}

/// `new class` added to `game`: the clip at `guns[gunstotal]` and its
/// record, at its first frame, then the event that shows it.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8581–8581
fn make_clip(
    state: &State,
    world: &mut World,
    level: &mut Level,
    class: &'static str,
    events: &mut Vec<MapEvent>,
) -> Result<usize, LoadError> {
    let total_frames = class_frames(class)?;
    let at = slot(state.gunstotal).ok_or(LoadError::Unrepresentable(9121))?;
    let mut gun = Gun {
        total_frames,
        current_frame: 1.0,
        ..Gun::default()
    };
    gun.clip.alpha = 1.0;
    gun.clip.scale_y = 1.0;
    gun.clip.visible = true;
    put(&mut world.guns, at, Gun::default(), gun).ok_or(LoadError::Unrepresentable(9121))?;
    let record = GunRecord {
        class,
        mouse_enabled: true,
        ..GunRecord::default()
    };
    put(&mut level.guns, at, GunRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(9121))?;
    events.push(MapEvent::ClipMade(ClipRef::Gun(at)));
    Ok(at)
}

/// `idd`, the two atoms at the gun's offsets with the class's sizes, and
/// the constraint between them.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:9121–9127
fn place_atoms(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    at: usize,
) -> Result<(), LoadError> {
    let index = state.gunstotal;
    let owner = state.owner_base_guns + state.gunstotal;
    let (gun, record) = gun_at(world, level, at, 9122)?;
    gun.idd = index;
    let (horizontal, vertical) = (gun.position_horizontal, gun.position_vertical);
    let (len1, len2, size1, size2) = (record.len1, record.len2, record.size1, record.size2);
    let point = |state: &mut State, world: &mut World, offset: f64, radius: f64, line: u32| {
        create_point(
            state,
            world,
            horizontal + offset,
            vertical,
            PointShape {
                speed_horizontal: 0.0,
                speed_vertical: 0.0,
                radius,
                round: false,
                material: GUN_ATOM_MATERIAL,
                owner,
            },
        )
        .ok_or(LoadError::Unrepresentable(line))
    };
    let b_p1 = point(state, world, len1, size1, 9125)?;
    gun_at(world, level, at, 9125)?.0.b_p1 = b_p1;
    let b_p2 = point(state, world, len2, size2, 9126)?;
    gun_at(world, level, at, 9126)?.0.b_p2 = b_p2;
    let ch_ch1 = connect(
        state,
        world,
        b_p1,
        b_p2,
        Link {
            kind: 0.0,
            length: math_abs(len1 - len2),
            stiffness: -1.0,
        },
    )
    .ok_or(LoadError::Unrepresentable(9127))?;
    gun_at(world, level, at, 9127)?.0.clip.ch_ch1 = ch_ch1;
    Ok(())
}

/// `guns[at]` and its record.
fn gun_at<'world>(
    world: &'world mut World,
    level: &'world mut Level,
    at: usize,
    line: u32,
) -> Result<(&'world mut Gun, &'world mut GunRecord), LoadError> {
    let gun = world
        .guns
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(line))?;
    let record = level
        .guns
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(line))?;
    Ok((gun, record))
}
