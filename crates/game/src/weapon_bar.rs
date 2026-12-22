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
/// app. The loop variables `upd_weps_i` and `upd_weps_i2` are globals that
/// only the bar's setup (frame18.js:364) reads again: they are locals here.
/// `None` where the original reads a missing character or gun and throws.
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
    let mut counter = 0.0;
    if state.plazma_game {
        if !state.mp_mode {
            let mut gun_index = 0.0;
            while gun_index < state.gunstotal {
                let gun = world.guns.get(slot(gun_index)?)?;
                if gun.io && gun.model == GRENADE_MODEL {
                    if gun.picken_by == state.mp_myid && !gun.forcars {
                        if counter < GRENADE_ICONS {
                            counter += 1.0;
                        }
                    }
                }
                gun_index += 1.0;
            }
            state.grenades_total = counter;
        } else {
            while counter < GRENADE_ICONS && counter < state.grenades_total {
                counter += 1.0;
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
    }
    Some(())
}

/// The bar's first loop (4955–4996), whose writes are the slot clips' only:
/// each of the ten slots hides its clip and scans the guns until one of the
/// local player's guns of that slot shows it, reading the local player's
/// `curwea` then and for the first slot. Kept for the reads that throw.
///
/// Original: block in `$pрMТl`, game/scripts/frame2.js:4955–4996
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
)]
fn read_slot_guns(state: &State, world: &World) -> Option<()> {
    let mut bar_slot = 0.0;
    while bar_slot < BAR_SLOTS {
        let mut is_shown = false;
        let mut gun_index = 0.0;
        while gun_index < state.gunstotal && !is_shown {
            let gun = world.guns.get(slot(gun_index)?)?;
            if gun.io {
                if gun.picken_by == state.mp_myid && !gun.forcars {
                    if gun.wep == bar_slot {
                        is_shown = true;
                        let _: f64 = world.mens.get(slot(state.mp_myid)?)?.curwea;
                    }
                }
            }
            gun_index += 1.0;
        }
        if bar_slot == 0.0 {
            let _: f64 = world.mens.get(slot(state.mp_myid)?)?.curwea;
        }
        bar_slot += 1.0;
    }
    Some(())
}
