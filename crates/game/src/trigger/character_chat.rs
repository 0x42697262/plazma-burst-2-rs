//! The action that shows a chat line as a character says it: the
//! character's chat name in its team's color, then the text.
use crate::level_variables::{VariableValue, replace_with_variables};
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::{Game, Stop};
use alloc::string::String;

/// The chat name colors of the named teams: the global team color list
/// of the multiplayer screens, set once at the page's start and never
/// written again. A team with no entry reads `undefined`.
const TEAM_COLORS: [(f64, &str); 11] = [
    (8.0, "#b2d6ea"),
    (9.0, "#5d160b"),
    (10.0, "#efe66c"),
    (11.0, "#eacf98"),
    (12.0, "#fe0000"),
    (13.0, "#5dc6fd"),
    (14.0, "#80fc9a"),
    (15.0, "#ededed"),
    (16.0, "#3d3d3d"),
    (17.0, "#666666"),
    (-123.0, "#333333"),
];

/// The color of a team with no entry in [`TEAM_COLORS`].
const OTHER_TEAM_COLOR: &str = "#78DBE2";

/// The parts of the line: before the color, between the color and the
/// name, between the name and the text, after the text.
const LINE_PARTS: (&str, &str, &str, &str) = (
    "<font color=\"",
    "\">",
    "</font><font color=\"#FFFFFF\">: ",
    "</font>",
);

/// The characters of the chat name that are escaped, and their entities.
const ESCAPES: [(&str, &str); 2] = [("<", "&lt;"), (">", "&gt;")];

/// `team_colors[team]`: the entry whose key is the team's number as text,
/// which only a number equal to a key has.
#[expect(clippy::float_cmp, reason = "The key is the number's text")]
fn team_color(team: f64) -> Option<&'static str> {
    TEAM_COLORS
        .iter()
        .find(|(key, _)| *key == team)
        .map(|(_, color)| *color)
}

/// `text.split(from).join(to)`.
fn split_join(text: &str, from: &str, to: &str) -> String {
    text.split(from).collect::<alloc::vec::Vec<_>>().join(to)
}

/// Case 422: the chat shows a line ([`crate::chat_message::chat_new_message`])
/// with the chat name `chat_name` of character `to_int(B)`, its `<` and
/// `>` escaped, in its team's color (`#78DBE2` for a team with none), then
/// text A with the level variables written in. A and B are the values the
/// runner read before the `switch`. A character that does not exist
/// throws where its team is read, a chat name that is no text where it is
/// split.
pub(crate) fn say_as_character(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let (first, second) = targets;
    let index = pb2_js_number::js_floor(second.to_number());
    let at = crate::atom::slot(index)
        .filter(|at| game.world.mens.get(*at).is_some())
        .ok_or(Stop::Thrown(Site::SayAsCharacter))?;
    let team = game
        .world
        .mens
        .get(at)
        .ok_or(Stop::Thrown(Site::SayAsCharacter))?
        .team;
    let color = team_color(team).unwrap_or(OTHER_TEAM_COLOR);
    let chat_name = game
        .level
        .characters
        .get(at)
        .ok_or(Stop::Untranslated(Site::SayAsCharacter))?
        .chat_name
        .clone();
    let Some(VariableValue::Text(name)) = chat_name else {
        return Err(Stop::Thrown(Site::SayAsCharacter));
    };
    let mut escaped = name;
    for (character, entity) in ESCAPES {
        escaped = split_join(&escaped, character, entity);
    }
    let text = first
        .to_text()
        .ok_or(Stop::Untranslated(Site::SayAsCharacter))?;
    let said = replace_with_variables(&game.state.level_variables, &text);
    let (start, after_color, after_name, end) = LINE_PARTS;
    let mut line = String::from(start);
    line.push_str(color);
    line.push_str(after_color);
    line.push_str(&escaped);
    line.push_str(after_name);
    line.push_str(&said);
    line.push_str(end);
    crate::chat_message::chat_new_message(game.state, game.events, &line)
        .ok_or(Stop::Untranslated(Site::SayAsCharacter))
}
