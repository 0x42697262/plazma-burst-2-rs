//! The chat input of a level, in the key-down handler: Enter (and T in a
//! match) opens it, the keys type into it, Backspace takes the last
//! character back, and Enter sends the line: in single player as a chat
//! line and, outside a forced custom map with every campaign level passed,
//! as a command (the cheats); the commands `render 0`, `render 1`,
//! `bot 1`, `bot 0` and `kill` work on any single-player map.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, Sound, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::{ClipRef, Level};
use crate::site::Site;
use alloc::string::String;

/// T, which opens the chat in a match with `T_KEY_ACTION` 2 or 3.
pub const T_KEY: u32 = 84;

/// Enter, which opens the chat and sends its line.
pub const ENTER_KEY: u32 = 13;

/// Backspace, which takes the last character back.
const BACKSPACE_KEY: u32 = 8;

/// X, C and V, which with Ctrl cut, copy and paste the line.
const CLIPBOARD_KEYS: (u32, u32, u32) = (88, 67, 86);

/// `T_KEY_ACTION` or `ENTER_KEY_ACTION` that opens the chat.
const OPENS_CHAT: f64 = 2.0;

/// `T_KEY_ACTION` or `ENTER_KEY_ACTION` that opens the team chat.
const OPENS_TEAM_CHAT: f64 = 3.0;

/// `chat_mode` of the chat to everyone, `CHAT_MODE_ALL`.
const CHAT_MODE_ALL: f64 = 1.0;

/// `chat_mode` of the team chat, `CHAT_MODE_TEAM`.
const CHAT_MODE_TEAM: f64 = 2.0;

/// The label's left edge and the shift for the longer team prompt.
const LABEL_LEFT: f64 = 7.0;
const TEAM_SHIFT: f64 = 2.0;
const SAY_LABEL: (&str, &str) = ("#ffffff", "Say:");
const TEAM_LABEL: (&str, &str) = ("#FEFE67", "Team:");

/// Match chat and the local command which never goes to the server.
const DEATHMATCH: f64 = 1.0;
const KILL_COMMAND: &str = "-kill";
const RANKED: &str = "ranked";
const APPROVED: &str = "approved";
const RANKED_DELAY: f64 = 2000.0;
const RANKED_NOTICE: &str = "Waiting on ranked match delay...";
const CHAT_VISIBLE: f64 = 1.0;
const CHAT_WARNING: &str = "Note: You've said something, but you have ''DISPLAY CHAT'' set to ''NO'' in your Graphics & Gameplay settings.";
const WARNING_COLOR: &str = "#FFFF00";

/// The prompt a single-player chat line starts with, the global
/// `chat_prompt`: never assigned after its declaration.
const CHAT_PROMPT: &str = "unset@localhost:~$ ";

/// The characters the chat takes without a test of their code.
const CHAT_CHARACTERS: &str = " ,.'][{}:?!@#$%^*()_-+=1234567890qwertyuiopasdfghjklzxcvbnmQAZWSXEDCRFVBGTYHNMJUIKLOP;<>\"/\\|`~&";

/// The parts of a chat line of a forced custom map: the name's color, the
/// text's color, the end.
const CUSTOM_MAP_LINE: (&str, &str, &str) = (
    "<font color=\"#78DBE2\">",
    "</font><font color=\"#FFFFFF\">: ",
    "</font>",
);

/// The line of a command the game does not know.
const UNKNOWN_COMMAND: (&str, &str) = ("bash: ", ": command not found");

/// The line Enter gives before every campaign level is passed.
const ACCESS_DENIED: &str = "E: Access denied; complete all campaign levels first";

/// The two lines `ShowNoAch` adds.
const NO_ACHIEVEMENTS: (&str, &str) = (
    "<font color=\"#a16d4b\">WARNING: Use of cheats disables Achievements. You can clear all saved data at:</font>",
    "<font color=\"#a16d4b\"> Main menu &gt; Settings &amp; Performance &gt; Export game state &gt; Clear all saved data.</font>",
);

