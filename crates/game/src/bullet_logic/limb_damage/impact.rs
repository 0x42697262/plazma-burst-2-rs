//! The blood flow and the push of a hit that takes effect: the character
//! and the atoms near the one hit move, and the local player's hit is
//! marked and reported.
use crate::atom::{World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::barrel::number_at;
use crate::bullet_logic::limb_damage::{HEAD, LimbHit};
use crate::contact::{Event, Events, State, js_max, js_min};
use crate::flow::{FlowSync, flow_at};
use crate::physics::math_pow2;
use crate::script_value::read;
use crate::trace::{ThinRectangles, trace_line_f_nopushers};
use pb2_js_number::js_sqrt;

/// The blood flow's speed is the projectile's times the root of its
/// power over this.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32672, 32680, 32702, 32708
const FLOW_SPEED_DIVISOR: f64 = 2.0;

/// Effect kind of the blood flow.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32672, 32680, 32702, 32708
const FLOW_KIND: f64 = 0.0;

/// Drops of the blood flow per unit of power: head, and other parts.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32672, 32680, 32702, 32708
const FLOW_DROPS: (f64, f64) = (5.0, 2.0);

/// Most drops of a living character's blood flow.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32672, 32680
const MOST_FLOW_DROPS: f64 = 7.0;

/// Push per unit of speed and root of power.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32688–32689, 32728–32734
const PUSH: f64 = 0.05;

/// Extra factor of the character's push.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32688–32689
const CHARACTER_PUSH: f64 = 0.66;

/// Damage of the local player's hurt per unit of damage.
///
/// Original: literal in `$eМcМlТ`, game/scripts/frame2.js:32717–32717
const HURT_FACTOR: f64 = 10.0;

/// Square of the distance within which atoms of the character move with
/// the one hit.
///
/// Original: literal in `$eМcМlТ`, game/scripts/frame2.js:32726–32726
const PUSH_RANGE_SQUARED: f64 = 900.0;

/// The hit marker's opacity per unit of power over the most health, at
/// least the second.
///
/// Original: literals in `$eМcМlТ`, game/scripts/frame2.js:32754–32754
const MARKER_ALPHA: (f64, f64) = (50.0, 0.3);

/// The hit marker's extra opacity when the victim died.
///
/// Original: literal in `$eМcМlТ`, game/scripts/frame2.js:32758–32758
const KILL_MARKER_ALPHA: f64 = 0.5;

/// Blood flow, push of the character and its atoms, the local player's
/// hurt and hit marker, and the atom woken. `damage` is `v`,
/// `damage_scale` `$HMHОТl`. `None` where the original throws, a draw is
/// missing, or a callee returns `None`.
///
/// Original: block in `$eМcМlТ`, game/scripts/frame2.js:32647–32774
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn bleed_and_push(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    hit: &LimbHit,
    damage: f64,
    damage_scale: f64,
) -> Option<()> {
    let character = slot(hit.character)?;
    let (horizontal, vertical) = hit.position;
    let (speed_horizontal, speed_vertical) = hit.speed;
    let power = hit.power;
    let (head_drops, other_drops) = FLOW_DROPS;
    let flow_speed = (
        speed_horizontal * js_sqrt(power) / FLOW_SPEED_DIVISOR,
        speed_vertical * js_sqrt(power) / FLOW_SPEED_DIVISOR,
    );
    let sync = FlowSync::from_flag(hit.is_mine);
    if hit.was_alive {
        state.xx = horizontal;
        state.yy = vertical;
        state.effcolor = Some(hit.character);
        let origin = (state.xx, state.yy);
        if hit.part == HEAD {
            let drops = js_min(head_drops * power, MOST_FLOW_DROPS);
            flow_at(
                state, world, events, origin, FLOW_KIND, flow_speed, drops, sync,
            )?;
        } else {
            let drops = js_min(other_drops * power, MOST_FLOW_DROPS);
            flow_at(
                state, world, events, origin, FLOW_KIND, flow_speed, drops, sync,
            )?;
        }
        let found = world.mens.get_mut(character)?;
        found.tox += speed_horizontal
            * js_sqrt(power)
            * PUSH
            * (found.mobility * found.mobility + 1.0)
            * CHARACTER_PUSH
            * hit.knockback_multiplier
            / found.scale;
        found.toy += speed_vertical
            * js_sqrt(power)
            * PUSH
            * (found.mobility * found.mobility + 1.0)
            * CHARACTER_PUSH
            * hit.knockback_multiplier
            / found.scale;
    } else {
        state.effcolor = Some(hit.character);
        state.xx = horizontal;
        state.yy = vertical;
        let origin = (state.xx, state.yy);
        if hit.part == HEAD {
            let drops = head_drops * power;
            flow_at(
                state, world, events, origin, FLOW_KIND, flow_speed, drops, sync,
            )?;
        } else {
            let drops = other_drops * power;
            flow_at(
                state, world, events, origin, FLOW_KIND, flow_speed, drops, sync,
            )?;
        }
    }
    if hit.character == state.mp_myid {
        crate::hurt_feedback::hurt_my_player(
            state,
            world,
            events,
            (-speed_horizontal, -speed_vertical),
            damage * HURT_FACTOR,
        )?;
    }
    let isplayer = world.mens.get(character)?.isplayer;
    if !state.mp_mode || state.apply_remote_impulses || hit.character == state.mp_myid || !isplayer
    {
        push_atoms(state, world, hit)?;
    }
    if !state.mp_mode || !world.mens.get(character)?.isplayer || state.mp_favor_the_shooter {
        if hit.owner == state.mp_myid {
            if hit.character != hit.owner {
                if !world.mens.get(character)?.dead {
                    report_hit(state, world, events, hit, damage * damage_scale)?;
                }
            }
        }
    }
    if read(&world.atoms.aio, hit.atom).loosely_equals_boolean(false) {
        wake_up_atom(world, hit.atom, SleepTimer::Reset)?;
    }
    Some(())
}

/// The loop over every atom (the global `i4`) that moves the atoms of
/// the character near the one hit, where the move is free, and wakes
/// them: frame2.js:32723–32744 of [`bleed_and_push`]'s block.
#[expect(clippy::float_cmp, reason = "Keep the original exact comparisons")]
fn push_atoms(state: &mut State, world: &mut World, hit: &LimbHit) -> Option<()> {
    let character = slot(hit.character)?;
    let (speed_horizontal, speed_vertical) = hit.speed;
    let power = hit.power;
    let atom = hit.atom;
    state.i4 = 0.0;
    while state.i4 < state.atotal {
        let other = state.i4;
        if element(&world.atoms.aof, other) == element(&world.atoms.aof, atom) {
            let awake = read(&world.atoms.aio, other);
            if awake.strictly_equals_boolean(true) || awake.strictly_equals_boolean(false) {
                let is_near =
                    math_pow2(number_at(&world.atoms.ax, other) - number_at(&world.atoms.ax, atom))
                        + math_pow2(
                            number_at(&world.atoms.ay, other) - number_at(&world.atoms.ay, atom),
                        )
                        < PUSH_RANGE_SQUARED;
                if other == atom || is_near {
                    let found = world.mens.get(character)?;
                    let (mobility, scale) = (found.mobility, found.scale);
                    let index = slot(other)?;
                    *world.atoms.atox.get_mut(index)? += speed_horizontal
                        * js_sqrt(power)
                        * PUSH
                        * (js_min(mobility * mobility, 1.0) + 1.0)
                        * hit.knockback_multiplier
                        / scale;
                    *world.atoms.atoy.get_mut(index)? += speed_vertical
                        * js_sqrt(power)
                        * PUSH
                        * (js_min(mobility * mobility, 1.0) + 1.0)
                        * hit.knockback_multiplier
                        / scale;
                    state.xx2 = number_at(&world.atoms.ax, other)
                        + speed_horizontal
                            * js_sqrt(power)
                            * PUSH
                            * (js_min(mobility * mobility, 1.0) + 1.0)
                            * state.gspeed;
                    state.yy2 = number_at(&world.atoms.ay, other)
                        + speed_vertical
                            * js_sqrt(power)
                            * PUSH
                            * (js_min(mobility * mobility, 1.0) + 1.0)
                            * state.gspeed;
                    let (from_horizontal, from_vertical) = (
                        number_at(&world.atoms.ax, other),
                        number_at(&world.atoms.ay, other),
                    );
                    let (to_horizontal, to_vertical) = (state.xx2, state.yy2);
                    if trace_line_f_nopushers(
                        state,
                        from_horizontal,
                        from_vertical,
                        to_horizontal,
                        to_vertical,
                        ThinRectangles::Test,
                    )? {
                        *world.atoms.ax.get_mut(index)? = state.xx2;
                        *world.atoms.ay.get_mut(index)? = state.yy2;
                    }
                    wake_up_atom(world, other, SleepTimer::Reset)?;
                }
            }
        }
        state.i4 += 1.0;
    }
    Some(())
}

/// The local player's hit on a living other: the hit marker, the damage
/// report, and the frag report of a bot that died: frame2.js:32752–32764
/// of [`bleed_and_push`]'s block.
#[expect(clippy::float_cmp, reason = "Keep the original exact comparisons")]
fn report_hit(
    state: &mut State,
    world: &World,
    events: &mut Events,
    hit: &LimbHit,
    reported: f64,
) -> Option<()> {
    let character = slot(hit.character)?;
    if state.hq && state.screen_effects {
        let found = world.mens.get(character)?;
        let (per_power, least) = MARKER_ALPHA;
        state.whitness_alpha += js_max(hit.power * per_power / found.hmax, least);
        if found.hea <= 0.0 {
            state.whitness_alpha += KILL_MARKER_ALPHA;
        }
        state.whitness_visible = true;
    }
    events.push(Event::DamageReport(reported));
    crate::hit_sound::damage_report(state, reported);
    let found = world.mens.get(character)?;
    if found.hea <= 0.0 && !found.isplayer {
        let same_team = found.team == world.mens.get(slot(state.mp_myid)?)?.team;
        events.push(Event::FragReport(same_team, hit.character));
        crate::hit_sound::queue_frag(state, hit.character);
    }
    Some(())
}
