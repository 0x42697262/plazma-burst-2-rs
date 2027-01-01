//! The trigger runner `exec_trigger` of the original: a stack of
//! `[trigger, action position]` pairs, run from the top, one action per
//! step. An action that calls another trigger pushes it with the
//! runner's inner `exec_trigger`, so the called trigger runs to its end
//! before the caller's next action. Each action is one case of a
//! `switch` on its type; [`run_action`] is that `switch`, and its arms
//! are the functions of the child modules, grouped by what they change.
//!
//! A trigger lives in two places: its switches `enabledd` and `maxcalls`
//! in [`crate::region::Trigger`] (`World::triggers`), its actions in
//! [`crate::map_load::level::TriggerRecord`] (`Level::triggers`).
//!
//! The module's other declarations: `action_times`, the time each action type took, [`ActionTimes`];
//! `error_depth`, the depth the error message names, never changed from 0; `unknown_trigger_actions`, the
//! unknown types already traced, [`crate::contact::State::unknown_trigger_actions`]; `character_text`,
//! [`crate::map_load::level::Level::trigger_pair`]; `to_int`, `to_number` and `Number`, the `Math.floor`,
//! `Math.max(0,Math.floor(v))` and `parseFloat` the later cases use.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::FrameLabel;
use crate::map_load::first_pass::skin_properties::SkinValue;
use crate::map_load::level::Level;
use crate::region::UseTarget;
use crate::site::Site;
use crate::trigger::events::TriggerEvent;
use crate::trigger::target::Side;
use alloc::string::String;
use alloc::vec::Vec;

pub mod events;
pub mod filters;

pub(crate) mod array_keys;
mod barrel_actions;
mod carried;
mod character_chat;
mod character_copies;
mod character_flags;
mod character_hits;
mod character_looks;
mod character_values;
mod character_variables;
mod characters;
mod dates;
mod decor_looks;
mod decors;
mod display_actions;
mod doors;
mod game_values;
mod gun_lists;
mod gun_moves;
mod gun_turns;
mod guns;
mod hunted;
mod key_binds;
mod labels;
mod lamps;
mod level_end;
mod level_flags;
mod match_values;
mod messages;
mod mirror_teleport;
mod models;
mod page_values;
mod placements;
mod projectile_regions;
mod pushers;
mod region_actions;
mod region_moves;
mod region_objects;
mod region_teleport;
mod revive;
mod seats;
mod settings;
mod sight;
mod songs;
mod sounds;
mod spawn;
mod spawn_texts;
mod speech;
mod speeds;
pub(crate) mod sprite_lookup;
mod sprites;
mod status_effects;
mod switches;
mod target;
mod translated;
mod var_sync;
mod variable_arrays;
mod variable_math;
mod variable_reads;
mod variable_values;
mod variables;
mod water_moves;

pub use crate::trigger::display_actions::{MapUrlAnswer, answer_map_url_request};
pub(crate) use crate::trigger::messages::dialog_say;
pub use crate::trigger::translated::{case_first_line, is_case_translated};

/// The globals an action reads and writes.
#[derive(Debug)]
pub struct Game<'call> {
    /// The simulation globals.
    pub state: &'call mut State,
    /// Atoms, characters, regions, triggers and timers.
    pub world: &'call mut World,
    /// What the loader keeps besides: door clips, trigger actions.
    pub level: &'call mut Level,
    /// Calls across the simulation boundary.
    pub events: &'call mut Events,
    /// `getTimer()`, which an action reads where it asks the time.
    pub clock: Clock<'call>,
}

/// The game's clock, `getTimer()`, in milliseconds, and the runner's
/// `performance.now()`: read from the page's recorded reads of the frame
/// ([`State::performance_reads`]) where `None`, from the caller where a
/// message of the network runs the trigger between frames.
pub struct Clock<'call>(
    pub &'call dyn Fn() -> f64,
    pub Option<&'call dyn Fn() -> f64>,
);

/// `action_times`, the milliseconds each action type took, summed by
/// type: the array the runner adds to after each action whose
/// `performance.now()` moved, holes `undefined`. `null` where it is
/// declared, an empty array from the next line on (4).
#[derive(Debug, Clone, PartialEq)]
pub struct ActionTimes(pub Option<Vec<crate::script_value::ScriptValue>>);

impl Default for ActionTimes {
    fn default() -> Self {
        Self(Some(Vec::new()))
    }
}

impl core::fmt::Debug for Clock<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        formatter.write_str("Clock")
    }
}

/// Run `body` with `clock` as one shared `getTimer()`, which the trigger
/// runner reads through [`Clock`].
pub(crate) fn shared_clock<Output>(
    clock: &mut (impl FnMut() -> f64 + ?Sized),
    body: impl FnOnce(&dyn Fn() -> f64) -> Output,
) -> Output {
    let shared = core::cell::RefCell::new(clock);
    body(&|| (shared.borrow_mut())())
}

/// The action being run: `triggers[a]` and its position
/// `action_index`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Action {
    /// The trigger's slot.
    pub(crate) trigger: usize,
    /// The position of the action in the trigger.
    pub(crate) position: usize,
}

/// Where an action ends before its last statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The original throws at this place of the trigger runner, and the
    /// runner's `catch` takes it.
    Thrown(Site),
    /// The translation ends at this place of the trigger runner: the case,
    /// or a callee that returned `None` there, is not translated or
    /// throws where no `catch` of the runner can be followed.
    Untranslated(Site),
}

/// The deepest the stack grows before an action throws.
const STACK_LIMIT: usize = 2048;

/// `maxcalls` of a trigger that runs any number of times.
const UNLIMITED_CALLS: f64 = -1.0;

/// The local `a` before the loop reads the stack.
const START_TRIGGER: f64 = -48.0;

/// The local `action_index` before the loop reads the stack.
const START_POSITION: f64 = -55.0;

/// One element of the stack `stack`: `[trigger, position]`.
#[derive(Debug, Clone, PartialEq)]
struct Entry {
    /// `ptr[0]`.
    trigger: UseTarget,
    /// `ptr[1]`.
    position: f64,
}

/// The stack and the runner's locals `a`, `action_index` and `mc`.
#[derive(Debug)]
pub(crate) struct Runner {
    /// `stack`.
    stack: Vec<Entry>,
    /// `a`.
    trigger: UseTarget,
    /// `action_index`.
    position: f64,
    /// `mc`, the `var` local the cases that name a character or a gun
    /// write and case 461 reads: `undefined` at each run of the runner.
    mc: RunnerClip,
}

/// The runner's local `mc`: what it holds as case 461 reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum RunnerClip {
    /// `undefined`.
    #[default]
    Undefined,
    /// `null`, which the gun constructor returns for a model no class
    /// test matches.
    Null,
    /// A character.
    Character,
    /// A gun.
    Gun,
    /// A barrel clip case 461 made, by its object in `barrels`
    /// ([`crate::barrel_slots::Slots`]), held by an element or not.
    Barrel(usize),
}

impl RunnerClip {
    /// `mens[index]`: a character, or `undefined` where none is at the
    /// index (`None` names no element).
    pub(crate) fn character(world: &crate::atom::World, index: Option<usize>) -> Self {
        match index.and_then(|at| world.mens.get(at)) {
            Some(_) => Self::Character,
            None => Self::Undefined,
        }
    }

    /// `guns[index]`: a gun, or `undefined` where none is at the index.
    pub(crate) fn gun(world: &crate::atom::World, index: Option<usize>) -> Self {
        match index.and_then(|at| world.guns.get(at)) {
            Some(_) => Self::Gun,
            None => Self::Undefined,
        }
    }
}

