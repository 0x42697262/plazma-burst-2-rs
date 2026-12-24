//! The rope, vehicle kind 5 (frame2.js:39921–40147): a chain of ten atoms
//! hanging from the vehicle's position. Once rested, the local player
//! grabs the atom its back hand touches; the holder swings it with the
//! walk keys, climbs with the up and down keys, and lets go with the use
//! key, the fall key or death, jumping off with a walk key held.
use crate::atom::World;
use crate::contact::{Event, Events, State, js_max, js_min};
use crate::frame::FrameLocals;
use crate::physics::dist2_d;
use crate::script_value::{ScriptValue, read};
use crate::vehicle_kinds::car::DRIVER_STABILITY;
use crate::vehicle_kinds::{
    character, character_mut, number, number_mut, set_atom_state, set_sleep_time, vehicle,
    vehicle_mut,
};
use pb2_js_number::{js_atan2, js_ceil, js_cos, js_floor, js_round, js_sin};

/// Segments of the rope, each from atom `n` to atom `n+1`.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39934–39934
const SEGMENTS: f64 = 9.0;

/// `scaleY` of a segment clip per unit of length.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39947–39947
const SEGMENT_SCALE: f64 = 0.01;

/// Reach of the local player's back hand for a rope atom.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:39956–39956
const GRAB_REACH: f64 = 40.0;

/// `gspeed` above which reduced physics doubles the holder's pull.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:39983–39984
const FAST_TICK: (f64, f64) = (1.25, 2.0);

/// Share of the pull in a swing, and per climb key.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40024–40029
const SWING: (f64, f64) = (0.5, 0.25);

/// Lowest and highest place along the rope.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40029–40029
const CLIMB_RANGE: (f64, f64) = (0.5, 8.0);

/// Least speed of a holder jumping off, sideways and up.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:40067–40076
const JUMP_OFF: f64 = 25.0;

/// Rest after the holder lets go.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:40141–40141
const LET_GO_REST: f64 = 40.0;

/// The rope's atom `"b_c"+number` for `number` 0 to 9; the inner `None`
/// for `undefined`, which any other number reads; `None` where the rope
/// is missing.
#[expect(
    clippy::option_option,
    reason = "The outer `None` is a missing object, the inner the original's `undefined`"
)]
fn rope_atom(world: &World, index: f64, number: f64) -> Option<Option<f64>> {
    let rope = vehicle(world, index)?;
    let [first, fifth, sixth, seventh, eighth, ninth, tenth] = rope.rope_atoms;
    let atoms = [
        first, rope.b_c1, rope.b_c2, rope.b_c3, fifth, sixth, seventh, eighth, ninth, tenth,
    ];
    Some(
        crate::atom::slot(number)
            .and_then(|position| atoms.get(position).copied())
            .flatten(),
    )
}

/// A rope's tick: its first atom holds still at the rope's position, it
/// counts down its rest, places each segment, lets the local player grab
/// and its holder swing and climb, carries the holder, and lets it go.
/// The loop variable is the frame's local `i2`; `$HТolp1` is
/// `lets_go`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39921–40147
///
/// # Quirk
/// A swinging holder's atom gets `atim[atom]=true` (40033), the boolean,
/// which the physics adds `gspeed` to as 1 (25420, 25440) and never finds
/// strictly equal to 0 (25341–25342).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
pub fn update_rope(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    locals: &mut FrameLocals,
    index: f64,
) -> Option<()> {
    let rope = vehicle(world, index)?;
    let [anchor, ..] = rope.rope_atoms;
    let (horizontal, vertical) = (rope.position_horizontal, rope.position_vertical);
    *number_mut(&mut world.atoms.ax, anchor)? = horizontal;
    *number_mut(&mut world.atoms.ay, anchor)? = vertical;
    *number_mut(&mut world.atoms.atox, anchor)? = 0.0;
    *number_mut(&mut world.atoms.atoy, anchor)? = 0.0;
    let rope = vehicle_mut(world, index)?;
    if rope.resttim > 0.0 {
        rope.resttim -= state.gspeed;
    }
    let mut lets_go = false;
    let mut segment = 0.0;
    locals.second_loop_index = Some(segment);
    while segment < SEGMENTS {
        place_segment(world, events, index, segment)?;
        if vehicle(world, index)?.resttim <= 0.0 {
            grab(state, world, index, segment)?;
        }
        let master = vehicle(world, index)?.master;
        if master != -1.0 {
            if read(&world.atoms.aactive, master).is_truthy() {
                if js_round(vehicle(world, index)?.grab_position) == segment {
                    swing(state, world, index, segment, &mut lets_go)?;
                }
            }
        }
        segment += 1.0;
        locals.second_loop_index = Some(segment);
    }
    let master = vehicle(world, index)?.master;
    if master != -1.0 {
        if read(&world.atoms.aactive, master).is_truthy() {
            carry(state, world, index, lets_go)?;
        }
    }
    if lets_go {
        let master = vehicle(world, index)?.master;
        character_mut(world, master)?.key_fall = false;
        if master == state.mp_myid {
            state.key_fall = false;
        }
        let rope = vehicle_mut(world, index)?;
        rope.master = -1.0;
        rope.resttim = LET_GO_REST;
        character_mut(world, master)?.holding_vehicle = -1.0;
    }
    Some(())
}

