//! The barrel loop of the game loop (frame2.js:41110–41200): a barrel
//! near the screen is active; an intact one follows its four atoms and
//! breaks when they fold flat, a broken one places its halves and its
//! debris, whose pieces fade out once their atoms sleep.
use crate::atom::{World, slot};
use crate::atom_life::dispose_atom;
use crate::barrel::{BarrelBlow, BarrelSync, DEBRIS_COUNT, atom_state, hurt_barrel, number_at};
use crate::contact::{Event, Events, State};
use crate::frame::FrameLocals;
use crate::physics::dist2_d;
use crate::script_value::{ScriptValue, read_optional, write};
use core::f64::consts::PI;
use pb2_js_number::js_atan2;

/// Degrees of a half turn.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41131–41131
const HALF_TURN: f64 = 180.0;

/// The four corner atoms' average.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41128–41128
const CORNERS: f64 = 4.0;

/// Half of the triangle's perimeter (Heron's formula).
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41138–41138
const HALF: f64 = 0.5;

/// Degrees a debris piece turns per unit of its horizontal position, and
/// per piece.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:41167–41167
const DEBRIS_TURN: (f64, f64) = (3.0, 60.0);

/// Opacity a debris piece gains or loses per tick.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:41172–41172
const DEBRIS_FADE: f64 = 0.1;

/// Whether a point lies within a screen around the view in each
/// direction and two screens past it.
fn is_near_view(state: &State, horizontal: f64, vertical: f64) -> bool {
    let scale = state.game_scale;
    horizontal > -state.game_horizontal / scale - state.screen_x / scale
        && horizontal < -state.game_horizontal / scale + state.screen_x * 2.0 / scale
        && vertical > -state.game_vertical / scale - state.screen_y / scale
        && vertical < -state.game_vertical / scale + state.screen_y * 2.0 / scale
}

/// Run each barrel; the loop variable is the frame's local `i`, the
/// barrel the global `mc`. `frame_time` is the frame's time stamp
/// `$оIeHeТ`. `None` where the original throws, or where a breaking
/// barrel's `hurt_barrel` reaches code not translated.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41110–41200
pub fn update_barrels(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    frame_time: f64,
) -> Option<()> {
    let mut index = 0.0;
    locals.loop_index = Some(index);
    while index < state.barrelstotal {
        let barrel_slot = slot(index)?;
        let found = world.barrels.get(barrel_slot)?;
        let atoms = &world.atoms;
        let is_near = is_near_view(state, found.position_horizontal, found.position_vertical)
            || is_near_view(
                state,
                number_at(&atoms.ax, found.b_left_top),
                number_at(&atoms.ay, found.b_left_top),
            )
            || is_near_view(
                state,
                number_at(&atoms.ax, found.b_left_bottom),
                number_at(&atoms.ay, found.b_left_bottom),
            );
        if is_near {
            write(
                &mut world.atoms.aactive,
                index + state.owner_base_barrels,
                ScriptValue::Boolean(true),
            )?;
            state.mc = None;
            state.mc_vehicle = None;
            state.mc_gun = None;
            state.mc_barrel = Some(barrel_slot);
            state.mc_flare = None;
            if world.barrels.get(barrel_slot)?.hea > 0.0 {
                follow_intact(state, world, events, index, frame_time)?;
            } else {
                place_broken(state, world, barrel_slot)?;
            }
            let found = world.barrels.get_mut(barrel_slot)?;
            if !found.visible {
                found.visible = true;
            }
            events.push(Event::SampleBarrelClips(index, frame_time));
        } else {
            write(
                &mut world.atoms.aactive,
                index + state.owner_base_barrels,
                ScriptValue::Boolean(false),
            )?;
            let found = world.barrels.get_mut(barrel_slot)?;
            if found.visible {
                found.visible = false;
            }
        }
        index += 1.0;
        locals.loop_index = Some(index);
    }
    Some(())
}

/// An intact barrel sits at its corners' average, turned along its left
/// side; when an atom is awake and the triangle of three corners has no
/// area left (Heron's formula in the globals `u`, `v`, `yy` and `xx`), its
/// health drops to 0 and it breaks.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41126–41148
fn follow_intact(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    frame_time: f64,
) -> Option<()> {
    let barrel_slot = slot(index)?;
    let atoms = &world.atoms;
    let found = world.barrels.get(barrel_slot)?;
    let corners = [
        found.b_left_top,
        found.b_right_bottom,
        found.b_right_top,
        found.b_left_bottom,
    ];
    let [left_top, right_bottom, right_top, left_bottom] = corners;
    let horizontal = (number_at(&atoms.ax, left_top)
        + number_at(&atoms.ax, right_bottom)
        + number_at(&atoms.ax, right_top)
        + number_at(&atoms.ax, left_bottom))
        / CORNERS;
    let vertical = (number_at(&atoms.ay, left_top)
        + number_at(&atoms.ay, right_bottom)
        + number_at(&atoms.ay, right_top)
        + number_at(&atoms.ay, left_bottom))
        / CORNERS;
    let rotation = HALF_TURN
        - js_atan2(
            number_at(&atoms.ax, left_top) - number_at(&atoms.ax, left_bottom),
            number_at(&atoms.ay, left_top) - number_at(&atoms.ay, left_bottom),
        ) / PI
            * HALF_TURN;
    let found = world.barrels.get_mut(barrel_slot)?;
    found.position_horizontal = horizontal;
    found.position_vertical = vertical;
    found.rotation = rotation;
    let is_awake = atom_state(world, left_top).loosely_equals_boolean(true)
        || atom_state(world, left_bottom).loosely_equals_boolean(true)
        || atom_state(world, right_top).loosely_equals_boolean(true)
        || atom_state(world, right_bottom).loosely_equals_boolean(true);
    if is_awake {
        let atoms = &world.atoms;
        let point = |atom: f64| (number_at(&atoms.ax, atom), number_at(&atoms.ay, atom));
        let (top_left_x, top_left_y) = point(left_top);
        let (top_right_x, top_right_y) = point(right_top);
        let (bottom_left_x, bottom_left_y) = point(left_bottom);
        state.horizontal_contact = dist2_d(top_left_x, top_left_y, top_right_x, top_right_y);
        state.vertical_contact = dist2_d(top_left_x, top_left_y, bottom_left_x, bottom_left_y);
        state.yy = dist2_d(bottom_left_x, bottom_left_y, top_right_x, top_right_y);
        state.xx = (state.horizontal_contact + state.vertical_contact + state.yy) * HALF;
        state.xx = state.xx
            * (state.xx - state.horizontal_contact)
            * (state.xx - state.vertical_contact)
            * (state.xx - state.yy);
        if state.xx <= 0.0 {
            world.barrels.get_mut(barrel_slot)?.hea = 0.0;
            hurt_barrel(
                state,
                world,
                events,
                index,
                BarrelSync::Quiet,
                BarrelBlow::Other,
                frame_time,
            )?;
        }
    }
    Some(())
}

