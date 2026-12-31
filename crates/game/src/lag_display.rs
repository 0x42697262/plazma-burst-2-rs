//! The lag display of a match and the scoreboard's rows: each frame in
//! multiplayer, a server that has been silent for long shows the lag
//! panel with the ping, or the HUD layer of a connection still being
//! opened; then the scoreboard's rows take their order and fade.
use crate::atom::World;
use crate::contact::{Event, Events, State, js_max, js_min};
use crate::map_load::level::Level;
use crate::script_value::ScriptValue;
use crate::site::Site;

/// Milliseconds of silence after which an app shows the lag.
const APP_SILENCE: f64 = 500.0;

/// Milliseconds of silence after which the page shows the lag.
const SILENCE: f64 = 3500.0;

/// Milliseconds after the last ping before the lag panel shows.
const PANEL_DELAY: f64 = 500.0;

/// The lag panel's text around the ping.
pub mod text {
    /// Before the ping.
    pub const PING: &str = "Your ping is ";
    /// After it.
    pub const MILLISECONDS: &str = " ms";
}

/// A row of the scoreboard, the clip `hero[i]`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScoreboardRow {
    /// The row's order key, a property only this update writes:
    /// `undefined` until then.
    pub order: ScriptValue,
    /// `alpha`.
    pub alpha: f64,
}

/// The order key of a row with no player in play.
const ABSENT_ORDER: f64 = -1.0;

/// The order key of a row past the match's slots.
const CLOSED_ORDER: f64 = 0.0;

/// What a row past the match's slots loses from its key.
const CLOSED_SHIFT: f64 = 100.0;

/// The faintest a row fades to.
const FAINTEST: f64 = 0.2;

/// The fade of a row each frame.
const FADE_STEP: f64 = 0.1;

/// A row's full opacity.
const OPAQUE: f64 = 1.0;

/// The kills' divisor is the deaths plus this.
const DEATHS_OFFSET: f64 = 1.0;

/// The lag display of the frame's start in multiplayer: a server silent
/// for more than 3.5 seconds (half a second in an app) shows the lag
/// (`inlag`): the HUD layer of a player-hosted connection still being
/// opened, or else the lag panel half a second after the last ping, with
/// the ping as its text; otherwise both hide. Then the scoreboard's rows
/// are updated ([`update_scoreboard`]). `clock` is `getTimer()`.
///
/// # Errors
/// `None` where the original throws: a pending connection without a peer
/// (its `connected` is read on `null`), and the throws of
/// [`update_scoreboard`].
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn update_lag_display(
    state: &mut State,
    world: &World,
    level: &Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let is_silent = (state.mp_app && clock() - state.mp_ping1 > APP_SILENCE)
        || clock() - state.mp_ping1 > SILENCE;
    if is_silent {
        let is_connecting = is_connecting(state)?;
        if is_connecting {
            state.frame_rate.inlag = true;
            state.hud_layer_effects_shown = true;
        } else {
            state.frame_rate.inlag = true;
            if !state.lag_panel_shown {
                if clock() - state.mp_ping_last > PANEL_DELAY {
                    state.lag_panel_shown = true;
                }
            }
            let mut line = alloc::string::String::from(text::PING);
            line.push_str(&crate::number_text::number_to_string(state.mp_ping_rl));
            line.push_str(text::MILLISECONDS);
            events.push(Event::LagPanelText(line));
        }
    } else {
        if state.hud_layer_effects_shown {
            state.hud_layer_effects_shown = false;
        }
        state.frame_rate.inlag = false;
        if state.lag_panel_shown {
            state.lag_panel_shown = false;
        }
    }
    update_scoreboard(state, world, level)
}

/// `(match_details && match_details.p2p && !pending_connection) ||
/// (pending_connection && !peer.connected && peer._connecting)`. `None`
/// where the original throws: a pending connection with no peer.
fn is_connecting(state: &mut State) -> Option<bool> {
    let multiplayer = &state.multiplayer;
    let is_hosted = multiplayer
        .match_details
        .as_ref()
        .is_some_and(crate::multiplayer::MatchDetails::is_p2p)
        && multiplayer.pending_connection.is_none();
    if is_hosted {
        return Some(true);
    }
    let Some(pending) = &multiplayer.pending_connection else {
        return Some(false);
    };
    let Some(peer) = &pending.peer else {
        return crate::thrown::throw(state, Site::LagPeer);
    };
    Some(!peer.connected.is_truthy() && peer.connecting.is_truthy())
}

