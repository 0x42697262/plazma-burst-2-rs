//! The second pass's `gun` element and `make_gun_by_class`, the gun
//! constructor it calls, in both its forms: the one that makes a new gun
//! and [`rebuild_gun_by_class`], which trigger actions call to give an
//! existing gun a new clip; with what the constructor writes on a gun
//! that [`Gun`] does not hold.
#![expect(
    clippy::collapsible_if,
    reason = "Keep the original's nested tests as written"
)]
use crate::atom::{World, slot};
use crate::constraint::{Link, NOT_GIVEN, connect};
use crate::contact::{Event, Events, State};
use crate::gun_pickup::set_picken_by;
use crate::integration::Gun;
use crate::level_variables::VariableValue;
use crate::map_load::attributes::Attributes;
use crate::map_load::events::MapEvent;
use crate::map_load::first_pass::push_synonym;
use crate::map_load::gun_class::{CLASS_TESTS, ItemCount, cet, class_frames};
use crate::map_load::gun_onmade::onmade;
use crate::map_load::level::{ClipRef, Level, MapText};
use crate::map_load::stop_address;
use crate::map_load::{LoadError, LoadInput};
use crate::physics::math_abs;
use crate::projectile::{PointShape, create_point, put};
use crate::reconnect::re_connect;
use crate::region::UseTarget;
use crate::script_text::trim;
use alloc::boxed::Box;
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
    /// `size1` (Flash name, `$cMооTc`): the front atom's radius.
    pub size1: f64,
    /// `size2` (Flash name, `$р0еТIТ`): the rear atom's radius.
    pub size2: f64,
    /// `cost` (Flash name, `$IТpAо`): the gun's price in the shop.
    pub cost: f64,
    /// `costupg` (Flash name, `$MoOMрo`): the price of an upgrade.
    pub costupg: f64,
    /// `sou` (`$оТlс0`): the class of the firing sound (game/scripts/sounds.js).
    pub sou: &'static str,
    /// The script wrote `sou = null` (`gun_sharkgun`, guns.js:1991) rather
    /// than leaving it `undefined`; both read as no sound
    /// ([`crate::integration::Gun::has_sound`]).
    pub is_sound_null: bool,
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
pub struct GunParams {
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
/// The stop address is 4002 (11851), then gets the model (11892).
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
    stop_address::set(&mut level.stop_address, 4002.0);
    let mut model = attributes.get("model");
    let command = attributes.int("command");
    let upgrade = attributes.int("upg");
    if state.mp_app {
        replace_model(&mut model, &input.match_settings);
    }
    stop_address::append_attribute(&mut level.stop_address, "; ", &model, 11892)?;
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
    state.mc = match made {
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
/// `null`) when no class test matches. This is the form with `$THcАОp`
/// false, which the loader calls; [`rebuild_gun_by_class`] is the other.
///
/// The clip is stored at `guns[gunstotal]` once the class tests have
/// made it and the model is known to be text, where 9121 stores it: the
/// common part (8852–9086) and the `picken_by` setter read it through
/// that element, and nothing between reads that element otherwise.
///
/// # Incomplete
/// A class whose clip and `onmade` script are not translated stops with
/// [`LoadError::Untranslated`] at 9039 (see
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
    let at = slot(state.gunstotal).ok_or(LoadError::Unrepresentable(9121))?;
    let MapText::Text(model) = model else {
        return Ok(None);
    };
    let Some(clip) = make_class_clip(level, model, ClipRef::Gun(at), events)? else {
        return Ok(None);
    };
    let (gun, record) = clip;
    put(&mut world.guns, at, Gun::default(), gun).ok_or(LoadError::Unrepresentable(9121))?;
    put(&mut level.guns, at, GunRecord::default(), record)
        .ok_or(LoadError::Unrepresentable(9121))?;
    let mut called = Events(Vec::new());
    set_up_clip(state, world, level, at, model, params, &mut called)?;
    set_picken_by(state, world, &mut called, at, NOBODY_PICKS)
        .ok_or(LoadError::Unrepresentable(9119))?;
    events.extend(called.0.into_iter().map(MapEvent::Simulation));
    place_atoms(state, world, level, at)?;
    state.gunstotal += 1.0;
    Ok(Some(at))
}

/// `make_gun_by_class(model, guns[gun], true)`, which only trigger
/// actions call (game/scripts/actions.js:3804, 3866): a clip of the class
/// `model` names takes the place of the gun `guns[gun]`, with its
/// properties, its index, its holder, its atoms and its constraint;
/// [`Rebuilt::Nothing`] (the original's `null`) when no class test
/// matches, which a `model` that is not a string (`None`) never does
/// (`===`, 8580–8849), and the gun is left as it was. Where `guns[gun]`
/// is the plain object a thrown grenade leaves, the clip goes to
/// `guns.undefined` instead ([`rebuild_plain_object`]); the clip was made
/// for no element ([`ClipRef::UnlistedGun`]).
///
/// The common part reads `params`' properties from the gun as
/// JavaScript does: every gun the constructor made holds `onshot`, the
/// four multipliers and `startx`/`starty`, so none reads `undefined`.
/// The new clip is stored at `guns[gun]` once it is made, where 9103
/// stores it; the old gun is kept aside meanwhile and read from there,
/// and put back at its element for its own `picken_by` setter (9091),
/// which may read the guns of its holder.
///
/// # Errors
/// - [`LoadError::Thrown`] at 8993 where `guns[gun]` does not exist (an
///   index past the end, or `None` for one that names no element: below
///   0, not a whole number or `undefined`): the original reads a property
///   of `undefined` there, after the class tests made and counted the
///   clip ([`ClipRef::UnlistedGun`]);
/// - [`LoadError::Unrepresentable`] at 9105 where the gun's `idd`
///   does not name `guns[gun]`, so the new clip would go to another
///   element; or where a setter, an atom or the constraint cannot be
///   written;
/// - [`LoadError::Untranslated`] at 9039 for a class whose `onmade`
///   script or frame 2 script is not translated.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8574–9114
/// Original: `$еАеО1`, game/scripts/frame2.js:9132–9134
pub fn rebuild_gun_by_class(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    model: Option<&str>,
    gun: Option<usize>,
    events: &mut Vec<MapEvent>,
) -> Result<Rebuilt, LoadError> {
    let Some(model) = model else {
        return Ok(Rebuilt::Nothing);
    };
    let listed = gun.filter(|at| world.guns.get(*at).is_some());
    let plain = listed
        .and_then(|at| world.guns.get(at))
        .and_then(|replaced| replaced.plain_object);
    let reference = match (listed, plain) {
        (Some(at), None) => ClipRef::Gun(at),
        (None, _) | (Some(_), Some(_)) => ClipRef::UnlistedGun,
    };
    let Some(clip) = make_class_clip(level, model, reference, events)? else {
        return Ok(Rebuilt::Nothing);
    };
    let gun = listed.ok_or(LoadError::Thrown(8993))?;
    let replaced = world.guns.get(gun).ok_or(LoadError::Thrown(8993))?;
    if let Some(plain) = plain {
        rebuild_plain_object(state, world, level, gun, model, clip, plain)?;
        return Ok(Rebuilt::AtUndefined);
    }
    let replaced_record = level
        .guns
        .get(gun)
        .ok_or(LoadError::Unrepresentable(9026))?;
    let params = params_of(replaced, replaced_record);
    if slot(replaced.idd) != Some(gun) {
        return Err(LoadError::Unrepresentable(9105));
    }
    let (built, record) = clip;
    let previous = core::mem::replace(
        world
            .guns
            .get_mut(gun)
            .ok_or(LoadError::Unrepresentable(9103))?,
        built,
    );
    *level
        .guns
        .get_mut(gun)
        .ok_or(LoadError::Unrepresentable(9103))? = record;
    let mut called = Events(Vec::new());
    set_up_clip(state, world, level, gun, model, &params, &mut called)?;
    take_place(state, world, level, gun, previous, &mut called)?;
    events.extend(called.0.into_iter().map(MapEvent::Simulation));
    Ok(Rebuilt::Gun(gun))
}

/// What [`rebuild_gun_by_class`] returns, the clip `make_gun_by_class`
/// returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rebuilt {
    /// `null`: no class test matched, and nothing changed.
    Nothing,
    /// The new clip, now `guns[index]`.
    Gun(usize),
    /// The new clip, now `guns.undefined`
    /// ([`crate::atom::World::gun_at_undefined`]): the gun was the plain
    /// object a thrown grenade leaves.
    AtUndefined,
}

