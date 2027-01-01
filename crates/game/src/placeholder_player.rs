//! The stand-in player of a multiplayer slot past the players
//! (`placeholder_players`), a spectator: a plain object, made by
//! `get_placeholder_player` with six properties, to which the server's
//! first state of the spectator adds any property it names.
use crate::map_load::first_pass::skin_properties::SkinValue;
use alloc::string::String;
use alloc::vec::Vec;

/// `multiplayer.TEAM_SPECTATOR`, the team of a stand-in.
const SPECTATOR_TEAM: f64 = 17.0;

/// The reputation a stand-in shows before the server names it.
const UNKNOWN_REPUTATION: &str = "?";

/// The key of a stand-in's team, `team`.
pub const TEAM_KEY: &str = "team";

/// The key of its reputation, `reputation`.
pub const REPUTATION_KEY: &str = "reputation";

/// The key of its ping, `ping`.
pub const PING_KEY: &str = "ping";

/// The key of its skill, `skill`.
pub const SKILL_KEY: &str = "skill";

/// The key of its name, `nickname`.
pub const NICKNAME_KEY: &str = "nickname";

/// The key of its login, `login`.
pub const LOGIN_KEY: &str = "login";

/// The key of its health, `hea`.
pub const HEALTH_KEY: &str = "hea";

/// The key `io`.
pub const IO_KEY: &str = "io";

/// The key `visible`.
pub const VISIBLE_KEY: &str = "visible";

/// The key `x`.
pub const HORIZONTAL_KEY: &str = "x";

/// The key `y`.
pub const VERTICAL_KEY: &str = "y";

/// The key `tox`.
pub const TOX_KEY: &str = "tox";

/// The key `toy`.
pub const TOY_KEY: &str = "toy";

/// The key `tarx`.
pub const TARX_KEY: &str = "tarx";

/// The key `tary`.
pub const TARY_KEY: &str = "tary";

/// The key `curwea`.
pub const CURWEA_KEY: &str = "curwea";

/// The key `scale`.
pub const SCALE_KEY: &str = "scale";

/// The key `sit`.
pub const SIT_KEY: &str = "sit";

/// The key `gui`.
pub const GUI_KEY: &str = "gui";

/// The key `effects`.
pub const EFFECTS_KEY: &str = "effects";

/// The key `alpha`.
pub const ALPHA_KEY: &str = "alpha";

/// A stand-in player: its own properties, each key with its value, in
/// the order they were made (none of its keys is an array index: a key
/// that is one stops where it would be added, see [`PlaceholderPlayer::set`]).
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceholderPlayer {
    /// The properties, in the order they were made.
    pub properties: Vec<(String, SkinValue)>,
}

/// Why a property cannot be written as a plain object writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceholderWrite {
    /// The key is an array index, which `for in` and `Object.keys` list
    /// before the other keys; not kept.
    IndexKey,
    /// The key is `__proto__`, whose write sets the object's prototype;
    /// not kept.
    Prototype,
}

/// The key whose write sets an object's prototype.
const PROTOTYPE_KEY: &str = "__proto__";

impl PlaceholderPlayer {
    /// `get_placeholder_player`'s new stand-in: `list_only` true, the
    /// spectators' team, `dead` false, `ping` 0, the reputation `"?"` and
    /// `isplayer` true, in that order.
    #[must_use]
    pub fn new() -> Self {
        Self {
            properties: alloc::vec![
                (
                    String::from(crate::original_names::LIST_ONLY_KEY),
                    SkinValue::Boolean(true),
                ),
                (String::from(TEAM_KEY), SkinValue::Number(SPECTATOR_TEAM)),
                (
                    String::from(crate::original_names::DEAD_KEY),
                    SkinValue::Boolean(false),
                ),
                (String::from(PING_KEY), SkinValue::Number(0.0)),
                (
                    String::from(REPUTATION_KEY),
                    SkinValue::Text(String::from(UNKNOWN_REPUTATION)),
                ),
                (
                    String::from(crate::original_names::IS_PLAYER_KEY),
                    SkinValue::Boolean(true),
                ),
            ],
        }
    }

