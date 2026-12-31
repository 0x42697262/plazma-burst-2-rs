//! The globals the level start `StartGame` writes that no other field of
//! [`crate::contact::State`], [`crate::atom::World`] or
//! [`crate::map_load::level::Level`] holds. The simulation reads none of
//! them; each is kept so that the level start writes every global it names.
//! Names follow the decompiled Flash game's frame 18, which sets them in the
//! same order.
use crate::script_value::ScriptValue;

/// A property key of `trigger_to_key_binds_down` or `_up`: the key code
/// `Keyboard[name]` gives, or `"undefined"`, the key of a name `Keyboard`
/// lacks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BindKey {
    /// A key code, the key `String(code)`.
    Code(f64),
    /// The key `"undefined"`, which no key code reads.
    Undefined,
}

/// The level start's own globals.
#[derive(Debug, Clone, Default, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is a global of the original"
)]
pub struct LevelStart {
    /// `trigger_to_key_binds_down`: key codes and the trigger a key press
    /// runs, an object a trigger fills and the key handler reads; emptied
    /// at each level start. Its properties in the order they were added;
    /// a key handler runs a value that is not `undefined`.
    pub trigger_to_key_binds_down: alloc::vec::Vec<(BindKey, ScriptValue)>,
    /// `trigger_to_key_binds_up`, the same for a key release.
    pub trigger_to_key_binds_up: alloc::vec::Vec<(BindKey, ScriptValue)>,
    /// `images_loaded`: custom images whose download finished; 0 at a
    /// level start.
    pub images_loaded: f64,
    /// `images_data_loaded`: bytes of custom images received; 0 at a
    /// level start.
    pub images_data_loaded: f64,
    /// `images_ready_to_render`; 0 at a level start.
    pub images_ready_to_render: f64,
    /// `images_finished_loading`; 0 at a level start.
    pub images_finished_loading: f64,
    /// `allow_screenshoting`: a screenshot may be taken; `true` at a level
    /// start, cleared by an image check's answer.
    pub allow_screenshoting: bool,
    /// `MP_BAD_WORDS_SAID`: lowered by one, not below 0, at each level
    /// start.
    pub mp_bad_words_said: f64,
    /// `ENEMY_SENDER_i`: 0 at a level start.
    pub enemy_sender_i: f64,
    /// `MP_last_message_patience`: 0 at a level start.
    pub mp_last_message_patience: f64,
    /// `MP_pbug`: 0 at a level start.
    pub mp_pbug: f64,
    /// `MP_pwarn`: `false` at a level start.
    pub mp_pwarn: bool,
    /// Six arrays the level start makes empty that no other code of the
    /// HTML5 build names. The Flash game empties `INTRUDER_DATABASE` and
    /// six `TraceLine` caches at this place; which six of the seven these
    /// are is not known, so they keep no name.
    pub unused_lists: [alloc::vec::Vec<f64>; 6],
    /// The count the level start sets to 0 after them, Flash's
    /// `TraceLine_cache_total`; no other code names it.
    pub unused_count: f64,
    /// `chtsilp`: emptied at a level start; no other code of the HTML5
    /// build writes it.
    pub chtsilp: alloc::vec::Vec<f64>,
    /// `placeholder_players`: the stand-in players of the multiplayer
    /// slots past the players, the spectators, by slot; `None` for a hole.
    /// Emptied at a level start.
    pub placeholder_players: alloc::vec::Vec<Option<crate::placeholder_player::PlaceholderPlayer>>,
    /// Flash's `dangerx`, `dangery`, `dangerrad`, `dangerteam` and `surf`:
    /// made empty at a level start and named by no other code.
    pub danger_lists: [alloc::vec::Vec<f64>; 5],
    /// `Disable_next_click`: `false` at a level start; the mouse
    /// handler reads it.
    pub disable_next_click: bool,
    /// `rnd`: 1 at a level start.
    pub rnd: f64,
    /// `MP_teamkills`: 0 at a level start.
    pub mp_teamkills: f64,
    /// `chat_was_open`: the chat input was open when the last level
    /// ended; read by the key handler and cleared at a level start.
    pub chat_was_open: bool,
    /// `MP_chat_input`: the chat input is open.
    pub mp_chat_input: bool,
    /// `gamechat_input_text`: the text typed in the chat input.
    pub gamechat_input_text: alloc::string::String,
    /// `MP_custom_events`: the events of this tick a multiplayer client
    /// reports, `""` at a level start.
    pub mp_custom_events: alloc::string::String,
    /// `MP_deaths`: 0 at a level start.
    pub mp_deaths: f64,
    /// `MP_kills`: 0 at a level start.
    pub mp_kills: f64,
    /// `MP_enc_restarts`: 0 at a level start.
    pub mp_enc_restarts: f64,
    /// `stoped_by_focus`: `false` at a level start.
    pub stoped_by_focus: bool,
    /// `joint_align`: -1 at a level start.
    pub joint_align: f64,
    /// `dangerstotal`: 0 at a level start.
    pub dangerstotal: f64,
    /// `lamps_skips`: 1 at a level start.
    pub lamps_skips: f64,
    /// `network_report_allowed`: `true` at a level start; read by
    /// the original.
    pub network_report_allowed: bool,
    /// `tracer_i3`: 0 at a level start.
    pub tracer_i3: f64,
    /// `mouse_down_seen`: `false` at a level start; the mouse handler
    /// reads it.
    pub mouse_down_seen: bool,
    /// `hero_list_frame_offset`: 0 at a level start; the
    /// multiplayer hero list reads it.
    pub hero_list_frame_offset: f64,
    /// `MP_specials_total`: 0 at a level start.
    pub mp_specials_total: f64,
    /// `TIME_PLAYED_MULTI`: `getTimer()` after the map loaded; the
    /// multiplayer clock reads it.
    pub time_played_multi: f64,
    /// `badges_enabled`: `true` at a level start.
    pub badges_enabled: bool,
    /// `can_get_exp_for_level`: `true` at a level start.
    pub can_get_exp_for_level: bool,
}
