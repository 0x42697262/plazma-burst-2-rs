//! The stores of the anti-tamper check: at the end of each frame of a
//! level, `VarChangePreventEnd` keeps a hashed copy of 87 protected values
//! and of a checksum per gun in `vc_cache`, which the multiplayer check
//! `VarChangeCheck` compares at the next frame's start.
use crate::atom::{World, slot};
use crate::contact::State;
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use crate::region::UseTarget;
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_sin;

/// Factor, angle step and offset of the hash of a number.
///
/// Original: literals in `$pcМТlс`, game/scripts/frame2.js:37893–37893
const NUMBER_HASH: (f64, f64, f64) = (1.223, 0.775, 31.101);

/// The digits a text's hash puts after each character count modulo 10.
///
/// Original: literal in `$pcМТlс`, game/scripts/frame2.js:37889–37889
const DIGITS: f64 = 10.0;

/// Scale and position of a clip, `scaleX`, `scaleY`, `x` and `y`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipPlacement {
    /// `scaleX`.
    pub scale_x: f64,
    /// `scaleY`.
    pub scale_y: f64,
    /// `x`.
    pub position_horizontal: f64,
    /// `y`.
    pub position_vertical: f64,
}

impl Default for ClipPlacement {
    /// A new clip: scale 1 at the origin (game/scripts/flash.js:687–690).
    fn default() -> Self {
        Self {
            scale_x: 1.0,
            scale_y: 1.0,
            position_horizontal: 0.0,
            position_vertical: 0.0,
        }
    }
}

/// A value the stores protect: a number, boolean, `undefined` or `null`,
/// or a text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProtectedValue<'text> {
    /// A value that is no text.
    Value(ScriptValue),
    /// A text.
    Text(&'text str),
}

/// An element of `vc_cache`: the hash of a number is a number, that of a
/// text a text.
#[derive(Debug, Clone, PartialEq)]
pub enum CachedValue {
    /// The hash of a value that is no text.
    Number(f64),
    /// The hash of a text.
    Text(String),
}

/// The hash of a value at slot `index`: a text interleaves its characters
/// with `(index + position + salt) % 10`; anything else becomes the
/// number `value * (1.223 + sin(index * 0.775)) + index * 31.101`.
///
/// Original: `$pcМТlс`, game/scripts/frame2.js:37883–37894
/// Flash: `VarHash`
#[must_use]
pub fn var_hash(value: ProtectedValue<'_>, index: f64, salt: f64) -> CachedValue {
    match value {
        ProtectedValue::Text(text) => {
            let mut hashed = String::new();
            let mut position = 0.0;
            for unit in text.encode_utf16() {
                hashed.push_str(&String::from_utf16_lossy(&[unit]));
                hashed.push_str(&number_to_string((index + position + salt) % DIGITS));
                position += 1.0;
            }
            CachedValue::Text(hashed)
        }
        ProtectedValue::Value(found) => {
            let (factor, step, offset) = NUMBER_HASH;
            CachedValue::Number(
                found.to_number() * (factor + js_sin(index * step)) + index * offset,
            )
        }
    }
}

/// `vc_cache[index] = var_hash(value, index)`; a slot past the end grows
/// the array as a script array grows. The stores write the slots in order
/// from 0, so no hole is ever made.
///
/// Original: `$TIМope`, game/scripts/frame2.js:37996–37999
/// Flash: `VarChangeCache`
pub fn var_change_cache(state: &mut State, value: ProtectedValue<'_>, index: f64) -> Option<()> {
    let hashed = var_hash(value, index, state.vs_salt);
    let position = slot(index)?;
    if position == state.vc_cache.len() {
        state.vc_cache.push(hashed);
        return Some(());
    }
    *state.vc_cache.get_mut(position)? = hashed;
    Some(())
}

