//! The stores of the anti-tamper check: at the end of each frame of a
//! level, `VarChangePreventEnd` keeps a hashed copy of 87 protected values
//! and of a checksum per gun in `vc_cache`, which the multiplayer check
//! `VarChangeCheck` compares at the next frame's start.
use crate::atom::{World, slot};
use crate::contact::State;
use crate::level_variables::{ScriptArray, VariableValue};
use crate::map_load::level::Level;
use crate::number_text::number_to_string;
use crate::region::UseTarget;
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;
use pb2_js_number::js_sin;

/// Factor, angle step and offset of the hash of a number.
const NUMBER_HASH: (f64, f64, f64) = (1.223, 0.775, 31.101);

/// The digits a text's hash puts after each character count modulo 10.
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
    /// A new clip: scale 1 at the origin.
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

/// The summands of `plain_gun_summands`: `onshot`, `onreload`, three
/// multipliers, `idd`, `command`, `stat_power`, `floatframe` and
/// `picken_by`.
const PLAIN_GUN_SUMMANDS: usize = 10;

/// A value of the sum `plain_gun_summands` adds up, as script
/// addition sees it.
#[derive(Debug, Clone, PartialEq)]
enum Summand {
    /// A number.
    Number(f64),
    /// A text: once one side is text, `+` concatenates.
    Text(String),
    /// `undefined`, `null` or a boolean: a number beside a number
    /// ([`ScriptValue::to_number`]), its text beside a text.
    Value(ScriptValue),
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
        (Summand::Number(first), Summand::Value(second)) => {
            Summand::Number(first + second.to_number())
        }
        (Summand::Value(first), Summand::Number(second)) => {
            Summand::Number(first.to_number() + second)
        }
        (Summand::Value(first), Summand::Value(second)) => {
            Summand::Number(first.to_number() + second.to_number())
        }
        (Summand::Text(mut text), Summand::Value(second)) => {
            text.push_str(&second.to_text());
            Summand::Text(text)
        }
        (Summand::Value(first), Summand::Text(second)) => {
            let mut text = first.to_text();
            text.push_str(&second);
            Summand::Text(text)
        }
    }
}

/// A number or `undefined` as a summand.
fn value_summand(value: ScriptValue) -> Summand {
    match value {
        ScriptValue::Number(number) => Summand::Number(number),
        ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_) => {
            Summand::Value(value)
        }
    }
}