/// `make_gun_by_class(model, guns[gun], true)` where `guns[gun]` is the
/// plain object a thrown grenade leaves (frame2.js:41400–41401), whose
/// only properties are `io` and those triggers added
/// ([`PlainObject`]): every other property `params` names reads
/// `undefined`.
///
/// The common part gives the new clip `onshot` and `onreload` -1, the
/// four multipliers 1, its model, `x`, `y`, the atom place, `startx` and
/// `starty` and `command` `undefined`, the object's `upg` (`undefined`
/// where it has none), the class's `onmade` script
/// ([`crate::map_load::gun_onmade::onmade_unlisted`]), the low health
/// shotgun power and the fields it is ready with. The rebuild branch then
/// gives it `idd` `undefined`; sets the object's `picken_by` to -1 after
/// reading it, and the clip's `picken_by` to what it read (`undefined`, or
/// -1 after an earlier rebuild), whose setter changes no holder
/// (`undefined>=0` is false); writes the clip's atom radii `size1`, then
/// `size2`, to the radii at `undefined`; joins the constraint arrays at
/// `undefined` ([`crate::reconnect::re_connect_undefined`]); stores the
/// clip at `guns[undefined]`, replacing an earlier one there, which stays
/// on the display; and gives it `ch_ch1`, `x`, `y`, `rotation`, `scaleX`
/// and `scaleY` `undefined`. `game.removeChild(params)` finds no such
/// child and runs `debugger`, a statement that does nothing
/// (game/scripts/flash.js:1105–1112).
///
/// [`Gun`] holds each of these `undefined` numbers as `Number(undefined)`
/// ([`crate::script_value::UNDEFINED_NUMBER`]), the clip's `upg` too
/// while the object has none: the `onmade` scripts and the low health
/// shotgun power only compare it with `==` to a number, which
/// `undefined` equals as little as `Number(undefined)` does; and no code
/// reads the clip at `guns[undefined]` but a trigger target that is
/// `undefined`, which stops ([`crate::trigger`]).
///
/// [`PlainObject`]: crate::integration::PlainObject
///
/// # Errors
/// As [`crate::map_load::gun_onmade::onmade_unlisted`].
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8852–9114
fn rebuild_plain_object(
    state: &State,
    world: &mut World,
    level: &mut Level,
    at: usize,
    model: &str,
    clip: (Gun, GunRecord),
    plain: crate::integration::PlainObject,
) -> Result<(), LoadError> {
    let undefined = crate::script_value::UNDEFINED_NUMBER;
    let (mut gun, mut record) = clip;
    record.mouse_enabled = false;
    gun.picken_by = NOBODY_PICKS;
    gun.clip.owner = None;
    gun.clip.owner_slot = -1.0;
    gun.custom_life = -1.0;
    gun.custom_speed = -1.0;
    gun.onshot = UseTarget::Index(-1.0);
    gun.clip.onreload = UseTarget::Index(-1.0);
    gun.speed_multiplier = 1.0;
    gun.recoil_multiplier = 1.0;
    gun.knockback_multiplier = 1.0;
    gun.projectile_scale = 1.0;
    gun.model = String::from(model);
    gun.position_horizontal = undefined;
    gun.position_vertical = undefined;
    gun.clip.atom_horizontal = gun.position_horizontal;
    gun.clip.atom_vertical = gun.position_vertical;
    record.startx = gun.position_horizontal;
    record.starty = gun.position_vertical;
    gun.clip.upg = plain.upg.unwrap_or(undefined);
    gun.command = undefined;
    crate::map_load::gun_onmade::onmade_unlisted(state, &mut gun, &mut record)?;
    if !state.force_custom_map {
        if !state.mp_mode {
            if state.low_hps {
                lower_shotgun_power(&mut gun);
            }
        }
    }
    gun.floatframe = 2.0;
    gun.io = true;
    gun.clip.deadtim = 0.0;
    gun.av = gun.clip.stat_averange_min;
    gun.idd = undefined;
    let holder = plain.picken_by.unwrap_or(undefined);
    let object = world
        .guns
        .get_mut(at)
        .and_then(|element| element.plain_object.as_mut())
        .ok_or(LoadError::Unrepresentable(9091))?;
    object.picken_by = Some(NOBODY_PICKS);
    gun.picken_by = holder;
    gun.b_p1 = None;
    world.atoms.arad_at_undefined = Some(record.size1);
    gun.b_p2 = None;
    world.atoms.arad_at_undefined = Some(record.size2);
    crate::reconnect::re_connect_undefined(
        world,
        GUN_LINK_KIND,
        math_abs(gun.len1 - gun.len2),
        NOT_GIVEN,
    );
    gun.clip.ch_ch1 = undefined;
    gun.position_horizontal = undefined;
    gun.position_vertical = undefined;
    gun.rotation = undefined;
    gun.clip.scale_x = VariableValue::Undefined;
    gun.clip.scale_y = VariableValue::Undefined;
    world.gun_at_undefined = Some(Box::new(gun));
    level.gun_record_at_undefined = Some(record);
    Ok(())
}

