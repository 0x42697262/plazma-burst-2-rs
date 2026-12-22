//! What `create_player`, `update_char_props` and the loader's `player`
//! and `enemy` elements write on a character besides
//! [`crate::contact::Player`].
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;

/// The part models of a character, the properties `mdl_leg1_upper` to
/// `mdl_head` (frame2.js:7841–7858): each part's character number.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PartModels {
    /// `mdl_leg1_upper` (`$AААH1`).
    pub leg1_upper: f64,
    /// `mdl_leg1_middle` (`$сТlAМ`).
    pub leg1_middle: f64,
    /// `mdl_leg1_lower` (`$ТIpec`).
    pub leg1_lower: f64,
    /// `mdl_leg2_upper` (`$НOоМO`).
    pub leg2_upper: f64,
    /// `mdl_leg2_middle` (`$ОIMОo`).
    pub leg2_middle: f64,
    /// `mdl_leg2_lower` (`$cHАoс`).
    pub leg2_lower: f64,
    /// `mdl_arm1_upper` (`$Hlppе`).
    pub arm1_upper: f64,
    /// `mdl_arm1_lower` (`$Аc01о`).
    pub arm1_lower: f64,
    /// `mdl_arm2_upper` (`$ТрH0c`).
    pub arm2_upper: f64,
    /// `mdl_arm2_lower` (`$ОАOрр`).
    pub arm2_lower: f64,
    /// `mdl_toe` (`$A0АоА`).
    pub toe: f64,
    /// `mdl_body` (`$THMcM`).
    pub body: f64,
    /// `mdl_head` (`$lOeНc`).
    pub head: f64,
}

impl PartModels {
    /// Every part set to `model`.
    #[must_use]
    pub const fn all(model: f64) -> Self {
        Self {
            leg1_upper: model,
            leg1_middle: model,
            leg1_lower: model,
            leg2_upper: model,
            leg2_middle: model,
            leg2_lower: model,
            arm1_upper: model,
            arm1_lower: model,
            arm2_upper: model,
            arm2_lower: model,
            toe: model,
            body: model,
            head: model,
        }
    }
}

/// What a multiplayer map's bot keeps of its element for its next spawn
/// (frame2.js:12651–12654, read back at 15928–15931).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SpawnMemory {
    /// `$ОМlАAА`: the team.
    pub team: f64,
    /// `$AсоНТ0`: the facing.
    pub side: f64,
    /// `$рHОМMM`: the bot action.
    pub botaction: f64,
    /// `$OОТpMо`: the character number.
    pub char: f64,
}

/// A character's properties that [`crate::contact::Player`] does not
/// hold.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CharacterRecord {
    /// `kills`, 0 at creation (frame2.js:7299).
    pub kills: f64,
    /// `deaths`, 0 at creation (frame2.js:7300).
    pub deaths: f64,
    /// `info`, `undefined` at creation (frame2.js:7302).
    pub info: ScriptValue,
    /// `$рAТTе`: a part of the skin still plays an animation, which the
    /// switch redraw advances (frame2.js:37530–37625).
    pub skin_animating: bool,
    /// `$оНeMТ`: the time of that animation in milliseconds
    /// (frame2.js:37558, 37622).
    pub skin_animation_time: f64,
    /// `exp_potential` (Flash name, MainTimeline.as:9764).
    pub exp_potential: f64,
    /// `nick` (`$оIpl`): the name shown above the character.
    pub nickname: String,
    /// `palette` (`$Нр01I`): the four color texts of the skin.
    pub palette: Vec<String>,
    /// `voice` (`$lоАо`): the key of the voice in `voices`
    /// (frame2.js:4183–4363).
    pub voice: &'static str,
    /// `$ОOсоH`: the player whose client sends this bot's position
    /// (game/scripts/libs/flash.js:760, 775); -1 at creation.
    pub sync_owner: f64,
    /// `mp_packets` (Flash name, MainTimeline.as:9814).
    pub mp_packets: f64,
    /// `mp_aliveping` (Flash name, MainTimeline.as:9815).
    pub mp_aliveping: f64,
    /// `login_name` (`$AHop`).
    pub login_name: String,
    /// `auth_id` (`$ТplpТ`): -1 at creation (frame2.js:7678).
    pub auth_id: f64,
    /// `ltox` (Flash name, MainTimeline.as:9885; `$ТoHрM`).
    pub ltox: f64,
    /// `ltoy` (Flash name, MainTimeline.as:9886; `$eрoOlO`).
    pub ltoy: f64,
    /// `ch_leg1_min` (Flash name, MainTimeline.as:9921; `$рeOоо`).
    pub ch_leg1_min: f64,
    /// `ch_leg2_min` (`$AТеОо`).
    pub ch_leg2_min: f64,
    /// `ch_arm1_max` (`$сН0АА`).
    pub ch_arm1_max: f64,
    /// `ch_arm2_max` (`$Ooс01`).
    pub ch_arm2_max: f64,
    /// `ch_arm1_min` (`$1HоAA`).
    pub ch_arm1_min: f64,
    /// `ch_arm2_min` (`$leOе0`).
    pub ch_arm2_min: f64,
    /// `ch_shoulder` (`$НА1eО`).
    pub ch_shoulder: f64,
    /// `ch_head` (`$Н10op`).
    pub ch_head: f64,
    /// `ch_body_ang3` (`$сMepо`).
    pub ch_body_ang3: f64,
    /// `ch_body_ang4` (`$MсoTO`).
    pub ch_body_ang4: f64,
    /// `ch_body_ang4b` (`$1I0el`).
    pub ch_body_ang4b: f64,
    /// `ch_body_ang5` (`$ToрlI`).
    pub ch_body_ang5: f64,
    /// The part models.
    pub models: PartModels,
    /// `startx` (`$Тссес`): the element's `x`.
    pub startx: f64,
    /// `starty` (`$I0IНA`): the element's `y`.
    pub starty: f64,
    /// `charset_by_user` (`$lОеMlp`): the character is the one the
    /// player chose; `undefined`, here `false`, until the loader sets it.
    pub charset_by_user: bool,
    /// `nick_color` (`$o0oоI`): the color text of the name.
    pub nick_color: String,
    /// What a multiplayer bot keeps for its next spawn; `None` while the
    /// four properties are `undefined`.
    pub spawn_memory: Option<SpawnMemory>,
    /// The closure variable `$оlо1е` of `$Нc0eМ` (frame2.js:8152): the
    /// `Date.now()` of the last position the character's client sent.
    pub position_sent_at: f64,
    /// The closure variable `$оHoНO` of `$pHсоH` (frame2.js:8203): a
    /// health report waits in a timer; `null`, here `false`, at creation.
    pub health_report_pending: bool,
}
