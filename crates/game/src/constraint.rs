//! Distance constraints between pairs of atoms, solved after integration.
use crate::atom::{ElementKey, World, element, slot};
use crate::atom_life::{SleepTimer, dispose_atom, wake_up_atom};
use crate::contact::State;
use crate::physics::{dist2_d, get_lite_phys, math_abs};
use crate::projectile::put;
use crate::script_value::{ScriptValue, read, read_optional, write};
use crate::trace::trace_point_no_ragdolls;
use alloc::vec::Vec;
use pb2_js_number::{parse_float_of_number, parse_int_of_number};

/// Most solver passes in one tick.
///
/// Original: literal in `$АIрIОе`, game/scripts/frame2.js:25843–25843
const MAX_STRESS_PASSES: f64 = 4.0;

/// `aactive` value of an atom active regardless of its owner.
///
/// Original: literal in `$АIрIОе`, game/scripts/frame2.js:25848–25848
pub const ALWAYS_ACTIVE: f64 = 1000.0;

/// `-1` for a rest length or a stiffness that is not given.
///
/// Original: literal in `$0pHАс`, game/scripts/frame2.js:7146–7146
pub const NOT_GIVEN: f64 = -1.0;

/// Stiffness of a constraint made without one.
///
/// Original: literal in `$0pHАс`, game/scripts/frame2.js:7152–7152
const DEFAULT_STIFFNESS: f64 = 1.0;

/// `chio` value of a removed constraint.
///
/// Original: literal in `$0pHАс`, game/scripts/frame2.js:7133–7133
const REMOVED: f64 = -1.0;

/// The parameters of `connect` after the two atoms.
#[derive(Debug, Clone, Copy)]
pub struct Link {
    /// Kind, `type`: 0 both ways, 1 pushes apart only, 2 pulls together
    /// only.
    pub kind: f64,
    /// Rest length, or [`NOT_GIVEN`] for the atoms' distance.
    pub length: f64,
    /// Stiffness, or [`NOT_GIVEN`] for 1.
    pub stiffness: f64,
}

/// Make a constraint from atom `first` to atom `second`; returns its
/// index. The globals `cr_i4` and `i5` are the slot and the loop
/// variable. `None` where the original reads a missing atom or constraint.
///
/// Original: `$0pHАс`, game/scripts/frame2.js:7128–7190
/// Flash: `Connect`, `flash/pb2_re34_fla/MainTimeline.as:9650`
///
/// # Quirk
/// The search for a removed slot runs while `cr_i4` differs from
/// `chtotal`, which it equals when the search starts: the loop body never
/// runs and every constraint is added at the end.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::if_not_else,
    reason = "Keep the original exact comparisons, nested tests and branch order"
)]
pub fn connect(
    state: &mut State,
    world: &mut World,
    first: impl ElementKey,
    second: impl ElementKey,
    link: Link,
) -> Option<f64> {
    state.cr_i4 = world.chains.chtotal;
    state.i5 = 0.0;
    while state.i5 < world.chains.chtotal && state.cr_i4 != world.chains.chtotal {
        if read(&world.chains.chio, state.i5).loosely_equals_number(REMOVED) {
            if element(&world.chains.ch_p, state.i5)? == REMOVED
                || element(&world.chains.ch_c, state.i5)? == REMOVED
            {
                state.cr_i4 = state.i5;
            }
        }
        state.i5 += 1.0;
    }
    let made = slot(state.cr_i4)?;
    let chains = &mut world.chains;
    put(
        &mut chains.ch_p,
        made,
        f64::NAN,
        parse_int_of_number(first.key_number()),
    )?;
    put(
        &mut chains.ch_c,
        made,
        f64::NAN,
        parse_int_of_number(second.key_number()),
    )?;
    if link.length != NOT_GIVEN {
        put(
            &mut chains.chdef,
            made,
            f64::NAN,
            parse_float_of_number(link.length),
        )?;
    } else {
        let distance = dist2_d(
            element(&world.atoms.ax, first)?,
            element(&world.atoms.ay, first)?,
            element(&world.atoms.ax, second)?,
            element(&world.atoms.ay, second)?,
        );
        put(
            &mut world.chains.chdef,
            made,
            f64::NAN,
            parse_float_of_number(distance),
        )?;
    }
    let chains = &mut world.chains;
    if link.stiffness == NOT_GIVEN {
        put(&mut chains.chdamp, made, f64::NAN, DEFAULT_STIFFNESS)?;
    } else {
        put(
            &mut chains.chdamp,
            made,
            f64::NAN,
            parse_float_of_number(link.stiffness),
        )?;
    }
    put(
        &mut chains.chtypa,
        made,
        f64::NAN,
        parse_int_of_number(link.kind),
    )?;
    write(&mut chains.chio, state.cr_i4, ScriptValue::Boolean(true))?;
    if state.cr_i4 == chains.chtotal {
        chains.chtotal += 1.0;
    }
    Some(state.cr_i4)
}

