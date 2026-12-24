//! The explosion of a destroyed vehicle: `explosion_sound` and
//! `physics_explosion` (frame2.js:17439–17532).
use crate::alert::p_alert;
use crate::atom::World;
use crate::barrel::number_at;
use crate::contact::{Event, Events, State};
use crate::effect::effect;
use crate::explosion::{ExplosionShake, physics_explosion_no_sprite};
use crate::script_value::read;
use crate::vehicle_kinds::VehicleSound;
use pb2_js_number::{js_cos, js_sin};

/// Share of the draws that pick `explode1` over `explode2`.
///
/// Original: literal in `$AеpАp`, game/scripts/frame2.js:17453–17453
const HALF: f64 = 0.5;

/// Largest size of the explosion's sparks.
///
/// Original: literal in `$рM1lМ`, game/scripts/frame2.js:17497–17498
const MAX_SIZE: f64 = 1000.0;

/// Effect kinds of the explosion: sparks, fire, bubbles and the blast
/// under water.
///
/// Original: literals in `$рM1lМ`, game/scripts/frame2.js:17516–17528
const EFFECTS: (f64, f64, f64, f64) = (7.0, 4.0, 2.0, 15.0);

/// Least share of a spark's speed, to which a draw adds.
///
/// Original: literal in `$рM1lМ`, game/scripts/frame2.js:17515, 17524
const SPARK_SPEED: f64 = 0.05;

/// Size per spark step, and the share of a size the fire and blast take.
///
/// Original: literals in `$рM1lМ`, game/scripts/frame2.js:17513–17528
const SPARK_STEP: (f64, f64) = (6.0, 100.0);

/// `$HОpcl` (`xx`) becomes 1 where the point is in water with friction;
/// the loop variable is the global `i6`.
///
/// Original: block in `$AеpАp`, game/scripts/frame2.js:17441–17449
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn find_water(state: &mut State, world: &World, horizontal: f64, vertical: f64) {
    let water = &world.water;
    state.xx = 0.0;
    state.i6 = 0.0;
    while state.i6 < state.watertotal {
        if horizontal > number_at(&water.wax, state.i6) {
            if horizontal < number_at(&water.wax, state.i6) + number_at(&water.waw, state.i6) {
                if vertical > number_at(&water.way, state.i6) {
                    if vertical < number_at(&water.way, state.i6) + number_at(&water.wah, state.i6)
                    {
                        if read(&water.wa_friction, state.i6).is_truthy() {
                            state.xx = 1.0;
                        }
                    }
                }
            }
        }
        state.i6 += 1.0;
    }
}

/// `explosion_sound(x, y)`: one of two explosion sounds, or the one under
/// water. `None` where a draw is missing.
///
/// Original: `$AеpАp`, game/scripts/frame2.js:17439–17462
/// Flash: `ExplosionSound`, `flash/pb2_re34_fla/MainTimeline.as:16716`
pub fn explosion_sound(
    state: &mut State,
    world: &World,
    events: &mut Events,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    find_water(state, world, horizontal, vertical);
    if state.xx == 0.0 {
        if state.random()? > HALF {
            crate::positioned_sound::place_sound(
                state,
                events,
                horizontal,
                vertical,
                crate::positioned_sound::Listing::Listed,
            )?;
            events.push(Event::PlayVehicleSound(
                VehicleSound::Explode1,
                horizontal,
                vertical,
            ));
        } else {
            crate::positioned_sound::place_sound(
                state,
                events,
                horizontal,
                vertical,
                crate::positioned_sound::Listing::Listed,
            )?;
            events.push(Event::PlayVehicleSound(
                VehicleSound::Explode2,
                horizontal,
                vertical,
            ));
        }
    } else {
        crate::positioned_sound::place_sound(
            state,
            events,
            horizontal,
            vertical,
            crate::positioned_sound::Listing::Listed,
        )?;
        events.push(Event::PlayVehicleSound(
            VehicleSound::ExplodeUnderwater,
            horizontal,
            vertical,
        ));
    }
    Some(())
}

/// `physics_explosion(x, y, size, power, damage, by, source)`: the push
/// and damage of [`physics_explosion_no_sprite`] with the screen shaking,
/// then sparks and fire, or bubbles and the blast under water, and the
/// bots near it alerted. The globals `xx` and `yy` are the spark angle
/// and speed. `clock` is `getTimer()`, which the callees read. `None` where
/// the push returns `None` or a draw is missing.
///
/// Original: `$рM1lМ`, game/scripts/frame2.js:17490–17543
/// Flash: `PhysicsExplosion`, `flash/pb2_re34_fla/MainTimeline.as:16798`
#[expect(
    clippy::too_many_arguments,
    reason = "The original's parameters and the clock"
)]
pub fn physics_explosion(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    center: (f64, f64),
    strength: (f64, f64, f64),
    by: f64,
    source: impl Into<crate::last_shot_by_gun::LastShotByGun>,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (horizontal, vertical) = center;
    let (mut size, power, _) = strength;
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
    if size > MAX_SIZE {
        size = MAX_SIZE;
    }
    if power > 0.0 {
        find_water(state, world, horizontal, vertical);
        let (sparks, fire, bubbles, underwater) = EFFECTS;
        let (per_step, share) = SPARK_STEP;
        if state.xx == 0.0 {
            state.xx = 0.0;
            while state.xx < core::f64::consts::PI * 2.0 {
                state.yy = SPARK_SPEED + state.random()?;
                let first = js_sin(state.xx + state.random()?) * power * state.yy;
                let second = js_cos(state.xx) * power * state.yy;
                effect(
                    state, world, events, horizontal, vertical, sparks, first, second,
                )?;
                state.xx += core::f64::consts::PI / per_step / size * share / state.game_scale;
            }
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                fire,
                size / share,
                0.0,
            )?;
        } else {
            if state.super_computer && !state.c_sim_stress {
                state.xx = 0.0;
                while state.xx < core::f64::consts::PI * 2.0 {
                    state.yy = SPARK_SPEED + state.random()?;
                    let bubble_horizontal =
                        horizontal + js_sin(state.xx + state.random()?) * power * state.yy;
                    let bubble_vertical = vertical + js_cos(state.xx) * power * state.yy;
                    effect(
                        state,
                        world,
                        events,
                        bubble_horizontal,
                        bubble_vertical,
                        bubbles,
                        0.0,
                        0.0,
                    )?;
                    state.xx += core::f64::consts::PI / per_step / size * share / state.game_scale;
                }
            }
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                underwater,
                size / share,
                0.0,
            )?;
        }
    }
    p_alert(state, world, horizontal, vertical)
}
