//! Voice reactions of a character to enemies: the alert when one is
//! spotted and the cheer when one goes down. Both draw from the random
//! queue, so they run here; the line itself is a
//! [`crate::contact::Event::Say`].
use crate::atom::{World, index_value, slot};
use crate::contact::{Events, State, VoiceList};
use crate::script_value::ScriptValue;
use pb2_js_number::js_floor;

/// Wake the character in slot `index` of `mens`: reset its contact clock
/// and, when it hunts nobody, say an `enemy_spotted` line. A player of
/// another team in multiplayer is left alone. `None` where the original
/// reads a property of a missing character or a draw is missing.
///
/// Original: `$Hерoоe`, game/scripts/frame2.js:15710–15817
/// Flash: `Alerted`, `flash/pb2_re34_fla/MainTimeline.as:16068`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn alerted(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: usize,
) -> Option<()> {
    let character = world.mens.get(index)?;
    if !character.dying
        && (!character.isplayer
            || !state.mp_mode
            || character.team == world.mens.get(slot(state.mp_myid)?)?.team)
    {
        let character = world.mens.get_mut(index)?;
        character.last_contact = 0.0;
        if character.hunt == -1.0 {
            if character.voice_enemy_spotted_lines > 0.0 {
                let line = js_floor(state.random()? * character.voice_enemy_spotted_lines);
                events.say(index_value(index)?, VoiceList::EnemySpotted, line);
            }
        }
    }
    Some(())
}

/// Cheer for a downed enemy: a living character says an `enemy_down`
/// line, in single player only with the voice's chance when it has one.
///
/// Original: `$оAAАМТ`, game/scripts/frame2.js:16695–16721
/// Flash: `MakeHappy`, `flash/pb2_re34_fla/MainTimeline.as:16404`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn make_happy(
    state: &mut State,
    world: &World,
    events: &mut Events,
    index: usize,
) -> Option<()> {
    let character = world.mens.get(index)?;
    if character.hea > 0.0 {
        if !character.dying {
            if character.voice_enemy_down_lines > 0.0 {
                let chance = character.voice_enemy_down_chance;
                let is_cheering = state.mp_mode
                    || chance.strictly_equals(ScriptValue::Undefined)
                    || state.random()? < chance.to_number();
                if is_cheering {
                    let line = js_floor(state.random()? * character.voice_enemy_down_lines);
                    events.say(index_value(index)?, VoiceList::EnemyDown, line);
                }
            }
        }
    }
    Some(())
}
