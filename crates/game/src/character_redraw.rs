//! The character's redraw `$OМoMА` (frame2.js:7891–8119), an HTML5-only
//! method that places the health bar, leg, arm, body and head clips of a
//! character at the interpolated positions of its atoms; Flash draws them
//! inline in `PlayerLogic` (MainTimeline.as:33514). Two of its writes are
//! read outside the display: each interpolated position stamps the newest
//! sample of its atom with the draw time (frame2.js:25033), which the next
//! sample copies, and the angle of the spine goes to the global `xx`
//! (8000–8003). Those run here; the clips are placed by the display on
//! [`Event::RedrawCharacter`].
use crate::atom::{World, index_value};
use crate::contact::{Event, Events, Player, State};
use crate::interpolation::{Point, interpolated_atom_position};
use crate::script_value::read;
use pb2_js_number::js_atan2;

/// Interpolated position of one atom of the character at `time`.
fn position(state: &State, world: &mut World, atom: f64, time: f64) -> Option<Point> {
    let mut point = Point::default();
    interpolated_atom_position(state, world, atom, time, &mut point)?;
    Some(point)
}

/// Redraw character `index` at `time`, the method's parameter `t`
/// (`Date.now()` where the caller passes none). The head's position is
/// taken first; while the toe or the body is awake, the positions of the
/// toe, legs, body, arms, split atoms and head end are taken in the
/// original order and `xx` becomes the angle from the body to the toe, or
/// to the upper split atom of a split body while blood is shown or in
/// multiplayer. `None` where the original throws.
///
/// The leg and arm bones it calls (`$с0сеО`, frame2.js:20444, and
/// `$МOocM`, 20418) write only clip properties and the globals
/// `$еlIpcO` and `$el0eOc`, which only they read (20415–20521).
///
/// Original: `$OМoMА`, game/scripts/frame2.js:7891–8119
pub(crate) fn redraw_character(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: usize,
    time: f64,
) -> Option<()> {
    let mover: Player = world.mens.get(index)?.clone();
    position(state, world, mover.b_head_start, time)?;
    let is_awake = read(&world.atoms.aio, mover.b_toe).is_truthy()
        || read(&world.atoms.aio, mover.b_body).is_truthy();
    if is_awake {
        let toe = position(state, world, mover.b_toe, time)?;
        position(state, world, mover.b_leg1, time)?;
        position(state, world, mover.b_leg2, time)?;
        let body = position(state, world, mover.b_body, time)?;
        position(state, world, mover.b_arm1, time)?;
        position(state, world, mover.b_arm2, time)?;
        let upper_split = position(state, world, mover.b_brk1, time)?;
        position(state, world, mover.b_brk2, time)?;
        position(state, world, mover.b_head_end, time)?;
        let is_split_shown = mover.brk_body && (state.violence || state.mp_mode);
        if is_split_shown {
            state.xx = js_atan2(
                upper_split.position_horizontal - body.position_horizontal,
                upper_split.position_vertical - body.position_vertical,
            );
        } else {
            state.xx = js_atan2(
                toe.position_horizontal - body.position_horizontal,
                toe.position_vertical - body.position_vertical,
            );
        }
    }
    events.push(Event::RedrawCharacter(index_value(index)?, time));
    Some(())
}
