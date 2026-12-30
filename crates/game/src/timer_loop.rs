//! The timer loop of the game loop: each enabled timer with calls left
//! counts ticks and, after its delay, uses a call and runs its trigger.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::frame::FrameLocals;
use crate::map_load::level::Level;

/// `""`, the text the debug mode traces before the timers.
const TIMERS_TRACE: &str = "";

/// The factor of `gspeed` a timer counts by, stored in `yy2`.
const TIMER_RATE: f64 = 1.0;

/// `maxcalls` of a timer without a limit.
const UNLIMITED_CALLS: f64 = -1.0;

/// Run each timer; the loop variable is the frame's local `i`. `None`
/// where a timer slot is `undefined`, whose properties the original reads,
/// or where the trigger runner [`crate::trigger::exec_trigger`], which a
/// timer calls at 41104, stops.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn update_timers(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    locals: &mut FrameLocals,
) -> Option<()> {
    if state.debug_mode {
        events.debug_trace(TIMERS_TRACE);
    }
    let mut index = 0.0;
    locals.loop_index = Some(index);
    while index < state.timerstotal {
        let timer = world.timers.get_mut(crate::atom::slot(index)?)?.as_mut()?;
        if state.debug_mode {
            events.push(Event::TraceTimer(index));
        }
        if timer.enabledd {
            if timer.maxcalls > 0.0 || timer.maxcalls == UNLIMITED_CALLS {
                state.yy2 = TIMER_RATE;
                timer.ticknew += state.gspeed * state.yy2;
                if timer.ticknew >= timer.ddelay {
                    timer.ticknew = 0.0;
                    if timer.maxcalls != UNLIMITED_CALLS {
                        timer.maxcalls -= 1.0;
                        if timer.maxcalls <= 0.0 {
                            timer.enabledd = false;
                        }
                    }
                    if timer.actions_target.is_not_strictly_minus_one() {
                        let target = timer.actions_target.clone();
                        crate::trigger::exec_trigger(
                            &mut crate::trigger::Game {
                                state,
                                world,
                                level,
                                events,
                                clock: crate::trigger::Clock(clock, None),
                            },
                            &target,
                        )?;
                    }
                }
            }
        }
        index += 1.0;
        locals.loop_index = Some(index);
    }
    Some(())
}