/// `$ММ.$pTcHМ`, the `picken_by` of a gun nobody holds: the rebuilt gun
/// gets it before the new clip takes its holder (frame2.js:9091), and a
/// new gun gets it at 9119.
///
/// Original: `$ММ.$pTcHМ`, game/scripts/libs/flash.js:251–251
const NOBODY_PICKS: f64 = -1.0;

/// Kind of the constraint between a gun's atoms.
///
/// Original: literal in `$еАеО1`, game/scripts/frame2.js:9100–9100
const GUN_LINK_KIND: f64 = 0.0;

/// The properties of `params` the common part reads, read from the gun
/// a trigger rebuilds and its record: each is set on every gun the
/// constructor made, so none is `undefined`.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8993–9036
fn params_of(gun: &Gun, record: &GunRecord) -> GunParams {
    GunParams {
        position_horizontal: gun.position_horizontal,
        position_vertical: gun.position_vertical,
        upg: gun.clip.upg,
        command: gun.command,
        onshot: Some(gun.onshot.clone()),
        speed_multiplier: Some(gun.speed_multiplier),
        recoil_multiplier: Some(gun.recoil_multiplier),
        knockback_multiplier: Some(gun.knockback_multiplier),
        projectile_scale: Some(gun.projectile_scale),
        start: Some((record.startx, record.starty)),
    }
}