/// Constraint globals, indexed by constraint.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Chains {
    /// State: `true` awake, `false` asleep, `-1` removed, `2` held.
    pub chio: Vec<ScriptValue>,
    /// First atom.
    pub ch_p: Vec<f64>,
    /// Second atom.
    pub ch_c: Vec<f64>,
    /// Rest length.
    pub chdef: Vec<f64>,
    /// Stiffness; 1 also projects the atoms onto the rest length.
    pub chdamp: Vec<f64>,
    /// Kind: 0 both ways, 1 pushes apart only, 2 pulls together only.
    pub chtypa: Vec<f64>,
    /// Constraint count.
    pub chtotal: f64,
    /// Solver passes taken this tick.
    pub phys_stress: f64,
    /// Some constraint is still far from its rest length.
    pub phys_got_stress: bool,
    /// The six arrays' property `"undefined"`, which
    /// [`crate::reconnect::re_connect_undefined`] writes; `None` until
    /// then. No code reads a constraint array at `undefined`.
    pub at_undefined: Option<ChainAtUndefined>,
}

/// What `ch_p`, `ch_c`, `chdef`, `chdamp`, `chtypa` and `chio` hold at
/// their property `"undefined"`.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct ChainAtUndefined {
    /// `ch_p.undefined`: the first atom, `undefined` (`None`).
    pub ch_p: Option<f64>,
    /// `ch_c.undefined`: the second atom, `undefined` (`None`).
    pub ch_c: Option<f64>,
    /// `chdef.undefined`: the rest length.
    pub chdef: f64,
    /// `chdamp.undefined`: the stiffness.
    pub chdamp: f64,
    /// `chtypa.undefined`: the kind.
    pub chtypa: f64,
    /// `chio.undefined`.
    pub chio: ScriptValue,
}

/// `ch_p[link]` as an array index; `None` once disposed (`Infinity`).
fn first_atom(world: &World, link: f64) -> Option<usize> {
    slot(element(&world.chains.ch_p, link)?)
}

/// `ch_c[link]` as an array index.
fn second_atom(world: &World, link: f64) -> Option<usize> {
    slot(element(&world.chains.ch_c, link)?)
}

/// Element of an atom array at a resolved index.
fn at(list: &[f64], index: usize) -> Option<f64> {
    list.get(index).copied()
}

/// Whether a constraint takes part: its first atom is always active, or
/// the owner of its first atom is.
fn is_active(world: &World, link: f64) -> Option<bool> {
    let first = element(&world.chains.ch_p, link)?;
    let is_always = read(&world.atoms.aactive, first).loosely_equals_number(ALWAYS_ACTIVE);
    if is_always {
        return Some(true);
    }
    let owner = element(&world.atoms.aof, first);
    Some(read_optional(&world.atoms.aactive, owner).is_truthy())
}