    /// `player[key]`: the value of an own property, `undefined` for any
    /// other key.
    ///
    /// # Quirk
    /// A key of `Object.prototype` (`toString`, …) reads the prototype's
    /// member, which is no [`SkinValue`]: `None` for those.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<SkinValue> {
        if let Some((_, value)) = self.properties.iter().find(|(name, _)| name == key) {
            return Some(value.clone());
        }
        if crate::sound_library::is_prototype_member(key) {
            return None;
        }
        Some(SkinValue::Undefined)
    }

    /// `player[key]=value`: an own property takes the value, a new key is
    /// added last.
    ///
    /// # Errors
    /// [`PlaceholderWrite`] for a key a plain object does not keep in
    /// that order.
    pub fn set(&mut self, key: &str, value: SkinValue) -> Result<(), PlaceholderWrite> {
        if let Some((_, held)) = self.properties.iter_mut().find(|(name, _)| name == key) {
            *held = value;
            return Ok(());
        }
        if key == PROTOTYPE_KEY {
            return Err(PlaceholderWrite::Prototype);
        }
        if is_array_index(key) {
            return Err(PlaceholderWrite::IndexKey);
        }
        self.properties.push((String::from(key), value));
        Ok(())
    }

    /// `list_only`, read as a condition.
    #[must_use]
    pub fn is_list_only(&self) -> bool {
        self.truth(crate::original_names::LIST_ONLY_KEY)
    }

    /// `isplayer`, read as a condition.
    #[must_use]
    pub fn is_player(&self) -> bool {
        self.truth(crate::original_names::IS_PLAYER_KEY)
    }

    /// The property `key` read as a condition; `false` for a member of
    /// `Object.prototype`, which none of the callers' keys is.
    #[must_use]
    pub fn truth(&self, key: &str) -> bool {
        self.get(key).is_some_and(|value| value.is_truthy())
    }

    /// The property `key` converted to a number as JavaScript `ToNumber`
    /// converts it (`NaN` for `undefined`, objects or non-numeric text).
    #[must_use]
    pub fn number(&self, key: &str) -> f64 {
        self.get(key).map_or(f64::NAN, |value| value.to_number())
    }

    /// `player.effects.length = 0`: clears an array held at `effects`;
    /// returns `false` where `effects` is `undefined` or `null` (which
    /// throws a `TypeError`), and `true` for any other value.
    pub fn clear_effects(&mut self) -> bool {
        let Some((_, held)) = self
            .properties
            .iter_mut()
            .find(|(name, _)| name == EFFECTS_KEY)
        else {
            return false;
        };
        match held {
            SkinValue::Undefined | SkinValue::Null => false,
            SkinValue::Array(items) => {
                items.clear();
                true
            }
            SkinValue::Object(entries) => {
                if let Some((_, value)) = entries.iter_mut().find(|(key, _)| key == "length") {
                    *value = SkinValue::Number(0.0);
                } else {
                    entries.push((String::from("length"), SkinValue::Number(0.0)));
                }
                true
            }
            SkinValue::Boolean(_) | SkinValue::Number(_) | SkinValue::Text(_) => true,
        }
    }

    /// `if (player.gui) { player.gui.visible = true; player.gui.alpha = 1; }`:
    /// updates `visible` and `alpha` when `gui` is a plain object, does
    /// nothing when `gui` is falsy or primitive.
    pub fn show_gui(&mut self) {
        let Some((_, SkinValue::Object(entries))) =
            self.properties.iter_mut().find(|(name, _)| name == GUI_KEY)
        else {
            return;
        };
        for (key, value) in [
            (VISIBLE_KEY, SkinValue::Boolean(true)),
            (ALPHA_KEY, SkinValue::Number(1.0)),
        ] {
            if let Some((_, held)) = entries.iter_mut().find(|(name, _)| name == key) {
                *held = value;
            } else {
                entries.push((String::from(key), value));
            }
        }
    }
}

impl Default for PlaceholderPlayer {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether `key` is an array index: the canonical text of an integer
/// below 2^32 - 1.
fn is_array_index(key: &str) -> bool {
    let Ok(number) = key.parse::<u32>() else {
        return false;
    };
    alloc::format!("{number}") == key && number != u32::MAX
}
