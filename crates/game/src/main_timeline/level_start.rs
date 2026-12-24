//! The globals the level start `StartGame` (game/scripts/frame18.js:11–1773)
//! writes that no other field of [`crate::contact::State`],
//! [`crate::atom::World`] or [`crate::map_load::level::Level`] holds. The
//! simulation reads none of them; each is kept so that the level start
//! writes every global it names. Names follow the decompiled Flash game's
//! frame 18 (`flash/pb2_re34_fla/MainTimeline.as:47981`), which sets them
//! in the same order.
use crate::script_value::ScriptValue;

/// A property key of `trigger_to_key_binds_down` or `_up`: the key code
/// `Keyboard[name]` gives, or `"undefined"`, the key of a name `Keyboard`
/// lacks (actions.js:3812, 3820).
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
    /// `trigger_to_key_binds_down` (`$ОТAHе`): key codes and the trigger
    /// a key press runs, an object a trigger fills (actions.js:3812) and
    /// the key handler reads (frame2.js:26352–26357); emptied at each
    /// level start (frame18.js:60). Its properties in the order they were
    /// added; a key handler runs a value that is not `undefined`.
    pub trigger_to_key_binds_down: alloc::vec::Vec<(BindKey, ScriptValue)>,
    /// `trigger_to_key_binds_up` (`$сIМрO`), the same for a key release
    /// (frame18.js:61).
    pub trigger_to_key_binds_up: alloc::vec::Vec<(BindKey, ScriptValue)>,
    /// `images_loaded` (`$TOcHе`): custom images whose download finished
    /// (frame2.js:669); 0 at a level start (frame18.js:99).
    pub images_loaded: f64,
    /// `images_data_loaded` (`$IОТ0H`): bytes of custom images received
    /// (frame2.js:589); 0 at a level start (frame18.js:100).
    pub images_data_loaded: f64,
    /// `images_ready_to_render` (`$0АТоI`, frame2.js:609); 0 at a level
    /// start (frame18.js:101).
    pub images_ready_to_render: f64,
    /// `images_finished_loading` (`$IрOOО`, frame2.js:586); 0 at a level
    /// start (frame18.js:102).
    pub images_finished_loading: f64,
    /// `allow_screenshoting` (`$HlОеН`): a screenshot may be taken; `true`
    /// at a level start (frame18.js:104), cleared by an image check's
    /// answer (frame2.js:667).
    pub allow_screenshoting: bool,
    /// `MP_BAD_WORDS_SAID` (`$Moe1Н`): lowered by one, not below 0, at
    /// each level start (frame18.js:113).
    pub mp_bad_words_said: f64,
    /// `ENEMY_SENDER_i` (`$eIOcе`): 0 at a level start (frame18.js:120).
    pub enemy_sender_i: f64,
    /// `MP_last_message_patience` (`$1HIpс`): 0 at a level start
    /// (frame18.js:125).
    pub mp_last_message_patience: f64,
    /// `MP_pbug` (`$Т0реT`): 0 at a level start (frame18.js:139).
    pub mp_pbug: f64,
    /// `MP_pwarn` (`$А1Hр1`): `false` at a level start (frame18.js:140).
    pub mp_pwarn: bool,
    /// Six arrays the level start makes empty (`$AНTOО`, `$ОoоМp`,
    /// `$oTTTМ`, `$HеHHe`, `$рeАсl`, `$OоIМO`, frame18.js:146–151) that no
    /// other code of the HTML5 build names. The Flash game empties
    /// `INTRUDER_DATABASE` and six `TraceLine` caches at this place; which
    /// six of the seven these are is not known, so they keep no name.
    pub unused_lists: [alloc::vec::Vec<f64>; 6],
    /// The count the level start sets to 0 after them (`$AАHcc`,
    /// frame18.js:152), Flash's `TraceLine_cache_total`; no other code
    /// names it.
    pub unused_count: f64,
    /// `chtsilp` (`$lМleO`): emptied at a level start (frame18.js:210);
    /// no other code of the HTML5 build writes it.
    pub chtsilp: alloc::vec::Vec<f64>,
    /// `$HрТМc`: the stand-in characters of a multiplayer slot whose player
    /// has not arrived, by slot (frame2.js:8239–8257); `true` where a
    /// slot holds one. Emptied at a level start (frame18.js:214).
    pub placeholder_players: alloc::vec::Vec<bool>,
    /// Flash's `dangerx`, `dangery`, `dangerrad`, `dangerteam` and `surf`
    /// (`$АIНМp`, `$МеeНe`, `$11TcM`, `$l0рМl`, `$ТсMНT`): made empty at a
    /// level start (frame18.js:224–228) and named by no other code.
    pub danger_lists: [alloc::vec::Vec<f64>; 5],
    /// `Disable_next_click` (`$HAIор`): `false` at a level start
    /// (frame18.js:246); the mouse handler reads it (frame2.js:27852).
    pub disable_next_click: bool,
    /// `rnd`: 1 at a level start (frame18.js:247).
    pub rnd: f64,
    /// `MP_teamkills` (`$МeI1H`): 0 at a level start (frame18.js:254).
    pub mp_teamkills: f64,
    /// `$еMо0H`: the chat input was open when the last level ended; read
    /// by the key handler (frame2.js:26197) and cleared at a level start
    /// (frame18.js:271).
    pub chat_was_open: bool,
    /// `MP_chat_input` (`$ТоМ1c`): the chat input is open
    /// (frame2.js:3937, 3953).
    pub mp_chat_input: bool,
    /// `gamechat_input_text` (`$ТНpОО`): the text typed in the chat input.
    pub gamechat_input_text: alloc::string::String,
    /// `MP_custom_events`: the events of this tick a multiplayer client
    /// reports, `""` at a level start (frame18.js:276).
    pub mp_custom_events: alloc::string::String,
    /// `MP_deaths` (`$рОорМ`): 0 at a level start (frame18.js:277).
    pub mp_deaths: f64,
    /// `MP_kills` (`$осс1Т`): 0 at a level start (frame18.js:278).
    pub mp_kills: f64,
    /// `MP_enc_restarts` (`$0оТOT`): 0 at a level start (frame18.js:286).
    pub mp_enc_restarts: f64,
    /// `stoped_by_focus` (`$lрТрO`): `false` at a level start
    /// (frame18.js:292).
    pub stoped_by_focus: bool,
    /// `joint_align` (`$OIMAI`): -1 at a level start (frame18.js:328).
    pub joint_align: f64,
    /// `dangerstotal` (`$cсpсT`): 0 at a level start (frame18.js:329).
    pub dangerstotal: f64,
    /// `lamps_skips` (`$IpсpО`): 1 at a level start (frame18.js:332).
    pub lamps_skips: f64,
    /// `$АlАTl`: `true` at a level start (frame18.js:337); read by
    /// game/scripts/libs/flash.js:650.
    pub network_report_allowed: bool,
    /// `tracer_i3` (`$MМcA1`): 0 at a level start (frame18.js:341).
    pub tracer_i3: f64,
    /// `$IНMAТ`: `false` at a level start (frame18.js:349); the mouse
    /// handler reads it (frame2.js:27857).
    pub mouse_down_seen: bool,
    /// `hero_list_frame_offset` (`$AeНcс`): 0 at a level start
    /// (frame18.js:1120); the multiplayer hero list reads it
    /// (frame2.js:20736).
    pub hero_list_frame_offset: f64,
    /// `MP_specials_total` (`$сеp1o`): 0 at a level start
    /// (frame18.js:1091).
    pub mp_specials_total: f64,
    /// `TIME_PLAYED_MULTI` (`$еМpОA`): `getTimer()` after the map loaded
    /// (frame18.js:1243); the multiplayer clock reads it
    /// (frame2.js:20661).
    pub time_played_multi: f64,
    /// `badges_enabled` (`$eТТТI`): `true` at a level start
    /// (frame18.js:1079).
    pub badges_enabled: bool,
    /// `can_get_exp_for_level` (`$Mpleo`): `true` at a level start
    /// (frame18.js:1726).
    pub can_get_exp_for_level: bool,
}
