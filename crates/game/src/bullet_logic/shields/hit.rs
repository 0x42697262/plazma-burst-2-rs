//! A bullet, rail or other projectile that is not a grenade hitting a
//! shield (frame2.js:28980–29108).
use crate::atom::{World, slot};
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::kinds::{BULLET, RAIL};
use crate::bullet_logic::shields::{MIRROR, damage_shield_grenade, shield_center};
use crate::contact::{Event, Events, Sound, State};
use crate::effect::effect;
use crate::physics::{dist2_d, vector_dist2_d};
use crate::projectile::{projectile, projectile_mut};
use crate::script_value::ScriptValue;
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_ceil, js_cos, js_round, js_sin, js_sqrt};

/// A bullet glances off when minus the cosine of its incidence is below
/// `1/2`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28992–28992
const GLANCE_COSINE: f64 = 1.0 / 2.0;

/// Share of its power a glancing projectile spends on the shield.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29006–29006
const GLANCE_SHARE: f64 = 0.5;

/// Frames of rails with their own hit effect: 29, 51, 40, then 48 or
/// 22.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29010–29019
const RAIL_FRAMES: (f64, f64, f64, f64, f64) = (29.0, 51.0, 40.0, 48.0, 22.0);

/// The hit effects of those frames, in the same order.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29011–29020
const RAIL_FRAME_EFFECTS: (f64, f64, f64, f64) = (21.0, 24.0, 22.0, 23.0);

/// A rail of maximum power below this shows effect 5, else effect 17.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29023–29026
const RAIL_POWER_EFFECTS: (f64, f64, f64) = (5.0, 5.0, 17.0);

/// Effect at the point the rail met the shield.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29028–29028
const SHIELD_POINT_EFFECT: f64 = 6.0;

/// The sparks: effect kind, count factor of the root of the power, least
/// count, and speed factor (twice).
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29035–29041
const SPARKS: (f64, f64, f64, f64, f64) = (8.0, 2.0, 3.0, 0.03, 0.03);

/// Shield damage per unit of spent power.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29065–29065
const DAMAGE_PER_POWER: f64 = 8.0;

/// Spent power above which the hit sounds loud.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29095–29095
const LOUD_HIT: f64 = 1.2;

/// A projectile below this power is spent.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29104–29104
const SPENT_POWER: f64 = 0.4;

/// The rotation `270-atan2(spx,spy)/PI*180` in degrees.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:29107–29107
const ROTATION: (f64, f64) = (270.0, 180.0);

/// A bullet, rail or other projectile hits the shield: a glancing bullet
/// or any rail is mirrored and spends half its power, sparks fly, the
/// shield grenade loses health, and the projectile loses the power spent.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn hit_shield(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    shield_index: f64,
) -> Option<()> {
    let _ = projectile(world, state.i3)?.hea;
    let mut power = projectile(world, index)?.power;
    let (center_horizontal, center_vertical) = shield_center(state, world)?;
    let normal_angle = js_atan2(state.yy - center_vertical, state.xx - center_horizontal);
    let bullet = projectile(world, index)?;
    let motion_angle = js_atan2(bullet.spy, bullet.spx);
    let incidence = js_atan2(
        js_sin(normal_angle - motion_angle),
        js_cos(normal_angle - motion_angle),
    );
    let (center_horizontal, center_vertical) = shield_center(state, world)?;
    let distance = dist2_d(state.xx, state.yy, center_horizontal, center_vertical);
    let cclass = projectile(world, index)?.cclass;
    if (cclass == BULLET && -js_cos(incidence) < GLANCE_COSINE) || cclass == RAIL {
        mirror(world, index, normal_angle, incidence)?;
        power *= GLANCE_SHARE;
        if projectile(world, index)?.cclass == RAIL {
            rail_effects(state, world, events, index, normal_angle, distance)?;
        }
    }
    state.cx = power;
    sparks(state, world, events, index, normal_angle, distance)?;
    if hits_here(state, world, index)? {
        let damage = js_round(power * DAMAGE_PER_POWER);
        let health = js_ceil(projectile(world, state.i3)?.hea);
        damage_shield_grenade(state, world, events, state.i3, damage)?;
        let master = projectile(world, index)?.master;
        if state.mp_myid == master && state.mp_mode {
            let shield_grenade = projectile(world, state.i3)?;
            if shield_grenade.network_id != ScriptValue::Undefined {
                events.push(Event::Bullet(BulletEvent::SendHitShield(
                    shield_grenade.network_id,
                    health,
                    damage,
                    shield_grenade.master,
                )));
            }
        }
    }
    if power > 0.0 {
        if state.shnades.get(slot(shield_index)?)?.io {
            let bullet = projectile(world, index)?;
            let sound = if power > LOUD_HIT {
                Sound::ShnadeHit
            } else {
                Sound::ShnadeHitLow
            };
            crate::positioned_sound::play_sound(
                state,
                events,
                sound,
                bullet.position_horizontal,
                bullet.position_vertical,
            )?;
        }
        projectile_mut(world, index)?.power -= power;
    }
    let bullet = projectile_mut(world, index)?;
    if bullet.power < SPENT_POWER {
        bullet.visible = false;
    } else {
        bullet.rotation = ROTATION.0 - js_atan2(bullet.spx, bullet.spy) / PI * ROTATION.1;
    }
    Some(())
}