impl Runner {
    /// The runner's inner `exec_trigger`, which actions call: push
    /// `[target, 0]`.
    pub(crate) fn push(&mut self, target: UseTarget) {
        self.stack.push(Entry {
            trigger: target,
            position: 0.0,
        });
    }
}

/// Run trigger `target` and the triggers its actions call. `Some(false)`
/// where the stage is not on its `gaming` label, `Some(true)` after the
/// runner; `None` where it stops (see [`Stop::Untranslated`]), after a
/// [`TriggerEvent::Stopped`] event, or where its `catch` throws. A case
/// that stops where its callee recorded the original's exception
/// ([`crate::thrown`]), such as a character's line at a NaN place, is
/// caught as the original catches it.
///
/// The second parameter, `unused_parameter`, is read by nothing and
/// not kept.
///
/// # Incomplete
/// Translated: the runner and the cases [`run_action`] lists. The
/// other cases stop with [`TriggerEvent::Stopped`] at their first
/// line: `complete_level`.
pub fn exec_trigger(game: &mut Game, target: &UseTarget) -> Option<bool> {
    let is_gaming =
        FrameLabel::from_frame(game.state.main_timeline_frame) == Some(FrameLabel::Gaming);
    if !is_gaming {
        return Some(false);
    }
    let mut runner = Runner {
        stack: Vec::from([Entry {
            trigger: target.clone(),
            position: 0.0,
        }]),
        trigger: UseTarget::Index(START_TRIGGER),
        position: START_POSITION,
        mc: RunnerClip::Undefined,
    };
    while !runner.stack.is_empty() {
        match step(game, &mut runner) {
            Ok(()) => {}
            Err(Stop::Thrown(line)) => catch(game, &mut runner, line)?,
            Err(Stop::Untranslated(line)) if game.state.exception.is_some() => {
                catch(game, &mut runner, line)?;
            }
            Err(Stop::Untranslated(line)) => {
                let kind = action_kind(game.level, &runner).and_then(case_number);
                game.events
                    .push(Event::Trigger(TriggerEvent::Stopped(kind, line)));
                return None;
            }
        }
    }
    crate::map_load::prologue::open_protected_arrays(game.level);
    Some(true)
}

/// `action_times ? performance.now() : 0`, read from the caller's clock
/// where it gives one. A read the frame's recorded reads supply no value
/// for stops at `line`.
fn profile_clock(state: &mut State, clock: &Clock, line: Site) -> Result<f64, Stop> {
    if state.action_times.0.is_none() {
        return Ok(0.0);
    }
    if let Some(read) = clock.1 {
        return Ok(read());
    }
    state.performance_now().ok_or(Stop::Untranslated(line))
}

/// `action_times[type]=(action_times[type]||0)+took`. A type that is
/// not an array index names a property of the array, which is not
/// modeled, and stops there.
fn add_action_time(times: &mut ActionTimes, kind: f64, took: f64) -> Result<(), Stop> {
    let Some(list) = times.0.as_mut() else {
        return Ok(());
    };
    let index = crate::atom::slot(kind).ok_or(Stop::Untranslated(Site::AddActionTime))?;
    if list.len() <= index {
        list.resize(index + 1, crate::script_value::ScriptValue::Undefined);
    }
    let kept = list
        .get_mut(index)
        .ok_or(Stop::Untranslated(Site::AddActionTime))?;
    let before = if kept.is_truthy() {
        kept.to_number()
    } else {
        0.0
    };
    *kept = crate::script_value::ScriptValue::Number(before + took);
    Ok(())
}

/// The action type and place of the [`TriggerEvent::Stopped`] event among
/// `events`: where a run of [`exec_trigger`] that returned `None` stopped.
#[must_use]
pub fn stop_of(events: &Events) -> Option<(Option<u32>, Site)> {
    events.0.iter().rev().find_map(|event| match event {
        Event::Trigger(TriggerEvent::Stopped(kind, line)) => Some((*kind, *line)),
        _ => None,
    })
}

/// The type of the action at the runner's position, for the stop event.
fn action_kind(level: &Level, runner: &Runner) -> Option<f64> {
    let trigger = level.triggers.get(runner.trigger.slot()?)?;
    trigger
        .actions_type
        .get(crate::atom::slot(runner.position)?)
        .copied()
}

/// The `catch`: take the exception ([`crate::thrown::catch`]), report the
/// error with the trigger's `uid` and the action's number, then drop the
/// top of the stack. `None` where `triggers[a]` does not exist, so that
/// reading its `uid` throws out of the runner.
fn catch(game: &mut Game, runner: &mut Runner, line: Site) -> Option<()> {
    crate::thrown::catch(game.state);
    let at = runner.trigger.slot()?;
    game.world.triggers.get(at)?.as_ref()?;
    let uid = match &game.level.triggers.get(at)?.uid {
        crate::map_load::level::MapText::Text(text) => text.clone(),
        crate::map_load::level::MapText::Undefined => String::from("undefined"),
        crate::map_load::level::MapText::Method => return None,
    };
    game.events.push(Event::Trigger(TriggerEvent::ActionError(
        uid,
        runner.position + 1.0,
        line,
    )));
    runner.stack.pop();
    Some(())
}

/// One pass of the loop's `try`: the top of the stack runs its next
/// action, or ends.
fn step(game: &mut Game, runner: &mut Runner) -> Result<(), Stop> {
    if runner.stack.len() > STACK_LIMIT {
        return Err(Stop::Thrown(Site::Step1));
    }
    let top = runner
        .stack
        .len()
        .checked_sub(1)
        .ok_or(Stop::Thrown(Site::Step2))?;
    let entry = runner
        .stack
        .get(top)
        .ok_or(Stop::Thrown(Site::Step2))?
        .clone();
    runner.trigger = entry.trigger;
    runner.position = entry.position;
    let found = runner
        .trigger
        .slot()
        .and_then(|at| game.world.triggers.get(at))
        .and_then(Option::as_ref)
        .cloned();
    let Some(switches) = found else {
        game.events
            .push(Event::Trigger(TriggerEvent::TriggerNotFound));
        runner.stack.pop();
        return Ok(());
    };
    let at = runner.trigger.slot().ok_or(Stop::Thrown(Site::Step3))?;
    if runner.position == 0.0 {
        if game.state.debug_mode {
            game.events.push(Event::Trigger(TriggerEvent::DebugCall(
                runner.trigger.clone(),
            )));
        }
        if switches.enabledd && (switches.maxcalls == UNLIMITED_CALLS || switches.maxcalls > 0.0) {
        } else {
            runner.stack.pop();
            return Ok(());
        }
    }
    let actions_total = game
        .level
        .triggers
        .get(at)
        .ok_or(Stop::Thrown(Site::Step4))?
        .actions_total;
    if runner.position < actions_total {
        let action = Action {
            trigger: at,
            position: crate::atom::slot(runner.position).ok_or(Stop::Thrown(Site::Step5))?,
        };
        let targets = (
            target::read(game.level, action, Side::First, Site::Step5)?,
            target::read(game.level, action, Side::Second, Site::Step6)?,
        );
        let kind = game
            .level
            .triggers
            .get(at)
            .ok_or(Stop::Thrown(Site::Step7))?
            .actions_type
            .get(action.position)
            .copied()
            .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
        if game.state.debug_mode {
            game.events.push(Event::Trigger(TriggerEvent::DebugAction(
                runner.position,
                kind,
                targets.0.to_text().unwrap_or_default(),
                targets.1.to_text().unwrap_or_default(),
            )));
        }
        let started = profile_clock(game.state, &game.clock, Site::Step8)?;
        run_action(game, runner, action, kind, &targets)?;
        let entry = runner.stack.get_mut(top).ok_or(Stop::Thrown(Site::Step9))?;
        entry.trigger = runner.trigger.clone();
        entry.position = runner.position;
        if game.state.action_times.0.is_some() {
            let ended = profile_clock(game.state, &game.clock, Site::Step10)?;
            if ended > started {
                add_action_time(&mut game.state.action_times, kind, ended - started)?;
            }
        }
        runner.position += 1.0;
        let entry = runner
            .stack
            .get_mut(top)
            .ok_or(Stop::Thrown(Site::Step11))?;
        entry.position = runner.position;
    } else {
        let switches = game
            .world
            .triggers
            .get_mut(at)
            .and_then(Option::as_mut)
            .ok_or(Stop::Thrown(Site::Step12))?;
        if switches.maxcalls != UNLIMITED_CALLS {
            switches.maxcalls -= 1.0;
        }
        runner.stack.pop();
    }
    Ok(())
}