/// Solve the distance constraints for up to four passes, while some
/// constraint stays stressed, then average positions in reduced physics.
/// `None` where the original would read missing atoms.
///
/// Original: `$АIрIОе`, game/scripts/frame2.js:25835–26076
/// Flash: `Physics2`, `flash/pb2_re34_fla/MainTimeline.as:23500`
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    clippy::manual_midpoint,
    reason = "Preserve original nested tests, exact comparisons and statement order"
)]
pub fn physics2(state: &mut State, world: &mut World) -> Option<()> {
    {
        world.chains.phys_stress = 0.0;
        world.chains.phys_got_stress = true;
        while world.chains.phys_stress < MAX_STRESS_PASSES && world.chains.phys_got_stress {
            world.chains.phys_got_stress = false;
            state.i2 = 0.0;
            while state.i2 < world.chains.chtotal {
                let link = state.i2;
                if !read(&world.chains.chio, link).loosely_equals_number(-1.0) {
                    if is_active(world, link)? {
                        solve_link(state, world, link)?;
                    }
                }
                state.i2 += 1.0;
            }
            state.i2 = 0.0;
            while state.i2 < world.chains.chtotal && !world.chains.phys_got_stress {
                let link = state.i2;
                if !read(&world.chains.chio, link).loosely_equals_number(-1.0) {
                    if is_active(world, link)? {
                        if read(&world.chains.chio, link).loosely_equals_boolean(true) {
                            if element(&world.chains.chdamp, link)? == 1.0 {
                                let first = first_atom(world, link)?;
                                let second = second_atom(world, link)?;
                                let atoms = &world.atoms;
                                state.xx = dist2_d(
                                    at(&atoms.ax, first)?,
                                    at(&atoms.ay, first)?,
                                    at(&atoms.ax, second)?,
                                    at(&atoms.ay, second)?,
                                );
                                let rest = element(&world.chains.chdef, link)?;
                                let kind = element(&world.chains.chtypa, link)?;
                                if kind == 0.0
                                    || (state.xx > rest && kind == 2.0)
                                    || (state.xx < rest && kind == 1.0)
                                {
                                    state.yy = (rest - state.xx).abs();
                                    if state.yy > 15.0 && state.yy > rest * 0.5 {
                                        world.chains.phys_stress += 1.0;
                                        world.chains.phys_got_stress = true;
                                    }
                                }
                            }
                        }
                    }
                }
                state.i2 += 1.0;
            }
        }
    }
    if get_lite_phys(state.lite_phys) {
        state.loop_index = 0.0;
        while state.loop_index < state.atotal {
            let index = state.loop_index;
            if !read(&world.atoms.aio, index).loosely_equals_number(-1.0) {
                let atom = slot(index)?;
                let atoms = &mut world.atoms;
                state.xx = at(&atoms.ax, atom)?;
                state.yy = at(&atoms.ay, atom)?;
                *atoms.ax.get_mut(atom)? = (at(&atoms.ax, atom)? + at(&atoms.lax, atom)?) / 2.0;
                *atoms.ay.get_mut(atom)? = (at(&atoms.ay, atom)? + at(&atoms.lay, atom)?) / 2.0;
                *atoms.lax.get_mut(atom)? = state.xx;
                *atoms.lay.get_mut(atom)? = state.yy;
            }
            state.loop_index += 1.0;
        }
    }
    Some(())
}

/// Body of the first constraint loop of [`physics2`] for one active
/// constraint, frame2.js:25849–26026. Everything, the pull included, runs
/// only for a constraint that starts the pass awake or asleep.
fn solve_link(state: &mut State, world: &mut World, link: f64) -> Option<()> {
    let state_of = |world: &World| read(&world.chains.chio, link);
    let first_state =
        |world: &World| element(&world.chains.ch_p, link).map(|atom| read(&world.atoms.aio, atom));
    let second_state =
        |world: &World| element(&world.chains.ch_c, link).map(|atom| read(&world.atoms.aio, atom));
    if state_of(world).loosely_equals_boolean(true) || state_of(world).loosely_equals_boolean(false)
    {
        if state.debug_mode {
            state.ok = false;
        }
        if first_state(world)?.loosely_equals_number(2.0)
            || second_state(world)?.loosely_equals_number(2.0)
        {
            write(&mut world.chains.chio, link, ScriptValue::Number(2.0))?;
        }
        if first_state(world)?.loosely_equals_number(-1.0)
            || second_state(world)?.loosely_equals_number(-1.0)
        {
            write(&mut world.chains.chio, link, ScriptValue::Number(-1.0))?;
            dispose_atom(state, world, element(&world.chains.ch_p, link)?)?;
            dispose_atom(state, world, element(&world.chains.ch_c, link)?)?;
            *world.chains.ch_p.get_mut(slot(link)?)? = f64::INFINITY;
            *world.chains.ch_c.get_mut(slot(link)?)? = f64::INFINITY;
        }
        if state_of(world).loosely_equals_boolean(true)
            || state_of(world).loosely_equals_boolean(false)
        {
            if first_state(world)?.loosely_equals_boolean(false)
                && second_state(world)?.loosely_equals_boolean(false)
            {
                write(&mut world.chains.chio, link, ScriptValue::Boolean(false))?;
            } else {
                write(&mut world.chains.chio, link, ScriptValue::Boolean(true))?;
                wake_up_atom(world, element(&world.chains.ch_p, link)?, SleepTimer::Keep)?;
                wake_up_atom(world, element(&world.chains.ch_c, link)?, SleepTimer::Keep)?;
            }
        }
        if state_of(world).loosely_equals_boolean(true) {
            pull_link(state, world, link)?;
        }
    }
    Some(())
}

