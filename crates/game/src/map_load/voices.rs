//! The voices table `voices` and the write `mc.voice = voices[name]`.
//!
//! The simulation reads only the number of lines of each list and
//! `enemy_down_sp_chance`;
//! the sounds themselves are played by the display.
use crate::contact::Player;
use crate::map_load::character::CharacterRecord;
use crate::script_value::ScriptValue;

/// One voice of `voices`: the number of sounds of each list.
///
/// A list written with the builder `voice_list(volume, [...])` is the
/// same array, each sound replaced by its sound source with
/// `custom_volume` set to `volume`: its length is the number of sounds
/// written, and the volume is only heard, so it is not kept.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Voice {
    /// `_name`, the voice's key.
    pub name: &'static str,
    /// Length of `death`.
    pub death: f64,
    /// Length of `enemy_down`.
    pub enemy_down: f64,
    /// Length of `enemy_spotted`.
    pub enemy_spotted: f64,
    /// Length of `hurt`.
    pub hurt: f64,
    /// Length of `dying`.
    pub dying: f64,
    /// `enemy_down_sp_chance`; `undefined` where the voice leaves it
    /// out.
    pub enemy_down_sp_chance: ScriptValue,
}

/// A voice with the lengths of `death`, `enemy_down`, `enemy_spotted`,
/// `hurt` and `dying`, in the original's order, and no
/// `enemy_down_sp_chance`.
const fn plain(name: &'static str, lengths: [f64; 5]) -> Voice {
    let [death, enemy_down, enemy_spotted, hurt, dying] = lengths;
    Voice {
        name,
        death,
        enemy_down,
        enemy_spotted,
        hurt,
        dying,
        enemy_down_sp_chance: ScriptValue::Undefined,
    }
}

/// `enemy_down_sp_chance` of the voice `android`.
const ANDROID_ENEMY_DOWN_CHANCE: f64 = 0.333;

/// The voices in the original's order, each with the lengths of its
/// lists as written in the table.
pub const VOICES: [Voice; 22] = [
    plain("mute", [0.0, 0.0, 0.0, 0.0, 0.0]),
    plain("marine", [2.0, 0.0, 3.0, 4.0, 0.0]),
    plain("cs", [3.0, 0.0, 4.0, 3.0, 1.0]),
    plain("ghost", [1.0, 0.0, 1.0, 0.0, 0.0]),
    plain("usurpation", [5.0, 0.0, 1.0, 4.0, 0.0]),
    plain("usurpation_destroyer", [2.0, 0.0, 1.0, 1.0, 1.0]),
    Voice {
        name: "android",
        death: 1.0,
        enemy_down: 1.0,
        enemy_spotted: 3.0,
        hurt: 1.0,
        dying: 0.0,
        enemy_down_sp_chance: ScriptValue::Number(ANDROID_ENEMY_DOWN_CHANCE),
    },
    plain("hum_droid", [1.0, 0.0, 1.0, 1.0, 0.0]),
    plain("proxy", [4.0, 4.0, 3.0, 10.0, 2.0]),
    plain("proxy_helmetless", [4.0, 4.0, 3.0, 10.0, 2.0]),
    plain("silk", [2.0, 6.0, 3.0, 4.0, 1.0]),
    plain("noir_lime", [1.0, 0.0, 0.0, 2.0, 0.0]),
    plain("grub", [3.0, 0.0, 1.0, 3.0, 0.0]),
    plain("falkok", [3.0, 0.0, 1.0, 3.0, 0.0]),
    plain("falkok_phoenix", [3.0, 0.0, 1.0, 3.0, 0.0]),
    plain("star_defender", [1.0, 0.0, 1.0, 2.0, 0.0]),
    plain("mine_droid", [1.0, 1.0, 1.0, 1.0, 0.0]),
    plain("reakhohsha", [1.0, 0.0, 2.0, 3.0, 0.0]),
    plain("hexagon", [2.0, 0.0, 3.0, 4.0, 0.0]),
    plain("civilian_male", [2.0, 2.0, 2.0, 4.0, 1.0]),
    plain("vulture", [2.0, 3.0, 3.0, 4.0, 1.0]),
    plain("crossfire_sentinel", [3.0, 2.0, 3.0, 3.0, 1.0]),
];