/// The commands of the chat in single player.
mod commands {
    /// `god` and `god 1`.
    pub(super) const GOD: (&str, &str) = ("god 1", "god");
    /// `god 0`.
    pub(super) const MORTAL: &str = "god 0";
    /// `gm`.
    pub(super) const ARCADE: &str = "gm";
    /// `grow`, `shrink`, `grow enemies`, `shrink enemies`.
    pub(super) const SCALES: (&str, &str, &str, &str) =
        ("grow", "shrink", "grow enemies", "shrink enemies");
    /// `give <model>`.
    pub(super) const GIVE: &str = "give ";
    /// `skin enemies <model>` and `skin <model>`.
    pub(super) const SKINS: (&str, &str) = ("skin enemies ", "skin ");
    /// `quick start`.
    pub(super) const QUICK_START: &str = "quick start";
    /// `hero1skin ` and `hero2skin `.
    pub(super) const HERO_SKINS: (&str, &str) = ("hero1skin ", "hero2skin ");
    /// `no players`, `no barrels`, `no vehicles`, `no lights`, `no lamps`,
    /// `no guns`.
    pub(super) const EMPTIES: [&str; 6] = [
        "no players",
        "no barrels",
        "no vehicles",
        "no lights",
        "no lamps",
        "no guns",
    ];
    /// `debug`, `debug 1`, `debug 0`.
    pub(super) const DEBUG: (&str, &str, &str) = ("debug", "debug 1", "debug 0");
    /// `headshot`.
    pub(super) const HEADSHOT: &str = "headshot";
    /// `friends`, `dm`, `kill enemies`.
    pub(super) const TEAMS: (&str, &str, &str) = ("friends", "dm", "kill enemies");
    /// `hyper jump`.
    pub(super) const HYPER_JUMP: &str = "hyper jump";
    /// The speeds: each command and its multiple of the default frame
    /// rate; `normal` ends the unlimited frame rate.
    pub(super) const SPEEDS: [(&str, f64); 10] = [
        ("over fast", 5.0),
        ("uber fast", 4.0),
        ("extra fast", 3.0),
        ("very fast", 2.0),
        ("faster", 1.5),
        ("fast", 1.25),
        ("normal", 1.0),
        ("slow", 0.75),
        ("slower", 0.5),
        ("very slow", 0.25),
    ];
    /// `normal`.
    pub(super) const NORMAL: &str = "normal";
    /// The zooms and their `game_scale`.
    pub(super) const ZOOMS: [(&str, f64); 4] = [
        ("zoom 100", 1.0),
        ("zoom 200", 2.0),
        ("zoom 50", 0.5),
        ("zoom 25", 0.25),
    ];
    /// `give all`.
    pub(super) const GIVE_ALL: &str = "give all";
    /// `render 0`, `render 1`.
    pub(super) const RENDER: (&str, &str) = ("render 0", "render 1");
    /// `bot 1`, `bot 0`.
    pub(super) const BOT: (&str, &str) = ("bot 1", "bot 0");
    /// `kill`.
    pub(super) const KILL: &str = "kill";
}

/// The scale of `grow` and `shrink`.
const GROWTH: f64 = 1.25;

/// The health multiple of `god` and `god 0`.
const GOD_HEALTH: f64 = 100_000.0;

/// `cmpg_money` after `quick start`.
const QUICK_START_MONEY: f64 = 999_999.0;

/// `levels_total`, never assigned after its declaration.
const LEVELS_TOTAL: f64 = 42.0;

/// The upgrade of a gun `give` makes.
const GIVEN_UPGRADE: f64 = 3.0;

/// `command` of a gun `give` makes: none.
const NO_COMMAND: f64 = -1.0;

/// `stability` after `headshot`.
const HEADSHOT_STABILITY: f64 = -2.0;

/// How far `headshot` throws the head up, and back per `side`.
const HEADSHOT_THROW: (f64, f64) = (10.0, 5.0);

/// `toy` after `hyper jump`.
const HYPER_JUMP_SPEED: f64 = -25.0;

/// `default_fps`, a getter of `globalThis` that always returns 30.
const DEFAULT_FPS: f64 = 30.0;

/// The chat input's globals the key handler reads and writes.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatInput {
    /// `chat_mode`: 1 for everyone where it is declared, 2 for the team.
    pub chat_mode: f64,
    /// `ENTER_KEY_ACTION`, a saved setting: 3 by default.
    pub enter_key_action: f64,
    /// `T_KEY_ACTION`, a saved setting: 2 by default.
    pub t_key_action: f64,
    /// `dev_mode`: `false` where it is declared and never set.
    pub dev_mode: bool,
    /// `chat_input_box.visible`.
    pub box_shown: bool,
    /// `chat_input_box.mode_label.currentFrame`, the frame of the box's
    /// "Say:" or "Team:" label: 1 where the label is made.
    pub box_mode_frame: f64,
    /// The label's text color after its frame callback.
    pub label_color: &'static str,
    /// The prompt written by the frame callback.
    pub label_text: &'static str,
    /// The left edge of the prompt within the input box.
    pub label_horizontal: f64,
    /// The clipboard calls of Ctrl+X, Ctrl+C and Ctrl+V whose promises
    /// the page has not settled yet, in the order they were made: the
    /// host takes them ([`take_clipboard_calls`]) and settles each later
    /// ([`clipboard_settled`]).
    pub clipboard_calls: alloc::vec::Vec<ClipboardCall>,
}

/// A call of `navigator.clipboard` the chat made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardCall {
    /// `writeText(text)` of Ctrl+X: once written, the line is emptied.
    Cut(String),
    /// `writeText(text)` of Ctrl+C: once written, nothing more.
    Copy(String),
    /// `readText()` of Ctrl+V: once read, the text is added to the line.
    Paste,
}

/// How the clipboard settled a call's promise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardResult {
    /// Fulfilled: written, or read with this text (empty for a write).
    Done(String),
    /// Rejected (no permission, no focus): the `then` callback does not
    /// run, and the page reports the unhandled rejection.
    Refused,
}

/// The clipboard calls made since the last take, oldest first.
pub fn take_clipboard_calls(state: &mut State) -> alloc::vec::Vec<ClipboardCall> {
    core::mem::take(&mut state.chat_input.clipboard_calls)
}

