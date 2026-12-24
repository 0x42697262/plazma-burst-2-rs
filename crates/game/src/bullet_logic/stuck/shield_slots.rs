//! The shield slots `shnades` (frame2.js:4839–4841): making one, finding
//! a free one, and exploding a shield.
use crate::atom::{World, slot};
use crate::contact::{Events, Shnade, Sound, State};
use crate::effect::effect;
use crate::script_value::ScriptValue;
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin};

/// Effect kinds of an exploding shield: the flash and the sparks.
///
/// Original: literals in `$HсТoТ`, game/scripts/frame2.js:5147, 5150
const EXPLODE_EFFECTS: (f64, f64) = (6.0, 8.0);

/// Angle step of the exploding shield's sparks, their spread (twice) and
/// speed (twice).
///
/// Original: literals in `$HсТoТ`, game/scripts/frame2.js:5149–5150
const EXPLODE_SPARKS: (f64, f64, f64, f64, f64) = (0.25, 5.0, 5.0, 15.0, 15.0);

/// The angle loop's bound `Math.PI*2`.
///
/// Original: literal in `$HсТoТ`, game/scripts/frame2.js:5149–5149
const FULL_TURN: f64 = 2.0;

/// The number element of an atom array; `None` for a key that is not an
/// index of it, where the original reads `undefined` (and throws on the
/// next tracked write) or writes a property no index reads.
pub(crate) fn atom_number_mut(list: &mut [f64], atom: f64) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// The slot `shnades[key]` names; `None` where it is `undefined`, so the
/// original throws on its property.
pub(crate) fn shield_slot(key: ScriptValue) -> Option<usize> {
    match key {
        ScriptValue::Number(number) => slot(number),
        ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_) => None,
    }
}

/// `shnades[key]=new Object()`. The slot is at most the array's length
/// (`shnades_next` never passes `shnades_total`, which counts the made
/// slots); `None` past it, where the original would leave holes.
pub(crate) fn put_shield(state: &mut State, key: f64, shield: Shnade) -> Option<()> {
    let position = slot(key)?;
    if position == state.shnades.len() {
        state.shnades.push(shield);
    } else {
        *state.shnades.get_mut(position)? = shield;
    }
    Some(())
}

/// Explode a shield: a sound, a flash and a ring of sparks at its center.
/// `None` where the original throws: no shield at `key`, or a missing
/// draw.
///
/// Original: `$HсТoТ`, game/scripts/frame2.js:5144–5151
pub(crate) fn explode_shield(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    key: ScriptValue,
) -> Option<()> {
    let position = shield_slot(key)?;
    let shield = state.shnades.get(position)?;
    crate::positioned_sound::play_sound(
        state,
        events,
        Sound::ShnadeOffline,
        shield.position_horizontal,
        shield.position_vertical,
    )?;
    let shield = state.shnades.get(position)?;
    let horizontal = shield.position_horizontal;
    let vertical = shield.position_vertical;
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        EXPLODE_EFFECTS.0,
        0.0,
        0.0,
    )?;
    let mut angle = 0.0;
    while angle < PI * FULL_TURN {
        let horizontal = state.shnades.get(position)?.position_horizontal;
        let spark_horizontal = horizontal + js_sin(angle) * state.random()? * EXPLODE_SPARKS.1;
        let vertical = state.shnades.get(position)?.position_vertical;
        let spark_vertical = vertical + js_sin(angle) * state.random()? * EXPLODE_SPARKS.2;
        let speed_horizontal = js_sin(angle) * state.random()? * EXPLODE_SPARKS.3;
        let speed_vertical = js_cos(angle) * state.random()? * EXPLODE_SPARKS.4;
        effect(
            state,
            world,
            events,
            spark_horizontal,
            spark_vertical,
            EXPLODE_EFFECTS.1,
            speed_horizontal,
            speed_vertical,
        )?;
        angle += EXPLODE_SPARKS.0;
    }
    Some(())
}

/// Point `shnades_next` at the first free shield slot, or past the last
/// one when all are taken (counting the new slot in `shnades_total`).
/// `None` where the original throws on a missing slot.
///
/// Original: `$оpHНI`, game/scripts/frame2.js:6793–6809
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn find_next_shield_slot(state: &mut State) -> Option<()> {
    if state.bullet_logic.shnades_next == state.shnades_total {
        state.shnades_total += 1.0;
        state.bullet_logic.shnades_next = state.shnades_total;
    }
    state.bullet_logic.nextsh_i2 = 0.0;
    while state.bullet_logic.nextsh_i2 < state.shnades_total {
        if !state.shnades.get(slot(state.bullet_logic.nextsh_i2)?)?.io {
            state.bullet_logic.shnades_next = state.bullet_logic.nextsh_i2;
            break;
        }
        state.bullet_logic.nextsh_i2 += 1.0;
    }
    Some(())
}
