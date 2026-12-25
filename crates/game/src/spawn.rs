//! The spawn of a character that waited for it: it is marked spawned,
//! its skin chosen for the single-player heroes, and its gun and psi
//! blades redrawn; its clip frames, names, colors and part models go to
//! the display.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, SpawnStep, State};
use crate::thrown::FRAME_SCRIPT;
use crate::weapon::{changed_gun, redraw_psi};

/// The color of the local player's name, `$Aoppе`.
///
/// Original: literal in `$Aoppе`, game/scripts/frame2.js:4165–4165
const COLOR_PLAYER: &str = "#AAFFAA";

/// The color of an ally's name, `$TНА1l`.
///
/// Original: literal in `$TНА1l`, game/scripts/frame2.js:4166–4166
const COLOR_FRIENDLY: &str = "#FFFF22";

/// The color of an enemy's name, `$AНMee`.
///
/// Original: literal in `$AНMee`, game/scripts/frame2.js:4167–4167
const COLOR_ENEMY: &str = "#FF8888";

/// The script of the text field's `textColor` setter.
const FLASH_SCRIPT: &str = "flash.js";

/// `throw new Error('CSS color string expected')` of the `textColor`
/// setter, for a color that is no text.
///
/// Original: `set textColor`, game/scripts/flash.js:1949–1960
const TEXT_COLOR_THROW_LINE: u32 = 1952;

/// The line of `update_team_color` that reads the character's `idd`.
///
/// Original: `$ОTсcО`, game/scripts/frame2.js:24110–24110
const TEAM_COLOR_READ_LINE: u32 = 24110;

/// A name color `nick_color` holds: one of the three globals, which no
/// code changes after their declaration (frame2.js:4165–4167).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameColor {
    /// `$Aoppе`, the local player's.
    Player,
    /// `$TНА1l`, an ally's.
    Friendly,
    /// `$AНMee`, an enemy's.
    Enemy,
}

impl NameColor {
    /// The CSS color text the global holds.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Player => COLOR_PLAYER,
            Self::Friendly => COLOR_FRIENDLY,
            Self::Enemy => COLOR_ENEMY,
        }
    }

    /// The color whose text is `text`, `None` for any other text.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        [Self::Player, Self::Friendly, Self::Enemy]
            .into_iter()
            .find(|color| color.text() == text)
    }
}

/// `update_team_color`: character `index`'s name color. Another
/// character's is the ally's color on the local player's team and the
/// enemy's on any other, left as it was where `mens[mp_myid]` does not
/// exist; the local player's is its own. The name's text field takes it
/// ([`Event::UpdateTeamColor`]); a color that is no text, `undefined`
/// where nothing set it, throws in the `textColor` setter. A character
/// that does not exist throws at its `idd`.
///
/// Original: `$ОTсcО`, game/scripts/frame2.js:24108–24124
/// Flash: `UpdateTeamColor`, `flash/pb2_re34_fla/MainTimeline.as:22299`
#[expect(
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "The original compares the ids and teams exactly, in its branch order"
)]
pub(crate) fn update_team_color(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let Some(character) = slot(index).and_then(|at| world.mens.get(at)) else {
        return crate::thrown::throw(state, FRAME_SCRIPT, TEAM_COLOR_READ_LINE);
    };
    let team = character.team;
    if state.mp_myid != character.idd {
        let local_team = slot(state.mp_myid)
            .and_then(|at| world.mens.get(at))
            .map(|local| local.team);
        if let Some(local_team) = local_team {
            let color = if team == local_team {
                NameColor::Friendly
            } else {
                NameColor::Enemy
            };
            world.mens.get_mut(slot(index)?)?.nick_color = Some(color);
        }
    } else {
        world.mens.get_mut(slot(index)?)?.nick_color = Some(NameColor::Player);
    }
    let Some(color) = world.mens.get(slot(index)?)?.nick_color else {
        return crate::thrown::throw(state, FLASH_SCRIPT, TEXT_COLOR_THROW_LINE);
    };
    events.push(Event::UpdateTeamColor(index, color));
    Some(())
}

/// Debug text of the disabled `check_if_player_info_update_needed`.
///
/// Original: `$рoМe1`, game/_strings.js
const PLAYER_INFO_CHECK_DISABLED: &str = "CheckIfPlayerInfoUpdateNeeded has been disabled";

/// `i3` while the character has no single-player skin.
///
/// Original: literal in `$AOеоО`, game/scripts/frame2.js:24204–24204
const NO_SKIN: f64 = -1.0;

/// `char` of the hero with the first skin.
///
/// Original: literal in `$AOеоО`, game/scripts/frame2.js:24205–24205
const FIRST_SKIN_CHARACTER: f64 = 1.0;

/// The first skin.
///
/// Original: literal in `$AOеоО`, game/scripts/frame2.js:24206–24206
const FIRST_SKIN: f64 = 0.0;

/// `char` of the hero with the second skin.
///
/// Original: literal in `$AOеоО`, game/scripts/frame2.js:24207–24207
const SECOND_SKIN_CHARACTER: f64 = 3.0;