/// The `then` callback of a settled clipboard call, its own task: a cut
/// empties the line, a copy does nothing, a paste adds the text read;
/// the box shows the line ([`ScreenEvent::ChatInputText`]). A refused
/// call runs nothing.
pub fn clipboard_settled(
    state: &mut State,
    events: &mut Events,
    call: &ClipboardCall,
    result: ClipboardResult,
) {
    let ClipboardResult::Done(text) = result else {
        return;
    };
    let start = &mut state.main_timeline.level_start;
    match call {
        ClipboardCall::Cut(_) => {
            start.gamechat_input_text = String::new();
            update_input_text(state, events);
        }
        ClipboardCall::Copy(_) => {}
        ClipboardCall::Paste => {
            start.gamechat_input_text.push_str(&text);
            update_input_text(state, events);
        }
    }
}

impl Default for ChatInput {
    fn default() -> Self {
        Self {
            chat_mode: CHAT_MODE_ALL,
            enter_key_action: OPENS_TEAM_CHAT,
            t_key_action: OPENS_CHAT,
            dev_mode: false,
            box_shown: false,
            box_mode_frame: LABEL_FIRST_FRAME,
            label_color: SAY_LABEL.0,
            label_text: SAY_LABEL.1,
            label_horizontal: LABEL_LEFT,
            clipboard_calls: alloc::vec::Vec::new(),
        }
    }
}

/// The first frame of a clip, which a new clip shows.
pub const LABEL_FIRST_FRAME: f64 = 1.0;

/// The frames of the chat input's label, a text field, which has the 30
/// frames of every clip.
const LABEL_TOTAL_FRAMES: f64 = 30.0;

/// The frame `gotoAndStop(frame)` of the chat input's label shows: the
/// number kept between the first and the last frame.
fn label_frame(frame: f64) -> f64 {
    crate::contact::js_max(
        LABEL_FIRST_FRAME,
        crate::contact::js_min(LABEL_TOTAL_FRAMES, frame),
    )
}

impl ChatInput {
    /// Setting the mode label's frame runs its callback even when the frame is unchanged.
    pub fn set_label_frame(&mut self, frame: f64) {
        self.box_mode_frame = label_frame(frame);
        if self.box_mode_frame == LABEL_FIRST_FRAME {
            self.label_color = SAY_LABEL.0;
            self.label_text = SAY_LABEL.1;
            self.label_horizontal = LABEL_LEFT;
        } else {
            self.label_color = TEAM_LABEL.0;
            self.label_text = TEAM_LABEL.1;
            self.label_horizontal = LABEL_LEFT - TEAM_SHIFT;
        }
    }
}

/// A key that went down, as the handler reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    /// `event.keyCode`.
    pub code: u32,
    /// `event.key`, the key's text; `None` where the page did not say.
    pub key: Option<String>,
    /// `event.ctrlKey`.
    pub ctrl: bool,
}

impl KeyPress {
    /// A key with no text and Ctrl up.
    #[must_use]
    pub fn code(code: u32) -> Self {
        Self {
            code,
            key: None,
            ctrl: false,
        }
    }
}

/// The chat keys of `T_KEY_ACTION` and `ENTER_KEY_ACTION`: whether the key
/// opens the chat, and whether it opens the team chat.
#[must_use]
pub fn chat_actions(state: &State, is_t_key: bool, is_enter: bool) -> (bool, bool) {
    let mut opens = false;
    let mut opens_team = false;
    let chat = &state.chat_input;
    if is_t_key {
        if chat.t_key_action == OPENS_CHAT {
            opens = true;
        }
        if chat.t_key_action == OPENS_TEAM_CHAT {
            opens_team = true;
        }
    } else if is_enter {
        if chat.enter_key_action == OPENS_CHAT {
            opens = true;
        }
        if chat.enter_key_action == OPENS_TEAM_CHAT {
            opens_team = true;
        }
    }
    (opens, opens_team)
}

/// Enter or a chat key: with the chat open, Enter sends its line
/// ([`send_line`]) and the box hides; else the chat opens where every
/// campaign level is passed, in a match, on a forced custom map or in dev
/// mode, and otherwise a line says access is denied. `None` where a
/// callee stops.
pub fn enter(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    code: u32,
    (opens, opens_team): (bool, bool),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.main_timeline.level_start.mp_chat_input && code == ENTER_KEY {
        state.main_timeline.level_start.mp_chat_input = false;
        events.push(Event::Screen(ScreenEvent::ChatInputText(String::new())));
        send_line(state, world, level, events, clock)?;
        state.chat_input.box_shown = false;
        events.push(Event::Screen(ScreenEvent::HideChatInput));
    } else {
        let may_chat = state.campaign.levels_passed >= LEVELS_TOTAL
            || state.mp_mode
            || state.force_custom_map
            || state.chat_input.dev_mode;
        if may_chat {
            if opens_team || opens {
                let team_only = (state.mp_mode || state.chat_input.dev_mode) && opens;
                open_chat(state, events, "", team_only);
            }
        } else {
            crate::chat_message::chat_new_message(state, events, ACCESS_DENIED)?;
        }
    }
    Some(())
}

