//! Voice reactions of a character to enemies: the alert when one is
//! spotted and the cheer when one goes down. Both draw from the random
//! queue, so they run here; the line itself is a
//! [`crate::contact::Event::Say`]. A noise wakes idle bots near it.
use crate::atom::{World, index_value, slot};
use crate::contact::{Events, State, VoiceList};
use crate::line_trace::trace_line;
use crate::physics::dist2_d;
use crate::script_value::ScriptValue;
use pb2_js_number::js_floor;

/// Wake the character in slot `index` of `mens`: reset its contact clock
/// and, when it hunts nobody, say an `enemy_spotted` line, `say` reading
/// `clock` (frame2.js:6813). A player of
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
    clock: &dyn Fn() -> f64,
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
                crate::positioned_sound::say(
                    state,
                    world,
                    events,
                    (index_value(index)?, VoiceList::EnemySpotted, line),
                    clock(),
                    crate::positioned_sound::Speech::Quiet,
                )?;
            }
        }
    }
    Some(())
}

/// Cheer for a downed enemy: a living character says an `enemy_down`
/// line, in single player only with the voice's chance when it has one;
/// `say` reads `clock` (frame2.js:6813).
///
/// Original: `$оAAАМТ`, game/scripts/frame2.js:16695–16721
/// Flash: `MakeHappy`, `flash/pb2_re34_fla/MainTimeline.as:16404`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn make_happy(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: usize,
    clock: &dyn Fn() -> f64,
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
                    crate::positioned_sound::say(
                        state,
                        world,
                        events,
                        (index_value(index)?, VoiceList::EnemyDown, line),
                        clock(),
                        crate::positioned_sound::Speech::Quiet,
                    )?;
                }
            }
        }
    }
    Some(())
}

/// Distance within which a noise always wakes an idle bot.
///
/// Original: literal in `$TMOср`, game/scripts/frame2.js:17943–17943
const ALERT_RANGE: f64 = 250.0;

/// Height above the feet from which a bot looks for a noise.
///
/// Original: literal in `$TMOср`, game/scripts/frame2.js:17943–17943
const ALERT_EYE_HEIGHT: f64 = 40.0;

/// `botaction` of a bot that has heard a noise.
///
/// Original: literal in `$TMOср`, game/scripts/frame2.js:17951–17951
const ALERTED_ACTION: f64 = 3.0;

/// A noise at a point: every steady, living bot after the first character
/// that hunts nobody and is within 250 units, or within the screen width
/// with a clear line, turns toward it, and an idle one starts to look.
/// The globals `alert_i5` and `alert_tes` are the loop variable and the
/// distance. `None` where the original reads a missing object.
///
/// Original: `$TMOср`, game/scripts/frame2.js:17934–17954
/// Flash: `PAlert`, `flash/pb2_re34_fla/MainTimeline.as:17097`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn p_alert(state: &mut State, world: &mut World, horizontal: f64, vertical: f64) -> Option<()> {
    state.alert_i5 = 1.0;
    while state.alert_i5 < state.playerstotal {
        let bot = world.mens.get(slot(state.alert_i5)?)?;
        if bot.stability >= 0.3 {
            if !bot.isplayer {
                if bot.hea > 0.0 && bot.hunt == -1.0 {
                    let (bot_horizontal, bot_vertical) =
                        (bot.position_horizontal, bot.position_vertical);
                    state.alert_tes = dist2_d(horizontal, vertical, bot_horizontal, bot_vertical);
                    let hears = state.alert_tes < ALERT_RANGE
                        || (state.alert_tes < state.screen_x
                            && trace_line(
                                state,
                                world,
                                bot_horizontal,
                                bot_vertical - ALERT_EYE_HEIGHT,
                                horizontal,
                                vertical,
                            )?);
                    if hears {
                        let bot = world.mens.get_mut(slot(state.alert_i5)?)?;
                        if bot.position_horizontal > horizontal {
                            bot.side = -1.0;
                        } else {
                            bot.side = 1.0;
                        }
                        if bot.botaction == 0.0 {
                            bot.botaction = ALERTED_ACTION;
                        }
                    }
                }
            }
        }
        state.alert_i5 += 1.0;
    }
    Some(())
}
