//! The teams' names and colours of a match: the lists `teams_names`,
//! `teams_short_names`, `teams_colors` and `teams_colors_light`, and the
//! name `Multiplayer.team_name` gives a team.
use alloc::string::String;

/// The teams' names by number, 0 to 17.
const NAMES: [&str; 18] = [
    "Alpha",
    "Beta",
    "Gamma",
    "Delta",
    "Zeta",
    "Lambda",
    "Sigma",
    "Omega",
    "Counter-Terrorists",
    "Terrorists",
    "Usurpation Forces",
    "Civil Security",
    "Red Team",
    "Blue Team",
    "Green Team",
    "White Team",
    "Black Team",
    "Spectator",
];

/// The team of a player whose team is not known yet, and its name, kept
/// under the key `-123` of the names' list.
const PENDING: (f64, &str) = (-123.0, "Pending...");

/// The only short name: team 10's.
const SHORT_NAME: (f64, &str) = (10.0, "Usurpation");

/// What a team with no name is called, before its number.
const UNNAMED: &str = "Team ";

/// The light colours of teams 0 to 7 (`teams_colors_light`).
const LIGHT_COLORS: [&str; 8] = [
    "#b0ff7b", "#7eb0fa", "#dbbb28", "#7a7a7a", "#3fa042", "#bc5d00", "#8d95ff", "#e1ddba",
];

/// The colours of teams 8 to 17 (`teams_colors`), from team 8 on.
const COLORS: [&str; 10] = [
    "#b2d6ea", "#5d160b", "#efe66c", "#eacf98", "#fe0000", "#5dc6fd", "#80fc9a", "#ededed",
    "#3d3d3d", "#666666",
];

/// The first team of [`COLORS`].
const FIRST_COLORED: f64 = 8.0;

/// The colour of the pending team (`teams_colors[-123]`).
const PENDING_COLOR: &str = "#333333";

/// The element at `team` of a list of `length` elements: `team` names an
/// element only as an array index below the length (a fraction, a
/// negative number or NaN names a property the lists do not have).
fn listed(team: f64, length: usize) -> Option<usize> {
    let index = crate::atom::slot(team)?;
    (index < length).then_some(index)
}

/// `Multiplayer.team_name(team, short)`: the team's short name where it
/// has one and `short`, else its name, else `"Team "` and its number.
#[must_use]
#[expect(clippy::float_cmp, reason = "A key of the list matches exactly")]
pub fn team_name(team: f64, short: bool) -> String {
    let (short_team, short_name) = SHORT_NAME;
    if short && team == short_team {
        return String::from(short_name);
    }
    let (pending, pending_name) = PENDING;
    if team == pending {
        return String::from(pending_name);
    }
    if let Some(name) = listed(team, NAMES.len()).and_then(|index| NAMES.get(index)) {
        return String::from(*name);
    }
    let mut text = String::from(UNNAMED);
    text.push_str(&crate::number_text::number_to_string(team));
    text
}

/// `teams_colors[team]`: the team's colour from the dark/chat list only
/// (`teams_colors`), or `None` where it has none.
#[must_use]
#[expect(clippy::float_cmp, reason = "A key of the list matches exactly")]
pub fn chat_team_color(team: f64) -> Option<&'static str> {
    if team == PENDING.0 {
        return Some(PENDING_COLOR);
    }
    let colored = listed(team - FIRST_COLORED, COLORS.len()).filter(|_| team >= FIRST_COLORED);
    colored.and_then(|index| COLORS.get(index).copied())
}

/// `teams_colors[team]||teams_colors_light[team]`: the team's colour, or
/// `None` where neither list has one.
#[must_use]
pub fn team_color(team: f64) -> Option<&'static str> {
    if let Some(color) = chat_team_color(team) {
        return Some(color);
    }
    listed(team, LIGHT_COLORS.len()).and_then(|index| LIGHT_COLORS.get(index).copied())
}