/// The line is sent: in single player (or the commands `bot 1` and
/// `bot 0` in a match) a line with text is said, on a forced custom map
/// as a chat line with the player's name, else as a command
/// ([`run_command`]); then the commands every single-player map takes run
/// ([`run_map_commands`]). `None` where a callee stops.
///
/// In a match, `-kill` is handled locally; only nonempty chat is sent.
fn send_line(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let text = state.main_timeline.level_start.gamechat_input_text.clone();
    let (bot_on, bot_off) = commands::BOT;
    if !state.mp_mode || text == bot_on || text == bot_off {
        if !text.is_empty() {
            if state.force_custom_map {
                let (name_color, text_color, end) = CUSTOM_MAP_LINE;
                let name = level.characters.get(slot(state.mp_myid)?)?.nickname.clone();
                let mut line = String::from(name_color);
                line.push_str(&name);
                line.push_str(text_color);
                line.push_str(&text);
                line.push_str(end);
                crate::chat_message::chat_new_message(state, events, &line)?;
                crate::positioned_sound::play_sound_full(state, events, Sound::Chat)?;
                user_says(state, world, level, events, clock, &text)?;
            } else if !state.mp_mode {
                let mut line = String::from(CHAT_PROMPT);
                line.push_str(&text);
                crate::chat_message::chat_new_message(state, events, &line)?;
                run_command(state, world, level, events, clock, &text)?;
            }
        }
        return run_map_commands(state, world, events, clock, &text);
    }
    state.ok = true;
    if text == KILL_COMMAND {
        if is_approved_ranked(state) {
            ranked_kill(state, world, events, clock)?;
        } else {
            kill_local(state, world, events, clock)?;
        }
        state.ok = false;
    }
    if state.ok && !text.is_empty() {
        send_chat(state, clock)?;
        if state.chat.display_chat < CHAT_VISIBLE && state.mp_mode {
            crate::trigger::dialog_say(state, events, CHAT_WARNING, String::from(WARNING_COLOR))?;
        }
    }
    Some(())
}

/// The ranked and approved flags of the current match, tested in order.
fn is_approved_ranked(state: &State) -> bool {
    state
        .multiplayer
        .match_details
        .as_ref()
        .is_some_and(|details| details.get(RANKED).is_truthy() && details.get(APPROVED).is_truthy())
}

/// The ranked delay applies only to a living local player.
fn ranked_kill(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.mp_mode
        && is_approved_ranked(state)
        && !state.mp_spectator
        && slot(state.mp_myid)
            .and_then(|index| world.mens.get(index))
            .is_some_and(|player| player.hea > 0.0)
    {
        crate::respawn::respawn_at::set_timeout(
            state,
            crate::respawn::TimeoutCall::RankedKill,
            RANKED_DELAY,
            &mut || clock(),
        );
        crate::chat_message::chat_new_message(state, events, RANKED_NOTICE)?;
    } else {
        finish_ranked_kill(state, world, events, clock)?;
    }
    Some(())
}

/// The ranked callback tests the slot again when the delay ends.
pub(crate) fn finish_ranked_kill(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if slot(state.mp_myid)
        .and_then(|index| world.mens.get(index))
        .is_some()
    {
        kill_local(state, world, events, clock)?;
    }
    Some(())
}

/// Clear head health, apply the hit and clear total health.
fn kill_local(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    world.mens.get_mut(slot(state.mp_myid)?)?.hp_head = 0.0;
    crate::hurt::hurt(state, world, events, state.mp_myid, 1.0, clock)?;
    world.mens.get_mut(slot(state.mp_myid)?)?.hea = 0.0;
    Some(())
}

/// Close the input and send the selected destination and unchanged line.
fn send_chat(state: &mut State, clock: &dyn Fn() -> f64) -> Option<()> {
    state.main_timeline.level_start.mp_chat_input = false;
    let destination = if state.game_mode == DEATHMATCH && !state.mp_spectator {
        CHAT_MODE_ALL
    } else {
        state.chat_input.chat_mode
    };
    let message = [
        crate::multiplayer::SendPart::Number(crate::multiplayer::MessageType::Chat.number()),
        crate::multiplayer::encoded(destination),
        crate::multiplayer::SendPart::Text(
            state.main_timeline.level_start.gamechat_input_text.clone(),
        ),
    ];
    crate::multiplayer::event(
        state,
        &message,
        &mut crate::multiplayer::SendClock(&mut || clock()),
    )
    .ok()?;
    state.chat_input.box_shown = false;
    Some(())
}

/// `user_says(id, text)`: with a chat trigger set (`user_says_trigger`),
/// the speaker and the line are kept and the trigger runs.
fn user_says(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    text: &str,
) -> Option<()> {
    let speaker = state.mp_myid;
    user_says_as(state, world, level, events, clock, speaker, text)
}