/// The second skin.
///
/// Original: literal in `$AOеоО`, game/scripts/frame2.js:24208–24208
const SECOND_SKIN: f64 = 1.0;

/// `check_if_player_info_update_needed`: it logs once (`traceOnce`, a
/// debug output) that it is disabled and returns.
///
/// Original: `$Т0оорA`, game/scripts/frame2.js:44542–44675
///
/// # Quirk
/// Every statement after the unconditional `return` at frame2.js:44545
/// (44547–44674, the health bar's info text) never runs.
fn check_if_player_info_update_needed(events: &mut Events) {
    events.debug_trace(PLAYER_INFO_CHECK_DISABLED);
}

/// Spawn character `index` now (the original receives the character).
/// The list entry of a player without a character (`list_only`) is left
/// alone. `None` where the original reads a missing character: the
/// character itself, or the local player's in single player.
///
/// The display receives, in source order: the clip's frames 3 then 2
/// when it was not spawned (frame2.js:24136–24137), the info text
/// (24140–24147), the name's text color from [`update_team_color`]
/// (24159), which writes `nick_color`, and the nick (24162), the health bar's visibility (24165–24202), the
/// single-player skin `update_player_color_sp` (`$0cТeо`, 2654) and the
/// palette and part models (24215–24265). A part model's frame change
/// throws where its clip has no such frame ([`crate::part_clip`]): the
/// spawn stops there with the exception recorded, before `changed_gun`
/// and `redraw_psi`. The local `s` (24161) is read by nothing.
///
/// Original: `$AOеоО`, game/scripts/frame2.js:24126–24272
/// Flash: `SpawnPlayerImmediately`, `flash/pb2_re34_fla/MainTimeline.as:22322`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn spawn_player_immediately(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let character = world.mens.get(slot(index)?)?;
    if character.list_only {
        return Some(());
    }
    if character.notspawned {
        events.push(Event::SpawnDisplay(index, SpawnStep::Frames));
    }
    events.push(Event::SpawnDisplay(index, SpawnStep::InfoText));
    if state.mp_mode {
        if character.idd == state.mp_myid {
            check_if_player_info_update_needed(events);
        }
    }
    let character = world.mens.get_mut(slot(index)?)?;
    character.notspawned = false;
    update_team_color(state, world, events, index)?;
    events.push(Event::SpawnDisplay(index, SpawnStep::Nick));
    let character = world.mens.get(slot(index)?)?;
    let is_alive = character.hea > 0.0;
    if state.mp_mode {
        let is_local = character.idd == state.mp_myid;
        show_multiplayer_gui(
            state,
            events,
            (index, character.isplayer, is_local),
            is_alive,
        );
    } else {
        let local_team = world.mens.get(slot(state.mp_myid)?)?.team;
        if character.team != local_team || !state.plazma_game {
            events.push(Event::GuiVisible(index, false));
        } else {
            show_gui(events, index, is_alive);
        }
        state.i3 = NO_SKIN;
        if character.char == FIRST_SKIN_CHARACTER {
            state.i3 = FIRST_SKIN;
        }
        if character.char == SECOND_SKIN_CHARACTER {
            state.i3 = SECOND_SKIN;
        }
        if state.i3 != NO_SKIN {
            events.push(Event::SpawnDisplay(index, SpawnStep::Skin(state.i3)));
        }
    }
    events.push(Event::SpawnDisplay(index, SpawnStep::Models));
    let character = world.mens.get(slot(index)?)?;
    let broken = crate::part_clip::Broken {
        legs: character.brk_legs,
        arms: character.brk_arms,
        body: character.brk_body,
        head: character.brk_head,
    };
    crate::part_clip::show_models(state, &character.models, broken)?;
    let idd = world.mens.get(slot(index)?)?.idd;
    changed_gun(state, world, events, idd)?;
    let idd = world.mens.get(slot(index)?)?.idd;
    redraw_psi(state, world, events, idd)
}

/// The health bar in multiplayer, frame2.js:24167–24188: hidden for a
/// bot, shown for a player, in anonymous mode only for the local one.
/// `subject` is the character index, its `isplayer` and whether it is the
/// local player.
#[expect(
    clippy::unnecessary_semicolon,
    reason = "Keep the original nested test"
)]
fn show_multiplayer_gui(
    state: &State,
    events: &mut Events,
    subject: (f64, bool, bool),
    is_alive: bool,
) {
    let (index, isplayer, is_local) = subject;
    if !isplayer {
        events.push(Event::GuiVisible(index, false));
    } else if state.anonymous_mode {
        if is_local {
            show_gui(events, index, is_alive);
        };
    } else {
        show_gui(events, index, is_alive);
    }
}

/// `gui.visible=true`, then `gui.alpha=1` while the character lives,
/// frame2.js:24175–24178 and the same lines at 24183–24186 and
/// 24198–24201.
fn show_gui(events: &mut Events, index: f64, is_alive: bool) {
    if is_alive {
        events.push(Event::ShowGui(index));
    } else {
        events.push(Event::GuiVisible(index, true));
    }
}
