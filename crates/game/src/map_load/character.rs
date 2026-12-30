//! What `create_player`, `update_char_props` and the loader's `player`
//! and `enemy` elements write on a character besides
//! [`crate::contact::Player`].
use crate::script_value::ScriptValue;
use alloc::string::String;
use alloc::vec::Vec;

/// The JavaScript value of a character's `char` or of a part model: a
/// number, `undefined` (an element of `skin_model` never set), or text
/// (a custom character's `c` and digits, from `int`).
#[derive(Debug, Clone, PartialEq)]
pub enum CharacterValue {
    /// A value that is not text.
    Script(ScriptValue),
    /// A string.
    Text(String),
}

impl Default for CharacterValue {
    fn default() -> Self {
        Self::Script(ScriptValue::Undefined)
    }
}

impl CharacterValue {
    /// A number.
    #[must_use]
    pub const fn number(value: f64) -> Self {
        Self::Script(ScriptValue::Number(value))
    }

    /// `Number(value)`, which `==`, `<`, `>=` and the like apply when the
    /// other side is a number.
    #[must_use]
    pub fn to_number(&self) -> f64 {
        match self {
            Self::Script(value) => value.to_number(),
            Self::Text(text) => crate::script_value::string_to_number(text),
        }
    }

    /// The number for `===`: `None` for a value that is not a number,
    /// which equals no number strictly.
    #[must_use]
    pub const fn strict_number(&self) -> Option<f64> {
        match self {
            Self::Script(ScriptValue::Number(value)) => Some(*value),
            Self::Script(_) | Self::Text(_) => None,
        }
    }
}

/// `mens[i].char`.
#[must_use]
pub fn character_value(player: &crate::contact::Player) -> CharacterValue {
    match &player.char_value {
        Some(value) => value.clone(),
        None => CharacterValue::number(player.char),
    }
}

/// `mens[i].char = value`: a number goes to [`crate::contact::Player::char`].
pub fn set_character_value(player: &mut crate::contact::Player, value: CharacterValue) {
    match value {
        CharacterValue::Script(ScriptValue::Number(number)) => {
            player.char_value = None;
            player.char = number;
        }
        other => player.char_value = Some(other),
    }
}

/// The part models of a character, the properties `mdl_leg1_upper` to
/// `mdl_head`: each part's character number.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PartModels {
    /// `mdl_leg1_upper`.
    pub leg1_upper: CharacterValue,
    /// `mdl_leg1_middle`.
    pub leg1_middle: CharacterValue,
    /// `mdl_leg1_lower`.
    pub leg1_lower: CharacterValue,
    /// `mdl_leg2_upper`.
    pub leg2_upper: CharacterValue,
    /// `mdl_leg2_middle`.
    pub leg2_middle: CharacterValue,
    /// `mdl_leg2_lower`.
    pub leg2_lower: CharacterValue,
    /// `mdl_arm1_upper`.
    pub arm1_upper: CharacterValue,
    /// `mdl_arm1_lower`.
    pub arm1_lower: CharacterValue,
    /// `mdl_arm2_upper`.
    pub arm2_upper: CharacterValue,
    /// `mdl_arm2_lower`.
    pub arm2_lower: CharacterValue,
    /// `mdl_toe`.
    pub toe: CharacterValue,
    /// `mdl_body`.
    pub body: CharacterValue,
    /// `mdl_head`.
    pub head: CharacterValue,
}

impl PartModels {
    /// Every part set to `model`.
    #[must_use]
    pub fn all(model: &CharacterValue) -> Self {
        Self {
            leg1_upper: model.clone(),
            leg1_middle: model.clone(),
            leg1_lower: model.clone(),
            leg2_upper: model.clone(),
            leg2_middle: model.clone(),
            leg2_lower: model.clone(),
            arm1_upper: model.clone(),
            arm1_lower: model.clone(),
            arm2_upper: model.clone(),
            arm2_lower: model.clone(),
            toe: model.clone(),
            body: model.clone(),
            head: model.clone(),
        }
    }
}

