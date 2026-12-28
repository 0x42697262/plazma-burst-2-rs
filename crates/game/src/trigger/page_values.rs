//! Actions that read the page around the level: the state of the chat
//! input and the number of drawings of the last second.
use crate::level_variables::{VariableValue, write_variable};
use crate::site::Site;
use crate::trigger::target::TargetValue;
use crate::trigger::variables::name_of;
use crate::trigger::{Game, Stop};

/// The value of a hidden chat input.
const CHAT_HIDDEN: f64 = 0.0;

/// The value of a chat input open to everyone, whose label shows its first
/// frame.
const CHAT_TO_EVERYONE: f64 = 1.0;

/// The value of a chat input open to the team.
const CHAT_TO_TEAM: f64 = 2.0;

/// The frame of the chat input's label that shows the chat to everyone.
const EVERYONE_FRAME: f64 = 1.0;

/// Case 463: variable A takes 0 where the chat input box is hidden, 1
/// where its label shows its first frame (the chat to everyone), else 2.
/// A is the value the runner read before the `switch`.
pub(crate) fn read_chat_input(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let chat = &game.state.chat_input;
    if !chat.box_shown {
        let name = name_of(&targets.0, Site::ReadChatInput1)?;
        write_variable(
            game.state,
            Site::ReadChatInput1,
            name,
            VariableValue::Number(CHAT_HIDDEN),
        );
    } else if chat.box_mode_frame == EVERYONE_FRAME {
        let name = name_of(&targets.0, Site::ReadChatInput2)?;
        write_variable(
            game.state,
            Site::ReadChatInput2,
            name,
            VariableValue::Number(CHAT_TO_EVERYONE),
        );
    } else {
        let name = name_of(&targets.0, Site::ReadChatInput3)?;
        write_variable(
            game.state,
            Site::ReadChatInput3,
            name,
            VariableValue::Number(CHAT_TO_TEAM),
        );
    }
    Ok(())
}

/// Case 510: variable A takes `to_int` of the number of drawings the page
/// started in the last second, the frame rate its counter shows
/// ([`crate::contact::State::render_frame_starts`]). A is the value the
/// runner read before the `switch`.
pub(crate) fn read_frame_count(
    game: &mut Game,
    targets: &(TargetValue, TargetValue),
) -> Result<(), Stop> {
    let length = crate::atom::index_value(game.state.render_frame_starts.len())
        .ok_or(Stop::Untranslated(Site::ReadFrameCount))?;
    let count = pb2_js_number::js_floor(length);
    let name = name_of(&targets.0, Site::ReadFrameCount)?;
    write_variable(
        game.state,
        Site::ReadFrameCount,
        name,
        VariableValue::Number(count),
    );
    Ok(())
}
