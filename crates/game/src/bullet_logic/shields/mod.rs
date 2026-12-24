//! Projectiles meeting shields (frame2.js:28907–29112): a projectile that
//! enters a shield of `shnades` this step turns back, a grenade without
//! hurting the shield, a bullet or rail by damaging it.
use crate::atom::{World, slot};
use crate::bullet_logic::kinds::{HAND_GRENADE, LAUNCHED_GRENADE};
use crate::bullet_logic::pass::Pass;
use crate::bullet_logic::shields::hit::hit_shield;
use crate::bullet_logic::stuck::shield_slots::{atom_number_mut, explode_shield, shield_slot};
use crate::contact::{Events, Sound, State};
use crate::physics::{dist2_d, vector_dist2_d};
use crate::projectile::{projectile, projectile_mut};
use pb2_js_number::{js_atan2, js_cos, js_sin};

pub(crate) mod hit;

/// Margin around a shield's box inside which the exact test runs.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28919–28922
const BOX_MARGIN: f64 = 100.0;

/// Gap a deflected grenade is put outside the shield's edge.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28955–28956
const DEFLECT_GAP: f64 = 2.0;

/// Twice the normal speed is taken away to mirror the speed.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28960–28961, 28996–28997
pub(crate) const MIRROR: f64 = 2.0;

/// Speed above which a deflected grenade makes the shield sound, and the
/// lost health it adds, `1*8`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28963, 28966
const LOUD_DEFLECTION: (f64, f64) = (4.0, 8.0);

/// A deflected grenade's new speed may exceed the old by this factor.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28971–28971
const SPEED_TOLERANCE: f64 = 1.01;

/// A projectile that crosses into a shield this step, from outside at
/// `lx, ly` to inside at `nx, ny`, meets it. The loop variable is the
/// function's `var i2`, which leaves `shnades_total` for the vehicle
/// block of a launched grenade (see [`crate::bullet_logic`]). `None`
/// where the original throws.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28907–29112
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn meet_shields(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    i2: &mut f64,
) -> Option<()> {
    let index = pass.index;
    state.xx = projectile(world, index)?.nx;
    state.yy = projectile(world, index)?.ny;
    state.xx2 = projectile(world, index)?.flight.lx.to_number();
    state.yy2 = projectile(world, index)?.flight.ly.to_number();
    *i2 = 0.0;
    while *i2 < state.shnades_total {
        let shield_index = *i2;
        let shield = state.shnades.get(slot(shield_index)?)?.clone();
        if shield.io {
            let center_horizontal = shield.position_horizontal;
            let center_vertical = shield.position_vertical;
            let radius = shield.radius;
            if state.xx > center_horizontal - radius - BOX_MARGIN {
                if state.xx < center_horizontal + radius + BOX_MARGIN {
                    if state.yy > center_vertical - radius - BOX_MARGIN {
                        if state.yy < center_vertical + radius + BOX_MARGIN {
                            if dist2_d(state.xx, state.yy, center_horizontal, center_vertical)
                                < radius
                            {
                                if dist2_d(state.xx2, state.yy2, center_horizontal, center_vertical)
                                    >= radius
                                {
                                    meet_shield(state, world, events, index, shield_index)?;
                                }
                            }
                        }
                    }
                }
            }
        }
        *i2 += 1.0;
    }
    Some(())
}

/// The projectile meets the shield in slot `shield_index`, made by the
/// grenade `i3`.
fn meet_shield(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    shield_index: f64,
) -> Option<()> {
    state.i3 = state.shnades.get(slot(shield_index)?)?.parentish;
    let cclass = projectile(world, index)?.cclass;
    if cclass == LAUNCHED_GRENADE || cclass == HAND_GRENADE {
        deflect_grenade(state, world, events, index)
    } else {
        hit_shield(state, world, events, index, shield_index)
    }
}

/// The center of the shield grenade `i3`.
pub(crate) fn shield_center(state: &State, world: &World) -> Option<(f64, f64)> {
    let grenade = projectile(world, state.i3)?;
    Some((grenade.position_horizontal, grenade.position_vertical))
}

/// A grenade's atom is put just outside the shield and its speed mirrored
/// on the shield's normal, never faster than before.
fn deflect_grenade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let bullet = projectile(world, index)?;
    let motion_angle = js_atan2(bullet.spy, bullet.spx);
    let speed = vector_dist2_d(bullet.spy, bullet.spx);
    let (center_horizontal, center_vertical) = shield_center(state, world)?;
    let normal_angle = js_atan2(state.yy - center_vertical, state.xx - center_horizontal);
    let distance = dist2_d(state.xx, state.yy, center_horizontal, center_vertical);
    let attached = projectile(world, index)?.attached;
    let (center_horizontal, _) = shield_center(state, world)?;
    *atom_number_mut(&mut world.atoms.ax, attached)? =
        center_horizontal + js_cos(normal_angle) * (distance + DEFLECT_GAP);
    let (_, center_vertical) = shield_center(state, world)?;
    *atom_number_mut(&mut world.atoms.ay, attached)? =
        center_vertical + js_sin(normal_angle) * (distance + DEFLECT_GAP);
    let incidence = js_atan2(
        js_sin(normal_angle - motion_angle),
        js_cos(normal_angle - motion_angle),
    );
    *atom_number_mut(&mut world.atoms.atox, attached)? -=
        js_cos(normal_angle) * speed * js_cos(incidence) * MIRROR;
    *atom_number_mut(&mut world.atoms.atoy, attached)? -=
        js_sin(normal_angle) * speed * js_cos(incidence) * MIRROR;
    if speed > LOUD_DEFLECTION.0 {
        let bullet = projectile(world, index)?;
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::ShnadeHitLow,
            bullet.position_horizontal,
            bullet.position_vertical,
        )?;
        projectile_mut(world, state.i3)?.losthea += LOUD_DEFLECTION.1;
    }
    let bullet = projectile(world, index)?;
    let new_speed = vector_dist2_d(bullet.spy, bullet.spx);
    if new_speed > speed * SPEED_TOLERANCE {
        let horizontal = atom_number_mut(&mut world.atoms.atox, attached)?;
        *horizontal = *horizontal / new_speed * speed;
        let vertical = atom_number_mut(&mut world.atoms.atoy, attached)?;
        *vertical = *vertical / new_speed * speed;
    }
    Some(())
}

/// The shield grenade `grenade` loses `damage` health; at none its shield
/// slot frees and the shield explodes. `None` where the original throws.
///
/// Original: `$ТеTAo`, game/scripts/frame2.js:5127–5143
pub(crate) fn damage_shield_grenade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    grenade: f64,
    damage: f64,
) -> Option<()> {
    projectile_mut(world, grenade)?.hea -= damage;
    projectile_mut(world, grenade)?.losthea += damage;
    if projectile(world, grenade)?.hea <= 0.0 {
        let childsh = projectile(world, grenade)?.flight.childsh;
        state.shnades.get_mut(shield_slot(childsh)?)?.io = false;
        explode_shield(state, world, events, childsh)?;
    }
    Some(())
}
