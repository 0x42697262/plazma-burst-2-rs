//! The local player's kinetic pull (frame2.js:37088–37237), part of the
//! limb poses of `PlayerLogic` ([`crate::limb_pose`]): the back arm
//! reaches along the aim, and the held atom (`cinetic_target`) is pulled
//! toward the aim point at the arm's distance from the aim, capped at
//! `kinetic_range`. A loose atom pushes the player back and both lose
//! stability; a character it belongs to is alerted. A gun held by a
//! teammate who may drop it is pulled from its hands; any other held gun
//! is let go.
use crate::alert::alerted;
use crate::atom::{ElementKey, World, element, slot};
use crate::contact::{Events, Player, State, js_max, js_min};
use crate::effect::{CINETIC_EFFECT, effect};
use crate::line_trace::trace_line;
use crate::physics::{dist2_d, vector_dist2_d};
use crate::player_logic::Center;
use crate::script_value::{ScriptValue, read, write};
use crate::standing::turn;
use pb2_js_number::{js_cos, js_sin};

/// Angle of the back arm from the aim toward the side, and its reach in
/// units of the scale.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37090–37090
const ARM_REACH: (f64, f64) = (0.2, 30.0);

/// Strength of the back arm's turn.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37090–37090
const ARM_TURN: f64 = 1.0;

/// Weapon pause while pulling, at least.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37091–37092
const PULL_PAUSE: f64 = 1.0;

/// Distance below which an empty test runs.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37097–37097
const NEAR_AIM: f64 = 70.0;

/// `cinetic_target` with no atom held.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37107–37107
const NO_TARGET: f64 = -1.0;

/// Speed of the body, or difference of the body's and the atom's speeds,
/// below which the atom is pulled.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37110–37110
const PULL_SPEED_LIMIT: f64 = 8.0;

/// Distance beyond `kinetic_range` within which the atom is pulled.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37111–37111
const RANGE_MARGIN: f64 = 50.0;

/// Shortest reach of the pull.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37113–37114
const MIN_REACH: f64 = 10.0;

/// Pull per unit of the atom's distance from its goal over the reach.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37118–37119
const PULL_GAIN: f64 = 4.0;

/// Pull strength, at least, by which the pull is divided.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37123–37124
const MIN_PULL: f64 = 50.0;

/// Pull speed at full strength, and the strength from which it is full.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37129–37130
const PULL_SPEED: (f64, f64) = (100.0, 30.0);

/// `aactive` of an atom that does not push back: 1000.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37159 and 37209
const STATIC_ATOM: f64 = 1000.0;

/// Share of the pull that pushes the player back.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37161–37162
const RECOIL_SHARE: f64 = 0.25;

/// Divisor of the push back given to a character's speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37167–37181
const SPEED_SHARE: f64 = 6.0;

/// Stability the pull leaves, at most, and its loss per unit of speed
/// difference.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37171–37178
const PULL_STABILITY: (f64, f64) = (-0.1, 0.025);

/// Owners below this are characters.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37174–37174
const CHARACTER_OWNERS: f64 = 100.0;

/// `incar` of a character on foot.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37174–37174
const ON_FOOT: f64 = -1.0;

/// Chance per tick of the pull's effects.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37198–37198
const EFFECT_CHANCE: f64 = 0.3;

/// `picken_by` of a gun nobody holds, and `curwea` of empty hands.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37213–37225
const NOBODY: f64 = -1.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