/// A broken barrel's halves sit between their atoms, turned along their
/// left sides; each shown debris piece follows its atom and fades out
/// once the atom sleeps, then its atom is disposed of. The loop variable
/// is the global `n2`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41150–41188
fn place_broken(state: &mut State, world: &mut World, barrel_slot: usize) -> Option<()> {
    let atoms = &world.atoms;
    let found = world.barrels.get(barrel_slot)?;
    let average = |list: &[f64], parts: [f64; 4]| {
        (number_at(list, parts[0])
            + number_at(list, parts[1])
            + number_at(list, parts[2])
            + number_at(list, parts[3]))
            / CORNERS
    };
    let upper = [
        found.b_left_top,
        found.b_left1,
        found.b_right_top,
        found.b_right1,
    ];
    let lower = [
        found.b_left_bottom,
        found.b_left2,
        found.b_right_bottom,
        found.b_right2,
    ];
    let (barrel_horizontal, barrel_vertical) = (found.position_horizontal, found.position_vertical);
    let upper_horizontal = average(&atoms.ax, upper) - barrel_horizontal;
    let upper_vertical = average(&atoms.ay, upper) - barrel_vertical;
    let upper_rotation = -js_atan2(
        number_at(&atoms.ax, found.b_left_top) - number_at(&atoms.ax, found.b_left1),
        number_at(&atoms.ay, found.b_left_top) - number_at(&atoms.ay, found.b_left1),
    ) / PI
        * HALF_TURN;
    let lower_horizontal = average(&atoms.ax, lower) - barrel_horizontal;
    let lower_vertical = average(&atoms.ay, lower) - barrel_vertical;
    let lower_rotation = -js_atan2(
        number_at(&atoms.ax, found.b_left_bottom) - number_at(&atoms.ax, found.b_left2),
        number_at(&atoms.ay, found.b_left_bottom) - number_at(&atoms.ay, found.b_left2),
    ) / PI
        * HALF_TURN;
    let found = world.barrels.get_mut(barrel_slot)?;
    found.b1.position_horizontal = upper_horizontal;
    found.b1.position_vertical = upper_vertical;
    found.b1.rotation = upper_rotation;
    found.b2.position_horizontal = lower_horizontal;
    found.b2.position_vertical = lower_vertical;
    found.b2.rotation = lower_rotation;
    state.n2 = 0.0;
    while state.n2 < DEBRIS_COUNT {
        place_debris(state, world, barrel_slot)?;
        state.n2 += 1.0;
    }
    Some(())
}

/// Debris piece `n2` of a broken barrel.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:41162–41187
#[expect(clippy::collapsible_else_if, reason = "Keep the original branches")]
fn place_debris(state: &mut State, world: &mut World, barrel_slot: usize) -> Option<()> {
    let piece = slot(state.n2)?;
    let found = world.barrels.get(barrel_slot)?;
    if !found.debris.get(piece)?.visible {
        return Some(());
    }
    let atom = *found.debris_atoms.get(piece)?;
    let atom_key = atom.unwrap_or(f64::NAN);
    let horizontal = number_at(&world.atoms.ax, atom_key) - found.position_horizontal;
    let vertical = number_at(&world.atoms.ay, atom_key) - found.position_vertical;
    let (per_unit, per_piece) = DEBRIS_TURN;
    let is_asleep = read_optional(&world.atoms.aio, atom).loosely_equals_boolean(false);
    let clip = world.barrels.get_mut(barrel_slot)?.debris.get_mut(piece)?;
    clip.position_horizontal = horizontal;
    clip.position_vertical = vertical;
    clip.rotation = clip.position_horizontal * per_unit + state.n2 * per_piece;
    if is_asleep {
        if clip.alpha > 0.0 {
            clip.alpha -= DEBRIS_FADE;
        } else {
            clip.visible = false;
            dispose_atom(state, world, atom_key)?;
            *world
                .barrels
                .get_mut(barrel_slot)?
                .debris_atoms
                .get_mut(piece)? = None;
        }
    } else {
        if clip.alpha < 1.0 {
            clip.alpha += DEBRIS_FADE;
        }
    }
    Some(())
}