/// `voices[name]`; `None` for a key the table does not hold.
#[must_use]
pub fn voice(name: &str) -> Option<Voice> {
    VOICES.iter().find(|entry| entry.name == name).copied()
}

/// What a character's `voice` holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoiceHeld {
    /// A voice of the table, whose lists the character's counts give.
    #[default]
    Table,
    /// `undefined`, where `voices` has no property of the key.
    Undefined,
    /// A property every object inherits from `Object.prototype`.
    Inherited(InheritedVoice),
}

impl VoiceHeld {
    /// The voice has the lists `death`, `enemy_down`, `enemy_spotted`,
    /// `hurt` and `dying`: reading one of them of `undefined`, or the
    /// `length` of the `undefined` an inherited property gives for it,
    /// throws.
    #[must_use]
    pub const fn has_lists(self) -> bool {
        matches!(self, Self::Table)
    }
}

/// A property of `Object.prototype` that `voices[key]` gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InheritedVoice {
    /// A method: a function.
    Method,
    /// `__proto__`: the prototype itself, an object.
    Prototype,
}

/// What `voices[key]` gives, the table being a plain object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VoiceLookup {
    /// An own property: a voice of the table.
    Own(Voice),
    /// No property.
    Undefined,
    /// A property of `Object.prototype`.
    Inherited(InheritedVoice),
}

/// The own property names of `Object.prototype` in the pinned browser
/// (`Object.getOwnPropertyNames`) but `__proto__`, all methods. The game
/// adds none (it replaces `toString`, which is one already).
const OBJECT_PROTOTYPE_METHODS: [&str; 11] = [
    "constructor",
    "__defineGetter__",
    "__defineSetter__",
    "hasOwnProperty",
    "__lookupGetter__",
    "__lookupSetter__",
    "isPrototypeOf",
    "propertyIsEnumerable",
    "toString",
    "valueOf",
    "toLocaleString",
];

/// The key of `Object.prototype` that gives the prototype itself.
const PROTOTYPE_KEY: &str = "__proto__";

/// `voices[key]` for any key.
#[must_use]
pub fn look_up(key: &str) -> VoiceLookup {
    if let Some(entry) = voice(key) {
        return VoiceLookup::Own(entry);
    }
    if key == PROTOTYPE_KEY {
        return VoiceLookup::Inherited(InheritedVoice::Prototype);
    }
    if OBJECT_PROTOTYPE_METHODS.contains(&key) {
        return VoiceLookup::Inherited(InheritedVoice::Method);
    }
    VoiceLookup::Undefined
}

/// `mc.voice = voices[key]` for any key: a voice of the table as
/// [`assign_voice`] writes it; any other value only changes what the
/// character holds ([`Player::voice_held`]), the counts of the lists it
/// no longer has being read by nothing before a read of the lists throws.
pub(crate) fn assign_looked_up(
    player: &mut Player,
    record: &mut CharacterRecord,
    found: VoiceLookup,
) -> Option<()> {
    match found {
        VoiceLookup::Own(entry) => assign_voice(player, record, entry.name),
        VoiceLookup::Undefined => {
            player.voice_held = VoiceHeld::Undefined;
            Some(())
        }
        VoiceLookup::Inherited(inherited) => {
            player.voice_held = VoiceHeld::Inherited(inherited);
            Some(())
        }
    }
}

/// `mc.voice = voices[name]`: the key goes to the record, the lengths
/// and the chance the simulation reads to the character. `None` for a
/// key the table does not hold, where the original would store
/// `undefined`.
pub(crate) fn assign_voice(
    player: &mut Player,
    record: &mut CharacterRecord,
    name: &'static str,
) -> Option<()> {
    let entry = voice(name)?;
    player.voice_held = VoiceHeld::Table;
    record.voice = entry.name;
    player.voice_hurt_lines = entry.hurt;
    player.voice_enemy_spotted_lines = entry.enemy_spotted;
    player.voice_enemy_down_lines = entry.enemy_down;
    player.voice_death_lines = entry.death;
    player.voice_dying_lines = entry.dying;
    player.voice_enemy_down_chance = entry.enemy_down_sp_chance;
    Some(())
}