fn atom(list: &mut [f64], atom: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// Reach with the back arm and pull the held atom. The arm's distance
/// from the aim is the global `u`; `events` receives the effects. `None`
/// where the original throws or a draw is missing.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37088–37237
#[expect(
    clippy::needless_ifs,
    clippy::collapsible_if,
    reason = "Keep the original empty test and nested tests"
)]
pub(crate) fn pull_kinetic_target(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    center: &mut Center,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (spread, reach) = ARM_REACH;
    let mover = character(state, world)?;
    let body_horizontal = element(&world.atoms.ax, mover.b_body)?;
    let body_vertical = element(&world.atoms.ay, mover.b_body)?;
    let target = (
        body_horizontal + js_sin(mover.ang + mover.side * spread) * reach * mover.scale,
        body_vertical + js_cos(mover.ang + mover.side * spread) * reach * mover.scale,
    );
    let arm = mover.b_arm2;
    turn(state, world, arm, target, ARM_TURN)?;
    let mover = character_mut(state, world)?;
    if mover.wep_pause < PULL_PAUSE {
        mover.wep_pause = PULL_PAUSE;
    }
    let mover = character(state, world)?;
    state.horizontal_contact = dist2_d(
        element(&world.atoms.ax, mover.b_arm2)?,
        element(&world.atoms.ay, mover.b_arm2)?,
        mover.tarx,
        mover.tary,
    );
    if state.horizontal_contact < NEAR_AIM {}
    if state.horizontal_contact > state.kinetic_range {
        state.horizontal_contact = state.kinetic_range;
    }
    let held = state.cinetic_target;
    if held != NO_TARGET {
        let awake = read(&world.atoms.aio, held);
        if awake.loosely_equals_boolean(true) || awake.loosely_equals_boolean(false) {
            if state.kinetic_through_walls || has_clear_line(state, world, held)? {
                if is_slow_enough(state, world, held)? {
                    if state.horizontal_contact < state.kinetic_range + RANGE_MARGIN {
                        pull(state, world, events, held, center, clock)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// `trace_line` from the back arm to the held atom.
fn has_clear_line(state: &mut State, world: &World, held: f64) -> Option<bool> {
    let arm = character(state, world)?.b_arm2;
    let atoms = &world.atoms;
    let (arm_horizontal, arm_vertical) = (element(&atoms.ax, arm)?, element(&atoms.ay, arm)?);
    let (held_horizontal, held_vertical) = (element(&atoms.ax, held)?, element(&atoms.ay, held)?);
    trace_line(
        state,
        world,
        arm_horizontal,
        arm_vertical,
        held_horizontal,
        held_vertical,
    )
}

/// The body and the held atom move at nearly the same speed, or the body
/// nearly rests.
fn is_slow_enough(state: &State, world: &World, held: f64) -> Option<bool> {
    let body = character(state, world)?.b_body;
    let atoms = &world.atoms;
    let (body_horizontal, body_vertical) =
        (element(&atoms.atox, body)?, element(&atoms.atoy, body)?);
    Some(
        dist2_d(
            body_horizontal,
            body_vertical,
            element(&atoms.atox, held)?,
            element(&atoms.atoy, held)?,
        ) < PULL_SPEED_LIMIT
            || vector_dist2_d(body_horizontal, body_vertical) < PULL_SPEED_LIMIT,
    )
}

/// Pull the held atom toward the aim point at the reach `u`, with the
/// push back, the effects, the wake-up and the gun taken from its holder.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37112–37236
fn pull(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    held: f64,
    center: &mut Center,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.horizontal_contact < MIN_REACH {
        state.horizontal_contact = MIN_REACH;
    }
    let mover = character(state, world)?;
    let reach = state.horizontal_contact;
    center.horizontal =
        ScriptValue::Number(element(&world.atoms.ax, mover.b_arm2)? + js_sin(mover.ang) * reach);
    center.vertical =
        ScriptValue::Number(element(&world.atoms.ay, mover.b_arm2)? + js_cos(mover.ang) * reach);
    center.horizontal = ScriptValue::Number(
        (center.horizontal.to_number() - element(&world.atoms.ax, held)?) / reach * PULL_GAIN,
    );
    center.vertical = ScriptValue::Number(
        (center.vertical.to_number() - element(&world.atoms.ay, held)?) / reach * PULL_GAIN,
    );
    state.horizontal_contact = dist2_d(
        center.horizontal.to_number(),
        center.vertical.to_number(),
        0.0,
        0.0,
    );
    if state.horizontal_contact < MIN_PULL {
        state.horizontal_contact = MIN_PULL;
    }
    let (full_speed, full_strength) = PULL_SPEED;
    let strength = state.horizontal_contact;
    center.horizontal = ScriptValue::Number(
        center.horizontal.to_number() / strength
            * full_speed
            * js_min(strength / full_strength, 1.0),
    );
    center.vertical = ScriptValue::Number(
        center.vertical.to_number() / strength * full_speed * js_min(strength / full_strength, 1.0),
    );
    let speed = state.thispulspeed;
    *atom(&mut world.atoms.atox, held)? += center.horizontal.to_number() * speed;
    *atom(&mut world.atoms.atoy, held)? += center.vertical.to_number() * speed;
    if !read(&world.atoms.aactive, held).strictly_equals_number(STATIC_ATOM) {
        push_back(state, world, events, held, center, clock)?;
    }
    if state.random()? < EFFECT_CHANCE * speed {
        let arm = character(state, world)?.b_arm2;
        let atoms = &world.atoms;
        let (held_horizontal, held_vertical) =
            (element(&atoms.ax, held)?, element(&atoms.ay, held)?);
        let (arm_horizontal, arm_vertical) = (element(&atoms.ax, arm)?, element(&atoms.ay, arm)?);
        effect(
            state,
            world,
            events,
            held_horizontal,
            held_vertical,
            CINETIC_EFFECT,
            0.0,
            0.0,
        )?;
        effect(
            state,
            world,
            events,
            arm_horizontal,
            arm_vertical,
            CINETIC_EFFECT,
            0.0,
            0.0,
        )?;
    }
    write(&mut world.atoms.aio, held, ScriptValue::Boolean(true))?;
    *world.atoms.atim.get_mut(slot(held)?)? = ScriptValue::Number(0.0);
    if !read(&world.atoms.aactive, held).strictly_equals_number(STATIC_ATOM) {
        let owner = element(&world.atoms.aof, held)?;
        if owner >= state.owner_base_guns && owner < state.owner_base_guns + state.owner_range {
            take_gun(state, world, events, owner - state.owner_base_guns)?;
        }
    }
    if !state.key_kinetic {
        state.cinetic_target = NO_TARGET;
    }
    Some(())
}

/// A quarter of the pull pushes the player's body and speed back, and it
/// loses stability in the air or pulling down; a character on foot the
/// atom belongs to takes the push, loses stability in the air or pulled
/// up, and an enemy of the local player hunts it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37160–37193
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    clippy::manual_range_contains,
    reason = "Keep the original nested tests, exact comparisons and bounds"
)]
fn push_back(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    held: f64,
    center: &mut Center,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    center.horizontal = ScriptValue::Number(center.horizontal.to_number() * RECOIL_SHARE);
    center.vertical = ScriptValue::Number(center.vertical.to_number() * RECOIL_SHARE);
    let speed = state.thispulspeed;
    let (horizontal, vertical) = (center.horizontal.to_number(), center.vertical.to_number());
    let body = character(state, world)?.b_body;
    *atom(&mut world.atoms.atox, body)? -= horizontal * speed;
    *atom(&mut world.atoms.atoy, body)? -= vertical * speed;
    let mover = character_mut(state, world)?;
    mover.tox -= horizontal * speed / SPEED_SHARE;
    mover.toy -= vertical * speed / SPEED_SHARE;
    let (lowest, loss) = PULL_STABILITY;
    if !character(state, world)?.stand || vertical > 0.0 {
        if character(state, world)?.stability > lowest {
            let difference = speed_difference(state, world, held)?;
            let mover = character_mut(state, world)?;
            mover.stability = js_max(lowest, mover.stability - difference * speed * loss);
        }
    }
    let owner = element(&world.atoms.aof, held)?;
    let is_on_foot =
        owner >= 0.0 && owner < CHARACTER_OWNERS && world.mens.get(slot(owner)?)?.incar == ON_FOOT;
    if is_on_foot {
        let index = slot(owner)?;
        let other = world.mens.get(index)?;
        if !other.stand || vertical < 0.0 {
            if other.stability > lowest {
                let difference = speed_difference(state, world, held)?;
                let other = world.mens.get_mut(index)?;
                other.stability = js_max(lowest, other.stability - difference * speed * loss);
            }
        }
        let other = world.mens.get_mut(index)?;
        other.tox += horizontal * speed / SPEED_SHARE;
        other.toy += vertical * speed / SPEED_SHARE;
        let local_team = world.mens.get(slot(state.mp_myid)?)?.team;
        let other = world.mens.get(index)?;
        if other.team != local_team {
            if other.hunt != state.mp_myid {
                if other.hea > 0.0 {
                    alerted(state, world, events, index, clock)?;
                    world.mens.get_mut(index)?.hunt = state.mp_myid;
                }
            }
        }
    }
    Some(())
}

/// `Dist2D` of the body's and the held atom's speeds.
fn speed_difference(state: &State, world: &World, held: f64) -> Option<f64> {
    let body = character(state, world)?.b_body;
    let atoms = &world.atoms;
    Some(dist2_d(
        element(&atoms.atox, body)?,
        element(&atoms.atoy, body)?,
        element(&atoms.atox, held)?,
        element(&atoms.atoy, held)?,
    ))
}

/// A held gun is let go (`cinetic_target` back to -1) unless it is for
/// cars or held by the local player, or its holder is a teammate who may
/// drop guns: that holder lets it go and empties its hands if it held it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37213–37231
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
)]
fn take_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    gun_index: f64,
) -> Option<()> {
    let gun = world.guns.get(slot(gun_index)?)?;
    if gun.picken_by != NOBODY {
        state.ok = true;
        let holder = gun.picken_by;
        if !gun.forcars {
            if holder != state.mp_myid {
                let local_team = world.mens.get(slot(state.mp_myid)?)?.team;
                let holding = world.mens.get(slot(holder)?)?;
                if holding.team == local_team {
                    if holding.can_drop_guns {
                        let holding = world.mens.get_mut(slot(holder)?)?;
                        if holding.curwea == gun_index {
                            holding.curwea = NOBODY;
                        }
                        crate::gun_pickup::set_picken_by(
                            state,
                            world,
                            events,
                            slot(gun_index)?,
                            NOBODY,
                        )?;
                        state.ok = false;
                    }
                }
            }
        }
        if state.ok {
            state.cinetic_target = NO_TARGET;
        }
    }
    Some(())
}