/// The `switch` on the action type: each translated case is a function
/// of a child module; the `default` traces an unknown type once.
///
/// Translated cases: 0, 1, 2, 18 ([`crate::trigger::doors`]); 3, 4, 6,
/// 14, 23, 29, 32, 33, 48 ([`crate::trigger::characters`]); 5, 39, 40, 45
/// ([`crate::trigger::settings`]); 19, 20, 21, 22, 25, 26, 27, 44, 46
/// 99 ([`crate::trigger::switches`]); 35, 36, 37, 38
/// ([`crate::trigger::pushers`]); 9, 41, 42, 43
/// ([`crate::trigger::messages`]); 28, 53 ([`crate::trigger::spawn`]);
/// 7, 47 ([`crate::trigger::level_end`]); 30, 31
/// ([`crate::trigger::region_teleport`]); 100 to 117, 123 to 125, 131,
/// 132, 137, 154, 155, 180, 181, 294, 342 and 361 to 365
/// ([`crate::trigger::variables`]); 118 to 122, 184, 185 (the same);
/// 58, 164 to 167, 318, 319, 321, 322, 374 ([`crate::trigger::models`]);
/// 62 to 65, 81, 170 to 173, 175, 303 to 305 ([`crate::trigger::guns`]);
/// 80, 83, 84, 87, 259, 323, 353 ([`crate::trigger::region_moves`]); 82,
/// 85, 86 ([`crate::trigger::doors`]); 15, 78
/// ([`crate::trigger::gun_moves`]); 260, 301, 302 (the guns' module); 59
/// ([`crate::trigger::revive`]); 231 to 234, 298 to 300, 345
/// ([`crate::trigger::decor_looks`]); 152, 153, 156, 178, 348
/// ([`crate::trigger::variable_values`]); 24, 223 to 227, 351
/// ([`crate::trigger::var_sync`]); 52, 71, 218, 220, 267
/// ([`crate::trigger::character_looks`]); 70 and 279
/// ([`crate::trigger::region_teleport`]); 149 to 151, 349, 350, 352 and
/// 354 ([`crate::trigger::variable_arrays`]); 10 and 141
/// ([`crate::trigger::character_hits`]); 51 (the settings' module); 95
/// and 96 ([`crate::trigger::sight`]); 168 (the models' module); 75
/// (the settings' module); 94 (the characters' module); 221 (the
/// characters' looks); 253 (the decorations' looks); 272 (the models'
/// module); 284 ([`crate::trigger::sounds`]); 559 (the region teleports'
/// module); 90 (the characters' looks); 91 to 93 (the characters'
/// module); 273, 274 and 297 (the models' module); 126 (the var sync
/// module); 127, 295 and 326 (the variables' module); 332 and 333 (the
/// variable values' module); 61 and 72 (the characters' module); 76, 77
/// and 238 (the guns' module); 88 and 89 (the models' module); 69, 237,
/// 444 and 486 (the guns' module); 252 (the decorations' looks); 314 and
/// 315 (the variable values' module); 245 and 246 (the settings'
/// module); 507 (the characters' module); 403 ([`crate::trigger::filters`]);
/// 54 and 55 ([`crate::trigger::lamps`]); 392
/// ([`crate::trigger::water_moves`]); 537 (the models' module); 174 (the
/// settings' module); 286 (the level end's module); 312 (the characters'
/// module); 157 and 158 (the variables' module); 128, 129 and 219 (the
/// guns' module); 139 (the variables' module); 308 to 311 (the level
/// end's module); 453 (the settings' module); 161 to 163 and 230
/// ([`crate::trigger::carried`]); 133 to 136, 204 to 206, 327 and 328
/// ([`crate::trigger::variable_math`]); 138, 140, 182, 183, 235, 236,
/// 263 to 266, 277, 278, 369, 397 and 436
/// ([`crate::trigger::variable_reads`]); 194, 207, 208, 228, 454, 468,
/// 544 and 552 ([`crate::trigger::game_values`]); 471, 472, 474 and 509
/// (the guns' module); 382 to 391, 413 to 415, 418, 419, 433 and 443
/// ([`crate::trigger::sprites`]); 399 and 405 (the variable arrays'
/// module); 446 to 449 (the characters' looks); 478 (the decorations'
/// looks); 240 to 242, 250, 251, 261, 262, 285, 307, 338 to 341, 381,
/// 441, 450 and 477 ([`crate::trigger::level_flags`]); 249, 275, 276,
/// 325, 366, 367, 400 to 402, 452, 545 to 548 and 554
/// ([`crate::trigger::character_flags`]); 513, 517, 522, 525, 527 to
/// 530, 535 and 536 ([`crate::trigger::character_values`]); 500 (the
/// settings' module); 313, 411 and 543 (the gun moves' module); 282, 538
/// and 539 ([`crate::trigger::status_effects`]); 346 (the characters'
/// looks); 408 (the filters' module); 334, 335 and 410 (the guns'
/// module); 395 (the waters' module); 416 and 417 (the region moves'
/// module); 176 and 555 (the guns' module); 270 and 271 (the character
/// values' module); 520, 526 and 534 (the characters' module); 438 to
/// 440, 455, 456, 476, 499, 502 to 504 and 518
/// ([`crate::trigger::labels`]); 98 (the doors' module); 11 (the
/// characters' module); 558 (the region teleports' module); 482 and 550
/// ([`crate::trigger::spawn_texts`]); 256, 505 and 512 (the characters'
/// module); 257 (the decorations' looks); 222 (the settings' module); 57,
/// 485, 506 and 551 (the characters' module); 269, whose body is empty;
/// 12, 16, 56 and 283 ([`crate::trigger::region_actions`]); 316 and 317
/// (the characters' module); 258 (the decorations' looks); 290 (the
/// models' module); 511 (the characters' module); 406, 407, 487, 488 and
/// 491 to 493 ([`crate::trigger::projectile_regions`]); 531 (the variable values' module); 458, 459, 549
/// and 460 ([`crate::trigger::barrel_actions`]); 462 (the decorations'
/// looks); 198 to 203 and 244 ([`crate::trigger::speech`]); 393 and 394
/// ([`crate::trigger::dates`]); 380 and 508
/// ([`crate::trigger::match_values`]); 469 ([`crate::trigger::gun_turns`]);
/// 280 and 281 ([`crate::trigger::hunted`]); 422
/// ([`crate::trigger::character_chat`]); 463 and 510
/// ([`crate::trigger::page_values`]); 229 ([`crate::trigger::songs`]); 50
/// (the level end's module);
/// 13 and 320
/// ([`crate::trigger::seats`]); 516, 540 and 542
/// ([`crate::trigger::character_variables`]); 371 and 556
/// ([`crate::trigger::placements`]); 557
/// ([`crate::trigger::mirror_teleport`]); 404, 514 and 515
/// ([`crate::trigger::character_copies`]); 179, 532 and 494
/// ([`crate::trigger::gun_lists`]); 461 and 437
/// ([`crate::trigger::region_objects`]); 195 to 197, 293, 378, 409, 420,
/// 423, 483, 329, 330, 169 and 243 ([`crate::trigger::display_actions`]); 8,
/// 17, the conversions alone.
///
/// `targets` are the runner's `let` locals `target_a` and `target_b`,
/// the two targets as they were before the `switch`, which the later
/// cases read.
fn run_action(
    game: &mut Game,
    runner: &mut Runner,
    action: Action,
    kind: f64,
    targets: &(target::TargetValue, target::TargetValue),
) -> Result<(), Stop> {
    let Some(case) = case_number(kind) else {
        unknown(game, kind);
        return Ok(());
    };
    match case {
        0 => doors::move_door(game, action),
        1 => doors::set_door_speed(game, action),
        2 => doors::move_region(game, action),
        3 => characters::scale_vehicle_health(game, action),
        4 => characters::set_health_percent(game, action),
        5 => settings::set_gravity(game, action),
        6 => characters::damage_in_region(game, action),
        8 | 17 => switches::convert_targets(game, action, case),
        7 => level_end::complete_level(game, action),
        9 => messages::fail_mission(game, action),
        10 => character_hits::shake_in_region(game, action),
        14 => characters::teleport(game, action),
        15 => gun_moves::move_to_region(game, action),
        18 => doors::center_region(game, action),
        19 => switches::disable_trigger(game, action),
        20 => switches::enable_trigger(game, action),
        21 => switches::stop_trigger(game, action),
        22 => switches::set_trigger_calls(game, action),
        23 => characters::set_health(game, action),
        79 => doors::center_region_on_starter(game, action),
        254 => characters::heal_starter(game, runner, action),
        255 => characters::heal(game, action),
        24 => var_sync::explode_in_region(game, action),
        25 => switches::start_timer(game, action),
        26 => switches::stop_timer(game, action),
        27 => switches::set_timer_delay(game, action),
        28 | 53 => spawn::copy_character(game, action, kind),
        29 => characters::hunt_in_region(game, action),
        30 => region_teleport::move_characters(game, action),
        31 => region_teleport::mirror_characters(game, action),
        32 => characters::set_bot_action(game, action),
        33 => characters::set_team(game, action),
        34 => decors::set_decor_model(game, action),
        35 => pushers::set_push_horizontal(game, action),
        36 => pushers::set_push_vertical(game, action),
        37 => pushers::set_push_stability(game, action),
        38 => pushers::set_push_damage(game, action),
        39 => settings::set_frame_rate(game, action),
        40 => settings::set_casual_mode(game, action),
        41 => messages::talk(game, action),
        42 => messages::say(game, action),
        43 => messages::hint(game, action),
        44 => switches::restart_timer(game, action),
        45 => settings::set_auto_revive(game, action),
        46 => switches::set_timer_calls(game, action),
        47 => level_end::beat_game(game),
        48 => characters::scale_health(game, action),
        51 => settings::set_zoom(game, action),
        52 => character_looks::set_nickname(game, action),
        58 => models::set_character(game, action),
        59 => revive::set_health_and_maximum(game, action),
        61 => characters::scale_speed(game, action),
        62 => guns::set_bullet_count(game, action),
        63 => guns::set_spread(game, action),
        64 => guns::set_power(game, action),
        65 => guns::make_plain(game, action),
        69 => guns::make_rocket(game, action),
        66..=68 => guns::set_shot_kind(game, action, case),
        146 | 147 => variables::set_initiator_name(game, action, case),
        337 => variables::set_side_of(game, targets),
        451 => characters::set_sword_life(game, targets),
        521 => characters::set_mobility_by_variables(game, targets),
        73 => settings::set_projectile_speed(game, action),
        49 => settings::set_no_psi(game, action),
        74 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::WeaponPenetration,
            settings::NumberSource::TargetWrittenBack,
        ),
        209 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::RegenSpeed,
            settings::NumberSource::Target,
        ),
        210 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::RegenSpeed,
            settings::NumberSource::Variable,
        ),
        211 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::RegenDelay,
            settings::NumberSource::Target,
        ),
        212 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::RegenDelay,
            settings::NumberSource::Variable,
        ),
        213 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::FallDamage,
            settings::NumberSource::Target,
        ),
        214 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::FallSensitivity,
            settings::NumberSource::Target,
        ),
        215 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::BoostMult,
            settings::NumberSource::Target,
        ),
        216 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::BoostHighPhysics,
            settings::NumberSource::Target,
        ),
        217 => settings::set_level_number(
            game,
            action,
            settings::LevelNumber::BoostLowPhysics,
            settings::NumberSource::Target,
        ),
        190 | 191 => {
            settings::show_frag_messages(game, case);
            Ok(())
        }
        370 => settings::set_zoom_percent_for(game, targets),
        187 => variables::set_character_field(game, action, variables::CharacterField::Login),
        188 => variables::set_character_field(game, action, variables::CharacterField::Name),
        189 => variables::set_character_field(game, action, variables::CharacterField::Team),
        496 => {
            variables::set_character_field(game, action, variables::CharacterField::HorizontalInput)
        }
        97 => characters::set_hunt(game, action),
        60 => gun_moves::drop_all_guns(game, action, targets, gun_moves::DropSource::Target),
        519 => gun_moves::drop_all_guns(game, action, targets, gun_moves::DropSource::Variable),
        553 => gun_moves::let_go_of_gun(game, targets, gun_moves::HolderSource::Variable),
        411 => gun_moves::let_go_of_gun(game, targets, gun_moves::HolderSource::Target),
        313 => gun_moves::drop_held_gun(game, targets, gun_moves::HolderSource::Target),
        543 => gun_moves::drop_held_gun(game, targets, gun_moves::HolderSource::Variable),
        466 => {
            decor_looks::set_scale_axis_by_variable(game, targets, decor_looks::DecorScale::Across)
        }
        467 => {
            decor_looks::set_scale_axis_by_variable(game, targets, decor_looks::DecorScale::Down)
        }
        375 => characters::set_stability_by_variable(game, targets),
        376 => variables::set_stability_of(game, targets),
        541 => characters::set_jump_scale_by_variables(game, targets, &mut runner.mc),
        148 => variables::set_room_name(game, action),
        291 | 292 => {
            settings::set_freeze_offscreen(game, case);
            Ok(())
        }
        396 => region_moves::move_to_view(game, targets),
        145 => characters::count_in_region(game, action),
        343 => decor_looks::move_to_view_place(game, targets),
        344 => decor_looks::read_rotation(game, targets),
        379 => decor_looks::set_flare_color(game, targets),
        495 => variables::set_character_field(game, action, variables::CharacterField::Firing),
        497 => {
            variables::set_character_field(game, action, variables::CharacterField::VerticalInput)
        }
        480 | 481 => region_moves::move_by_variable(game, targets, case),
        484 => characters::store_gun_in_hand(game, targets),
        347 => models::set_character_by_variables(game, targets, &mut runner.mc),
        159 | 160 => variables::set_user_says(game, action, case),
        403 => filters::set_gun_filter(game, targets),
        537 => models::set_voice_by_variable(game, targets, &mut runner.mc),
        54 | 55 => lamps::switch_lamp(game, action, case),
        392 => water_moves::move_to_region(game, targets),
        312 => characters::set_weapon_in_hand(game, action),
        174 => settings::set_bot_skill(game, action),
        157 | 158 => variables::set_speaker_name(game, action, case),
        286 => {
            level_end::level_done_by_starter(game);
            Ok(())
        }
        479 => {
            settings::set_fall_impact_height(game, targets);
            Ok(())
        }
        464 => revive::revive_by(game, action, targets, revive::ReviveSource::TargetIndex),
        465 => revive::revive_by(game, action, targets, revive::ReviveSource::VariableIndex),
        498 => revive::revive_by(
            game,
            action,
            targets,
            revive::ReviveSource::VariableIndexTargetHealth,
        ),
        177 => variables::set_game_mode(game, action),
        331 => variables::set_match_settings(game, action),
        355 => guns::set_gun_cursor(game, targets, &mut runner.mc),
        377 => guns::set_gun_upgrade(game, targets),
        372 => variable_arrays::slice_variable(game, targets),
        193 => decor_looks::set_sky_color(game, action),
        70 | 279 => region_teleport::move_initiator(game, action, kind),
        71 => character_looks::color_surface_link(game, action),
        72 => characters::scale_speed_in_region(game, action),
        75 => settings::set_bullet_life(game, action),
        76 | 77 => guns::set_for_vehicles(game, action, case),
        78 => gun_moves::set_slot(game, action),
        80 => region_moves::center_on_character(game, action),
        81 => guns::set_shot_trigger(game, action),
        82 => doors::set_shot_trigger(game, action),
        83 => region_moves::move_right(game, action),
        84 => region_moves::move_down(game, action),
        85 | 86 => doors::set_door_sounds(game, action, case),
        87 => region_moves::center_on_aim(game, action),
        88 => models::set_mobility(game, action),
        89 => models::set_armor(game, action),
        90 => character_looks::set_blood_color(game, action),
        91 | 92 => characters::set_walk(game, action, case),
        93 => characters::set_fire(game, action),
        94 => characters::aim_into_region(game, action),
        95 | 96 => sight::skip_by_sight(game, runner, action, kind),
        99 => switches::call_trigger(game, runner, action),
        100 => variables::set_variable(game, action),
        101 => variables::set_variable_once(game, action),
        102 => variables::add_number(game, action),
        103 => variables::multiply_number(game, action),
        104 => variables::add_variable(game, action),
        105 => variables::multiply_variable(game, action),
        106 => variables::set_random(game, action),
        107 => variables::set_random_integer(game, action),
        108 => variables::round_variable(game, action),
        109 => variables::floor_variable(game, action),
        110 => variables::continue_if_greater(game, runner, action),
        111 => variables::continue_if_less(game, runner, action),
        112 => variables::continue_if_equal(game, runner, action),
        113 => variables::continue_if_not_equal(game, runner, action),
        114 => variables::continue_if_greater_than_value(game, runner, action),
        115 => variables::continue_if_less_than_value(game, runner, action),
        116 => variables::continue_if_equal_to_value(game, runner, action),
        117 => variables::continue_if_not_equal_to_value(game, runner, action),
        118 | 119 => variables::set_region_corner(game, action, case),
        120 | 121 => variables::move_region_to_variable(game, action, case),
        122 => variables::set_health_of(game, action),
        123 => variables::skip_unless_text_equals(game, runner, action),
        124 => variables::remainder_number(game, action),
        125 => variables::copy_variable(game, action),
        126 => var_sync::explode_by_variable(game, action),
        127 => variables::remainder_variable(game, action),
        131 => variables::divide_number(game, action),
        132 => variables::divide_variable(game, action),
        137 => variables::set_my_id(game, action),
        130 => guns::set_power_from_variable(game, action),
        141 => character_hits::hurt_part(game, action, character_hits::HitPart::Head),
        142 => character_hits::hurt_part(game, action, character_hits::HitPart::Arms),
        143 => character_hits::hurt_part(game, action, character_hits::HitPart::Body),
        144 => character_hits::hurt_part(game, action, character_hits::HitPart::Legs),
        149 => variable_arrays::find_target(game, action),
        150 => variable_arrays::find_variable(game, action),
        151 => variable_arrays::set_length(game, action),
        152 => variable_values::append_variable(game, action),
        153 => variable_values::subtract_from_one(game, action),
        154 => variables::negate_variable(game, action),
        155 => variables::set_game_speed(game, action),
        156 => variable_values::set_chat_trigger(game, action),
        164 => models::set_head_model(game, action, &mut runner.mc),
        165 => models::set_body_model(game, action, &mut runner.mc),
        166 => models::set_arm_models(game, action, &mut runner.mc),
        167 => models::set_leg_models(game, action, &mut runner.mc),
        168 => models::set_palette(game, action, &mut runner.mc),
        170 => guns::set_speed_multiplier(game, action),
        171 => guns::set_speed_multiplier_from_variable(game, action),
        172 => guns::set_recoil_multiplier(game, action),
        173 => guns::set_recoil_multiplier_from_variable(game, action),
        175 => guns::set_projectile(game, action),
        178 => variable_values::list_held_guns(game, action),
        180 => variables::set_initiator(game, action),
        181 => variables::set_killer(game, action),
        184 | 185 => variables::set_character_name(game, action, case),
        186 => variable_values::set_team_variable(game, action),
        192 => decor_looks::set_sky_frame(game, action),
        259 => region_moves::center_on_character_aim(game, action),
        218 => character_looks::set_knockback(game, action),
        220 => character_looks::set_scale(game, action),
        221 => character_looks::set_scale_from_variable(game, action),
        223..=227 => var_sync::sync_variable(game, action, case),
        231 => decor_looks::set_text(game, action),
        232 => decor_looks::set_color(game, action),
        233 => decor_looks::set_scale(game, action),
        234 => decor_looks::set_scale_from_variable(game, action),
        237 => guns::set_largest_spread(game, action),
        238 => guns::set_added_spread(game, action),
        239 => guns::set_spread_decrease(game, action),
        247 => variable_values::set_horizontal_input(game, action),
        248 => variable_values::set_vertical_input(game, action),
        252 => decor_looks::set_turn_from_variable(game, action),
        253 => decor_looks::set_turn(game, action),
        260 => guns::set_sound(game, action),
        267 => character_looks::set_decor_width(game, action),
        268 => character_looks::set_decor_height(game, action),
        272 => models::set_voice(game, action),
        273 | 274 => models::set_ghost(game, action, case),
        284 => sounds::play_named_sound(game, action),
        287 | 296 => guns::rebuild_gun(game, action, case),
        288 => key_binds::bind_key(game, action, key_binds::KeyEvent::Down),
        289 => key_binds::bind_key(game, action, key_binds::KeyEvent::Up),
        294 => variables::copy_named_variable(game, action),
        295 | 326 => variables::set_replaced_text(game, action, case),
        297 => models::set_jump_scale(game, action),
        298 => decor_looks::set_opacity(game, targets),
        299 => decor_looks::set_opacity_from_variable(game, targets),
        300 => decor_looks::follow_gun(game, action),
        301 => guns::set_projectile_scale(game, action),
        302 => guns::set_projectile_scale_from_variable(game, action),
        303 => guns::set_front_reach(game, action),
        304 => guns::set_back_reach(game, action),
        305 => guns::set_attachment(game, action),
        306 => guns::set_gun_length(game, action),
        318 => models::make_unhittable(game, action, &mut runner.mc),
        319 => models::make_hittable(game, action, &mut runner.mc),
        321 | 322 => models::set_gun_drops(game, action, case, &mut runner.mc),
        323 => region_moves::center_on_gun(game, action),
        324 => guns::set_reload_trigger(game, action),
        342 => variables::set_named_variable(game, targets),
        345 => decor_looks::move_to_region(game, targets),
        348 => variable_values::set_clock(game, targets),
        349 => variable_arrays::split_variable(game, targets),
        350 => variable_arrays::take_element(game, targets),
        351 => var_sync::move_to_region_by_variable(game, targets),
        352 => variable_arrays::push_text(game, targets),
        353 => region_moves::center_on_toe(game, targets),
        354 => variable_arrays::make_array(game, targets),
        356 => {
            models::set_models_by_variables(game, targets, models::ModelParts::Head, &mut runner.mc)
        }
        357 => {
            models::set_models_by_variables(game, targets, models::ModelParts::Body, &mut runner.mc)
        }
        358 => {
            models::set_models_by_variables(game, targets, models::ModelParts::Arms, &mut runner.mc)
        }
        359 => models::set_palette_by_variables(game, targets, &mut runner.mc),
        360 => {
            models::set_models_by_variables(game, targets, models::ModelParts::Legs, &mut runner.mc)
        }
        361 => variables::skip_if_texts_equal(game, runner, targets),
        362 => variables::go_to_trigger_in_variable(game, runner, targets),
        363 => {
            variables::go_to_trigger(runner, targets);
            Ok(())
        }
        364 => variables::skip_if_greater(game, runner, targets),
        365 => variables::skip_if_less(game, runner, targets),
        314 => variable_values::set_dying(game, action),
        315 => variable_values::set_initiator_dying(game, action),
        332 | 333 => variable_values::set_gun_held(game, action, case),
        336 => guns::set_gun_side(game, action),
        470 => guns::set_gun_scale(game, targets, guns::GunScale::Across),
        473 => guns::set_gun_scale(game, targets, guns::GunScale::Down),
        398 => region_moves::set_region_distance(game, targets),
        523 => character_looks::set_blood_color_by_variable(game, targets),
        533 => character_looks::set_scale_by_variables(game, targets),
        507 => characters::set_team_by_variable(game, targets),
        245 => settings::lock_camera(game, action),
        246 => {
            settings::unlock_camera(game);
            Ok(())
        }
        368 => settings::set_zoom_by_variable(game, targets),
        373 => region_moves::set_region_angle(game, targets),
        374 => models::set_stability(game, targets),
        424 => region_moves::center_on_toe_by_variable(game, targets),
        425 => speeds::read_speed(game, targets, speeds::Axis::Horizontal),
        426 => speeds::read_speed(game, targets, speeds::Axis::Vertical),
        427 => speeds::read_speed_by_variable(game, targets, speeds::Axis::Horizontal),
        428 => speeds::read_speed_by_variable(game, targets, speeds::Axis::Vertical),
        429 => speeds::set_speed(
            game,
            targets,
            speeds::Axis::Horizontal,
            speeds::Owner::Target,
        ),
        430 => speeds::set_speed(game, targets, speeds::Axis::Vertical, speeds::Owner::Target),
        431 => speeds::set_speed(
            game,
            targets,
            speeds::Axis::Horizontal,
            speeds::Owner::Variable,
        ),
        432 => speeds::set_speed(
            game,
            targets,
            speeds::Axis::Vertical,
            speeds::Owner::Variable,
        ),
        434 => speeds::read_speed_length(game, targets, speeds::Owner::Target),
        435 => speeds::read_speed_length(game, targets, speeds::Owner::Variable),
        444 | 486 => guns::set_custom_flight(game, targets, case),
        559 => region_teleport::move_by_variable(game, targets),
        240 => {
            level_flags::set_projectile_speed_mult(game, action, level_flags::Projectile::Rocket)
        }
        241 => {
            level_flags::set_projectile_speed_mult(game, action, level_flags::Projectile::Grenade)
        }
        242 => {
            level_flags::set_projectile_speed_mult(game, action, level_flags::Projectile::Plasma)
        }
        250 | 251 => {
            level_flags::set_level_switch(
                game,
                level_flags::LevelSwitch::KineticModule,
                case == 250,
            );
            Ok(())
        }
        261 | 262 => {
            level_flags::set_level_switch(game, level_flags::LevelSwitch::Timeshift, case == 261);
            Ok(())
        }
        338 | 339 => {
            level_flags::set_level_switch(game, level_flags::LevelSwitch::HearDead, case == 339);
            Ok(())
        }
        340 | 341 => {
            level_flags::set_level_switch(
                game,
                level_flags::LevelSwitch::LeaderboardDetails,
                case == 341,
            );
            Ok(())
        }
        441 => {
            level_flags::set_kinetic_through_walls(game, targets);
            Ok(())
        }
        477 => {
            level_flags::set_fall_impact_stability(game, targets);
            Ok(())
        }
        450 => {
            level_flags::set_reflect_distance(game, targets);
            Ok(())
        }
        381 => level_flags::set_max_guns_on_spawn(game, targets),
        285 => {
            level_flags::level_done(game);
            Ok(())
        }
        307 => {
            level_flags::restart_level(game);
            Ok(())
        }
        249 => character_flags::read_fire_key(game, action),
        400 | 401 => character_flags::set_ghost_by_variable(game, targets, case == 400),
        402 => character_flags::move_to_start(game, targets),
        545 | 546 => character_flags::set_character_switch(
            game,
            targets,
            character_flags::CharacterSwitch::Hittable,
            case == 546,
            &mut runner.mc,
        ),
        547 | 548 => character_flags::set_character_switch(
            game,
            targets,
            character_flags::CharacterSwitch::DropsGuns,
            case == 548,
            &mut runner.mc,
        ),
        452 => character_flags::set_sword_life_by_variable(
            game,
            targets,
            character_flags::SwordOwner::VariableKey,
        ),
        554 => character_flags::set_sword_life_by_variable(
            game,
            targets,
            character_flags::SwordOwner::FlooredVariable,
        ),
        325 => character_flags::write_in_variables(game, action),
        275 => character_flags::skip_until_images(
            game,
            runner,
            action,
            character_flags::ImageCount::Finished,
        ),
        276 => character_flags::skip_until_images(
            game,
            runner,
            action,
            character_flags::ImageCount::Ready,
        ),
        366 => character_flags::set_door_speed_by_variable(game, targets),
        367 => character_flags::set_timer_delay_by_variable(game, targets),
        513 => character_values::set_character_number(
            game,
            targets,
            character_values::CharacterNumber::Health,
        ),
        517 => character_values::set_character_number(
            game,
            targets,
            character_values::CharacterNumber::BotAction,
        ),
        522 => character_values::set_character_number(
            game,
            targets,
            character_values::CharacterNumber::Armor,
        ),
        525 => character_values::aim_into_region_randomly(game, targets),
        527 => {
            character_values::hurt_part_by_variables(game, targets, character_hits::HitPart::Head)
        }
        528 => {
            character_values::hurt_part_by_variables(game, targets, character_hits::HitPart::Arms)
        }
        529 => {
            character_values::hurt_part_by_variables(game, targets, character_hits::HitPart::Body)
        }
        530 => {
            character_values::hurt_part_by_variables(game, targets, character_hits::HitPart::Legs)
        }
        535 => character_values::set_antigravity(
            game,
            targets,
            character_values::Antigravity::Strength,
            &mut runner.mc,
        ),
        536 => character_values::set_antigravity(
            game,
            targets,
            character_values::Antigravity::Radius,
            &mut runner.mc,
        ),
        500 => settings::set_frame_rate_by_variable(game, targets),
        282 => status_effects::clear_starter_effects(game),
        538 => status_effects::add_damage_over_time(game, targets),
        539 => status_effects::clear_effects(game, targets),
        346 => character_looks::show_label(game, targets),
        408 => filters::set_decor_filter(game, targets),
        410 => guns::read_held_model(game, targets),
        334 => guns::read_gun_readiness(game, action, guns::GunReadiness::Frames),
        335 => guns::read_gun_readiness(game, action, guns::GunReadiness::Ready),
        395 => water_moves::set_water_damage(game, targets),
        416 => region_moves::center_on_character_point(
            game,
            targets,
            region_moves::CharacterPoint::Place,
        ),
        417 => region_moves::center_on_character_point(
            game,
            targets,
            region_moves::CharacterPoint::Target,
        ),
        176 => guns::set_projectile_from_variable(game, action),
        555 => guns::read_held_model_by_variable(game, targets),
        270 => character_values::set_antigravity_from_targets(
            game,
            action,
            character_values::Antigravity::Strength,
        ),
        271 => character_values::set_antigravity_from_targets(
            game,
            action,
            character_values::Antigravity::Radius,
        ),
        520 => characters::scale_speed_by_variables(game, targets),
        98 => doors::center_region_on_door(game, action),
        11 => characters::kill_in_region(game, action),
        512 => characters::kill_in_region_by_variable(game, targets),
        505 => characters::set_team_from_variable(game, targets),
        256 => characters::heal_by_variable_value(game, action),
        257 => decor_looks::turn_by_variable(game, action),
        222 => settings::set_zoom_for(game, action),
        485 => characters::hold_gun_of_weapon(game, targets, characters::HOLD_GUN_LINES),
        551 => characters::hold_gun_of_weapon_by_variable(game, targets),
        57 => characters::bounce_in_region(game, action),
        269 => Ok(()),
        511 => characters::set_health_percent_by_variables(game, targets),
        487 => projectile_regions::change_projectiles_in_region(
            game,
            targets,
            projectile_regions::ProjectileChange::Stop,
            (
                Site::StopProjectilesInRegion1,
                Site::StopProjectilesInRegion2,
            ),
        ),
        488 => projectile_regions::change_projectiles_in_region(
            game,
            targets,
            projectile_regions::ProjectileChange::Move,
            (
                Site::MoveProjectilesInRegion1,
                Site::MoveProjectilesInRegion2,
            ),
        ),
        491 => projectile_regions::change_projectiles_in_region(
            game,
            targets,
            projectile_regions::ProjectileChange::Speed,
            (
                Site::SpeedProjectilesInRegion1,
                Site::SpeedProjectilesInRegion2,
            ),
        ),
        492 | 493 => projectile_regions::skip_by_projectiles(game, runner, (action, kind), targets),
        406 | 407 => projectile_regions::regions_see_each_other(Site::RegionsSeeEachOther),
        12 => region_actions::destroy_vehicles_in_region(game, action),
        56 => region_actions::turn_back_in_region(game, action),
        16 => region_actions::move_barrel_to_region(game, action),
        283 => region_actions::flow_in_region(game, action),
        316 => characters::read_killer_dying(game, action),
        317 => characters::set_starter_team(game, action),
        258 => decor_looks::turn_by_radians(game, action),
        290 => models::set_palette_floored(game, action),
        506 => characters::set_team_from_variables(game, targets),
        531 => variable_values::list_held_guns_by_variable(game, targets),
        482 => spawn_texts::show_text_over(
            game,
            targets,
            spawn_texts::TextTarget::Target,
            Site::ShowTextOver1,
        ),
        550 => spawn_texts::show_text_over(
            game,
            targets,
            spawn_texts::TextTarget::Variable,
            Site::ShowTextOver2,
        ),
        558 => region_teleport::move_shown_by_variable(game, targets),
        458 => barrel_actions::set_own_no_psi(
            game,
            targets,
            barrel_actions::CharacterSource::Target,
            (Site::SetOwnNoPsi1, Site::SetOwnNoPsi2),
        ),
        459 | 549 => barrel_actions::set_own_no_psi(
            game,
            targets,
            barrel_actions::CharacterSource::Variable,
            (Site::SetOwnNoPsi3, Site::SetOwnNoPsi4),
        ),
        460 => barrel_actions::set_barrel_health(
            game,
            targets,
            (Site::SetBarrelHealth1, Site::SetBarrelHealth2),
        ),
        462 => decor_looks::move_to_barrel(game, targets),
        502 => labels::set_trigger_flag(
            game,
            targets,
            labels::FlagSource::Variable,
            Site::SetTriggerFlag1,
        ),
        503 => labels::set_trigger_flag(
            game,
            targets,
            labels::FlagSource::Target,
            Site::SetTriggerFlag2,
        ),
        504 => labels::set_trigger_flag(
            game,
            targets,
            labels::FlagSource::Variable,
            Site::SetTriggerFlag3,
        ),
        455 => labels::set_chat_name(
            game,
            targets,
            labels::NameOwner::Character,
            Site::SetChatName1,
        ),
        476 => labels::set_chat_name(
            game,
            targets,
            labels::NameOwner::Vehicle,
            Site::SetChatName2,
        ),
        456 => labels::set_label_text(game, targets, Site::SetLabelText),
        518 => labels::set_chat_name_by_variables(
            game,
            targets,
            (Site::SetChatNameByVariables1, Site::SetChatNameByVariables2),
        ),
        438 => labels::show_vehicle(game, targets, Site::ShowVehicle),
        439 => labels::set_destroyed_trigger(game, targets, Site::SetDestroyedTrigger),
        440 => labels::start_region(
            game,
            runner,
            targets,
            labels::StarterSource::Target,
            Site::StartRegion1,
        ),
        499 => labels::start_region(
            game,
            runner,
            targets,
            labels::StarterSource::Variable,
            Site::StartRegion2,
        ),
        526 => characters::set_hunt_by_variables(game, targets),
        534 => characters::heal_by_variables(game, targets),
        399 => variable_arrays::split_by_variable(game, targets),
        405 => variable_arrays::join_variable(game, targets),
        446 => character_looks::set_gui_alpha(game, targets, character_looks::GuiSource::Targets),
        447 => character_looks::set_gui_alpha(
            game,
            targets,
            character_looks::GuiSource::VariableOpacity,
        ),
        448 => character_looks::set_gui_alpha(
            game,
            targets,
            character_looks::GuiSource::VariableCharacter,
        ),
        449 => character_looks::set_gui_alpha(game, targets, character_looks::GuiSource::Variables),
        478 => decor_looks::set_blend_mode(game, targets),
        382 => sprites::draw_line(game, targets),
        383 => sprites::make_sprite(game, targets),
        384 => sprites::pick_sprite(game, targets),
        385 => sprites::begin_fill(game, targets),
        386 => sprites::call_sprite(game, targets, sprites::SpriteCall::EndFill),
        387 => sprites::draw_circle(game, targets),
        388 => sprites::call_sprite(game, targets, sprites::SpriteCall::Clear),
        389 => sprites::set_stroke(game, targets),
        390 => sprites::draw_to_region(game, targets, sprites::Pen::Move),
        391 => sprites::draw_to_region(game, targets, sprites::Pen::Line),
        443 => sprites::call_missing_style(game, targets),
        418 => sprites::draw_rectangle(game, targets),
        413 => sprites::set_sprite_property(game, targets, sprites::SpriteProperty::Horizontal),
        414 => sprites::set_sprite_property(game, targets, sprites::SpriteProperty::Vertical),
        415 => sprites::set_sprite_property(game, targets, sprites::SpriteProperty::Rotation),
        419 => sprites::set_sprite_property(game, targets, sprites::SpriteProperty::Scale),
        433 => sprites::set_sprite_property(game, targets, sprites::SpriteProperty::Opacity),
        194 => game_values::set_respawn_speed(game, action),
        207 | 208 => {
            game_values::set_anonymous(game, case);
            Ok(())
        }
        228 => game_values::set_connect_trigger(game, action),
        468 => {
            game_values::set_limb_breaking(game, targets);
            Ok(())
        }
        454 => game_values::read_timer_ticks(game, targets),
        544 => game_values::read_character_state(game, targets, game_values::CharacterState::Dying),
        552 => game_values::read_character_state(game, targets, game_values::CharacterState::Gun),
        471 => guns::read_gun_look(game, targets, guns::GunLook::Rotation),
        472 => guns::read_gun_look(game, targets, guns::GunLook::ScaleAcross),
        474 => guns::read_gun_look(game, targets, guns::GunLook::ScaleDown),
        509 => guns::read_gun_length(game, targets),
        133 => variable_math::power_by_variable(game, action),
        134 => variable_math::power_by_number(game, action),
        135 => variable_math::set_wave(game, action, variable_math::Wave::Sine),
        136 => variable_math::set_wave(game, action, variable_math::Wave::Cosine),
        204 => variable_math::set_wave(game, action, variable_math::Wave::ArcSine),
        205 => variable_math::set_wave(game, action, variable_math::Wave::ArcCosine),
        206 => variable_math::angle_of_variables(game, action),
        327 => variable_math::random_by_variable(game, action),
        328 => variable_math::random_integer_by_variable(game, action),
        138 => variable_reads::set_in_match(game, action),
        140 => variable_reads::set_light_physics(game, action),
        182 | 183 => variable_reads::set_killer_name(game, action, case),
        235 => variable_reads::set_projectile_power(game, action),
        236 => variable_reads::subtract_projectile_power(game, action),
        263 => variable_reads::read_energy(game, action),
        264 => variable_reads::set_energy(game, action),
        265 => variable_reads::set_energy_max(game, action),
        266 => variable_reads::read_bot_skill(game, action),
        277 => variable_reads::read_images_ready(game, action),
        278 => variable_reads::read_images_requested(game, action),
        369 => variable_reads::read_zoom_percent(game, targets),
        397 => variable_reads::read_fire_held(game, targets),
        436 => variable_reads::read_map_id(game, targets),
        161 => {
            carried::forget_carried(game);
            Ok(())
        }
        162 => carried::carry_value(game, action),
        163 => carried::take_carried_value(game, action),
        230 => carried::skip_unless_carried_from(game, runner, action),
        128 => guns::set_bullet_count_from_variable(game, action),
        129 => guns::set_spread_from_variable(game, action),
        219 => guns::set_knockback_from_variable(game, action),
        139 => variables::set_spectating(game, action),
        308 => {
            level_end::hide_darkness(game);
            Ok(())
        }
        309 => {
            level_end::leave_level(game, level_end::Leaver::Anyone);
            Ok(())
        }
        310 => {
            level_end::leave_level(game, level_end::Leaver::Starter);
            Ok(())
        }
        311 => {
            level_end::leave_level(game, level_end::Leaver::Killer);
            Ok(())
        }
        453 => {
            settings::set_global_collision(game, targets);
            Ok(())
        }
        198 => speech::make_voice(game, action),
        199 => speech::set_voice_part(game, action, speech::VOLUME, Site::SetVoiceVolume),
        200 => speech::set_voice_part(game, action, speech::PITCH, Site::SetVoicePitch),
        244 => speech::set_voice_part(game, action, speech::RATE, Site::SetVoiceRate),
        201 => speech::set_voice_name(game, action),
        202 => speech::speak_text(game, action),
        203 => speech::speak_variable(game, action),
        393 => dates::set_time_now(game, targets),
        394 => dates::set_date_time(game, targets),
        380 => match_values::set_spawn_slots(game, targets),
        508 => match_values::list_named_players(game, targets),
        469 => gun_turns::set_gun_rotation(game, targets),
        280 => hunted::read_danger(game, action),
        281 => hunted::add_starter_damage_over_time(game, action),
        50 => level_end::load_next_map(game, action),
        229 => songs::play_song(game, action),
        422 => character_chat::say_as_character(game, targets),
        463 => page_values::read_chat_input(game, targets),
        510 => page_values::read_frame_count(game, targets),
        13 => seats::drive_vehicle(game, action),
        320 => seats::become_character(game, action),
        516 => character_variables::hunt_in_region_by_variable(game, targets),
        540 => character_variables::flow_by_variable(game, targets),
        542 => character_variables::hold_gun_by_variable(game, targets),
        371 => placements::place_randomly(game, targets),
        556 => placements::place_randomly_by_variable(game, targets),
        557 => mirror_teleport::mirror_by_variable(game, targets),
        404 => character_copies::copy_traits(game, targets),
        514 | 515 => character_copies::copy_at_random(game, action, targets),
        179 => gun_lists::make_guns_at(game, action),
        532 => gun_lists::make_guns_by_variable(game, targets),
        494 => gun_lists::copy_gun_to_region(game, targets, &mut runner.mc),
        461 => region_objects::copy_barrel_to_region(game, targets, &mut runner.mc),
        437 => region_objects::move_to_vehicle(game, targets),
        195 => display_actions::tint_sky(game, action, display_actions::SkyChannel::Red),
        196 => display_actions::tint_sky(game, action, display_actions::SkyChannel::Green),
        197 => display_actions::tint_sky(game, action, display_actions::SkyChannel::Blue),
        293 => display_actions::mask_decor(game, action),
        378 => display_actions::tint_gun(game, targets),
        409 => display_actions::tint_water(),
        420 => display_actions::call_missing_mask(targets),
        423 => display_actions::fill_from_decor_image(),
        483 => {
            display_actions::switch_ambience(game, targets);
            Ok(())
        }
        329 => display_actions::fade_hud(game, action),
        330 => display_actions::fade_hud_by_variables(game, action),
        169 => display_actions::request_map_url(game, action),
        243 => display_actions::screenshot_region(game, action),
        _ => untranslated(game, case, kind),
    }
}

