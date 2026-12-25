//! A grenade riding its atom (frame2.js:28773–28904): it follows the atom,
//! a hand grenade arms itself, and a shield grenade opens its shield, keeps
//! it up while it has health and explodes it when it runs out. The shields
//! live in [`crate::contact::State::shnades`].
use crate::atom::{World, element, slot};
use crate::atom_life::dispose_atom;
use crate::bullet_logic::atoms::reset_sleep_time;
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::kinds::{HAND_GRENADE, LAUNCHED_GRENADE};
use crate::bullet_logic::pass::Pass;
use crate::bullet_logic::stuck::shield_slots::{
    atom_number_mut, explode_shield, find_next_shield_slot, put_shield, shield_slot,
};
use crate::contact::{Event, Events, Shnade, Sound, State, js_max};
use crate::projectile::go_to_and_stop;
use crate::projectile::{projectile, projectile_mut, tracked};
use crate::script_value::ScriptValue;

pub(crate) mod shield_slots;

/// A grenade showing this frame skips the arming and the shield.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28780–28780
const SKIPPED_FRAME: f64 = 14.0;

/// Life after which a hand grenade arms itself.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28784–28784
const ARM_LIFE: f64 = 50.0;

/// `nadekind` of a high explosive, a teleport and a shield grenade.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28792, 28797, 28802, 28809
const GRENADE_KINDS: (f64, f64, f64) = (1.0, 2.0, 3.0);

/// Frame an armed high explosive, teleport and shield grenade shows.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28794, 28799, 28804
const ARMED_FRAMES: (f64, f64, f64) = (13.0, 18.0, 20.0);

/// Life after which a shield grenade opens its shield.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28810–28810
const OPEN_LIFE: f64 = 60.0;

/// Radius at which the shield clip has scale 1.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28826–28826
const UNIT_SCALE_RADIUS: f64 = 100.0;

/// Radius a shield grows toward, and the easing weight of its radius over
/// the game speed.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28828–28828
const SHIELD_GROWTH: (f64, f64) = (150.0, 4.0);

/// Lost health forgotten per unit of game speed.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28833–28833
const LOST_HEALTH_DECAY: f64 = 10.0;

/// Health a shield regains per unit of game speed, from `heapo`.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28839–28840
const HEALTH_REGAIN: f64 = 5.0;

/// The outer ring's alpha: gain, full radius, share of the radius and of
/// the lost health, and full health (twice).
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28843–28843
const OUTER_RING: (f64, f64, f64, f64, f64, f64) = (3.0, 150.0, 0.1, 0.1, 100.0, 100.0);

/// The inner ring's alpha: full radius, gain, and the `heapo` scale
/// (three times).
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:28845–28845
const INNER_RING: (f64, f64, f64, f64, f64) = (150.0, 10.0, 90.0, 90.0, 90.0);

/// Fall speed per unit of game speed given to the atom of a spent shield
/// grenade.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28865–28865
const SPENT_DROP: f64 = 2.0;

/// Frame of an open shield grenade.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:28880–28880
const OPEN_FRAME: f64 = 21.0;

