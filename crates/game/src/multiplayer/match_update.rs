//! `RELIABLE_MATCH_INFO_PARTIAL_UDPATE` on a client: the server writes a
//! value at a dotted path of the match's details, as the match's own
//! `set` writes it with the flag of a received update. A co-op state
//! going from playing to its first state drops the guns the local player
//! and the bots hold; from its first to its second state a new round
//! starts ([`crate::round::start_new_round`]); a team score remakes the
//! multiplayer interface.
use crate::atom::{World, index_value, slot};
use crate::contact::{Events, State};
use crate::map_load::first_pass::skin_properties::{SkinValue, parse_json};
use crate::map_load::level::Level;
use crate::multiplayer::{MatchDetails, NetworkClock, NetworkStop, StopKind};
use crate::site::Site;
use alloc::string::String;
use alloc::vec::Vec;

/// The separator of a path's keys.
const PATH_SEPARATOR: char = '.';

/// The most keys an object may hold before a new key is refused.
const MOST_KEYS: usize = 100;

/// The key of the co-op state.
const COOP_STATE: &str = "coop_state";

/// The key of the teams' scores.
const TEAM_SCORES: &str = "team_scores";

/// The co-op state while the round is played, `match_playing`.
const MATCH_PLAYING: f64 = 0.0;

/// The co-op state once the round ended, `match_state_one`.
const MATCH_STATE_ONE: f64 = 1.0;

/// The co-op state before a new round, `match_state_two`.
const MATCH_STATE_TWO: f64 = 2.0;

/// A gun's holder or owner when nobody holds it.
const NOBODY: f64 = -1.0;

/// The message's handler: `match_details.set(parts[1],
/// JSON.parse(parts[2]), true)`.
///
/// # Errors
/// [`NetworkStop`] where the original throws: no path, a value that is no
/// JSON text, no match details, a key read on `undefined` or `null` or
/// written on a value that is no object, a new key on an object of more
/// than 100 keys (the plain details have no method to report it); where a
/// callee stops; and where the translation ends (a path through a text,
/// a number or a boolean, a named key of an array) or where the remade HUD stops
/// ([`crate::hud_buttons::make_coop_timer`]).
pub(crate) fn match_info_partial_update(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    parts: &[String],
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let throws = NetworkStop::new(StopKind::Throws, Site::MatchInfoPartialUpdate);
    let path = parts.get(1).ok_or(throws)?.clone();
    let value_text = parts.get(2).map_or("undefined", String::as_str);
    let value = parse_json(value_text).ok_or(throws)?;
    set_received(state, world, level, events, (&path, value), clock)
}

/// `set(path, value, true)` called on the plain details: the keys are
/// walked from the details, the last key's parent takes the value, then a
/// co-op state change or a team score acts.
///
/// # Incomplete
/// The branch of a set the match makes itself (not received), which
/// sends the change to its connections, is the server's: a client never
/// takes it, and it is not translated.
#[expect(
    clippy::float_cmp,
    reason = "The original compares the states strictly"
)]
fn set_received(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    (path, value): (&str, SkinValue),
    clock: &mut impl NetworkClock,
) -> Result<(), NetworkStop> {
    let throws = NetworkStop::new(StopKind::Throws, Site::MatchDetailsSet);
    let keys: Vec<&str> = path.split(PATH_SEPARATOR).collect();
    let details = state.multiplayer.match_details.as_mut().ok_or(throws)?;
    let (first, parent_keys) = keys.split_first().ok_or(throws)?;
    let prop = *keys.last().ok_or(throws)?;
    let mut ptr = SkinValue::Object(details.fields.clone());
    let mut parent = ptr.clone();
    let mut walked: Vec<&str> = Vec::new();
    for key in core::iter::once(first).chain(parent_keys.iter()) {
        parent = ptr;
        ptr = read_key(&parent, key)?;
        walked.push(key);
    }
    let old = read_key(&parent, prop)?;
    let parent_path = walked.get(..walked.len().saturating_sub(1)).unwrap_or(&[]);
    if old == SkinValue::Undefined && key_count(&parent)? > MOST_KEYS {
        return Err(throws);
    }
    write_path(details, parent_path, prop, value.clone())?;
    if prop == COOP_STATE {
        let was = |number: f64| matches!(old, SkinValue::Number(found) if found == number);
        let is = |number: f64| matches!(value, SkinValue::Number(found) if found == number);
        if was(MATCH_PLAYING) && is(MATCH_STATE_ONE) {
            drop_held_guns(state, world, events)
                .ok_or(NetworkStop::new(StopKind::Callee, Site::DropHeldGuns))?;
        }
        if was(MATCH_STATE_ONE) && is(MATCH_STATE_TWO) {
            crate::round::start_new_round(state, world, level, events, clock)?;
        }
    }
    if *first == TEAM_SCORES {
        let mut date_now = || clock.date_now();
        crate::hud_buttons::make_coop_timer(state, world, events, &mut date_now).map_err(
            |stop| match stop {
                crate::hud_buttons::HudStop::Thrown(site) => {
                    NetworkStop::new(StopKind::Throws, site)
                }
                crate::hud_buttons::HudStop::Untranslated(site) => {
                    NetworkStop::new(StopKind::Untranslated, site)
                }
            },
        )?;
    }
    Ok(())
}

