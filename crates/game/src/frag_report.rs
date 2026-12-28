//! The local player's frag of a character (`frag_report`): in a
//! multiplayer app match outside team mode a frag of an enemy player
//! refills a grenade every second frag, a second later; a frag of an
//! enemy bot is an experience task; the frag's hit sound is queued.
use crate::atom::{World, slot};
use crate::contact::{Events, Sound, State};
use crate::respawn::TimeoutCall;
use crate::site::Site;

/// Milliseconds after a frag at which its grenade refill runs.
const REFILL_DELAY: f64 = 1000.0;

/// Frags after which a grenade is refilled.
const FRAGS_PER_GRENADE: f64 = 2.0;

/// `frag_report(is_teammate, mens[target])`.
///
/// # Errors
/// `None` where `target` is no character (the original reads a property
/// of `undefined`, with no exception recorded: callers pass a character).
pub(crate) fn frag_report(
    state: &mut State,
    world: &World,
    events: &mut Events,
    (is_teammate, target): (bool, f64),
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let victim = world.mens.get(slot(target)?)?;
    if !is_teammate {
        if state.mp_app && state.mp_mode && victim.isplayer {
            if state.game_mode != crate::swim::TEAM_MODE {
                crate::respawn::respawn_at::set_timeout(
                    state,
                    TimeoutCall::GrenadeRefill,
                    REFILL_DELAY,
                    clock,
                );
            }
        } else if !victim.isplayer {
            crate::limb_break::exp_task(events, crate::experience::types::KILL_ENEMY_NON_PLAYER);
        }
    }
    crate::hit_sound::queue_frag(state, target);
    Some(())
}

/// The function `frag_report` gives `set_timeout`: one more frag counts;
/// every second one refills a hand grenade, else a portal grenade, while
/// fewer than the match starts with are held, and plays the pickup sound
/// at the local player. `None` where the original throws (no local
/// player, with the exception recorded) or a callee stops.
pub(crate) fn refill_grenade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
) -> Option<()> {
    state.respawn.grenade_refill_calls += 1.0;
    if state.respawn.grenade_refill_calls >= FRAGS_PER_GRENADE {
        state.respawn.grenade_refill_calls = 0.0;
        if state.grenades_total < state.respawn.mp_start_grenades_count {
            state.grenades_total += 1.0;
            refilled(state, world, events, Site::GrenadeRefillSound)?;
        } else if state.grenades_port_total < state.respawn.mp_start_grenades_port_count {
            state.grenades_port_total += 1.0;
            refilled(state, world, events, Site::GrenadeRefillPortSound)?;
        }
    }
    Some(())
}

/// `update_weps()` and the pickup sound at the local player, whose
/// absence throws at `site`.
fn refilled(state: &mut State, world: &mut World, events: &mut Events, site: Site) -> Option<()> {
    crate::weapon_bar::update_weps(state, world, events)?;
    let Some(me) = slot(state.mp_myid).and_then(|index| world.mens.get(index)) else {
        return crate::thrown::throw(state, site);
    };
    let place = (me.position_horizontal, me.position_vertical);
    crate::positioned_sound::play_sound(state, events, Sound::WeaPickup, place.0, place.1)
}