/// The case label a type matches, `None` where no label of the `switch`
/// (0 to 559) equals it.
fn case_number(kind: f64) -> Option<u32> {
    let whole = crate::atom::slot(kind)?;
    let number = u32::try_from(whole).ok()?;
    if number > LAST_CASE {
        return None;
    }
    Some(number)
}

/// The highest case label of the `switch`.
const LAST_CASE: u32 = 559;

/// A case not translated stops at its first line; a label no case has
/// runs the `default`.
fn untranslated(game: &mut Game, case: u32, kind: f64) -> Result<(), Stop> {
    if let Some(site) = case_first_line(case) {
        return Err(Stop::Untranslated(site));
    }
    unknown(game, kind);
    Ok(())
}

/// The `default`: trace the type the first time it is seen.
fn unknown(game: &mut Game, kind: f64) {
    let is_known = game
        .state
        .unknown_trigger_actions
        .iter()
        .any(|seen| seen.to_bits() == kind.to_bits() || (seen.is_nan() && kind.is_nan()));
    if !is_known {
        game.state.unknown_trigger_actions.push(kind);
        game.events
            .push(Event::Trigger(TriggerEvent::UnknownAction(kind)));
    }
}

/// `may_set_health`: whether triggers may set a character's health;
/// not in a match whose details hold a `force_player_health` that is not
/// `null` (`undefined`, a key the details lack, forces it too).
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn may_set_health(state: &State) -> bool {
    if state.mp_mode {
        if let Some(details) = &state.multiplayer.match_details {
            if *details.get(FORCE_PLAYER_HEALTH) != SkinValue::Null {
                return false;
            }
        }
    }
    true
}

/// The key of the match details that forces the players' health.
const FORCE_PLAYER_HEALTH: &str = "force_player_health";
