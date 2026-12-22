//! A limb hit applies (frame2.js:30408–30579): the part moves off broken
//! limbs, who applies the damage is settled for multiplayer, the hit is
//! announced, the limb takes the damage and the projectile stops or
//! loses power.
use crate::atom::{World, index_value, slot};
use crate::bullet_logic::characters::sync::{allow_extra_bullet_class_sync, r2};
use crate::bullet_logic::characters::{ARMS, BODY, HEAD, LEGS, set_part, subject, subject_index};
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::kinds;
use crate::bullet_logic::limb_damage::{LimbHit, apply_limb_damage_to_player};
use crate::contact::{Event, Events, State, js_max};
use crate::heal::apply_lowered_hp;
use crate::projectile::{ignore_character, projectile, projectile_mut};
use crate::wave_damage::global_atom_id_toplayer_local_atom_id;

/// Lowest `match_details.netcode` that sends `RELIABLE_HIT_PLAYER`
/// instead of the text event.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30473–30473
const SYNCED_NETCODE: f64 = 3.0;

/// Factor of the power and knockback `RELIABLE_HIT_PLAYER` sends.
///
/// Original: `$ММ.$Мссe1o`, game/scripts/libs/flash.js:191–191
const NETWORK_POWER_SCALE: f64 = 100.0;

/// Factor of the speeds `RELIABLE_HIT_PLAYER` sends.
///
/// Original: `$ММ.$MеМMА`, game/scripts/libs/flash.js:178–178
const NETWORK_SPEED_SCALE: f64 = 5.0;

/// Position of the health taken in the values of
/// [`BulletEvent::SendHitPlayer`]: 13 in the original's array, which
/// starts with the message name.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30527–30527
const DAMAGE_ENTRY: usize = 12;

/// Factor of the health taken in `RELIABLE_HIT_PLAYER`.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30527–30527
const DAMAGE_SCALE: f64 = 100.0;

/// Health a living character the shooter's client hit keeps at least
/// when the server does not allow client side kills.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30538–30538
const MIN_KEPT_HEALTH: f64 = 10.0;

/// Share of its power a bullet keeps through a living character.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30565–30565
const POWER_KEPT_THROUGH_LIVING: f64 = 0.3;

/// Share of its power a bullet keeps through a dead character.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30568–30568
const POWER_KEPT_THROUGH_DEAD: f64 = 0.6;

/// A bullet below this power stops.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30573–30573
const MIN_POWER: f64 = 0.4;

/// Projectile and character of `pair` (`i`, `i2`): the hit at `position`
/// on limb `found` applies, with `i3` the atom hit and `mc2` the
/// character. `None` where the original throws.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn apply_hit(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pair: (f64, f64),
    position: (f64, f64),
    found: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let (index, character) = pair;
    let part = move_off_broken_limbs(state, world, found)?;
    let (is_applied, is_mine, was_alive) = settle_applier(state, world, index, character)?;
    let mut reliable: Option<[f64; 14]> = None;
    if state.mp_mode {
        if state.mp_favor_the_shooter {
            if projectile(world, index)?.master == state.mp_myid {
                let bullet = projectile(world, index)?;
                let local_atom =
                    global_atom_id_toplayer_local_atom_id(world, state.i3, slot(character)?)?;
                if state.netcode < SYNCED_NETCODE {
                    events.push(Event::Bullet(BulletEvent::AnnounceHit([
                        state.mp_myid,
                        character,
                        part,
                        r2(bullet.power),
                        r2(bullet.knockback_multiplier),
                        bullet.current_frame,
                        r2(position.0),
                        r2(position.1),
                        r2(bullet.spx),
                        r2(bullet.spy),
                        bullet.cclass,
                        bullet.thisis,
                        local_atom,
                    ])));
                } else {
                    let respawns = world.mens.get(slot(character)?)?.respawns;
                    reliable = Some([
                        character,
                        part,
                        bullet.power * NETWORK_POWER_SCALE,
                        bullet.knockback_multiplier * NETWORK_POWER_SCALE,
                        bullet.current_frame,
                        position.0,
                        position.1,
                        bullet.spx * NETWORK_SPEED_SCALE,
                        bullet.spy * NETWORK_SPEED_SCALE,
                        bullet.cclass,
                        bullet.thisis,
                        local_atom,
                        0.0,
                        respawns,
                    ]);
                }
            }
        }
    }
    let health_before = world.mens.get(slot(character)?)?.hea;
    let bullet = projectile(world, index)?;
    let hit = LimbHit {
        character,
        part,
        owner: bullet.master,
        power: bullet.power,
        knockback_multiplier: bullet.knockback_multiplier,
        frame: bullet.current_frame,
        position,
        speed: (bullet.spx, bullet.spy),
        cclass: bullet.cclass,
        thisis: bullet.thisis,
        is_applied,
        was_alive,
        is_mine,
        atom: state.i3,
        flag: true,
        time: -1.0,
    };
    let power = apply_limb_damage_to_player(state, world, events, hit, clock)?;
    projectile_mut(world, index)?.power = power;
    let health_after = world.mens.get(slot(character)?)?.hea;
    if let Some(mut values) = reliable {
        *values.get_mut(DAMAGE_ENTRY)? = (health_before - health_after) * DAMAGE_SCALE;
        events.push(Event::Bullet(BulletEvent::SendHitPlayer(values)));
    }
    if state.mp_favor_the_shooter {
        if was_alive {
            if !state.mp_allow_client_side_kills {
                if !subject(state, world)?.dead {
                    let target = world.mens.get_mut(subject_index(state)?)?;
                    target.hea = js_max(MIN_KEPT_HEALTH, target.hea);
                }
            }
            let target = subject(state, world)?;
            let kept = (target.hea, target.dying, f64::NEG_INFINITY);
            let kept_character = index_value(subject_index(state)?)?;
            let date_now = clock();
            apply_lowered_hp(state, kept_character, kept, date_now);
        }
    }
    let bullet = projectile(world, index)?;
    let mut is_synced_elsewhere = state.mp_mode
        && state.mp_myid != bullet.master
        && state.mp_favor_the_shooter
        && allow_extra_bullet_class_sync(bullet);
    if is_synced_elsewhere {
        is_synced_elsewhere = world.mens.get(slot(bullet.master)?)?.isplayer;
    }
    if !is_synced_elsewhere {
        pass_through(state, world, index, character)?;
    }
    Some(())
}

