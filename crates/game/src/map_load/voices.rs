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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceHeld {
    /// A voice of the table, whose lists the character's counts give,
    /// and its `_name` (`None` where this crate was not given it).
    Table(Option<&'static str>),
    /// `undefined`, where `voices` has no property of the key.
    Undefined,
    /// A property every object inherits from `Object.prototype`.
    Inherited(InheritedVoice),
}

impl Default for VoiceHeld {
    fn default() -> Self {
        Self::Table(None)
    }
}

impl VoiceHeld {
    /// The voice has the lists `death`, `enemy_down`, `enemy_spotted`,
    /// `hurt` and `dying`: reading one of them of `undefined`, or the
    /// `length` of the `undefined` an inherited property gives for it,
    /// throws.
    #[must_use]
    pub const fn has_lists(self) -> bool {
        matches!(self, Self::Table(_))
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
    player.voice_held = VoiceHeld::Table(Some(entry.name));
    record.voice = entry.name;
    player.voice_hurt_lines = entry.hurt;
    player.voice_enemy_spotted_lines = entry.enemy_spotted;
    player.voice_enemy_down_lines = entry.enemy_down;
    player.voice_death_lines = entry.death;
    player.voice_dying_lines = entry.dying;
    player.voice_enemy_down_chance = entry.enemy_down_sp_chance;
    Some(())
}

/// The sounds of each voice of `voices`, by its key, its lists in the
/// order `death`, `enemy_down`, `enemy_spotted`, `hurt` and `dying`: the
/// library's ids of the sound sources (a list written with
/// `voice_list(volume, [...])` gives the ids it names; any other, the
/// classes of its sounds).
pub const VOICE_SOUNDS: [(&str, [&[&str]; 5]); 22] = [
    ("mute", [&[], &[], &[], &[], &[]]),
    (
        "marine",
        [
            &["hero_death1", "hero_death2"],
            &[],
            &["hero_welcome1", "hero_welcome2", "hero_welcome3"],
            &["hero_pain1", "hero_pain2", "hero_pain3", "hero_pain4"],
            &[],
        ],
    ),
    (
        "cs",
        [
            &["marine_death1", "marine_death2", "marine_death3"],
            &[],
            &[
                "marine_alert",
                "marine_alert2",
                "marine_alert3",
                "marine_alert4",
            ],
            &["marine_hurt1", "marine_hurt2", "marine_hurt3"],
            &["marine_dying"],
        ],
    ),
    ("ghost", [&["slicer_die"], &[], &["slicer_alert"], &[], &[]]),
    (
        "usurpation",
        [
            &[
                "enemy_die_4",
                "enemy_die1",
                "enemy_die_1",
                "enemy_die_2",
                "enemy_die_3",
            ],
            &[],
            &["enemy_alert"],
            &[
                "enemy_hurt1",
                "enemy_hurt_1",
                "enemy_hurt_2",
                "enemy_hurt_3",
            ],
            &[],
        ],
    ),
    (
        "usurpation_destroyer",
        [
            &["usurpation_death2", "usurpation_death3"],
            &[],
            &["usurpation_alert"],
            &["usurpation_hurt"],
            &["usurpation_dying"],
        ],
    ),
    (
        "android",
        [
            &["android_die_1"],
            &["android_enemy_down1"],
            &["android_welcome1", "android_welcome2", "android_welcome3"],
            &["android_hurt"],
            &[],
        ],
    ),
    (
        "hum_droid",
        [
            &["android2_die"],
            &[],
            &["android2_welcome2"],
            &["android2_hurt"],
            &[],
        ],
    ),
    (
        "proxy",
        [
            &[
                "helm_proxy_death6",
                "helm_proxy_death5",
                "helm_proxy_death4",
                "helm_proxy_death3",
            ],
            &[
                "helm_proxy_enemy_down_niceC",
                "helm_proxy_enemy_down_niceA",
                "helm_proxy_enemy_down_got_oneD",
                "helm_proxy_enemy_down_fantasticA",
            ],
            &[
                "helm_proxy_alert_up_thereA",
                "helm_proxy_alert_take_coverB",
                "helm_proxy_alert_over_hereB",
            ],
            &[
                "helm_proxy_hurt9",
                "helm_proxy_hurt8",
                "helm_proxy_hurt5",
                "helm_proxy_hurt4",
                "helm_proxy_hurt17",
                "helm_proxy_hurt15",
                "helm_proxy_hurt14",
                "helm_proxy_hurt13",
                "helm_proxy_hurt12",
                "helm_proxy_hurt11",
            ],
            &["helm_proxy_dyingF", "helm_proxy_dyingC"],
        ],
    ),
    (
        "proxy_helmetless",
        [
            &[
                "proxy_death6",
                "proxy_death5",
                "proxy_death4",
                "proxy_death3",
            ],
            &[
                "proxy_enemy_down_niceC",
                "proxy_enemy_down_niceA",
                "proxy_enemy_down_got_oneD",
                "proxy_enemy_down_fantasticA",
            ],
            &[
                "proxy_alert_up_thereA",
                "proxy_alert_take_coverB",
                "proxy_alert_over_hereB",
            ],
            &[
                "proxy_hurt9",
                "proxy_hurt8",
                "proxy_hurt5",
                "proxy_hurt4",
                "proxy_hurt17",
                "proxy_hurt15",
                "proxy_hurt14",
                "proxy_hurt13",
                "proxy_hurt12",
                "proxy_hurt11",
            ],
            &["proxy_dyingF", "proxy_dyingC"],
        ],
    ),
    (
        "silk",
        [
            &["silk_death1B", "silk_death2B"],
            &[
                "silk_enemy_down_minus_oneB",
                "silk_enemy_down_brilliantC",
                "silk_enemy_down_eliminatedB",
                "silk_enemy_down_hell_yeahB",
                "silk_enemy_down_ive_got_oneB",
                "silk_enemy_down_no_kicking_for_youB",
            ],
            &[
                "silk_alert_contactA",
                "silk_alert_i_see_oneA",
                "silk_alert_there_is_oneA",
            ],
            &["silk_hurt1B", "silk_hurt2B", "silk_hurt5", "silk_hurt6"],
            &["silk_dyingB"],
        ],
    ),
    (
        "noir_lime",
        [&["noir_die"], &[], &[], &["noir_hurt1", "noir_hurt2"], &[]],
    ),
    (
        "grub",
        [
            &["g_death1", "g_death2", "g_death3"],
            &[],
            &["g_welcome1"],
            &["g_pain1", "g_pain2", "g_pain3"],
            &[],
        ],
    ),
    (
        "falkok",
        [
            &["f_death1", "f_death2", "f_death3"],
            &[],
            &["f_welcome1"],
            &["f_pain2", "f_pain3", "f_pain4"],
            &[],
        ],
    ),
    (
        "falkok_phoenix",
        [
            &["fp_death1", "fp_death2", "fp_death3"],
            &[],
            &["fp_welcome1"],
            &["fp_pain2", "fp_pain3", "fp_pain4"],
            &[],
        ],
    ),
    (
        "star_defender",
        [
            &["sd_death"],
            &[],
            &["sd_welcome2"],
            &["sd_hurt1", "sd_hurt2"],
            &[],
        ],
    ),
    (
        "mine_droid",
        [
            &["android_miner_die"],
            &["android_miner_enemy_down"],
            &["android_miner_welcome2"],
            &["android_miner_hurt"],
            &[],
        ],
    ),
    (
        "reakhohsha",
        [
            &["reakhohsha_death3"],
            &[],
            &["reakhohsha_welcome1", "reakhohsha_welcome2"],
            &["reakhohsha_hurt1", "reakhohsha_hurt2", "reakhohsha_hurt3"],
            &[],
        ],
    ),
    (
        "hexagon",
        [
            &["hexagon_death1", "hexagon_death2"],
            &[],
            &["hexagon_welcome1", "hexagon_welcome2", "hexagon_welcome3"],
            &[
                "hexagon_pain1",
                "hexagon_pain2",
                "hexagon_pain3",
                "hexagon_pain4",
            ],
            &[],
        ],
    ),
    (
        "civilian_male",
        [
            &["civilian_male_death1", "civilian_male_death2"],
            &["civilian_male_celebrate1", "civilian_male_celebrate2"],
            &["civilian_male_welcome1", "civilian_male_welcome2"],
            &[
                "civilian_male_hurt1",
                "civilian_male_hurt2",
                "civilian_male_hurt3",
                "civilian_male_hurt4",
            ],
            &["civilian_male_dying2"],
        ],
    ),
    (
        "vulture",
        [
            &["vulture_death1", "vulture_death2"],
            &[
                "vulture_celebrate1",
                "vulture_celebrate2",
                "vulture_celebrate3",
            ],
            &["vulture_welcome1", "vulture_welcome2", "vulture_welcome3"],
            &[
                "vulture_hurt1",
                "vulture_hurt2",
                "vulture_hurt3",
                "vulture_hurt4",
            ],
            &["vulture_dying"],
        ],
    ),
    (
        "crossfire_sentinel",
        [
            &[
                "crossfire_sentinel_death1",
                "crossfire_sentinel_death2",
                "crossfire_sentinel_death3",
            ],
            &[
                "crossfire_sentinel_celebrate1",
                "crossfire_sentinel_celebrate2",
            ],
            &[
                "crossfire_sentinel_welcome1",
                "crossfire_sentinel_welcome2",
                "crossfire_sentinel_welcome3",
            ],
            &[
                "crossfire_sentinel_hurt1",
                "crossfire_sentinel_hurt2",
                "crossfire_sentinel_hurt3",
            ],
            &["crossfire_sentinel_dying"],
        ],
    ),
];

/// The library's id of line `line` of list `list` of the voice `voice`,
/// `None` where the voice or the line is not in the table.
#[must_use]
pub fn voice_line_sound(
    voice: &str,
    list: crate::contact::VoiceList,
    line: f64,
) -> Option<&'static str> {
    let (_, lists) = VOICE_SOUNDS.iter().find(|(name, _)| *name == voice)?;
    let index = match list {
        crate::contact::VoiceList::Death => 0,
        crate::contact::VoiceList::EnemyDown => 1,
        crate::contact::VoiceList::EnemySpotted => 2,
        crate::contact::VoiceList::Hurt => 3,
        crate::contact::VoiceList::Dying => 4,
    };
    let sounds = lists.get(index)?;
    sounds.get(crate::atom::slot(line)?).copied()
}
