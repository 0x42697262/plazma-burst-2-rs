//! The game's own timers. `set_timeout`
//! ([`crate::respawn::respawn_at::set_timeout`]) and the pause menu's
//! `pause_timeout` ([`crate::esc_menu::pause_timeout`]) put a call and the `getTimer()` it is due at into one
//! of two lists; a listener of the stage's `ENTER_FRAME`, added when the
//! original loads and so before the frame handler `onEnterFrame` of a
//! level, runs the due calls on every dispatch, inside the anti-tamper
//! check's start and end.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::map_load::level::Level;
use crate::respawn::{Timeout, TimeoutCall};

/// `t` of an entry whose `cancel` ran.
const CANCELLED: f64 = -1.0;

/// The two lists, in the order the listener reads them: `g` 0 and 1.
const LISTS: [TimeoutList; 2] = [TimeoutList::Game, TimeoutList::Menu];

/// A list of timers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimeoutList {
    /// `timeouts`, which `set_timeout` fills.
    Game,
    /// `pause_timeouts`, which only the pause menu fills.
    Menu,
}

/// The stage's `ENTER_FRAME` listener of the timer lists: the anti-tamper
/// check starts ([`crate::frame::var_change_prevent_start`]), each list
/// in turn loses every entry due at `getTimer()` (a cancelled one too),
/// whose call then runs, unless it was cancelled; the check ends
/// ([`crate::frame::var_change_prevent_end`]). A call may add entries,
/// which the same pass runs when they are due. A call that throws ends
/// the pass: `ReportCaughtError(e)` and
/// `spawn_level_logic_error_if_needed` ([`Event::TimeoutError`]). `None`
/// where the check stops, or where a call stops without an exception.
///
/// The list is read into the local `arr` once per pass: a call that put
/// a new array into the global would leave the pass on the old one, but
/// no translated call does.
pub fn run_timeouts(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    crate::frame::var_change_prevent_start(state, world, level)?;
    let ran = run_due(state, world, level, events, clock);
    if ran.is_none() {
        crate::thrown::catch(state)?;
        events.push(Event::TimeoutError);
    }
    crate::frame::var_change_prevent_end(state, world, level, events)
}

/// The `try` body: the loops over both lists.
fn run_due(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let now = clock();
    for list in LISTS {
        let mut index = 0;
        while let Some(entry) = entries(state, list).get(index).copied() {
            if now >= entry.time {
                let is_cancelled = entry.time == CANCELLED;
                entries(state, list).remove(index);
                if !is_cancelled {
                    run_call(state, world, level, events, entry.call, clock)?;
                }
                continue;
            }
            index += 1;
        }
    }
    Some(())
}

/// The global a list is.
fn entries(state: &mut State, list: TimeoutList) -> &mut alloc::vec::Vec<Timeout> {
    match list {
        TimeoutList::Game => &mut state.respawn.timeouts,
        TimeoutList::Menu => &mut state.respawn.menu_timeouts,
    }
}

/// `f()` of an entry.
fn run_call(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    call: TimeoutCall,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    match call {
        TimeoutCall::SpawnGunsLater => {
            crate::respawn::respawn_at::spawn_guns_later(state, world, level, events, clock)
        }
        TimeoutCall::MenuVariables(panel) => {
            crate::esc_menu::variables_loop(state, events, panel, clock);
            Some(())
        }
        TimeoutCall::RespawnSearch(handle) => {
            crate::respawn::queue::run_search(state, world, level, events, handle, clock)
        }
        TimeoutCall::RankedKill => {
            let clock = core::cell::RefCell::new(clock);
            crate::chat_input::finish_ranked_kill(state, world, events, &|| clock.borrow_mut()())
        }
        TimeoutCall::GrenadeRefill => crate::frag_report::refill_grenade(state, world, events),
    }
}
