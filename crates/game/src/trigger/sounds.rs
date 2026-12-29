//! The action that plays a sound the map names.
use crate::contact::Event;
use crate::positioned_sound::{listing_of, place_sound};
use crate::site::Site;
use crate::trigger::characters::region;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::{Side, parse_integer, read};
use crate::trigger::{Action, Game, Stop};

/// Case 284: the sound named A plays at the middle of region B,
/// `play_sound(DefineSoundSource(A), …)` ([`TriggerEvent::NamedSound`]);
/// B is converted and written back. A region that does not exist throws
/// first; with sound on and the game shown, a sound the library does not
/// hold or a place that is not a number throws in `play_sound`
/// ([`place_sound`]), and so does every sound after a place that is not a
/// number stranded its channel. `DefineSoundSource` only makes an object,
/// so the `catch` never runs and the sound `t_switch_denied` the local
/// starts with is never played.
pub(crate) fn play_named_sound(game: &mut Game, action: Action) -> Result<(), Stop> {
    let second = parse_integer(game.level, action, Side::Second, Site::PlayNamedSound1)?;
    let name = read(game.level, action, Side::First, Site::PlayNamedSound2)?.to_text();
    let place = region(game, &second, Site::PlayNamedSound3)?;
    let horizontal = place.position_horizontal + place.width / 2.0;
    let vertical = place.position_vertical + place.height / 2.0;
    let placement = place_sound(
        game.state,
        game.events,
        horizontal,
        vertical,
        listing_of(name.as_deref()),
    )
    .ok_or(Stop::Thrown(Site::PlayNamedSound4))?;
    if let Some(transform) = placement.played() {
        game.events.push(Event::Trigger(TriggerEvent::NamedSound(
            name, horizontal, vertical, transform,
        )));
    }
    Ok(())
}
