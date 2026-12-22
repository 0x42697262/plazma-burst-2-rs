//! `update_weps` (`$pрMТl`, frame2.js:4953–5125): the weapon bar of the
//! local player. Most of it sets the bar's clips, which only the display
//! reads; it also recounts the frag grenades the local player holds in
//! single player and caps the local player's health in the multiplayer
//! app, which the simulation reads.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State};

/// Model of a frag grenade lying in the level, `$0lТe`.
///
/// Original: `$0lТe`, game/_strings.js
const GRENADE_MODEL: &str = "item_grenade";

/// Grenade icons of each kind on the bar.
///
/// Original: literals in `$pрMТl`, game/scripts/frame2.js:5006–5018
const GRENADE_ICONS: f64 = 6.0;

/// Slots of the weapon bar.
///
/// Original: literal in `$pрMТl`, game/scripts/frame2.js:4955–4955
const BAR_SLOTS: f64 = 10.0;

/// Redraw the weapon bar ([`Event::UpdateWeps`]), recount `grenades_total`
/// in single player and cap the local player's health in the multiplayer
/// app. The loop variables are the globals `upd_weps_i` and `upd_weps_i2`
/// ([`State::upd_weps_i`], [`State::upd_weps_i2`]), which every loop of
/// the bar steps, its display loops included. `None` where the original
/// reads a missing character or gun and throws.
///
/// Original: `$pрMТl`, game/scripts/frame2.js:4953–5125
/// Flash: `UpdateWeps`
///
/// # Quirk
/// The block under `if(grenades_total>mxnds1||…) if(!$TАeр1)`
/// (5039–5051) is empty: its test reads only numbers and changes nothing,
/// so it is not evaluated (a `dead_candidate`).
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "Keep the original nested tests, exact comparisons and branch order"
)]
pub fn update_weps(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    events.push(Event::UpdateWeps);
    read_slot_guns(state, world)?;
    state.upd_weps_i = 0.0;
    if state.plazma_game {
        if !state.mp_mode {
            state.upd_weps_i = 0.0;
            while state.upd_weps_i < GRENADE_ICONS {
                state.upd_weps_i += 1.0;
            }
            state.upd_weps_i = 0.0;
            state.upd_weps_i2 = 0.0;
            while state.upd_weps_i2 < state.gunstotal {
                let gun = world.guns.get(slot(state.upd_weps_i2)?)?;
                if gun.io {
                    if gun.model == GRENADE_MODEL {
                        if gun.picken_by == state.mp_myid && !gun.forcars {
                            if state.upd_weps_i < GRENADE_ICONS {
                                state.upd_weps_i += 1.0;
                            }
                        }
                    }
                }
                state.upd_weps_i2 += 1.0;
            }
            state.grenades_total = state.upd_weps_i;
        } else {
            while state.upd_weps_i < GRENADE_ICONS && state.upd_weps_i < state.grenades_total {
                state.upd_weps_i += 1.0;
            }
            if !state.mp_spectator {
                if state.mp_app {
                    let mover = world.mens.get_mut(slot(state.mp_myid)?)?;
                    if mover.hea > mover.hmax {
                        mover.hea = mover.hmax;
                    }
                }
            }
        }
        while state.upd_weps_i < GRENADE_ICONS {
            state.upd_weps_i += 1.0;
        }
        if state.mp_mode {
            state.upd_weps_i = 0.0;
            while state.upd_weps_i < GRENADE_ICONS && state.upd_weps_i < state.grenades_port_total {
                state.upd_weps_i += 1.0;
            }
            while state.upd_weps_i < GRENADE_ICONS {
                state.upd_weps_i += 1.0;
            }
            state.upd_weps_i = 0.0;
            while state.upd_weps_i < GRENADE_ICONS && state.upd_weps_i < state.grenades_sh_total {
                state.upd_weps_i += 1.0;
            }
            while state.upd_weps_i < GRENADE_ICONS {
                state.upd_weps_i += 1.0;
            }
        }
    } else {
        state.upd_weps_i = 0.0;
        while state.upd_weps_i < GRENADE_ICONS {
            state.upd_weps_i += 1.0;
        }
    }
    Some(())
}

/// The bar's first loop (4955–4996), whose writes other than the loop
/// variables are the slot clips' only: each of the ten slots hides its
/// clip and scans the guns until one of the local player's guns of that
/// slot shows it, reading the local player's `curwea` then and for the
/// first slot. Kept for the reads that throw and for the globals
/// `upd_weps_i` and `upd_weps_i2` it leaves.
///
/// Original: block in `$pрMТl`, game/scripts/frame2.js:4955–4996
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
)]
fn read_slot_guns(state: &mut State, world: &World) -> Option<()> {
    state.upd_weps_i = 0.0;
    while state.upd_weps_i < BAR_SLOTS {
        let mut is_shown = false;
        state.upd_weps_i2 = 0.0;
        while state.upd_weps_i2 < state.gunstotal && !is_shown {
            let gun = world.guns.get(slot(state.upd_weps_i2)?)?;
            if gun.io {
                if gun.picken_by == state.mp_myid && !gun.forcars {
                    if gun.wep == state.upd_weps_i {
                        is_shown = true;
                        let _: f64 = world.mens.get(slot(state.mp_myid)?)?.curwea;
                    }
                }
            }
            state.upd_weps_i2 += 1.0;
        }
        if state.upd_weps_i == 0.0 {
            let _: f64 = world.mens.get(slot(state.mp_myid)?)?.curwea;
        }
        state.upd_weps_i += 1.0;
    }
    Some(())
}