/// The summands of `$O0рo1I`: `onshot`, `onreload`, three multipliers,
/// `idd`, `command`, `stat_power`, `floatframe` and `picken_by`.
///
/// Original: `$O0рo1I`, game/scripts/frame2.js:38128–38137
const PLAIN_GUN_SUMMANDS: usize = 10;

/// A value of the sum `$O0рo1I` adds up, as script addition sees it.
#[derive(Debug, Clone, PartialEq)]
enum Summand {
    /// A number.
    Number(f64),
    /// A text: once one side is text, `+` concatenates.
    Text(String),
}

/// Script `+` of the sum so far and a summand.
fn add(sum: Summand, summand: Summand) -> Summand {
    match (sum, summand) {
        (Summand::Number(first), Summand::Number(second)) => Summand::Number(first + second),
        (Summand::Number(first), Summand::Text(second)) => {
            let mut text = number_to_string(first);
            text.push_str(&second);
            Summand::Text(text)
        }
        (Summand::Text(mut text), Summand::Number(second)) => {
            text.push_str(&number_to_string(second));
            Summand::Text(text)
        }
        (Summand::Text(mut text), Summand::Text(second)) => {
            text.push_str(&second);
            Summand::Text(text)
        }
    }
}

/// A trigger target as a summand: an index or a name.
fn target_summand(target: &UseTarget) -> Summand {
    match target {
        UseTarget::Index(index) => Summand::Number(*index),
        UseTarget::Name(name) => Summand::Text(name.clone()),
    }
}

/// The checksum of gun `index`: the sum of its triggers, multipliers,
/// index, command, power, frame and holder, or 0 for no gun. The plain
/// object a taken grenade leaves ([`crate::integration::Gun::plain_object`])
/// is a gun too, whose first nine properties read `undefined`, each added
/// as `Number(undefined)`, and whose `picken_by` is `undefined` until a
/// trigger rebuilds the object (frame2.js:9091).
///
/// Original: `$O0рo1I`, game/scripts/frame2.js:38124–38141
fn gun_checksum(world: &World, index: f64) -> Option<Summand> {
    let Some(gun) = world.guns.get(slot(index)?) else {
        return Some(Summand::Number(0.0));
    };
    if let Some(plain) = gun.plain_object {
        let undefined = Summand::Number(ScriptValue::Undefined.to_number());
        let mut sum = undefined.clone();
        for _ in 2..PLAIN_GUN_SUMMANDS {
            sum = add(sum, undefined.clone());
        }
        let picken_by = plain
            .picken_by
            .unwrap_or_else(|| ScriptValue::Undefined.to_number());
        return Some(add(sum, Summand::Number(picken_by)));
    }
    let mut sum = target_summand(&gun.onshot);
    for summand in [
        target_summand(&gun.clip.onreload),
        Summand::Number(gun.speed_multiplier),
        Summand::Number(gun.recoil_multiplier),
        Summand::Number(gun.knockback_multiplier),
        Summand::Number(gun.idd),
        Summand::Number(gun.command),
        Summand::Number(gun.stat_power),
        Summand::Number(gun.floatframe),
        Summand::Number(gun.picken_by),
    ] {
        sum = add(sum, summand);
    }
    Some(sum)
}

/// A number to protect.
fn number(value: f64) -> ProtectedValue<'static> {
    ProtectedValue::Value(ScriptValue::Number(value))
}

/// A boolean to protect.
fn boolean(value: bool) -> ProtectedValue<'static> {
    ProtectedValue::Value(ScriptValue::Boolean(value))
}