/// Segment clip `"ch"+segment` follows its atom, turned and stretched
/// toward the next one; the atom stays awake.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39936–39947
fn place_segment(world: &mut World, events: &mut Events, index: f64, segment: f64) -> Option<()> {
    let atom = rope_atom(world, index, segment)?;
    let rope = vehicle(world, index)?;
    let horizontal = number(&world.atoms.ax, atom)? - rope.position_horizontal;
    let vertical = number(&world.atoms.ay, atom)? - rope.position_vertical;
    set_atom_state(world, atom, ScriptValue::Boolean(true))?;
    set_sleep_time(world, atom, ScriptValue::Number(0.0))?;
    let next = rope_atom(world, index, segment + 1.0)?;
    let atoms = &world.atoms;
    let rotation = 180.0
        - js_atan2(
            number(&atoms.ax, atom)? - number(&atoms.ax, next)?,
            number(&atoms.ay, atom)? - number(&atoms.ay, next)?,
        ) * 180.0
            / core::f64::consts::PI;
    let scale = dist2_d(
        number(&atoms.ax, atom)?,
        number(&atoms.ay, atom)?,
        number(&atoms.ax, next)?,
        number(&atoms.ay, next)?,
    ) * SEGMENT_SCALE;
    events.push(Event::PlaceRopeSegment(
        index,
        segment,
        [horizontal, vertical, rotation, scale],
    ));
    Some(())
}