/// The class tests: each test whose model names match makes a clip of
/// its class and adds to its counter; `None` when none matches.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8578–8849
fn make_class_clip(
    level: &mut Level,
    model: &str,
    reference: ClipRef,
    events: &mut Vec<MapEvent>,
) -> Result<Option<(Gun, GunRecord)>, LoadError> {
    let mut made = None;
    for (models, class, count) in CLASS_TESTS {
        let is_class = models.iter().any(|name| model == cet(name));
        if is_class {
            made = Some(make_clip(class, reference, events)?);
            match count {
                ItemCount::Nothing => {}
                ItemCount::Grenades => level.mxnds1 += 1.0,
                ItemCount::PortalGrenades => level.mxnds2 += 1.0,
                ItemCount::ShieldGrenades => level.mxnds3 += 1.0,
            }
        }
    }
    Ok(made)
}

/// The common part both forms run on the new clip at `guns[at]`: its
/// properties from `params`, the class's `onmade` script, the low health
/// shotgun power, and the fields it is ready with.
///
/// The clip is a `MovieClip` (game/scripts/flash.js:654–712). The setter
/// of `picken_by` (8863–8982) is [`set_picken_by`]; its closure variables
/// are [`Gun::picken_by`] and the owner fields of
/// [`crate::integration::GunClip`]. The methods `place_from_atoms`
/// (9062–9075) and `finish_reload` (9077–9085) are
/// [`crate::gun_pickup::place_from_atoms`] and
/// [`crate::gun_pickup::finish_reload`]; the two points they reuse
/// (9060–9061) are scratch values.
///
/// # Errors
/// As [`onmade`].
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8852–9086
fn set_up_clip(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    at: usize,
    model: &str,
    params: &GunParams,
    called: &mut Events,
) -> Result<(), LoadError> {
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
    gun.model = String::from(model);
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
    onmade(state, world, level, at, called)?;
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
    Ok(())
}