/// The stores: each protected value at the next slot, in source order,
/// then each gun's checksum. The local player is `mens[mp_myid]`, whose
/// `login_name` and `nick` are its record in [`Level::characters`];
/// `None` where it is missing, where the original throws. Only `vc_cache`
/// changes, and no value read here is read from it.
///
/// Original: block in `$oеeес`, game/scripts/frame2.js:38160–38253
pub(crate) fn store_protected_values(
    state: &mut State,
    world: &World,
    level: &Level,
) -> Option<()> {
    let me = world.mens.get(slot(state.mp_myid)?)?;
    let my_record = level.characters.get(slot(state.mp_myid)?)?;
    let parent = state.game_parent;
    let room = state.mp_room_name.clone();
    let map = state.mp_map_name.clone();
    let login = state.def_login.clone();
    let netcode = if state.match_details_present {
        state.netcode
    } else {
        0.0
    };
    let values: Vec<ProtectedValue<'_>> = alloc::vec![
        number(state.grenades_total),
        number(state.grenades_port_total),
        number(state.grenades_sh_total),
        number(state.respawn.mp_start_grenades_count),
        number(state.respawn.mp_start_grenades_port_count),
        number(state.respawn.mp_start_grenades_sh_count),
        number(me.team),
        number(me.hea),
        number(me.real_hea),
        number(me.hmax),
        number(state.pspeed),
        number(state.maxbulletlife),
        number(state.global_regen_speed),
        number(state.global_regen_delay),
        number(state.global_fall_damage_mult),
        number(state.global_fall_sensitivity_mult),
        number(state.boost_mult),
        number(state.boost_high_physics),
        number(state.boost_low_physics),
        number(state.gravity),
        number(state.regionstotal),
        number(state.doorstotal),
        number(state.playerstotal),
        number(state.watertotal),
        number(state.gunstotal),
        number(state.pushstotal),
        number(state.game_mode),
        number(me.stability),
        number(me.scale),
        number(me.position_horizontal),
        number(me.position_vertical),
        number(me.tox),
        number(me.toy),
        number(state.timeshift),
        number(state.weapon_penetration_factor),
        number(state.rocket_speed_mult),
        number(state.grenade_speed_mult),
        number(state.plasma_speed_mult),
        number(me.antigravity),
        number(me.antigravity_radius),
        number(me.tarx),
        number(me.tary),
        number(state.mouse_x),
        number(state.mouse_y),
        boolean(state.mp_favor_the_shooter),
        number(state.game_scale),
        number(state.game_clip_scale.0),
        number(state.game_clip_scale.1),
        number(parent.scale_x),
        number(parent.scale_y),
        number(parent.position_horizontal),
        number(parent.position_vertical),
        number(level.multiplayer_repsawn_timer_speed),
        boolean(state.mp_app),
        number(state.frame_rate.mp_fps),
        number(state.gspeed),
        number(state.gspeed2),
        boolean(me.stand),
        number(me.mobility),
        boolean(me.inwater),
        boolean(me.can_be_hit),
        ProtectedValue::Text(&my_record.login_name),
        ProtectedValue::Text(&my_record.nickname),
        number(me.jump_scale),
        boolean(me.can_drop_guns),
        number(me.char),
        ProtectedValue::Text(&room),
        ProtectedValue::Text(&map),
        boolean(state.anonymous_mode),
        boolean(state.kinetic_module_enabled),
        boolean(state.allow_timeshift),
        boolean(state.mp_let_alive_players_hear_dead),
        boolean(state.mp_allow_leaderboard_details),
        boolean(state.plazma_game),
        boolean(state.guest_access),
        boolean(state.pro_bots),
        boolean(state.easy_mode),
        number(state.game_scale),
        number(state.lgame_scale),
        boolean(state.april_2025),
        ProtectedValue::Text(&login),
        boolean(state.main_debug_mode),
        number(netcode),
    ];
    let mut index = 0.0;
    for value in values {
        var_change_cache(state, value, index)?;
        index += 1.0;
    }
    let mut gun = 0.0;
    while gun < state.gunstotal {
        match gun_checksum(world, gun)? {
            Summand::Number(found) => var_change_cache(state, number(found), index)?,
            Summand::Text(found) => {
                var_change_cache(state, ProtectedValue::Text(&found), index)?;
            }
        }
        index += 1.0;
        gun += 1.0;
    }
    Some(())
}
