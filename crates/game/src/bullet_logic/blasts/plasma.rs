//! A plasma ball's explosion in a pass of `bullet_logic`
//! (frame2.js:30629–30690, inside the block of
//! [`crate::bullet_logic::blasts::explode`]).
use crate::atom::World;
use crate::bullet_logic::blasts::{HALF_STEP, hit_point};
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, Sound, State};
use crate::effect::effect;
use crate::explosion::{ExplosionShake, physics_explosion_no_sprite};
use crate::projectile::projectile;

/// Size, power and damage of a plasma ball's explosion per unit of
/// `maxpower`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30638–30656
const PLASMA_BLAST: (f64, f64, f64) = (44.0, 3.0, 35.0);

/// Frames of a BFG ball, which hurts its own team: the big one first.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30633–30679
const BFG_FRAMES: (f64, f64, f64) = (10.0, 32.0, 22.0);

/// Frames of a plasma ball with the plasma explosion.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30645–30674
const PLASMA_FRAMES: [f64; 5] = [12.0, 37.0, 46.0, 6.0, 53.0];

/// Effect kind of a BFG explosion (`explosion_bfg`).
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30640–30662
const BFG_EXPLOSION_EFFECT: f64 = 11.0;

/// Scale of the BFG explosion of the small BFG balls.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30643–30662
const SMALL_BFG_SCALE: f64 = 0.25;

/// Effect kind of a plasma explosion (`explosion_plasma`).
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30646–30665
const PLASMA_EXPLOSION_EFFECT: f64 = 16.0;

/// Ticks over the step a flying BFG ball lives before it hurts around it.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30680–30680
const BFG_ARMING_TICKS: f64 = 3.0;

/// Size of a flying BFG ball's wave, and its power and damage per unit of
/// `maxpower` and of the step.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30683–30683
const BFG_WAVE: (f64, f64, f64) = (80.0, 0.5, 15.0);

/// Whether the frame is one of the BFG balls.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn is_bfg(frame: f64) -> bool {
    let (big, first_small, second_small) = BFG_FRAMES;
    frame == big || frame == first_small || frame == second_small
}

/// Whether the frame is one of the plasma balls with the plasma
/// explosion.
fn is_plasma(frame: f64) -> bool {
    PLASMA_FRAMES.contains(&frame)
}

/// A hidden plasma ball explodes a step back, or half a step back from
/// the hit point, with the effect of its kind, and its sound plays; a BFG
/// ball hurts its own team. A flying big BFG ball old enough hurts around
/// it every pass (frame2.js:30629–30690).
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::if_not_else,
    reason = "Keep the original exact comparisons, nested tests and branch order"
)]
pub(crate) fn explode_plasma(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (big_bfg, _, _) = BFG_FRAMES;
    if !projectile(world, pass.index)?.visible {
        if is_bfg(projectile(world, pass.index)?.current_frame) {
            state.expl_hurt_full = true;
        }
        let step = state.thispulspeed;
        if pass.side == -1.0 {
            let ball = projectile(world, pass.index)?;
            let center = (
                ball.position_horizontal - ball.spx * step,
                ball.position_vertical - ball.spy * step,
            );
            plasma_blast(state, world, events, pass, center, clock)?;
            let ball = projectile(world, pass.index)?;
            let at = (
                ball.position_horizontal - ball.spx * HALF_STEP,
                ball.position_vertical - ball.spy * HALF_STEP,
            );
            plasma_effects(state, world, events, pass, at)?;
        } else {
            let (hit_horizontal, hit_vertical) = hit_point(pass)?;
            let ball = projectile(world, pass.index)?;
            let center = (
                hit_horizontal - ball.spx * HALF_STEP * step,
                hit_vertical - ball.spy * HALF_STEP * step,
            );
            plasma_blast(state, world, events, pass, center, clock)?;
            let step = state.thispulspeed;
            let ball = projectile(world, pass.index)?;
            let at = (
                hit_horizontal - ball.spx * HALF_STEP * step,
                hit_vertical - ball.spy * HALF_STEP * step,
            );
            plasma_effects(state, world, events, pass, at)?;
        }
        if is_bfg(projectile(world, pass.index)?.current_frame) {
            state.expl_hurt_full = false;
        }
        let ball = projectile(world, pass.index)?;
        if is_bfg(ball.current_frame) {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::ExplodeBfg,
                ball.position_horizontal,
                ball.position_vertical,
            )?;
        }
        let ball = projectile(world, pass.index)?;
        if is_plasma(ball.current_frame) {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::PlasmaExplosion,
                ball.position_horizontal,
                ball.position_vertical,
            )?;
        }
    } else {
        if projectile(world, pass.index)?.current_frame == big_bfg {
            if projectile(world, pass.index)?.life > BFG_ARMING_TICKS / state.thispulspeed {
                state.expl_hurt_full = true;
                let step = state.thispulspeed;
                let ball = projectile(world, pass.index)?;
                let (size, power, damage) = BFG_WAVE;
                let center = (ball.position_horizontal, ball.position_vertical);
                let strength = (
                    size,
                    power * ball.maxpower * step * ball.knockback_multiplier,
                    damage * ball.maxpower * step,
                );
                let (by, source) = (ball.master, ball.thisis);
                physics_explosion_no_sprite(
                    state,
                    world,
                    events,
                    center,
                    strength,
                    by,
                    ExplosionShake::Shake,
                    source,
                    clock,
                )?;
                state.expl_hurt_full = false;
            }
        }
    }
    Some(())
}

/// The plasma explosion without a sprite at `center`, with the ball's
/// strength, owner and kind (frame2.js:30638, 30656).
fn plasma_blast(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    center: (f64, f64),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let ball = projectile(world, pass.index)?;
    let (size, power, damage) = PLASMA_BLAST;
    let strength = (
        size * ball.maxpower,
        power * ball.maxpower * ball.knockback_multiplier,
        damage * ball.maxpower,
    );
    let (by, source) = (ball.master, ball.thisis);
    physics_explosion_no_sprite(
        state,
        world,
        events,
        center,
        strength,
        by,
        ExplosionShake::Shake,
        source,
        clock,
    )
}

/// The explosion effect of the ball's kind at `at`: the BFG explosion,
/// small for the small BFG balls, or the plasma explosion. Each test
/// reads the frame again, as the original does (frame2.js:30639–30646,
/// 30658–30665).
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn plasma_effects(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    at: (f64, f64),
) -> Option<()> {
    let (horizontal, vertical) = at;
    let (big_bfg, first_small, second_small) = BFG_FRAMES;
    if projectile(world, pass.index)?.current_frame == big_bfg {
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            BFG_EXPLOSION_EFFECT,
            1.0,
            0.0,
        )?;
    }
    let frame = projectile(world, pass.index)?.current_frame;
    if frame == first_small || frame == second_small {
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            BFG_EXPLOSION_EFFECT,
            SMALL_BFG_SCALE,
            0.0,
        )?;
    }
    if is_plasma(projectile(world, pass.index)?.current_frame) {
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            PLASMA_EXPLOSION_EFFECT,
            1.0,
            0.0,
        )?;
    }
    Some(())
}