/// The rebuild branch: the new clip at `guns[at]` takes the index, the
/// holder, the atoms, the constraint and the placement of `previous`,
/// the gun it replaces, whose clip leaves the scene.
///
/// Each `picken_by` setter runs on its own clip at `guns[at]`: the old
/// gun's while the new clip is kept aside, as it is not yet in `guns`;
/// then the new clip's, whose `picken_by` is -1 from the common part, so
/// it only reads its own clip and the holder's weapon slots, which the
/// old gun's setter has just freed. Where the global `mc` held the old
/// gun, it still holds it: [`ClipRef::FormerGun`].
///
/// # Errors
/// [`LoadError::Unrepresentable`] where a setter, an atom radius or the
/// constraint names no array element.
///
/// Original: `$еАеО1`, game/scripts/frame2.js:9087–9114
fn take_place(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    at: usize,
    previous: Gun,
    called: &mut Events,
) -> Result<(), LoadError> {
    let (gun, _) = gun_at(world, level, at, 9089)?;
    gun.idd = previous.idd;
    let holder = previous.picken_by;
    let built = core::mem::replace(gun, previous);
    set_picken_by(state, world, called, at, NOBODY_PICKS)
        .ok_or(LoadError::Unrepresentable(9091))?;
    let element = world
        .guns
        .get_mut(at)
        .ok_or(LoadError::Unrepresentable(9091))?;
    let previous = core::mem::replace(element, built);
    set_picken_by(state, world, called, at, holder).ok_or(LoadError::Unrepresentable(9092))?;
    let (gun, record) = gun_at(world, level, at, 9094)?;
    let (len1, len2, size1, size2) = (gun.len1, gun.len2, record.size1, record.size2);
    gun.b_p1 = previous.b_p1;
    let b_p1 = gun.b_p1.ok_or(LoadError::Unrepresentable(9095))?;
    let radius = slot(b_p1)
        .and_then(|atom| world.atoms.arad.get_mut(atom))
        .ok_or(LoadError::Unrepresentable(9095))?;
    *radius = size1;
    let (gun, _) = gun_at(world, level, at, 9097)?;
    gun.b_p2 = previous.b_p2;
    let b_p2 = gun.b_p2.ok_or(LoadError::Unrepresentable(9098))?;
    let radius = slot(b_p2)
        .and_then(|atom| world.atoms.arad.get_mut(atom))
        .ok_or(LoadError::Unrepresentable(9098))?;
    *radius = size2;
    re_connect(
        world,
        previous.clip.ch_ch1,
        (b_p1, b_p2),
        GUN_LINK_KIND,
        math_abs(len1 - len2),
        NOT_GIVEN,
    )
    .ok_or(LoadError::Unrepresentable(9100))?;
    let (gun, _) = gun_at(world, level, at, 9101)?;
    gun.clip.ch_ch1 = previous.clip.ch_ch1;
    gun.position_horizontal = previous.position_horizontal;
    gun.position_vertical = previous.position_vertical;
    gun.rotation = previous.rotation;
    gun.clip.scale_x = previous.clip.scale_x.clone();
    gun.clip.scale_y = previous.clip.scale_y.clone();
    called.0.push(Event::RemoveGunClip(previous.idd));
    if state.mc == ClipRef::Gun(at) {
        state.mc = ClipRef::FormerGun;
        state.former_gun = Some(Box::new(previous));
    }
    Ok(())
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

/// `new class` added to `game`: the clip of `class` and its record, at
/// its first frame, shown, opaque, unscaled and unturned at 0, 0
/// (game/scripts/flash.js:654–712), then the event that shows it as the
/// gun `guns[at]` it becomes.
///
/// # Errors
/// As [`class_frames`].
///
/// Original: `$еАеО1`, game/scripts/frame2.js:8581–8581
fn make_clip(
    class: &'static str,
    reference: ClipRef,
    events: &mut Vec<MapEvent>,
) -> Result<(Gun, GunRecord), LoadError> {
    let total_frames = class_frames(class)?;
    let mut gun = Gun {
        total_frames,
        current_frame: 1.0,
        ..Gun::default()
    };
    gun.clip.alpha = 1.0;
    gun.clip.scale_x = VariableValue::Number(1.0);
    gun.clip.scale_y = VariableValue::Number(1.0);
    gun.clip.visible = true;
    run_first_frame(class, &mut gun);
    let record = GunRecord {
        class,
        mouse_enabled: true,
        ..GunRecord::default()
    };
    events.push(MapEvent::ClipMade(reference));
    Ok((gun, record))
}

/// Shots a `gun_vehgun` clip starts with.
///
/// Original: frame 1 of `gun_vehgun`, game/scripts/guns.js:2409–2409
const VEHGUN_FIRST_SHOTS: f64 = 3.0;

/// The statements of a class's first frame script besides its function
/// declarations, which installing the clip's frame logic runs once
/// (`onFrameChanged`, game/scripts/flash.js:930–944): only `gun_vehgun`
/// has one (`tools/oracle/gun-scripts.test.ts` lists the frame scripts).
///
/// Original: frame 1 of `gun_vehgun`, game/scripts/guns.js:2409–2409
fn run_first_frame(class: &str, gun: &mut Gun) {
    if class == "gun_vehgun" {
        gun.shots_left = VEHGUN_FIRST_SHOTS;
    }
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
    let (len1, len2, size1, size2) = (gun.len1, gun.len2, record.size1, record.size2);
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
    gun_at(world, level, at, 9125)?.0.b_p1 = Some(b_p1);
    let b_p2 = point(state, world, len2, size2, 9126)?;
    gun_at(world, level, at, 9126)?.0.b_p2 = Some(b_p2);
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