/// The player a scoreboard row shows: `placeholder_players[i]||mens[i]`,
/// kept only where it is a player.
enum RowPlayer {
    /// Neither holds a player.
    Nobody,
    /// The stand-in of a slot whose player has not arrived: a player, not
    /// in play, with no kills or deaths.
    StandIn,
    /// The character at the slot.
    Character(usize),
}

/// `placeholder_players[i]||mens[i]`, then `null` unless `isplayer`.
fn row_player(state: &State, world: &World, slot: usize) -> RowPlayer {
    let placeholders = &state.main_timeline.level_start.placeholder_players;
    if let Some(Some(stand_in)) = placeholders.get(slot) {
        if stand_in.is_player() {
            return RowPlayer::StandIn;
        }
        return RowPlayer::Nobody;
    }
    match world.mens.get(slot) {
        Some(character) if character.isplayer => RowPlayer::Character(slot),
        Some(_) | None => RowPlayer::Nobody,
    }
}

/// The scoreboard's update while its panel shows: for each slot of the
/// match, a row whose player is not in play (or any other player's row
/// while spectating) takes the order key -1 and fades by 0.1 down to 0.2;
/// any other row takes its player's kills over deaths plus one (0 past the
/// match's slots) and shows by 0.1 up to 1; a row past the slots loses 100
/// from its key.
///
/// # Errors
/// `None` where the original throws: a slot without its row clip, the
/// local player's row without a player, or `match_details` missing where
/// a row of a player in play is placed.
#[expect(clippy::float_cmp, reason = "The original compares the slot strictly")]
pub fn update_scoreboard(state: &mut State, world: &World, level: &Level) -> Option<()> {
    if state.frame_close.panel_shown {
        let mut slot = 0.0;
        while slot < state.slots_total {
            let at = crate::atom::slot(slot)?;
            let player = row_player(state, world, at);
            let is_in_play = match player {
                RowPlayer::Nobody | RowPlayer::StandIn => false,
                RowPlayer::Character(index) => world.mens.get(index)?.io,
            };
            let is_other = slot != state.mp_myid || state.mp_spectator;
            if is_other && !is_in_play {
                let Some(row) = state.hero.get_mut(at) else {
                    return crate::thrown::throw(state, Site::ScoreboardRow);
                };
                row.order = ScriptValue::Number(ABSENT_ORDER);
                row.alpha = js_max(FAINTEST, row.alpha - FADE_STEP);
            } else {
                let players_max = players_max(state)?;
                let is_closed = slot >= players_max;
                let order = if is_closed {
                    CLOSED_ORDER
                } else {
                    let (kills, deaths) = match player {
                        RowPlayer::Nobody => {
                            return crate::thrown::throw(state, Site::ScoreboardKills);
                        }
                        RowPlayer::StandIn => (f64::NAN, f64::NAN),
                        RowPlayer::Character(index) => {
                            let record = level.characters.get(index)?;
                            (record.kills, record.deaths)
                        }
                    };
                    kills / (deaths + DEATHS_OFFSET)
                };
                let Some(row) = state.hero.get_mut(at) else {
                    let site = if is_closed {
                        Site::ScoreboardRowClosed
                    } else {
                        Site::ScoreboardRowRatio
                    };
                    return crate::thrown::throw(state, site);
                };
                row.order = ScriptValue::Number(order);
                row.alpha = js_min(OPAQUE, row.alpha + FADE_STEP);
            }
            let players_max = players_max(state)?;
            if slot >= players_max {
                let row = state.hero.get_mut(at)?;
                row.order = ScriptValue::Number(row.order.to_number() - CLOSED_SHIFT);
            }
            slot += 1.0;
        }
    }
    Some(())
}

/// `match_details.players_max` as a number; `None` where the original
/// throws, `match_details` being `null` or `undefined`.
fn players_max(state: &mut State) -> Option<f64> {
    let Some(details) = &state.multiplayer.match_details else {
        return crate::thrown::throw(state, Site::ScoreboardSlots);
    };
    Some(details.players_max())
}
