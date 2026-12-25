//! The achievements ("badges", frame2.js:1249–1325): each has a count, the
//! count that reaches it, a title, and whether it counts only in a custom
//! map or only in a match. `inc_badge` counts one and, at the last count,
//! announces it in the chat and saves.
use crate::contact::{Event, Events, Sound, State};
use alloc::string::String;
use alloc::vec::Vec;

/// The badges the script's top level adds, in order: title, the count
/// that reaches it, only in a match, only in a custom map.
///
/// Original: block at the top level of frame2.js, game/scripts/frame2.js:1300–1324
const BADGES: [(&str, f64, bool, bool); 25] = [
    ("Kill 100 enemies", 100.0, false, false),
    ("Kill 30 enemies using swords", 30.0, false, false),
    ("Do 40 headshots", 40.0, false, false),
    ("Kill an enemy when you are dead", 1.0, false, false),
    ("Kill an enemy when you are dying", 1.0, false, false),
    (
        "Kill 10 enemies while you are not standing on your feet",
        10.0,
        false,
        false,
    ),
    (
        "Blow up all barrels on 3 levels (with at least 5 barrels per level)",
        3.0,
        false,
        false,
    ),
    ("Kill 20 dying enemies using swords", 20.0, false, false),
    (
        "Crush an enemy with help of elevator or door",
        1.0,
        false,
        false,
    ),
    ("Reflect 20 projectiles", 20.0, false, false),
    ("Pass a mission without kills", 1.0, false, false),
    (
        "Beat all campaign levels at any level of difficultly",
        1.0,
        false,
        false,
    ),
    (
        "Beat level 42 on at least Normal level of difficultly",
        1.0,
        false,
        false,
    ),
    (
        "Beat level 41 on at least Normal level of difficultly",
        1.0,
        false,
        false,
    ),
    (
        "Beat level 41 on at least Hard level of difficultly",
        1.0,
        false,
        false,
    ),
    ("Break 50 enemies in two parts", 50.0, false, false),
    (
        "Pass at least 10 levels at Hard level of difficultly",
        10.0,
        false,
        false,
    ),
    ("Destroy a vehicle using swords", 1.0, false, false),
    ("Kill 5 invisible enemies using swords", 5.0, false, false),
    (
        "Kill 40 enemies on at least Hard level of difficultly",
        40.0,
        false,
        false,
    ),
    ("Do a wall jump", 1.0, false, false),
    (
        "Pass a mission with no shots on at least Normal level of difficultly",
        1.0,
        false,
        false,
    ),
    (
        "Deal x5 times more damage than take during any mission (do at least 100 damage)",
        1.0,
        false,
        false,
    ),
    ("Play in Multiplayer mode", 1.0, true, false),
    ("Try a Custom map", 1.0, false, true),
];

/// The chat line of a reached badge: before and after its title, and its
/// color.
///
/// Original: `$О1рМ`, `$loTe` and `$НОoM`, game/_strings.js
const REACHED_LINE: (&str, &str, &str) = ("Achievement unlocked ''", "''", "#00FF00");

/// The badge globals; `badges_enabled` is
/// [`crate::main_timeline::level_start::LevelStart::badges_enabled`] and
/// `last_badge` [`crate::respawn::Respawn::last_badge`].
#[derive(Debug, Clone, PartialEq)]
pub struct Badges {
    /// `badges_total` (`$lМlос`): 25 after the top level (frame2.js:1325).
    pub badges_total: f64,
    /// `badge_stat` (`$рМ1ее`): each badge's count.
    pub badge_stat: Vec<f64>,
    /// `badge_stat_max` (`$MAосT`): the count that reaches each badge.
    pub badge_stat_max: Vec<f64>,
    /// `badge_title` (`$0lесp`).
    pub badge_title: Vec<String>,
    /// `badge_reached` (`$МНc0O`).
    pub badge_reached: Vec<bool>,
    /// `$О0oН1`: the badge counts only in a match (`mp_mode` must equal
    /// it).
    pub badge_multiplayer: Vec<bool>,
    /// `$Mp0НM`: the badge counts only in a custom map
    /// (`force_custom_map` must equal it).
    pub badge_custom_map: Vec<bool>,
}