/// Body of `if(chio[i2]==true)` inside [`solve_link`],
/// frame2.js:25886–26005: push or pull the two atoms toward the rest
/// length, project them onto it, and pull a torn constraint together.
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::float_cmp,
    reason = "Preserve original nested tests, exact comparisons and statement order"
)]
fn pull_link(state: &mut State, world: &mut World, link: f64) -> Option<()> {
    {
        let first = first_atom(world, link)?;
        let second = second_atom(world, link)?;
        let rest = element(&world.chains.chdef, link)?;
        let damping = element(&world.chains.chdamp, link)?;
        let kind = element(&world.chains.chtypa, link)?;
        let atoms = &mut world.atoms;
        state.cx = (at(&atoms.ax, first)? + at(&atoms.ax, second)?) * 0.5;
        state.cy = (at(&atoms.ay, first)? + at(&atoms.ay, second)?) * 0.5;
        if at(&atoms.aof, first)? == state.mp_myid {
            state.thispulspeed = state.gspeed2;
        } else {
            state.thispulspeed = state.gspeed;
        }
        if get_lite_phys(state.lite_phys) {
            state.thispulspeed *= 2.0;
        }
        state.xx = dist2_d(
            at(&atoms.ax, first)?,
            at(&atoms.ay, first)?,
            at(&atoms.ax, second)?,
            at(&atoms.ay, second)?,
        );
        state.yy = math_abs(state.xx - rest) * damping * 0.5;
        if state.mp_mode {
            if state.thispulspeed > 1.0 {
                state.yy /= state.thispulspeed * state.thispulspeed;
            }
        } else {
            if state.thispulspeed > 1.0 {
                state.yy /= state.thispulspeed;
            }
        }
        if state.xx < 1.0 {
            state.xx = 1.0;
        }
        if state.xx > rest {
            if kind == 0.0 || kind == 2.0 {
                if state.yy < 0.6 {
                    state.yy *= 0.5;
                }
                state.horizontal_contact =
                    (at(&atoms.ax, first)? - at(&atoms.ax, second)?) / state.xx * state.yy;
                state.vertical_contact =
                    (at(&atoms.ay, first)? - at(&atoms.ay, second)?) / state.xx * state.yy;
                *atoms.atox.get_mut(second)? += state.horizontal_contact;
                *atoms.atoy.get_mut(second)? += state.vertical_contact;
                *atoms.atox.get_mut(first)? -= state.horizontal_contact;
                *atoms.atoy.get_mut(first)? -= state.vertical_contact;
                if state.debug_mode {
                    state.ok = true;
                }
            }
        } else if state.xx < rest {
            if kind == 0.0 || kind == 1.0 {
                state.horizontal_contact =
                    (at(&atoms.ax, first)? - at(&atoms.ax, second)?) / state.xx * state.yy;
                state.vertical_contact =
                    (at(&atoms.ay, first)? - at(&atoms.ay, second)?) / state.xx * state.yy;
                *atoms.atox.get_mut(second)? -= state.horizontal_contact;
                *atoms.atoy.get_mut(second)? -= state.vertical_contact;
                *atoms.atox.get_mut(first)? += state.horizontal_contact;
                *atoms.atoy.get_mut(first)? += state.vertical_contact;
                if state.debug_mode {
                    state.ok = true;
                }
            }
        }
        if damping == 1.0 {
            if kind == 0.0 || (state.xx > rest && kind == 2.0) || (state.xx < rest && kind == 1.0) {
                state.horizontal_contact = (at(&atoms.ax, first)? - state.cx) * rest / state.xx;
                state.vertical_contact = (at(&atoms.ay, first)? - state.cy) * rest / state.xx;
                *atoms.ax.get_mut(first)? = state.cx + state.horizontal_contact;
                *atoms.ay.get_mut(first)? = state.cy + state.vertical_contact;
                *atoms.ax.get_mut(second)? = state.cx - state.horizontal_contact;
                *atoms.ay.get_mut(second)? = state.cy - state.vertical_contact;
            }
        }
        if kind == 0.0 || kind == 2.0 {
            if state.xx > rest + 10.0 || state.xx > rest * 1.5 + 5.0 || state.xx < rest * 0.75 - 5.0
            {
                let (center_horizontal, center_vertical) = (state.cx, state.cy);
                if !trace_point_no_ragdolls(state, center_horizontal, center_vertical)? {
                    let atoms = &mut world.atoms;
                    *atoms.ax.get_mut(first)? += state.cx - at(&atoms.ax, second)?;
                    *atoms.ay.get_mut(first)? += state.cy - at(&atoms.ay, second)?;
                    *atoms.ax.get_mut(second)? += state.cx - at(&atoms.ax, second)?;
                    *atoms.ay.get_mut(second)? += state.cy - at(&atoms.ay, second)?;
                    *atoms.atox.get_mut(first)? *= 0.5;
                    *atoms.atoy.get_mut(first)? *= 0.5;
                    *atoms.atox.get_mut(second)? *= 0.5;
                    *atoms.atoy.get_mut(second)? *= 0.5;
                }
            }
        }
    }
    Some(())
}
