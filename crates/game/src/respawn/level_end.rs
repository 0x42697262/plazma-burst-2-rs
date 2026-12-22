//! The end of a level once the death screen is dark
//! (frame2.js:42969–43079): the talker stops and the main timeline goes
//! to the screen of how the level ended.
use crate::atom::World;
use crate::contact::{Event, Events, LevelEnd, State};
use crate::main_timeline::FrameLabel;
use crate::map_load::level::Level;

/// Frames of the main timeline labeled `main`, `campaign`, `credits`,
/// `channel`, `loading` and `MPLobby` (`frame_to_label`, the stage's
/// `label_to_frame`).
///
/// Original: literals, game/scripts/flash.js:3389–3409
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainFrame {
    /// `main` (`$НcОoН`), frame 5: the mission failed screen.
    Main,
    /// `campaign` (`$OрHAH`), frame 6.
    Campaign,
    /// `credits` (`$Аo1O`), frame 9.
    Credits,
    /// `channel` (`$cpeT`), frame 15.
    Channel,
    /// `loading` (`$ОcMТ`), frame 17.
    Loading,
    /// `MPLobby` (`$0сp1`), frame 25.
    MultiplayerLobby,
}

impl MainFrame {
    /// `label_to_frame[label]`.
    ///
    /// Original: `frame_to_label`, game/scripts/flash.js:3389–3409
    #[must_use]
    pub fn frame(self) -> f64 {
        match self {
            Self::Main => 5.0,
            Self::Campaign => 6.0,
            Self::Credits => 9.0,
            Self::Channel => 15.0,
            Self::Loading => 17.0,
            Self::MultiplayerLobby => 25.0,
        }
    }

    /// The label itself.
    #[must_use]
    pub fn label(self) -> FrameLabel {
        match self {
            Self::Main => FrameLabel::Main,
            Self::Campaign => FrameLabel::Campaign,
            Self::Credits => FrameLabel::Credits,
            Self::Channel => FrameLabel::Channel,
            Self::Loading => FrameLabel::Loading,
            Self::MultiplayerLobby => FrameLabel::MultiplayerLobby,
        }
    }
}

/// The page function every level end calls, `"L2()"` (`$AoООА`).
///
/// Original: `$AoООА`, game/scripts/frame2.js:43011–43011
pub const PAGE_LEVEL_END_CALL: &str = "L2()";

/// `ExternalInterface.available`: the object of
/// game/scripts/flash.js:4124–4129 holds only `addCallback`, so the
/// property reads `undefined`.
///
/// Original: `ExternalInterface`, game/scripts/flash.js:4124–4129
const EXTERNAL_INTERFACE_AVAILABLE: bool = false;

/// The level ends: the talker stops, then the main timeline leaves for
/// the lobby or the campaign on an exit, the loading screen on a
/// restart, the mission failed screen on a failure, the channel or the
/// campaign on a completion, the credits after them. `clock` is
/// `getTimer()`.
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:42970–43079
///
/// # Incomplete
/// A `gotoAndStop` returns `None` where [`goto_and_stop`] does: for the
/// campaign (an exit or a completion in single player) and the
/// multiplayer lobby (an exit in multiplayer).
pub fn end_level(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    mark(state, 9);
    if state.respawn.has_talkerch {
        events.push(Event::StopTalker);
    }
    mark(state, 10);
    mark(state, 11);
    if state.level_end_force == LevelEnd::Exit {
        events.push(Event::LastError(""));
        state.fun_time_spend = 0.0;
        if state.mp_mode {
            mark(state, 12);
            mark(state, 13);
            state.mp_mode = false;
            mark(state, 14);
            call_page(events);
            goto_and_stop(
                state,
                world,
                level,
                events,
                MainFrame::MultiplayerLobby,
                clock,
            )?;
        } else {
            mark(state, 15);
            call_page(events);
            goto_and_stop(state, world, level, events, MainFrame::Campaign, clock)?;
        }
    }
    mark(state, 16);
    if state.level_end_force == LevelEnd::Restart {
        events.push(Event::LastError(""));
        goto_and_stop(state, world, level, events, MainFrame::Loading, clock)?;
    }
    if state.level_end_force == LevelEnd::Failed {
        call_page(events);
        state.fun_time_spend = 0.0;
        goto_and_stop(state, world, level, events, MainFrame::Main, clock)?;
    }
    if state.level_end_force == LevelEnd::Complete {
        call_page(events);
        if state.mp_mode {
            goto_and_stop(state, world, level, events, MainFrame::Channel, clock)?;
        } else {
            goto_and_stop(state, world, level, events, MainFrame::Campaign, clock)?;
        }
    }
    if state.level_end_force == LevelEnd::Credits {
        call_page(events);
        if state.sound_mix.music_volume <= 0.0 {
            state.sound_mix.music_volume = state.sound_mix.fx_volume;
        }
        goto_and_stop(state, world, level, events, MainFrame::Credits, clock)?;
    }
    Some(())
}

/// `respawn_logic_last_addr=address`.
fn mark(state: &mut State, address: u8) {
    state.respawn.respawn_logic_last_addr = f64::from(address);
}

/// `try{if(ExternalInterface.available) ExternalInterface.call("L2()");}
/// catch(e){}`: the property is never there, so nothing is called (a
/// `dead_candidate`).
///
/// Original: block in `$АрH0рс`, game/scripts/frame2.js:43008–43012
fn call_page(events: &mut Events) {
    if EXTERNAL_INTERFACE_AVAILABLE {
        events.push(Event::CallPage(PAGE_LEVEL_END_CALL));
    }
}

/// `gotoAndStop(label)` of the main timeline: the stage takes the
/// label's frame, then runs its frame change
/// ([`crate::main_timeline::go_to_and_stop`]).
///
/// Original: `MovieClip.gotoAndStop`, game/scripts/flash.js:993–1007
///
/// # Incomplete
/// The frame change returns `None` on entering `campaign` and `MPLobby`,
/// whose screens `HUD.CreateCampaignScreen` (screens/Campaign.js:165–537)
/// and `HUD.CreateMPLobbyScreen` (screens/MPLobby.js:675–831) are not
/// translated; see [`crate::main_timeline::on_frame_changed`].
pub fn goto_and_stop(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    label: MainFrame,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::main_timeline::go_to_and_stop(state, world, level, events, label.label(), clock)
}