impl Default for Badges {
    /// The globals as the script's top level leaves them: declared
    /// (frame2.js:1287–1298), then the 25 badges added (1300–1325).
    fn default() -> Self {
        let mut badges = Self {
            badges_total: 0.0,
            badge_stat: Vec::new(),
            badge_stat_max: Vec::new(),
            badge_title: Vec::new(),
            badge_reached: Vec::new(),
            badge_multiplayer: Vec::new(),
            badge_custom_map: Vec::new(),
        };
        for (title, maximum, multiplayer, custom_map) in BADGES {
            badges.add_badge(title, maximum, multiplayer, custom_map);
        }
        badges.badges_total = crate::atom::index_value(BADGES.len()).unwrap_or(0.0);
        badges
    }
}

impl Badges {
    /// Add the next badge: count 0, not reached. The badges are added in
    /// order, so the next index is the length.
    ///
    /// Original: `$AMТНI`, game/scripts/frame2.js:1253–1261
    fn add_badge(&mut self, title: &str, maximum: f64, multiplayer: bool, custom_map: bool) {
        self.badge_stat.push(0.0);
        self.badge_stat_max.push(maximum);
        self.badge_title.push(String::from(title));
        self.badge_reached.push(false);
        self.badge_multiplayer.push(multiplayer);
        self.badge_custom_map.push(custom_map);
    }
}

/// Count badge `id` once, where badges are on, it is not reached, and the
/// map and the mode are the ones it counts in; at its last count it is
/// reached: the badge sound plays, the chat says so and `last_badge`
/// takes the time. The game is then saved ([`Event::SaveGame`]). `None`
/// where the original throws.
///
/// Original: `$роHlс`, game/scripts/frame2.js:1262–1283
pub fn inc_badge(
    state: &mut State,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    id: f64,
) -> Option<()> {
    let Some(index) = crate::atom::slot(id) else {
        return Some(());
    };
    let badges = &state.badges;
    if !state.main_timeline.level_start.badges_enabled
        || badges.badge_reached.get(index).copied().unwrap_or(false)
    {
        return Some(());
    }
    let counts_here = badges.badge_custom_map.get(index) == Some(&state.force_custom_map)
        && badges.badge_multiplayer.get(index) == Some(&state.mp_mode);
    if !counts_here {
        return Some(());
    }
    let badges = &mut state.badges;
    let count = badges.badge_stat.get_mut(index)?;
    *count += 1.0;
    let maximum = *badges.badge_stat_max.get(index)?;
    if *count >= maximum {
        *count = maximum;
        *badges.badge_reached.get_mut(index)? = true;
        crate::positioned_sound::play_sound_full(state, events, Sound::BadgeEarned)?;
        let title = state.badges.badge_title.get(index)?.clone();
        let (before, after, color) = REACHED_LINE;
        let line = alloc::format!("{before}{title}{after}");
        crate::trigger::dialog_say(state, events, &line, String::from(color))?;
        state.respawn.last_badge = clock();
    }
    events.push(Event::SaveGame);
    Some(())
}

/// The badge a match counts once it has played two seconds, "Play
/// multiplayer".
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10600–10600
const MATCH_BADGE: f64 = 23.0;

/// The badge a forced custom map counts once it has played two seconds.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10605–10605
const CUSTOM_MAP_BADGE: f64 = 24.0;

/// The delay of the map load's badge timer, in milliseconds.
///
/// Original: literal in `$ееААT`, game/scripts/frame2.js:10607–10607
pub(crate) const LEVEL_BADGE_DELAY: f64 = 2000.0;

/// The timer every map load sets (frame2.js:10597): in a match it counts
/// badge 23, in a forced custom map badge 24 ([`inc_badge`]). It runs as
/// a task of the page, outside any `try` of the game: where the badge
/// sound throws on a stranded channel, `None` with the exception recorded
/// is an error the page reports (`window.onerror`, libs/errors.js:137),
/// and the badge stays counted and reached with no chat line, no
/// `last_badge` and no save.
///
/// Original: block in `$ееААT`, game/scripts/frame2.js:10597–10607
pub fn award_level_badge(
    state: &mut State,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.mp_mode {
        inc_badge(state, events, clock, MATCH_BADGE)?;
    } else if state.force_custom_map {
        inc_badge(state, events, clock, CUSTOM_MAP_BADGE)?;
    }
    Some(())
}