/// `user_says(sender, text)`: with a chat trigger set
/// (`user_says_trigger`), `sender` and `text` are kept and the trigger
/// runs.
pub(crate) fn user_says_as(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    sender: f64,
    text: &str,
) -> Option<()> {
    if level.user_says_trigger >= 0.0 {
        state.user_says_id = crate::level_variables::VariableValue::Number(sender);
        state.user_says_text = crate::level_variables::VariableValue::Text(String::from(text));
        let trigger = level.user_says_trigger;
        crate::trigger::exec_trigger(
            &mut crate::trigger::Game {
                state,
                world,
                level,
                events,
                clock: crate::trigger::Clock(clock, None),
            },
            &crate::region::UseTarget::Index(trigger),
        )?;
    }
    Some(())
}

/// A command of single player outside a forced custom map: each known
/// command runs (`ok` false after it); an unknown one gives the line
/// `bash: … : command not found`, a known one turns the badges off; a
/// cheat shows the warning and saves; then the line is said. `give all`
/// makes every gun of the list `inventory_c`, the loop variable `i` a
/// `var` local of the handler.
#[expect(
    clippy::too_many_lines,
    reason = "One branch per command, as the original"
)]
fn run_command(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    text: &str,
) -> Option<()> {
    state.ok = true;
    let myid = state.mp_myid;
    let (god_on, god) = commands::GOD;
    if text == god_on || text == god {
        let player = world.mens.get_mut(slot(myid)?)?;
        player.hmax *= GOD_HEALTH;
        player.hea = player.hmax;
        if player.dead {
            player.dead = false;
        }
        if player.dying {
            player.dying = false;
        }
        crate::limb_break::hurt_nopain(state, world, events, myid, clock)?;
        state.ok = false;
    }
    if text == commands::ARCADE {
        state.arcade_game_mode = !state.arcade_game_mode;
        state.ok = false;
    }
    let (grow, shrink, grow_enemies, shrink_enemies) = commands::SCALES;
    if text == grow {
        scale_player(state, world, level, events, slot(myid)?, Growth::Grow)?;
        state.game_scale /= GROWTH;
        state.main_timeline.load_input.im_a_cheater = true;
        state.ok = false;
    }
    if text == shrink {
        scale_player(state, world, level, events, slot(myid)?, Growth::Shrink)?;
        state.game_scale *= GROWTH;
        state.main_timeline.load_input.im_a_cheater = true;
        state.ok = false;
    }
    if text == grow_enemies {
        scale_enemies(state, world, level, events, Growth::Grow)?;
        state.main_timeline.load_input.im_a_cheater = true;
        state.ok = false;
    }
    if text == shrink_enemies {
        scale_enemies(state, world, level, events, Growth::Shrink)?;
        state.main_timeline.load_input.im_a_cheater = true;
        state.ok = false;
    }
    if let Some(model) = text.strip_prefix(commands::GIVE) {
        give_gun(
            state,
            world,
            level,
            model,
            crate::script_value::ScriptValue::Number(GIVEN_UPGRADE),
        )?;
        state.main_timeline.load_input.im_a_cheater = true;
        state.ok = false;
    }
    skin_commands(state, world, level, events, text)?;
    if text == commands::QUICK_START {
        state.campaign.cmpg_money = QUICK_START_MONEY;
        if state.campaign.levels_passed < LEVELS_TOTAL {
            state.campaign.levels_passed = LEVELS_TOTAL;
        }
        state.main_timeline.load_input.im_a_cheater = true;
        state.ok = false;
    }
    hero_skin_commands(state, events, text);
    empty_commands(state, text);
    let (debug, debug_on, debug_off) = commands::DEBUG;
    if text == debug || text == debug_on {
        state.main_debug_mode = true;
        state.ok = false;
    }
    if text == debug_off {
        state.main_debug_mode = false;
        state.ok = false;
    }
    if text == commands::MORTAL {
        let player = world.mens.get_mut(slot(myid)?)?;
        player.hea /= GOD_HEALTH;
        player.hmax /= GOD_HEALTH;
        crate::limb_break::hurt_nopain(state, world, events, myid, clock)?;
        state.ok = false;
    }
    if text == commands::HEADSHOT {
        headshot(state, world, events, clock)?;
        state.ok = false;
    }
    team_commands(state, world, events, clock, text)?;
    if text == commands::HYPER_JUMP {
        world.mens.get_mut(slot(myid)?)?.toy = HYPER_JUMP_SPEED;
        state.ok = false;
    }
    for (command, multiple) in commands::SPEEDS {
        if text == command {
            state.frame_rate.mp_fps = DEFAULT_FPS * multiple;
            state.ok = false;
            state.frame_rate.sp_unlimit_framerate = command != commands::NORMAL;
        }
    }
    for (command, scale) in commands::ZOOMS {
        if text == command {
            state.game_scale = scale;
            state.ok = false;
        }
    }
    if text == commands::GIVE_ALL {
        let mut index = 0;
        while index < state.campaign.inventory_c.len() {
            let item = state.campaign.inventory_c.get(index)?.clone();
            give_gun(state, world, level, &item.model, item.upg)?;
            index += 1;
        }
        if !state.force_custom_map {
            state.main_timeline.load_input.im_a_cheater = true;
        }
        state.ok = false;
    }
    if state.ok {
        let (start, end) = UNKNOWN_COMMAND;
        let mut line = String::from(start);
        line.push_str(text);
        line.push_str(end);
        crate::chat_message::chat_new_message(state, events, &line)?;
        crate::positioned_sound::play_sound_full(state, events, Sound::Chat)?;
    } else {
        state.main_timeline.level_start.badges_enabled = false;
    }
    if state.main_timeline.load_input.im_a_cheater {
        show_no_achievements(state, events)?;
        events.push(Event::SaveGame);
    }
    user_says(state, world, level, events, clock, text)
}