/// The projectile's speed mirrored on the shield's normal, keeping its
/// length.
fn mirror(world: &mut World, index: f64, normal_angle: f64, incidence: f64) -> Option<()> {
    let bullet = projectile_mut(world, index)?;
    let speed = vector_dist2_d(bullet.spy, bullet.spx);
    bullet.spx -= js_cos(normal_angle) * speed * js_cos(incidence) * MIRROR;
    bullet.spy -= js_sin(normal_angle) * speed * js_cos(incidence) * MIRROR;
    let new_speed = vector_dist2_d(bullet.spy, bullet.spx);
    if new_speed > 0.0 {
        bullet.spx = bullet.spx / new_speed * speed;
        bullet.spy = bullet.spy / new_speed * speed;
    }
    Some(())
}

/// The rail's hit effect by its frame, and a flash where it met the
/// shield.
fn rail_effects(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    normal_angle: f64,
    distance: f64,
) -> Option<()> {
    let bullet = projectile(world, index)?;
    let kind = rail_effect_kind(bullet.current_frame, bullet.maxpower);
    let horizontal = bullet.position_horizontal;
    let vertical = bullet.position_vertical;
    let rotation = bullet.rotation;
    effect(
        state, world, events, horizontal, vertical, kind, rotation, 0.0,
    )?;
    let (center_horizontal, center_vertical) = shield_center(state, world)?;
    effect(
        state,
        world,
        events,
        center_horizontal + js_cos(normal_angle) * distance,
        center_vertical + js_sin(normal_angle) * distance,
        SHIELD_POINT_EFFECT,
        0.0,
        0.0,
    )
}

/// The effect kind of a rail hitting a shield, by its frame and its
/// maximum power.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn rail_effect_kind(frame: f64, maxpower: f64) -> f64 {
    if frame == RAIL_FRAMES.0 {
        return RAIL_FRAME_EFFECTS.0;
    }
    if frame == RAIL_FRAMES.1 {
        return RAIL_FRAME_EFFECTS.1;
    }
    if frame == RAIL_FRAMES.2 {
        return RAIL_FRAME_EFFECTS.2;
    }
    if frame == RAIL_FRAMES.3 || frame == RAIL_FRAMES.4 {
        return RAIL_FRAME_EFFECTS.3;
    }
    if maxpower < RAIL_POWER_EFFECTS.0 {
        return RAIL_POWER_EFFECTS.1;
    }
    RAIL_POWER_EFFECTS.2
}

/// Sparks against the projectile's speed, at least 3 and twice the root
/// of the spent power `cx`: from behind a rail, from the shield's edge
/// for anything else.
fn sparks(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    normal_angle: f64,
    distance: f64,
) -> Option<()> {
    let is_rail = projectile(world, index)?.cclass == RAIL;
    let mut iteration = 0.0;
    while iteration < js_sqrt(state.cx) * SPARKS.1 || iteration < SPARKS.2 {
        let (horizontal, vertical) = if is_rail {
            let bullet = projectile(world, index)?;
            (
                bullet.position_horizontal - bullet.spx,
                bullet.position_vertical - bullet.spy,
            )
        } else {
            let (center_horizontal, center_vertical) = shield_center(state, world)?;
            (
                center_horizontal + js_cos(normal_angle) * distance,
                center_vertical + js_sin(normal_angle) * distance,
            )
        };
        let bullet_horizontal_speed = projectile(world, index)?.spx;
        let speed_horizontal = -bullet_horizontal_speed * state.cx * SPARKS.3 * state.random()?;
        let bullet_vertical_speed = projectile(world, index)?.spy;
        let speed_vertical = -bullet_vertical_speed * state.cx * SPARKS.4 * state.random()?;
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            SPARKS.0,
            speed_horizontal,
            speed_vertical,
        )?;
        iteration += 1.0;
    }
    Some(())
}

/// Whether this game applies the hit: in single player, for one's own
/// projectile, for a projectile of a character no player controls, or
/// for a shield grenade without a network id.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn hits_here(state: &State, world: &World, index: f64) -> Option<bool> {
    if !state.mp_mode {
        return Some(true);
    }
    let master = projectile(world, index)?.master;
    if state.mp_myid == master {
        return Some(true);
    }
    if !world.mens.get(slot(master)?)?.isplayer {
        return Some(true);
    }
    Some(projectile(world, state.i3)?.network_id == ScriptValue::Undefined)
}