/// A launched or hand grenade follows its atom; a hand grenade arms
/// itself after its first 50 ticks, and a shield grenade opens its shield
/// after 60. `None` where the original throws.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:28773–28904
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn follow_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
) -> Option<()> {
    let index = pass.index;
    let cclass = projectile(world, index)?.cclass;
    if cclass == LAUNCHED_GRENADE || cclass == HAND_GRENADE {
        let attached = projectile(world, index)?.attached;
        let speed_horizontal = element(&world.atoms.atox, attached)?;
        projectile_mut(world, index)?.spx = speed_horizontal;
        let speed_vertical = element(&world.atoms.atoy, attached)?;
        projectile_mut(world, index)?.spy = speed_vertical;
        let horizontal = element(&world.atoms.ax, attached)?;
        projectile_mut(world, index)?.position_horizontal = tracked(state, horizontal)?;
        let vertical = element(&world.atoms.ay, attached)?;
        projectile_mut(world, index)?.position_vertical = tracked(state, vertical)?;
        if projectile(world, index)?.current_frame != SKIPPED_FRAME {
            if projectile(world, index)?.cclass == HAND_GRENADE {
                arm(state, world, events, index)?;
                if projectile(world, index)?.nadekind == GRENADE_KINDS.2 {
                    if projectile(world, index)?.life > OPEN_LIFE {
                        if projectile(world, index)?.hasexploded {
                            hold_shield(state, world, events, index)?;
                        } else {
                            open_shield(state, world, events, index)?;
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// A hand grenade past its first 50 ticks shows its armed frame and plays
/// its kind's sound once.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn arm(state: &mut State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    if projectile(world, index)?.life > ARM_LIFE {
        if projectile(world, index)?.notbliped {
            projectile_mut(world, index)?.notbliped = false;
            if projectile(world, index)?.nadekind == GRENADE_KINDS.0 {
                arm_with(
                    state,
                    world,
                    events,
                    index,
                    ARMED_FRAMES.0,
                    Sound::GrenadeAct,
                )?;
            }
            if projectile(world, index)?.nadekind == GRENADE_KINDS.1 {
                arm_with(
                    state,
                    world,
                    events,
                    index,
                    ARMED_FRAMES.1,
                    Sound::PortnadeAct2,
                )?;
            }
            if projectile(world, index)?.nadekind == GRENADE_KINDS.2 {
                arm_with(
                    state,
                    world,
                    events,
                    index,
                    ARMED_FRAMES.2,
                    Sound::ShnadeAct,
                )?;
            }
        }
    }
    Some(())
}

/// `gotoAndStop(frame)` and the sound at the grenade.
fn arm_with(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    frame: f64,
    sound: Sound,
) -> Option<()> {
    go_to_and_stop(projectile_mut(world, index)?, frame)?;
    let bullet = projectile(world, index)?;
    crate::positioned_sound::play_sound(
        state,
        events,
        sound,
        bullet.position_horizontal,
        bullet.position_vertical,
    )?;
    Some(())
}

/// An open shield grenade keeps its shield while it has health: the
/// shield grows, regains health, and stays with its atom at the place the
/// grenade opened; at no health the shield explodes and the grenade goes.
fn hold_shield(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    if projectile(world, index)?.life > projectile(world, index)?.maxbulletlife {
        projectile_mut(world, index)?.hea = 0.0;
    }
    if projectile(world, index)?.hea > 0.0 {
        let shield = shield_slot(projectile(world, index)?.flight.childsh)?;
        if !state.shnades.get(shield)?.io {
            events.push(Event::Bullet(BulletEvent::ShieldLostTrace(index)));
            projectile_mut(world, index)?.hea = 0.0;
        }
        let gspeed = state.gspeed;
        let bullet = projectile_mut(world, index)?;
        bullet.flight.base_scale = bullet.radius / UNIT_SCALE_RADIUS;
        bullet.radius = (SHIELD_GROWTH.0 + bullet.radius * SHIELD_GROWTH.1 / gspeed)
            / (1.0 + SHIELD_GROWTH.1 / gspeed);
        bullet.losthea -= LOST_HEALTH_DECAY * gspeed;
        if bullet.losthea < 0.0 {
            bullet.losthea = 0.0;
        }
        if bullet.heapo > 0.0 {
            bullet.hea += bullet.heapo - js_max(bullet.heapo - gspeed * HEALTH_REGAIN, 0.0);
            bullet.heapo -= gspeed * HEALTH_REGAIN;
        }
        let draw = state.random()?;
        let bullet = projectile_mut(world, index)?;
        bullet.flight.outer_ring_alpha = OUTER_RING.0
            * (bullet.radius / OUTER_RING.1 * OUTER_RING.2 + bullet.losthea * OUTER_RING.3)
            * (1.0 - (OUTER_RING.4 - bullet.hea) / OUTER_RING.5 * draw);
        bullet.flight.inner_ring_alpha =
            (bullet.radius / INNER_RING.0 * bullet.losthea * INNER_RING.1)
                * bullet.flight.outer_ring_alpha
                * (INNER_RING.2 - bullet.heapo)
                / INNER_RING.3
                + bullet.heapo / INNER_RING.4;
        let attached = bullet.attached;
        let stuck_horizontal = bullet.flight.stuckx;
        let stuck_vertical = bullet.flight.stucky;
        let radius = bullet.radius;
        let childsh = bullet.flight.childsh;
        *atom_number_mut(&mut world.atoms.atox, attached)? = 0.0;
        *atom_number_mut(&mut world.atoms.atoy, attached)? = 0.0;
        *atom_number_mut(&mut world.atoms.ax, attached)? = stuck_horizontal;
        *atom_number_mut(&mut world.atoms.ay, attached)? = stuck_vertical;
        let shield = state.shnades.get_mut(shield_slot(childsh)?)?;
        shield.position_horizontal = stuck_horizontal;
        shield.position_vertical = stuck_vertical;
        shield.radius = radius;
    } else {
        let childsh = projectile(world, index)?.flight.childsh;
        explode_shield(state, world, events, childsh)?;
        let attached = projectile(world, index)?.attached;
        *atom_number_mut(&mut world.atoms.atoy, attached)? -= state.gspeed * SPENT_DROP;
        reset_sleep_time(world, attached)?;
        dispose_atom(state, world, attached)?;
        projectile_mut(world, index)?.attached = -1.0;
        let childsh = projectile(world, index)?.flight.childsh;
        state.shnades.get_mut(shield_slot(childsh)?)?.io = false;
        projectile_mut(world, index)?.visible = false;
    }
    Some(())
}

/// A shield grenade opens: it stays where it is, moves to the top of the
/// display, and makes its shield, of radius 0, in the next free slot.
fn open_shield(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let bullet = projectile_mut(world, index)?;
    bullet.hasexploded = true;
    crate::positioned_sound::play_sound(
        state,
        events,
        Sound::ShnadeExplode,
        bullet.position_horizontal,
        bullet.position_vertical,
    )?;
    go_to_and_stop(bullet, OPEN_FRAME)?;
    bullet.flight.outer_ring_alpha = 0.0;
    bullet.flight.inner_ring_alpha = 0.0;
    bullet.flight.stuckx = bullet.position_horizontal;
    bullet.flight.stucky = bullet.position_vertical;
    events.push(Event::Bullet(BulletEvent::RaiseShieldGrenade(index)));
    let next = state.bullet_logic.shnades_next;
    put_shield(state, next, Shnade::default())?;
    let stuck_horizontal = projectile(world, index)?.flight.stuckx;
    let stuck_vertical = projectile(world, index)?.flight.stucky;
    let shield = state.shnades.get_mut(slot(next)?)?;
    shield.io = true;
    shield.position_horizontal = stuck_horizontal;
    shield.position_vertical = stuck_vertical;
    shield.radius = 0.0;
    projectile_mut(world, index)?.flight.childsh = ScriptValue::Number(next);
    state.shnades.get_mut(slot(next)?)?.parentish = index;
    find_next_shield_slot(state)?;
    Some(())
}
