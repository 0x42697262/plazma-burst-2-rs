//! The guns' clips (`guns[i]`, `new <class>` added at the top of `game`
//! as the level or a trigger makes it, `game.removeChild` as it is
//! destroyed): each shows the frame `currentFrame` of its class's sprite
//! sheet part (`AssembleGunMovieClip`, the part `symbol_frames` names) at
//! the place, turn, scale, opacity and visibility the page left on it;
//! a held gun's place and turn are those `place_from_atoms` gives it at
//! the drawing's moment, which the page's render writes before the
//! drawing.
//!
//! # Incomplete
//! A gun's children are not drawn: the laser `ray`, the `riflestatus`
//! lamp and what its class's frame scripts add.
use crate::desktop::game::display::Clip;
use crate::desktop::game::display::decors::effects::PartOf;
use pb2_game::page::Game;

/// The clip of gun `at`, with the parts `part_of` gives; `None` for a
/// gun the level does not hold.
pub(crate) fn gun_clip(game: &Game, at: usize, part_of: &PartOf<'_>) -> Option<Clip> {
    let gun = game.world.guns.get(at)?;
    let record = game.level.guns.get(at)?;
    let arrays = &game.state.level_variables.arrays;
    let graphics = pb2_game::sprite_sheet::resource_part(record.class)
        .and_then(|name| part_of(name)?.frame_graphics(gun.current_frame, 1.0));
    Some(Clip {
        horizontal: gun.position_horizontal,
        vertical: gun.position_vertical,
        rotation: gun.rotation.0.to_number(arrays),
        scale_x: gun.clip.scale_x.to_number(arrays),
        scale_y: gun.clip.scale_y.to_number(arrays),
        alpha: gun.clip.alpha,
        visible: gun.clip.visible,
        graphics,
        ..Clip::default()
    })
}