/// A level variable's value as a summand: an array or a plain object
/// adds its text, as `ToPrimitive` gives it to `+`.
fn variable_summand(value: &VariableValue, arrays: &[ScriptArray]) -> Summand {
    match value {
        VariableValue::Undefined => Summand::Value(ScriptValue::Undefined),
        VariableValue::Number(number) => Summand::Number(*number),
        VariableValue::Text(text) => Summand::Text(text.clone()),
        VariableValue::Array(_) | VariableValue::Object(_) | VariableValue::Inherited(_) => {
            Summand::Text(value.to_text(arrays))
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

/// The checksum of gun `index`: the sum of its triggers, multipliers, index,
/// command, power, frame and holder, or 0 for no gun. The plain object a
/// taken grenade leaves ([`crate::integration::Gun::plain_object`]) is a gun
/// too, whose first nine properties read `undefined`, each added as
/// `Number(undefined)`, and whose `picken_by` is `undefined` until a trigger
/// rebuilds the object. The knockback multiplier is any value a level
/// variable holds, its arrays in `arrays`.
fn gun_checksum(world: &World, arrays: &[ScriptArray], index: f64) -> Option<Summand> {
    let Some(gun) = world.guns.get(slot(index)?) else {
        return Some(Summand::Number(0.0));
    };
    if let Some(plain) = gun.plain_object.as_ref() {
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
        variable_summand(&gun.knockback_multiplier, arrays),
        Summand::Number(gun.idd),
        value_summand(gun.command),
        Summand::Number(gun.stat_power),
        Summand::Number(gun.floatframe),
        Summand::Number(gun.picken_by),
    ] {
        sum = add(sum, summand);
    }
    Some(sum)
}

/// A protected value as the stores and the checks read it, owned.
#[derive(Debug, Clone, PartialEq)]
enum ReadValue {
    /// A value that is no text.
    Value(ScriptValue),
    /// A text.
    Text(String),
}

impl ReadValue {
    /// The value as the hash takes it.
    fn protected(&self) -> ProtectedValue<'_> {
        match self {
            Self::Value(found) => ProtectedValue::Value(*found),
            Self::Text(text) => ProtectedValue::Text(text),
        }
    }
}

/// A level variable's value to read, as `var_hash` tests it: a text is
/// hashed as a text, any other value by its number (`v*…`).
fn read_variable(value: &VariableValue, arrays: &[ScriptArray]) -> ReadValue {
    match value {
        VariableValue::Text(text) => ReadValue::Text(text.clone()),
        VariableValue::Undefined
        | VariableValue::Number(_)
        | VariableValue::Array(_)
        | VariableValue::Object(_)
        | VariableValue::Inherited(_) => read_number(value.to_number(arrays)),
    }
}

/// A number to read.
fn read_number(value: f64) -> ReadValue {
    ReadValue::Value(ScriptValue::Number(value))
}

/// A boolean to read.
fn read_boolean(value: bool) -> ReadValue {
    ReadValue::Value(ScriptValue::Boolean(value))
}

/// The protected values in source order, then each gun's checksum: the
/// list `VarChangePreventEnd` stores and `VarChangePreventStart` checks,
/// each of its two functions naming the same values in the same order.
/// The local player is `mens[mp_myid]`, whose `login_name` and `nick` are
/// its record in [`Level::characters`]; `None` where it is missing, where
/// the original throws. No value read here is read from `vc_cache`.
fn protected_values(state: &State, world: &World, level: &Level) -> Option<Vec<ReadValue>> {
    let me = world.mens.get(slot(state.mp_myid)?)?;
    let my_record = level.characters.get(slot(state.mp_myid)?)?;
    let parent = state.game_parent;
    let netcode = state.multiplayer.netcode().unwrap_or(0.0);
    let mut values: Vec<ReadValue> = alloc::vec![
        read_number(state.grenades_total),
        read_number(state.grenades_port_total),
        read_number(state.grenades_sh_total),
        read_number(state.respawn.mp_start_grenades_count),
        read_number(state.respawn.mp_start_grenades_port_count),
        read_number(state.respawn.mp_start_grenades_sh_count),
        read_number(me.team),
        read_number(me.hea),
        read_number(me.real_hea),
        read_number(me.hmax),
        read_number(state.pspeed),
        read_number(state.maxbulletlife),
        read_number(state.global_regen_speed),
        read_number(state.global_regen_delay),
        read_number(state.global_fall_damage_mult),
        read_number(state.global_fall_sensitivity_mult),
        read_number(state.boost_mult),
        read_number(state.boost_high_physics),
        read_number(state.boost_low_physics),
        read_number(state.gravity),
        read_number(state.regionstotal),
        read_number(state.doorstotal),
        read_number(state.playerstotal),
        read_number(state.watertotal),
        read_number(state.gunstotal),
        read_number(state.pushstotal),
        read_number(state.game_mode),
        read_number(me.stability),
        read_variable(&me.scale, &state.level_variables.arrays),
        read_number(me.position_horizontal),
        read_number(me.position_vertical),
        read_number(me.tox),
        read_number(me.toy),
        read_number(state.timeshift),
        read_number(state.weapon_penetration_factor),
        read_number(state.rocket_speed_mult),
        read_number(state.grenade_speed_mult),
        read_number(state.plasma_speed_mult),
        read_number(me.antigravity),
        read_number(me.antigravity_radius),
        read_number(me.tarx),
        read_number(me.tary),
        read_number(state.mouse_x),
        read_number(state.mouse_y),
        read_boolean(state.mp_favor_the_shooter),
        read_number(state.game_scale),
        read_number(state.game_clip_scale.0),
        read_number(state.game_clip_scale.1),
        read_number(parent.scale_x),
        read_number(parent.scale_y),
        read_number(parent.position_horizontal),
        read_number(parent.position_vertical),
        read_number(level.multiplayer_repsawn_timer_speed),
        read_boolean(state.mp_app),
        read_number(state.frame_rate.mp_fps),
        read_number(state.gspeed),
        read_number(state.gspeed2),
        read_boolean(me.stand),
        read_number(me.mobility),
        read_boolean(me.inwater),
        read_boolean(me.can_be_hit),
        ReadValue::Text(my_record.login_name.clone()),
        ReadValue::Text(my_record.nickname.clone()),
        read_number(me.jump_scale),
        read_boolean(me.can_drop_guns),
        read_number(me.char),
        ReadValue::Text(state.mp_room_name.clone()),
        ReadValue::Text(state.mp_map_name.clone()),
        read_boolean(state.anonymous_mode),
        read_boolean(state.kinetic_module_enabled),
        read_boolean(state.allow_timeshift),
        read_boolean(state.mp_let_alive_players_hear_dead),
        read_boolean(state.mp_allow_leaderboard_details),
        read_boolean(state.plazma_game),
        read_boolean(state.guest_access),
        read_boolean(state.pro_bots),
        read_boolean(state.easy_mode),
        read_number(state.game_scale),
        read_number(state.lgame_scale),
        read_boolean(state.april_2025),
        ReadValue::Text(state.def_login.clone()),
        read_boolean(state.main_debug_mode),
        read_number(netcode),
    ];
    let mut gun = 0.0;
    while gun < state.gunstotal {
        values.push(
            match gun_checksum(world, &state.level_variables.arrays, gun)? {
                Summand::Number(found) => read_number(found),
                Summand::Text(found) => ReadValue::Text(found),
                Summand::Value(found) => ReadValue::Value(found),
            },
        );
        gun += 1.0;
    }
    Some(values)
}

/// The stores: each protected value ([`protected_values`]) at the next
/// slot. Only `vc_cache` changes.
pub(crate) fn store_protected_values(
    state: &mut State,
    world: &World,
    level: &Level,
) -> Option<()> {
    let values = protected_values(state, world, level)?;
    let mut index = 0.0;
    for value in &values {
        var_change_cache(state, value.protected(), index)?;
        index += 1.0;
    }
    Some(())
}

/// The checks of multiplayer: each protected value ([`protected_values`])
/// against its slot of `vc_cache` ([`var_change_check`]).
///
/// # Errors
/// `None` where the original throws (the local player is missing) and
/// where a check finds a changed value ([`var_change_check`]).
pub(crate) fn check_protected_values(state: &State, world: &World, level: &Level) -> Option<()> {
    let values = protected_values(state, world, level)?;
    let mut index = 0.0;
    for value in &values {
        var_change_check(state, value, index)?;
        index += 1.0;
    }
    Some(())
}

/// What `typeof` gives a value: a text, or the type of a value that is no
/// text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ValueType {
    /// `"string"`.
    Text,
    /// Any other.
    Other(crate::script_value::TypeOf),
}

/// A slot of `vc_cache` as read: `undefined` past its end.
#[derive(Debug, Clone, PartialEq)]
enum CachedSlot {
    /// The slot holds a hash.
    Held(CachedValue),
    /// Past the end.
    Undefined,
}

impl CachedSlot {
    /// `typeof` of the slot.
    fn value_type(&self) -> ValueType {
        match self {
            Self::Held(CachedValue::Text(_)) => ValueType::Text,
            Self::Held(CachedValue::Number(_)) => {
                ValueType::Other(crate::script_value::TypeOf::Number)
            }
            Self::Undefined => ValueType::Other(crate::script_value::TypeOf::Undefined),
        }
    }

    /// `Number(slot)`.
    fn to_number(&self) -> f64 {
        match self {
            Self::Held(CachedValue::Number(found)) => *found,
            Self::Held(CachedValue::Text(text)) => crate::script_value::string_to_number(text),
            Self::Undefined => ScriptValue::Undefined.to_number(),
        }
    }
}

impl ReadValue {
    /// `typeof` of the value.
    fn value_type(&self) -> ValueType {
        match self {
            Self::Text(_) => ValueType::Text,
            Self::Value(found) => ValueType::Other(found.type_of()),
        }
    }

    /// `Number(value)`.
    fn to_number(&self) -> f64 {
        match self {
            Self::Text(text) => crate::script_value::string_to_number(text),
            Self::Value(found) => found.to_number(),
        }
    }
}

/// `var_unhash(v, i)`, the inverse of [`var_hash`]: a text keeps every
/// second character and doubles one whose digit is not
/// `(i + position + salt) % 10`; anything else becomes
/// `(v - i * 31.101) / (1.223 + sin(i * 0.775))`.
fn var_unhash(cached: &CachedSlot, index: f64, salt: f64) -> CachedValue {
    if let CachedSlot::Held(CachedValue::Text(text)) = cached {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut decoded: Vec<u16> = Vec::new();
        let mut position = 0;
        while position < units.len() {
            let Some(unit) = units.get(position).copied() else {
                break;
            };
            decoded.push(unit);
            let digit = number_to_string(
                (index + crate::atom::index_value(position).unwrap_or(f64::NAN) / 2.0 + salt)
                    % DIGITS,
            );
            let digit: Vec<u16> = digit.encode_utf16().collect();
            let next = units.get(position + 1).copied();
            if let Some(next) = next
                && digit != [next]
            {
                decoded.push(unit);
            }
            position += 2;
        }
        return CachedValue::Text(String::from_utf16_lossy(&decoded));
    }
    let (factor, step, offset) = NUMBER_HASH;
    CachedValue::Number((cached.to_number() - index * offset) / (factor + js_sin(index * step)))
}

/// `decoded === value`.
fn strictly_equals(decoded: &CachedValue, value: &ReadValue) -> bool {
    match (decoded, value) {
        (CachedValue::Text(first), ReadValue::Text(second)) => first == second,
        (CachedValue::Number(first), ReadValue::Value(second)) => {
            second.strictly_equals_number(*first)
        }
        (CachedValue::Text(_), ReadValue::Value(_))
        | (CachedValue::Number(_), ReadValue::Text(_)) => false,
    }
}

/// `Number(decoded)`.
fn decoded_number(decoded: &CachedValue) -> f64 {
    match decoded {
        CachedValue::Number(found) => *found,
        CachedValue::Text(text) => crate::script_value::string_to_number(text),
    }
}

/// The tolerance within which a number counts as unchanged.
const TOLERANCE: f64 = 0.01;

/// Beyond this both ways a number counts as unchanged.
const FAR: f64 = 10000.0;

/// `VarChangeCheck(v, i)`: in a multiplayer app a NaN whose type is not
/// the slot's, a text slot whose decoded text is not `v`, or a number that
/// differs from the decoded one by 0.01 or more (unless both lie beyond
/// 10000 the same way, or both are NaN) is a change, which runs the tamper
/// response.
///
/// # Incomplete
/// The tamper response `var_change_detected`, which evaluates a function
/// that corrupts the page's arrays on every frame, is not translated:
/// where a change is found this returns `None`.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn var_change_check(state: &State, value: &ReadValue, index: f64) -> Option<()> {
    let cached = match state.vc_cache.get(slot(index)?) {
        Some(found) => CachedSlot::Held(found.clone()),
        None => CachedSlot::Undefined,
    };
    if state.mp_app && state.mp_mode {
        if value.to_number().is_nan() && cached.value_type() != value.value_type() {
            return None;
        }
    }
    if cached.value_type() == ValueType::Text {
        if !strictly_equals(&var_unhash(&cached, index, state.vs_salt), value) {
            return None;
        }
    }
    let decoded = var_unhash(&cached, index, state.vs_salt);
    if strictly_equals(&decoded, value)
        || (cached.to_number().is_nan() && value.to_number().is_nan())
    {
        return Some(());
    }
    if crate::physics::math_abs(
        decoded_number(&var_unhash(&cached, index, state.vs_salt)) - value.to_number(),
    ) < TOLERANCE
    {
        return Some(());
    }
    if decoded_number(&var_unhash(&cached, index, state.vs_salt)) > FAR {
        if value.to_number() > FAR {
            return Some(());
        }
    }
    if decoded_number(&var_unhash(&cached, index, state.vs_salt)) < -FAR {
        if value.to_number() < -FAR {
            return Some(());
        }
    }
    None
}