/// What a multiplayer map's bot keeps of its element for its next spawn
/// (read back).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SpawnMemory {
    /// `team`: the team.
    pub team: f64,
    /// `side`: the facing.
    pub side: f64,
    /// `botaction`: the bot action.
    pub botaction: f64,
    /// `char`: the character number.
    pub char: CharacterValue,
}

/// A character's properties that [`crate::contact::Player`] does not
/// hold.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CharacterRecord {
    /// `kills`, 0 at creation.
    pub kills: f64,
    /// `deaths`, 0 at creation.
    pub deaths: f64,
    /// `info`, `undefined` at creation.
    pub info: ScriptValue,
    /// `skin_animating`: a part of the skin still plays an animation,
    /// which the switch redraw advances.
    pub skin_animating: bool,
    /// `skin_animation_time`: the time of that animation in
    /// milliseconds.
    pub skin_animation_time: f64,
    /// `exp_potential`.
    pub exp_potential: f64,
    /// `nick`: the name shown above the character.
    pub nickname: String,
    /// `trigger_flag`, a flag only trigger actions write and nothing
    /// reads; `None` until one writes it.
    pub trigger_flag: Option<bool>,
    /// `chat_name`, the name a chat line of a trigger action shows, as
    /// the action gave it; `None` until one writes it.
    pub chat_name: Option<crate::level_variables::VariableValue>,
    /// `palette`: the four color texts of the skin.
    pub palette: Vec<String>,
    /// `voice`: the key of the voice in `voices`.
    pub voice: &'static str,
    /// `sync_owner`: the player whose client sends this bot's
    /// position; -1 at creation.
    pub sync_owner: f64,
    /// The local `voice_stop_time` of the character's `stop_voice`
    /// closure: the `Date.now()` of the bot's last sent state, 0 where
    /// the character is made.
    pub voice_stop_time: f64,
    /// `mp_packets`.
    pub mp_packets: f64,
    /// `mp_aliveping`: the `getTimer()` of the last state of this player
    /// the server sent.
    pub mp_aliveping: f64,
    /// `skill`, as the server's state gives it: `None` while the
    /// character has no such property (`undefined`), before the first
    /// state.
    pub skill: Option<f64>,
    /// `reputation`, as the server's state gives it: `None` while the
    /// character has no such property.
    pub reputation: Option<f64>,
    /// `login_name`.
    pub login_name: String,
    /// `auth_id`: -1 at creation.
    pub auth_id: f64,
    /// `ltox`.
    pub ltox: f64,
    /// `ltoy`.
    pub ltoy: f64,
    /// `ch_leg1_min`.
    pub ch_leg1_min: f64,
    /// `ch_leg2_min`.
    pub ch_leg2_min: f64,
    /// `ch_arm1_max`.
    pub ch_arm1_max: f64,
    /// `ch_arm2_max`.
    pub ch_arm2_max: f64,
    /// `ch_arm1_min`.
    pub ch_arm1_min: f64,
    /// `ch_arm2_min`.
    pub ch_arm2_min: f64,
    /// `ch_shoulder`.
    pub ch_shoulder: f64,
    /// `ch_head`.
    pub ch_head: f64,
    /// `ch_body_ang3`.
    pub ch_body_ang3: f64,
    /// `ch_body_ang4`.
    pub ch_body_ang4: f64,
    /// `ch_body_ang4b`.
    pub ch_body_ang4b: f64,
    /// `ch_body_ang5`.
    pub ch_body_ang5: f64,
    /// `startx`: the element's `x`.
    pub startx: f64,
    /// `starty`: the element's `y`.
    pub starty: f64,
    /// `charset_by_user`: the character is the one the player chose;
    /// `undefined`, here `false`, until the loader sets it.
    pub charset_by_user: bool,
    /// What a multiplayer bot keeps for its next spawn; `None` while the
    /// four properties are `undefined`.
    pub spawn_memory: Option<SpawnMemory>,
    /// The closure variable `voice_stop_time` of `stop_voice`: the
    /// `Date.now()` of the last position the character's client sent.
    pub position_sent_at: f64,
    /// The closure variable `report_timer` of `report_health`: a health
    /// report waits in a timer; `null`, here `false`, at creation.
    pub health_report_pending: bool,
}