/// Whether a scale command grows or shrinks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Growth {
    /// The scale times 1.25, the health times 1.25 squared.
    Grow,
    /// The scale over 1.25, the health over 1.25 squared.
    Shrink,
}

/// `set_player_scale(mens[at], mens[at].scale*1.25)` (or `/1.25`), then
/// the most health and the health times (or over) `1.25*1.25`.
fn scale_player(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    at: usize,
    growth: Growth,
) -> Option<()> {
    let current = world
        .mens
        .get(at)?
        .scale_number(&state.level_variables.arrays);
    let scale = match growth {
        Growth::Grow => current * GROWTH,
        Growth::Shrink => current / GROWTH,
    };
    crate::character_scale::set_player_scale(
        state,
        world,
        level,
        events,
        at,
        crate::level_variables::VariableValue::Number(scale),
    )?;
    let player = world.mens.get_mut(at)?;
    match growth {
        Growth::Grow => {
            player.hmax *= GROWTH * GROWTH;
            player.hea *= GROWTH * GROWTH;
        }
        Growth::Shrink => {
            player.hmax /= GROWTH * GROWTH;
            player.hea /= GROWTH * GROWTH;
        }
    }
    Some(())
}

/// Every character but the local player grows or shrinks; the loop
/// variable is a `var` local of the handler.
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
fn scale_enemies(
    state: &mut State,
    world: &mut World,
    level: &Level,
    events: &mut Events,
    growth: Growth,
) -> Option<()> {
    let mut index = 0.0;
    while index < state.playerstotal {
        if index != state.mp_myid {
            scale_player(state, world, level, events, slot(index)?, growth)?;
        }
        index += 1.0;
    }
    Some(())
}

/// `mc=make_gun_by_class(model, {x, y, upg, command:-1})` at the local
/// player's place.
fn give_gun(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    model: &str,
    upgrade: crate::script_value::ScriptValue,
) -> Option<()> {
    let player = world.mens.get(slot(state.mp_myid)?)?;
    let params = crate::map_load::gun::GunParams {
        position_horizontal: player.position_horizontal,
        position_vertical: player.position_vertical,
        upg: upgrade,
        command: crate::script_value::ScriptValue::Number(NO_COMMAND),
        onshot: None,
        speed_multiplier: None,
        recoil_multiplier: None,
        knockback_multiplier: crate::level_variables::VariableValue::Undefined,
        projectile_scale: None,
        start: None,
    };
    let mut map_events = alloc::vec::Vec::new();
    let made = crate::map_load::gun::make_gun_by_class(
        state,
        world,
        level,
        &crate::map_load::level::MapText::Text(String::from(model)),
        &params,
        &mut map_events,
    )
    .ok()?;
    state.mc = match made {
        Some(at) => ClipRef::Gun(at),
        None => ClipRef::Null,
    };
    Some(())
}

/// `skin enemies <model>`: every character but the local player (the loop
/// variable `i` a `var` local of the handler); else `skin <model>`: the
/// local player. Each becomes character `int(model)` ([`reskin`]); the
/// command leaves `ok` as it is.
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
fn skin_commands(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    text: &str,
) -> Option<()> {
    let (enemies, own) = commands::SKINS;
    if let Some(model) = text.strip_prefix(enemies) {
        let mut index = 0.0;
        while index < state.playerstotal {
            if index != state.mp_myid {
                reskin(state, world, level, events, index, model)?;
            }
            index += 1.0;
        }
    } else if let Some(model) = text.strip_prefix(own) {
        let index = state.mp_myid;
        reskin(state, world, level, events, index, model)?;
    }
    Some(())
}

