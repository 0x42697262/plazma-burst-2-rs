//! The action that plays one of the map's songs.
use crate::site::Site;
use crate::trigger::target::{Side, TargetValue, parse_integer, read};
use crate::trigger::{Action, Game, Stop};

/// Case 229: the action's target A becomes `parse_integer(A)` in the
/// trigger, then the song it names plays
/// ([`crate::custom_song::custom_song_play`]) with A read again.
pub(crate) fn play_song(game: &mut Game, action: Action) -> Result<(), Stop> {
    parse_integer(game.level, action, Side::First, Site::PlaySong1)?;
    let id = match read(game.level, action, Side::First, Site::PlaySong2)? {
        TargetValue::Number(number) => Some(number),
        TargetValue::Undefined | TargetValue::Method => None,
        TargetValue::Text(_) => return Err(Stop::Untranslated(Site::PlaySong2)),
    };
    crate::custom_song::custom_song_play(game.state, game.level, id);
    Ok(())
}