/// `value[key]`: a key of an object, an index or `length` of an array;
/// `undefined` and `null` throw.
fn read_key(value: &SkinValue, key: &str) -> Result<SkinValue, NetworkStop> {
    match value {
        SkinValue::Object(fields) => Ok(fields
            .iter()
            .find(|(found, _)| found == key)
            .map_or(SkinValue::Undefined, |(_, child)| child.clone())),
        SkinValue::Array(elements) => {
            if key == "length" {
                let length = index_value(elements.len()).ok_or(untranslated())?;
                return Ok(SkinValue::Number(length));
            }
            match array_index(key) {
                Some(index) => Ok(elements.get(index).cloned().unwrap_or(SkinValue::Undefined)),
                None => Err(untranslated()),
            }
        }
        SkinValue::Undefined | SkinValue::Null => {
            Err(NetworkStop::new(StopKind::Throws, Site::MatchDetailsSet))
        }
        SkinValue::Boolean(_) | SkinValue::Number(_) | SkinValue::Text(_) => Err(untranslated()),
    }
}

/// `Object.keys(value).length` of the last key's parent.
fn key_count(value: &SkinValue) -> Result<usize, NetworkStop> {
    match value {
        SkinValue::Object(fields) => Ok(fields.len()),
        SkinValue::Array(elements) => Ok(elements.len()),
        SkinValue::Undefined
        | SkinValue::Null
        | SkinValue::Boolean(_)
        | SkinValue::Number(_)
        | SkinValue::Text(_) => Err(untranslated()),
    }
}

/// `parent[prop]=value` in strict code, at the object `parent_path` names
/// from the details: a value that is no object throws.
fn write_path(
    details: &mut MatchDetails,
    parent_path: &[&str],
    prop: &str,
    value: SkinValue,
) -> Result<(), NetworkStop> {
    let Some((first, rest)) = parent_path.split_first() else {
        details.set(prop, value);
        return Ok(());
    };
    let mut target = details
        .fields
        .iter_mut()
        .find(|(found, _)| found == first)
        .map(|(_, child)| child)
        .ok_or(untranslated())?;
    for key in rest {
        target = child_mut(target, key)?;
    }
    match target {
        SkinValue::Object(fields) => {
            match fields.iter_mut().find(|(found, _)| found == prop) {
                Some((_, kept)) => *kept = value,
                None => fields.push((String::from(prop), value)),
            }
            Ok(())
        }
        SkinValue::Array(elements) => {
            let index = array_index(prop).ok_or(untranslated())?;
            if let Some(kept) = elements.get_mut(index) {
                *kept = value;
            } else if index == elements.len() {
                elements.push(value);
            } else {
                return Err(untranslated());
            }
            Ok(())
        }
        SkinValue::Undefined
        | SkinValue::Null
        | SkinValue::Boolean(_)
        | SkinValue::Number(_)
        | SkinValue::Text(_) => Err(NetworkStop::new(StopKind::Throws, Site::MatchDetailsSet)),
    }
}

/// The child `key` of an object or an array the walk passed.
fn child_mut<'value>(
    value: &'value mut SkinValue,
    key: &str,
) -> Result<&'value mut SkinValue, NetworkStop> {
    match value {
        SkinValue::Object(fields) => fields
            .iter_mut()
            .find(|(found, _)| found == key)
            .map(|(_, child)| child)
            .ok_or(untranslated()),
        SkinValue::Array(elements) => {
            let index = array_index(key).ok_or(untranslated())?;
            elements.get_mut(index).ok_or(untranslated())
        }
        SkinValue::Undefined
        | SkinValue::Null
        | SkinValue::Boolean(_)
        | SkinValue::Number(_)
        | SkinValue::Text(_) => Err(untranslated()),
    }
}

/// The array index a key is: the canonical text of an integer below
/// 2^32 - 1.
fn array_index(key: &str) -> Option<usize> {
    let index: u32 = key.parse().ok()?;
    let is_canonical = alloc::format!("{index}") == key && index != u32::MAX;
    if !is_canonical {
        return None;
    }
    usize::try_from(index).ok()
}

/// A stop where the translation ends.
const fn untranslated() -> NetworkStop {
    NetworkStop::new(StopKind::Untranslated, Site::MatchDetailsSet)
}

/// `drop_held_guns`, at the round's end: every gun the local player holds,
/// or a character that is no player (a bot) holds, unless it is a
/// vehicle's, leaves its holder's hand (`picken_by=-1` through its
/// setter) and the holder's gun changes. `None` where the original
/// throws: a holder past the characters, or a setter or `changed_gun`
/// that stops.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "The original compares the holders strictly, in nested tests"
)]
fn drop_held_guns(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let mut gun = 0.0;
    while gun < state.gunstotal {
        let at = slot(gun)?;
        let holder = world.guns.get(at)?.picken_by;
        if holder != NOBODY {
            let is_bot = slot(holder)
                .and_then(|found| world.mens.get(found))
                .is_some_and(|found| !found.isplayer);
            if holder == state.mp_myid || is_bot {
                if !world.guns.get(at)?.forcars {
                    let owner = holder;
                    let character = world.mens.get_mut(slot(owner)?)?;
                    if character.curwea == gun {
                        character.curwea = NOBODY;
                    }
                    crate::gun_pickup::set_picken_by(state, world, events, at, NOBODY)?;
                    crate::weapon::changed_gun(state, world, events, owner)?;
                }
            }
        }
        gun += 1.0;
    }
    Some(())
}