/// `mdl=int(model)`, `mc=mens[index]`: its palette is cleared, its
/// character and every part become `mdl`, it shows, its properties are
/// set again and it spawns at once. A character that does not exist
/// throws at its palette.
fn reskin(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    index: f64,
    model: &str,
) -> Option<()> {
    let model = match crate::map_load::second_pass::int_of_text(model) {
        crate::map_load::second_pass::CharacterNumber::Number(number) => {
            crate::map_load::character::CharacterValue::number(number)
        }
        crate::map_load::second_pass::CharacterNumber::Custom(text) => {
            crate::map_load::character::CharacterValue::Text(text)
        }
    };
    let Some(at) = slot(index).filter(|at| world.mens.get(*at).is_some()) else {
        state.mc = ClipRef::Undefined;
        return crate::thrown::throw(state, Site::Reskin);
    };
    state.mc = ClipRef::Character(at);
    let record = level.characters.get_mut(at)?;
    for entry in (0..PALETTE_ENTRIES).rev() {
        *record.palette.get_mut(entry)? = String::from(NO_COLOR);
    }
    let character = world.mens.get_mut(at)?;
    crate::map_load::character::set_character_value(character, model);
    character.models = crate::map_load::character::PartModels::all(
        &crate::map_load::character::character_value(character),
    );
    character.alpha = 1.0;
    let input = &state.main_timeline.load_input;
    let skin = crate::map_load::char_props::CharPropsInput {
        skin_model: [
            input.skin_model.first().cloned().unwrap_or_default(),
            input.skin_model.get(1).cloned().unwrap_or_default(),
        ],
    };
    let mut map_events = alloc::vec::Vec::new();
    crate::map_load::char_props::update_char_props(
        state,
        world,
        level,
        at,
        false,
        &skin,
        &mut map_events,
    )
    .ok()?;
    events.push(Event::LoadMap(map_events));
    crate::spawn::spawn_player_immediately(state, world, events, index)
}

/// The entries of `palette` the skin commands set, `palette[0]` to
/// `palette[3]`.
const PALETTE_ENTRIES: usize = 4;

/// The palette text that leaves a part its own colors.
const NO_COLOR: &str = "-";

/// `hero1skin <n>` and `hero2skin <n>`: the hero's model is the number
/// after the first space, which is traced.
fn hero_skin_commands(state: &mut State, events: &mut Events, text: &str) {
    let (first, second) = commands::HERO_SKINS;
    for (hero, command) in [(0, first), (1, second)] {
        if text.contains(command) {
            let number = crate::script_text::parse_int(text.split(' ').nth(1).unwrap_or(""));
            let models = &mut state.main_timeline.load_input.skin_model;
            if let Some(model) = models.get_mut(hero) {
                *model = crate::map_load::character::CharacterValue::number(number);
            }
            events.push(Event::Trace(crate::number_text::number_to_string(number)));
            state.ok = false;
        }
    }
}

/// `no players`, `no barrels`, `no vehicles`, `no lights` or `no lamps`,
/// `no guns`.
fn empty_commands(state: &mut State, text: &str) {
    let [players, barrels, vehicles, lights, lamps, guns] = commands::EMPTIES;
    if text == players {
        state.playerstotal = 1.0;
        state.mp_myid = 0.0;
        state.ok = false;
    }
    if text == barrels {
        state.barrelstotal = 0.0;
        state.ok = false;
    }
    if text == vehicles {
        state.vehiclestotal = 0.0;
        state.ok = false;
    }
    if text == lights || text == lamps {
        state.lampstotal = 0.0;
        state.ok = false;
    }
    if text == guns {
        state.gunstotal = 0.0;
        state.ok = false;
    }
}

/// `headshot`: the local player's head loses its health through `hurt`,
/// the health comes back, the player stands up stunned and the head is
/// thrown.
fn headshot(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let myid = state.mp_myid;
    state.xx = world.mens.get(slot(myid)?)?.hea;
    world.mens.get_mut(slot(myid)?)?.hp_head = 0.0;
    crate::hurt::hurt(state, world, events, myid, 1.0, clock)?;
    let health = state.xx;
    let player = world.mens.get_mut(slot(myid)?)?;
    player.hea = health;
    player.dead = false;
    player.dying = false;
    player.stability = HEADSHOT_STABILITY;
    let (up, back) = HEADSHOT_THROW;
    let head = slot(player.b_head_end?)?;
    let side = player.side;
    *world.atoms.atoy.get_mut(head)? -= up;
    *world.atoms.atox.get_mut(head)? -= side * back;
    Some(())
}

/// `friends`, `dm` and `kill enemies`; the loop variable `i` is a `var`
/// local of the handler (it declares `var i` for `skin enemies`), so the
/// global `i` stays as it is.
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
fn team_commands(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    text: &str,
) -> Option<()> {
    let (friends, deathmatch, kill_enemies) = commands::TEAMS;
    if text == friends {
        let mut index = 0.0;
        while index < state.playerstotal {
            let player = world.mens.get_mut(slot(index)?)?;
            if player.io {
                player.team = 0.0;
            }
            index += 1.0;
        }
        state.ok = false;
    }
    if text == deathmatch {
        let mut index = 0.0;
        while index < state.playerstotal {
            let player = world.mens.get_mut(slot(index)?)?;
            if player.io {
                player.team = index;
            }
            index += 1.0;
        }
        state.ok = false;
    }
    if text == kill_enemies {
        let mut index = 0.0;
        while index < state.playerstotal {
            if world.mens.get(slot(index)?)?.io {
                let own_team = world.mens.get(slot(state.mp_myid)?)?.team;
                let player = world.mens.get_mut(slot(index)?)?;
                if player.team != own_team {
                    player.hea = 0.0;
                    crate::limb_break::hurt_nopain(state, world, events, index, clock)?;
                }
            }
            index += 1.0;
        }
        state.ok = false;
    }
    Some(())
}