/// The part moves off broken limbs (frame2.js:30410–30434): broken arms
/// to the body, a broken body to the head or, with broken arms too, the
/// arms; broken legs to the body; a broken head to the body or, with a
/// broken body, the arms. Each move writes `str`.
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn move_off_broken_limbs(state: &mut State, world: &World, found: f64) -> Option<f64> {
    let mut part = found;
    if part == ARMS {
        if subject(state, world)?.brk_arms {
            part = set_part(state, BODY);
        }
    }
    if part == BODY {
        if subject(state, world)?.brk_body {
            if subject(state, world)?.brk_arms {
                part = set_part(state, HEAD);
            } else {
                part = set_part(state, ARMS);
            }
        }
    }
    if subject(state, world)?.brk_legs {
        if part == LEGS {
            part = set_part(state, BODY);
        }
    }
    if subject(state, world)?.brk_head {
        if part == HEAD {
            if subject(state, world)?.brk_body {
                part = set_part(state, ARMS);
            } else {
                part = set_part(state, BODY);
            }
        }
    }
    Some(part)
}

/// Who applies the hit (frame2.js:30436–30465): `$HA1cоT` (the damage
/// applies on this client), `$сcoТеM` (the local player was hit) and
/// `$Нс1lOI` (the character was alive), in that order.
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn settle_applier(
    state: &State,
    world: &World,
    index: f64,
    character: f64,
) -> Option<(bool, bool, bool)> {
    let mut is_applied = false;
    let mut is_mine = state.mp_mode && state.mp_myid == character;
    let was_alive = subject(state, world)?.hea > 0.0;
    if state.mp_favor_the_shooter {
        let master = projectile(world, index)?.master;
        let mut applies = !state.mp_mode || (master == state.mp_myid && !state.mp_spectator);
        if !applies {
            applies = !world.mens.get(slot(master)?)?.isplayer
                && character == state.mp_myid
                && !state.mp_spectator;
        }
        if !applies {
            applies = !subject(state, world)?.isplayer && !world.mens.get(slot(master)?)?.isplayer;
        }
        if applies {
            is_applied = true;
        }
        if state.mp_mode {
            if world.mens.get(slot(master)?)?.isplayer {
                is_mine = false;
            }
        }
    } else if (state.mp_myid == character && !state.mp_spectator)
        || !state.mp_mode
        || !subject(state, world)?.isplayer
    {
        is_applied = true;
    }
    Some((is_applied, is_mine, was_alive))
}

/// The projectile after the hit, unless another client synchronizes it
/// (the empty branch at frame2.js:30551–30553; this is 30555–30576): a
/// rocket, launched grenade or plasma stops; anything else keeps part of
/// its power, passes through the character from now on, and stops below
/// 0.4.
fn pass_through(state: &State, world: &mut World, index: f64, character: f64) -> Option<()> {
    let cclass = projectile(world, index)?.cclass;
    if cclass == kinds::ROCKET || cclass == kinds::LAUNCHED_GRENADE || cclass == kinds::PLASMA {
        projectile_mut(world, index)?.visible = false;
    } else {
        let is_alive = subject(state, world)?.hea > 0.0;
        let bullet = projectile_mut(world, index)?;
        if is_alive {
            bullet.power = js_max(0.0, bullet.power * POWER_KEPT_THROUGH_LIVING);
        } else {
            bullet.power = js_max(0.0, bullet.power * POWER_KEPT_THROUGH_DEAD);
        }
        ignore_character(state, world, index, character)?;
        if projectile(world, index)?.power < MIN_POWER {
            projectile_mut(world, index)?.visible = false;
        }
    }
    Some(())
}