/// A free rope is grabbed by the local player, on foot, not pressing the
/// use key and holding nothing, whose back hand is within 40 units of the
/// atom: the atom jumps to the hand.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39949–39971
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original loose comparisons of numbers and nested tests"
)]
fn grab(state: &State, world: &mut World, index: f64, segment: f64) -> Option<()> {
    if vehicle(world, index)?.master == -1.0 {
        if !state.key_pick {
            let local = character(world, state.mp_myid)?;
            if local.incar == -1.0 {
                if local.holding_vehicle == -1.0 {
                    let atom = rope_atom(world, index, segment)?;
                    let hand = local.b_arm2;
                    let atoms = &world.atoms;
                    let distance = dist2_d(
                        number(&atoms.ax, atom)?,
                        number(&atoms.ay, atom)?,
                        number(&atoms.ax, hand)?,
                        number(&atoms.ay, hand)?,
                    );
                    if distance < GRAB_REACH {
                        let rope = vehicle_mut(world, index)?;
                        rope.master = state.mp_myid;
                        rope.grab_position = segment;
                        let master = rope.master;
                        let holder = character_mut(world, master)?;
                        holder.holding_vehicle = index;
                        let hand = holder.b_arm2;
                        let atoms = &mut world.atoms;
                        *number_mut(&mut atoms.ax, atom)? = number(&atoms.ax, hand)?;
                        *number_mut(&mut atoms.ay, atom)? = number(&atoms.ay, hand)?;
                        *number_mut(&mut atoms.atox, atom)? = number(&atoms.atox, hand)?;
                        *number_mut(&mut atoms.atoy, atom)? = number(&atoms.atoy, hand)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// The holder's atom: the walk keys swing it across the rope, the up and
/// down keys move the holder along it, and the use key, the holder's
/// fall key or its death make it let go.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:39977–40041
#[expect(clippy::similar_names, reason = "The original's two keys")]
fn swing(
    state: &State,
    world: &mut World,
    index: f64,
    segment: f64,
    lets_go: &mut bool,
) -> Option<()> {
    let master = vehicle(world, index)?.master;
    let holder = character_mut(world, master)?;
    holder.stability = DRIVER_STABILITY;
    let (act_movex, act_movey, key_fall) = (holder.act_movex, holder.act_movey, holder.key_fall);
    let mut pull = state.gspeed;
    let (fast, doubled) = FAST_TICK;
    if state.lite_phys && state.gspeed > fast {
        pull *= doubled;
    }
    let atom = rope_atom(world, index, segment)?;
    let rope = vehicle(world, index)?;
    let angle = js_atan2(
        rope.position_horizontal - number(&world.atoms.ax, atom)?,
        rope.position_vertical - number(&world.atoms.ay, atom)?,
    ) + core::f64::consts::PI / 2.0;
    let (swing_share, climb_share) = SWING;
    *number_mut(&mut world.atoms.atox, atom)? -= js_sin(angle) * act_movex * pull * swing_share;
    *number_mut(&mut world.atoms.atoy, atom)? -= js_cos(angle) * act_movex * pull * swing_share;
    let (lowest, highest) = CLIMB_RANGE;
    let rope = vehicle_mut(world, index)?;
    rope.grab_position = js_max(
        lowest,
        js_min(highest, rope.grab_position + act_movey * climb_share * pull),
    );
    set_atom_state(world, atom, ScriptValue::Boolean(true))?;
    set_sleep_time(world, atom, ScriptValue::Boolean(true))?;
    if state.key_pick || key_fall || character(world, master)?.dead {
        *lets_go = true;
    }
    Some(())
}

/// The holder's back hand and body move to its place between the two
/// nearest atoms with their speed, the rest of it with them; jumping off
/// with a walk key throws it at least 25 units sideways and up; its body
/// hangs below the rope's top and its toe the other way. The holder's
/// own tick speed is `gspeed2`, another's `gspeed`.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:40046–40129
#[expect(
    clippy::float_cmp,
    reason = "The original compares the holder strictly, both numbers"
)]
fn carry(state: &State, world: &mut World, index: f64, lets_go: bool) -> Option<()> {
    let rope = vehicle(world, index)?;
    let master = rope.master;
    let speed = if master == state.mp_myid {
        state.gspeed2
    } else {
        state.gspeed
    };
    let place = rope.grab_position;
    let lower_number = js_floor(place);
    let upper_number = js_ceil(place);
    let morph = place - lower_number;
    let lower = rope_atom(world, index, lower_number)?;
    let upper = rope_atom(world, index, upper_number)?;
    let atoms = &world.atoms;
    let target_horizontal =
        number(&atoms.ax, upper)? * morph + number(&atoms.ax, lower)? * (1.0 - morph);
    let target_vertical =
        number(&atoms.ay, upper)? * morph + number(&atoms.ay, lower)? * (1.0 - morph);
    let mut speed_horizontal =
        number(&atoms.atox, upper)? * morph + number(&atoms.atox, lower)? * (1.0 - morph);
    let mut speed_vertical =
        number(&atoms.atoy, upper)? * morph + number(&atoms.atoy, lower)? * (1.0 - morph);
    let holder = character(world, master)?;
    if lets_go {
        if holder.act_movex < 0.0 {
            speed_horizontal = js_min(-JUMP_OFF, speed_horizontal);
            if speed_vertical > -JUMP_OFF {
                speed_vertical = -JUMP_OFF;
            }
        } else if holder.act_movex > 0.0 {
            speed_horizontal = js_max(JUMP_OFF, speed_horizontal);
            if speed_vertical > -JUMP_OFF {
                speed_vertical = -JUMP_OFF;
            }
        }
    }
    let (hand, body) = (holder.b_arm2, holder.b_body);
    let rest = [
        holder.b_arm1,
        holder.b_toe,
        holder.b_leg1,
        holder.b_leg2,
        holder.b_head_start,
        holder.b_head_end,
    ];
    let toe = holder.b_toe;
    let atoms = &mut world.atoms;
    let moved_horizontal = target_horizontal - number(&atoms.ax, hand)?;
    let moved_vertical = target_vertical - number(&atoms.ay, hand)?;
    *number_mut(&mut atoms.ax, hand)? += moved_horizontal;
    *number_mut(&mut atoms.ay, hand)? += moved_vertical;
    *number_mut(&mut atoms.ax, body)? += moved_horizontal;
    *number_mut(&mut atoms.ay, body)? += moved_vertical;
    *number_mut(&mut atoms.atox, hand)? = speed_horizontal;
    *number_mut(&mut atoms.atoy, hand)? = speed_vertical;
    *number_mut(&mut atoms.atox, body)? = speed_horizontal;
    *number_mut(&mut atoms.atoy, body)? = speed_vertical;
    for atom in rest {
        *number_mut(&mut atoms.ax, atom)? += moved_horizontal;
        *number_mut(&mut atoms.ay, atom)? += moved_vertical;
    }
    let rope = vehicle(world, index)?;
    let angle = js_atan2(
        rope.position_horizontal - number(&world.atoms.ax, upper)?,
        rope.position_vertical - number(&world.atoms.ay, upper)?,
    );
    let atoms = &mut world.atoms;
    *number_mut(&mut atoms.atox, body)? += js_sin(angle) * speed;
    *number_mut(&mut atoms.atoy, body)? += js_cos(angle) * speed;
    *number_mut(&mut atoms.atox, toe)? -= js_sin(angle) * speed;
    *number_mut(&mut atoms.atoy, toe)? -= js_cos(angle) * speed;
    Some(())
}