/// The commands of any single-player map: `render 0` and `render 1` hide
/// and show the level's layers, `bot 1` and `bot 0` turn the half bot on
/// and off (in a match `bot 1` also makes the bots easy), `kill` kills
/// the local player.
fn run_map_commands(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    text: &str,
) -> Option<()> {
    let (render_off, render_on) = commands::RENDER;
    if text == render_off {
        state.main_timeline.game_visible = false;
        events.push(Event::Screen(ScreenEvent::LayersVisible(false)));
        events.push(Event::Screen(ScreenEvent::SkyVisible(false)));
    }
    if text == render_on {
        state.main_timeline.game_visible = true;
        events.push(Event::Screen(ScreenEvent::LayersVisible(true)));
        events.push(Event::Screen(ScreenEvent::SkyVisible(true)));
    }
    let (bot_on, bot_off) = commands::BOT;
    if text == bot_on {
        state.mp_half_bot = true;
        if state.mp_mode {
            state.easy_mode = true;
            state.pro_bots = false;
            state.low_hps = false;
        }
    }
    if text == bot_off {
        state.mp_half_bot = false;
    }
    if text == commands::KILL {
        let myid = state.mp_myid;
        world.mens.get_mut(slot(myid)?)?.hp_head = 0.0;
        crate::hurt::hurt(state, world, events, myid, 1.0, clock)?;
        world.mens.get_mut(slot(myid)?)?.hea = 0.0;
    }
    Some(())
}

/// `ShowNoAch()`: unless a custom map is forced, two lines warn that
/// cheats disable the achievements.
fn show_no_achievements(state: &mut State, events: &mut Events) -> Option<()> {
    if !state.force_custom_map {
        let (first, second) = NO_ACHIEVEMENTS;
        crate::chat_message::chat_new_message(state, events, first)?;
        crate::chat_message::chat_new_message(state, events, second)?;
    }
    Some(())
}

/// `open_chat(text, team_only)`: the chat input opens with `text`, to the
/// team or to everyone.
pub fn open_chat(state: &mut State, events: &mut Events, text: &str, team_only: bool) {
    state.main_timeline.level_start.mp_chat_input = true;
    if team_only {
        state.chat_input.chat_mode = CHAT_MODE_TEAM;
    } else {
        state.chat_input.chat_mode = CHAT_MODE_ALL;
    }
    events.push(Event::Screen(ScreenEvent::ChatInputText(String::from(
        text,
    ))));
    state.main_timeline.level_start.gamechat_input_text = String::from(text);
    events.push(Event::Screen(ScreenEvent::ChatInputMode(
        state.chat_input.chat_mode,
    )));
    state.chat_input.set_label_frame(state.chat_input.chat_mode);
    state.chat_input.box_shown = true;
}

/// A key while the chat is open: Backspace takes the last character back;
/// with Ctrl, X, C and V cut, copy and paste through the clipboard, whose
/// promises the page settles later ([`ClipboardCall`],
/// [`clipboard_settled`]); any other key whose text is a chat character
/// is added. The box shows the text ([`ScreenEvent::ChatInputText`]).
/// `None` where the original throws (one character outside the list,
/// whose test reads an undeclared `code`) or where the page gave no key
/// text.
pub fn type_key(state: &mut State, events: &mut Events, press: &KeyPress) -> Option<()> {
    let start = &mut state.main_timeline.level_start;
    if press.code == BACKSPACE_KEY {
        let mut units: alloc::vec::Vec<u16> = start.gamechat_input_text.encode_utf16().collect();
        units.pop();
        start.gamechat_input_text = String::from_utf16_lossy(&units);
        update_input_text(state, events);
        return Some(());
    }
    let (cut, copy, paste) = CLIPBOARD_KEYS;
    let line = &state.main_timeline.level_start.gamechat_input_text;
    if press.ctrl && press.code == cut {
        let call = ClipboardCall::Cut(line.clone());
        state.chat_input.clipboard_calls.push(call);
        return Some(());
    }
    if press.ctrl && press.code == copy {
        let call = ClipboardCall::Copy(line.clone());
        state.chat_input.clipboard_calls.push(call);
        return Some(());
    }
    if press.ctrl && press.code == paste {
        state.chat_input.clipboard_calls.push(ClipboardCall::Paste);
        return Some(());
    }
    let key = press.key.as_deref()?;
    if is_chat_character(state, key)? {
        state
            .main_timeline
            .level_start
            .gamechat_input_text
            .push_str(key);
        update_input_text(state, events);
    }
    Some(())
}

/// The box shows the text, emojis replaced; display only.
fn update_input_text(state: &State, events: &mut Events) {
    events.push(Event::Screen(ScreenEvent::ChatInputText(
        state.main_timeline.level_start.gamechat_input_text.clone(),
    )));
}

/// Whether `text` is one character of the chat: a text of one UTF-16
/// unit in the list; any other single unit reaches the test of its code,
/// which reads an undeclared `code` and throws.
fn is_chat_character(state: &mut State, text: &str) -> Option<bool> {
    if text.encode_utf16().count() != 1 {
        return Some(false);
    }
    if CHAT_CHARACTERS.contains(text) {
        return Some(true);
    }
    crate::thrown::throw(state, Site::ChatCharacter)
}
