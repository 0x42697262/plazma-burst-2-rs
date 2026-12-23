//! The per-player update `PlayerLogic`, translated in source order.
//!
//! The loop body is split into private functions, one per contiguous
//! block of the original, each citing its line range. Locals the original
//! declares with `var` anywhere in the function live in [`Frame`], because
//! they keep their values from one player to the next. Every line of the
//! function is translated; the trigger runner it calls is
//! [`crate::trigger::exec_trigger`].
use crate::alert::{alerted, make_happy};
use crate::antigravity::Separation;
use crate::appearance::update_appearance;
use crate::atom::{World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::bone::{NetworkPull, turn_mp_bone2, verift_mp};
use crate::bot_control::control_bot;
use crate::contact::{Events, Player, Sound, State, js_min};
use crate::death::update_death;
use crate::fire::update_fire;
use crate::gun_drop::prepare_shot;
use crate::health_effects::update_health_effects;
use crate::limb_pose::update_limb_poses;
use crate::map_load::level::{ClipRef, Level};
use crate::motion::update_motion;
use crate::physics::{dist2_d, get_lite_phys, math_abs, vector_dist2_d};
use crate::region::{Region, Trigger, UseTarget};
use crate::script_value::{ScriptValue, read, write};
use crate::spawn::spawn_player_immediately;
use crate::stability::update_stability;
use crate::standing::update_standing;
use crate::surroundings::update_surroundings;
use crate::trace::{ThinRectangles, trace_line_f_nopushers};
use crate::water::update_water_and_aim;
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_cos, js_sin, js_sqrt};

/// Match state in which dead players are not corrected.
///
/// Original: `$ММ.$оорoсH`, game/scripts/libs/flash.js:42–42
const MATCH_STATE_ONE: f64 = 1.0;

/// Match state while the match runs.
///
/// Original: `$ММ.$ОeрoT`, game/scripts/libs/flash.js:41–41
const MATCH_STATE_ZERO: f64 = 0.0;

/// Match state in which the local player's movement keys are ignored.
///
/// Original: `$ММ.$ОоcОMH`, game/scripts/libs/flash.js:43–43
const MATCH_STATE_TWO: f64 = 2.0;

/// A draw above this starts the hunt scan in a tick without fire.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33902–33902
const HUNT_SCAN_CHANCE: f64 = 0.97;

/// Distance from the aim point within which an enemy becomes the hunt.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33908–33908
const HUNT_RANGE: f64 = 150.0;

/// Distance from the aim point beyond which the hunt is dropped.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33935–33935
const HUNT_LOST_RANGE: f64 = 250.0;

/// Checkpoint number `verift_mp` receives before the network correction.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33369–33376
const CHECKPOINT_BEFORE: f64 = -7.0;

/// Checkpoint number `verift_mp` receives after the network correction.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33707–33714
const CHECKPOINT_AFTER: f64 = -6.0;

/// Checkpoint number `verift_mp` receives after the death block.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35417–35424
const CHECKPOINT_AFTER_DEATH: f64 = -4.0;

/// Checkpoint number `verift_mp` receives after the controls.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:34996–35003
const CHECKPOINT_CONTROLLED: f64 = -5.0;

/// Locals of `PlayerLogic` that are hoisted to the whole function. A
/// local not yet assigned is `undefined` in the original. Each field is
/// written before every read on every path, so the starting NaN is never
/// observed; the evidence is on each field. The globals the function
/// writes (`u`, `v`, `xx`, `xx2`, `u2`, `v2`, declared at frame2.js:4725)
/// live in [`State`].
#[derive(Debug, Clone, PartialEq)]
struct Frame {
    /// Loop variable `i` (frame2.js:33271), set to 0 before the loop.
    player_index: f64,
    /// Body minus toe of the network position, horizontal; `var` at
    /// frame2.js:33398, read at 33400 and 33408 in the same block.
    network_span_horizontal: f64,
    /// Body minus toe of the network position, vertical; `var` at 33399,
    /// read in the same block.
    network_span_vertical: f64,
    /// Squared length of the network span, then its length; `var` at
    /// 33400, read in the same block.
    network_span_length: f64,
    /// The locals `cx` and `cy`: the center of rotation of `rotate` here,
    /// and the scratch values of the other blocks.
    center: Center,
    /// Angle between the character and its network span; `var` at 33408,
    /// read in the same block and by `rotate` called from it.
    turn: f64,
    /// Toe correction is short or its path is clear; `var` at 33528, read
    /// at 33531.
    is_toe_path_clear: bool,
    /// Body correction is short or its path is clear; `var` at 33529, read
    /// at 33532.
    is_body_path_clear: bool,
    /// Share of the network correction applied per tick; `var` at 33539,
    /// read below it in the same block.
    correction_share: f64,
    /// Correction length above which atoms are pulled, not slowed; `var`
    /// at 33543, read below it in the same block.
    correction_distance: f64,
    /// The local `e`, the loop variable of the effects loop (`var` at
    /// frame2.js:36904): `undefined` until a player reaches that loop,
    /// then a number. Read by [`start_target`].
    effect_index: ScriptValue,
    /// The local `$АеpOМТ`, the bot's fire button before its control
    /// cleared it; `var` at 33958 and read at 34986 in the same block.
    was_firing: bool,
    /// The local `$0с0Мlс`, Flash `water_friction`: `true` (`var` at
    /// frame2.js:36301), or the friction of the water the toe is in
    /// (36311), read at 36937 and 37312 by the same player. Set before
    /// those reads on every path that reaches them.
    water_friction: ScriptValue,
    /// The locals `dx`, `dy` and `$cТеМM` of the antigravity field (`var`
    /// at frame2.js:37664–37666 and 37700–37702), written before every
    /// read in the same pass.
    separation: Separation,
}

impl Frame {
    fn new() -> Self {
        Self {
            player_index: f64::NAN,
            network_span_horizontal: f64::NAN,
            network_span_vertical: f64::NAN,
            network_span_length: f64::NAN,
            center: Center::default(),
            turn: f64::NAN,
            is_toe_path_clear: false,
            is_body_path_clear: false,
            correction_share: f64::NAN,
            correction_distance: f64::NAN,
            effect_index: ScriptValue::Undefined,
            was_firing: false,
            water_friction: ScriptValue::Undefined,
            separation: Separation::default(),
        }
    }
}

/// The function's own `var cx, cy` (frame2.js:33405–33406), one pair for
/// every block of `PlayerLogic` and its closure `rotate` (33423–33436):
/// they hide the globals [`State::cx`] and [`State::cy`] there, which the
/// callees, such as `Collision`, use. `undefined` when the call starts;
/// each block writes them before it reads them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Center {
    /// `cx`.
    pub horizontal: ScriptValue,
    /// `cy`.
    pub vertical: ScriptValue,
}

fn player(world: &World, player_index: f64) -> Option<&Player> {
    world.mens.get(slot(player_index)?)
}

fn player_mut(world: &mut World, player_index: f64) -> Option<&mut Player> {
    world.mens.get_mut(slot(player_index)?)
}

fn atom_mut(list: &mut [f64], atom: f64) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// Update every player in slot order. `None` where the original would
/// throw on a missing object. `date_now` is the value of `getTimer()`,
/// which is `Date.now()` (flash.js:3625); `tick_time` is the function's
/// argument `$оIeHeТ`, the `Date.now()` its caller took at the start of
/// the frame (frame2.js:38302) and passes on (38489), which only the
/// character redraw reads (37495). `None` also where the trigger runner
/// [`crate::trigger::exec_trigger`], run from a region (frame2.js:33818),
/// a death (35405) or a gun's `onshot` (35540), stops.
///
/// Original: `$0Мpеol`, game/scripts/frame2.js:33269–37846
/// Flash: `PlayerLogic`, `flash/pb2_re34_fla/MainTimeline.as:29656`
pub fn player_logic(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    tick_time: f64,
) -> Option<()> {
    let date_now = clock();
    let mut frame = Frame::new();
    frame.player_index = 0.0;
    while frame.player_index < state.playerstotal {
        if player(world, frame.player_index)?.io {
            update_player(
                state,
                world,
                level,
                events,
                clock,
                &mut frame,
                (date_now, tick_time),
            )?;
        }
        frame.player_index += 1.0;
    }
    Some(())
}

/// Loop body for a player whose slot is in use.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33275–37845
fn update_player(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    frame: &mut Frame,
    clocks: (f64, f64),
) -> Option<()> {
    regenerate(state, world, events, frame)?;
    if is_in_view(state, world, frame)? {
        update_visible_player(state, world, level, events, clock, frame, clocks)
    } else {
        hide_player(world, frame)
    }
}

/// Choose the tick speed and regenerate health.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33276–33324
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::if_not_else,
    clippy::unnecessary_semicolon,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn regenerate(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame: &Frame,
) -> Option<()> {
    let index = frame.player_index;
    if index == state.mp_myid {
        state.thispulspeed = state.gspeed2;
    } else {
        state.thispulspeed = state.gspeed;
    }
    let is_same_team = player(world, index)?.team == player(world, state.mp_myid)?.team;
    if is_same_team || state.pro_bots || player(world, index)?.isplayer {
        if !player(world, index)?.dying {
            if !player(world, index)?.dead {
                if player(world, index)?.hea > 0.0 {
                    let delay = state.global_regen_delay;
                    let speed = state.thispulspeed;
                    let character = player_mut(world, index)?;
                    if character.regentim * speed < 180.0 * delay {
                        character.regentim += 1.0;
                    }
                    if character.regentim * speed > 30.0 * delay {
                        if character.hea < character.hmax {
                            if !state.arcade_game_mode {
                                if character.regentim * speed > 60.0 * delay {
                                    regain(state, world, events, index, 1.0)?;
                                }
                            } else {
                                if character.regentim * speed < 60.0 * delay {
                                    regain(state, world, events, index, 1.0)?;
                                } else if character.regentim * speed < 90.0 * delay {
                                    regain(state, world, events, index, 2.0)?;
                                } else {
                                    regain(state, world, events, index, 4.0)?;
                                };
                            };
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// One regeneration step of `steps` times the regeneration speed, as each
/// branch of frame2.js:33296–33320 writes it.
fn regain(
    state: &State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    steps: f64,
) -> Option<()> {
    let character = player_mut(world, index)?;
    character.hea = js_min(
        character.hea + steps * state.global_regen_speed,
        character.hmax,
    );
    if state.mp_mode && character.isplayer {
        events.include_regen_in_hp_limit(index, steps * state.global_regen_speed);
    }
    Some(())
}

fn is_atom_in_view(state: &State, world: &World, atom: f64) -> Option<bool> {
    Some(
        element(&world.atoms.ax, atom)? > state.render_min_x
            && element(&world.atoms.ax, atom)? < state.render_max_x
            && element(&world.atoms.ay, atom)? > state.render_min_y
            && element(&world.atoms.ay, atom)? < state.render_max_y,
    )
}

/// The view test: a body or toe atom on screen, the character position on
/// screen, a player, a hunter, a bot told to act, or a driver of an active
/// vehicle. Short-circuits as the original does.
///
/// Original: condition in `$0Мpеol`, game/scripts/frame2.js:33327–33350
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and its separate brk_body test"
)]
fn is_in_view(state: &State, world: &World, frame: &Frame) -> Option<bool> {
    let character = player(world, frame.player_index)?;
    if character.brk_body {
        if is_atom_in_view(state, world, character.b_body)?
            || is_atom_in_view(state, world, character.b_toe)?
        {
            return Some(true);
        }
    }
    if !character.brk_body && is_atom_in_view(state, world, character.b_body)? {
        return Some(true);
    }
    let is_position_in_view = character.position_horizontal > state.render_min_x
        && character.position_horizontal < state.render_max_x
        && character.position_vertical > state.render_min_y
        && character.position_vertical < state.render_max_y;
    if is_position_in_view || character.isplayer || character.hunt != -1.0 {
        return Some(true);
    }
    if !character.isplayer && character.botaction == 1.0 {
        return Some(true);
    }
    Some(
        character.incar != -1.0
            && read(
                &world.atoms.aactive,
                character.incar + state.owner_base_vehicles,
            )
            .is_truthy(),
    )
}

/// The player is out of view: mark it inactive and hide it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37836–37844
fn hide_player(world: &mut World, frame: &Frame) -> Option<()> {
    write(
        &mut world.atoms.aactive,
        frame.player_index,
        ScriptValue::Boolean(false),
    )?;
    let character = player_mut(world, frame.player_index)?;
    if character.visible {
        character.visible = false;
        character.notseen = true;
    }
    Some(())
}

/// Visible branch: activation, network correction, regions and
/// controls, death, fire, surroundings, the living branch and the
/// appearance. `clocks` holds `getTimer()` and `PlayerLogic`'s argument.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33352–37835
#[expect(clippy::float_cmp, reason = "Keep the original exact comparisons")]
fn update_visible_player(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    frame: &mut Frame,
    clocks: (f64, f64),
) -> Option<()> {
    let (date_now, tick_time) = clocks;
    activate(state, world, events, frame)?;
    if state.mp_gamestate != MATCH_STATE_ONE || !player(world, frame.player_index)?.dead {
        correct_network_position(state, world, events, frame)?;
    }
    if state.mp_mode {
        verify_atoms(state, world, CHECKPOINT_AFTER)?;
    }
    if character(state, world)?.hea > 0.0 {
        use_regions(state, world, level, events, clock, frame)?;
        if frame.player_index == state.mp_myid && !state.mp_half_bot {
            if !state.mp_spectator {
                control_local_player(state, world, events)?;
            }
        } else {
            control_bot(
                state,
                world,
                events,
                frame.player_index,
                &mut frame.was_firing,
                &mut frame.center,
            )?;
        }
    }
    if state.mp_mode {
        verify_atoms(state, world, CHECKPOINT_CONTROLLED)?;
    }
    update_death(
        state,
        world,
        level,
        events,
        clock,
        frame.player_index,
        date_now,
    )?;
    if state.mp_mode {
        verify_atoms(state, world, CHECKPOINT_AFTER_DEATH)?;
    }
    if prepare_shot(state, world, events, frame.player_index, date_now)? {
        update_fire(
            state,
            world,
            level,
            events,
            clock,
            frame.player_index,
            date_now,
        )?;
    }
    update_surroundings(
        state,
        world,
        events,
        frame.player_index,
        date_now,
        &mut frame.center,
    )?;
    if character(state, world)?.hea > 0.0 {
        update_living_player(state, world, events, frame, date_now)?;
    }
    update_appearance(
        state,
        world,
        events,
        frame.player_index,
        tick_time,
        &mut frame.separation,
    )
}

/// The branch of a living character, `if(mc.hea>0)`: its blocks run in
/// source order.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36010–37484
fn update_living_player(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame: &mut Frame,
    date_now: f64,
) -> Option<()> {
    update_motion(state, world, events, date_now, &mut frame.center)?;
    update_water_and_aim(
        state,
        world,
        events,
        frame.player_index,
        date_now,
        &mut frame.water_friction,
    )?;
    update_standing(state, world, events, frame.player_index, &mut frame.center)?;
    update_health_effects(
        state,
        world,
        events,
        frame.player_index,
        date_now,
        frame.water_friction,
        &mut frame.effect_index,
    )?;
    update_limb_poses(
        state,
        world,
        events,
        frame.player_index,
        frame.water_friction,
        &mut frame.center,
    )?;
    update_stability(state, world, frame.player_index)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Movement keys, the aim point, the fire button and the hunted enemy of
/// the local player.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33849–33945
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn control_local_player(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let is_playing = state.mp_gamestate != MATCH_STATE_TWO;
    let mover = world.mens.get_mut(state.mc.character()?)?;
    if is_playing {
        if state.key_left {
            mover.act_movex = -1.0;
        } else if state.key_right {
            mover.act_movex = 1.0;
        } else {
            mover.act_movex = 0.0;
        }
        if state.key_up {
            mover.act_movey = -1.0;
        } else {
            if state.key_down {
                mover.act_movey = 1.0;
            } else {
                mover.act_movey = 0.0;
            }
        }
    } else {
        mover.act_movex = 0.0;
        mover.act_movey = 0.0;
    }
    mover.tarx = (state.mouse_x - state.game_horizontal) / state.game_scale;
    mover.tary = (state.mouse_y - state.game_vertical) / state.game_scale;
    if state.is_fire_held && state.mp_gamestate == MATCH_STATE_ZERO {
        if !mover.act_fire {
            if !state.mp_favor_the_shooter {
                events.announce_shot(state.mp_myid, mover.tarx, mover.tary);
            }
        }
        mover.act_fire = true;
    } else {
        mover.act_fire = false;
    }
    let is_scan_due = mover.act_fire || state.mp_mode || state.random()? > HUNT_SCAN_CHANCE;
    if is_scan_due {
        find_hunted_enemy(state, world, events)?;
    }
    keep_hunted_enemy(state, world, events)
}

/// Hunt the first living, active enemy within 150 units of the aim point,
/// alerting the character when the target changes. The global `i2` is
/// the loop variable; a find sets it to `playerstotal`, which ends the
/// loop after its increment.
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:33903–33917
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn find_hunted_enemy(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    state.i2 = 0.0;
    while state.i2 < state.playerstotal {
        let other = player(world, state.i2)?;
        let mover = character(state, world)?;
        if other.io {
            if other.team != mover.team {
                if !other.dead {
                    if read(&world.atoms.aactive, state.i2).is_truthy() {
                        let distance = dist2_d(
                            mover.tarx,
                            mover.tary,
                            other.position_horizontal,
                            other.position_vertical,
                        );
                        if distance < HUNT_RANGE {
                            if mover.hunt != state.i2 {
                                let index = state.mc.character()?;
                                character_mut(state, world)?.hunt = -1.0;
                                alerted(state, world, events, index)?;
                                character_mut(state, world)?.hunt = state.i2;
                            }
                            state.i2 = state.playerstotal;
                        }
                    }
                }
            }
        }
        state.i2 += 1.0;
    }
    Some(())
}

/// Drop the hunted enemy once it is dead, with a happy line, or farther
/// than 250 units from the aim point; report a hunted index out of range.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33921–33945
#[expect(clippy::float_cmp, reason = "The original compares the index exactly")]
fn keep_hunted_enemy(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let hunt = character(state, world)?.hunt;
    if hunt != -1.0 {
        if hunt >= 0.0 && hunt < state.playerstotal {
            let hunted = player(world, hunt)?;
            if hunted.io {
                if hunted.dead {
                    let index = state.mc.character()?;
                    make_happy(state, world, events, index)?;
                    character_mut(state, world)?.hunt = -1.0;
                } else {
                    let mover = character(state, world)?;
                    let hunted = player(world, mover.hunt)?;
                    let distance = dist2_d(
                        mover.tarx,
                        mover.tary,
                        hunted.position_horizontal,
                        hunted.position_vertical,
                    );
                    if distance > HUNT_LOST_RANGE {
                        character_mut(state, world)?.hunt = -1.0;
                    }
                }
            }
        } else {
            events.hunt_out_of_range(hunt);
        }
    }
    Some(())
}

/// The character the global `mc` names; [`activate`] set it to this
/// player at frame2.js:33357.
fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn region(world: &World, index: f64) -> Option<&Region> {
    world.regions.get(slot(index)?)
}

/// `triggers[use_target]`, `None` where the original reads a property of
/// `undefined` or `null` and throws.
fn trigger<'world>(world: &'world World, target: &UseTarget) -> Option<&'world Trigger> {
    world.triggers.get(target.slot()?)?.as_ref()
}

/// The character stands inside the region, feet 41 units above `y`.
///
/// Original: tests in `$0Мpеol`, game/scripts/frame2.js:33722–33725 and
/// 33759–33762
fn is_inside(character: &Player, region: &Region) -> bool {
    character.position_horizontal > region.position_horizontal
        && character.position_horizontal < region.position_horizontal + region.width
        && character.position_vertical - 41.0 > region.position_vertical
        && character.position_vertical - 41.0 < region.position_vertical + region.height
}

/// Use every region the living character stands in, in slot order, with
/// the global `i2` as the loop variable.
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:33720–33839
fn use_regions(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    frame: &Frame,
) -> Option<()> {
    state.i2 = 0.0;
    while state.i2 < state.regionstotal {
        let place = region(world, state.i2)?;
        let mover = character(state, world)?;
        if place.use_on != 0.0 && is_inside(mover, place) && is_region_used(state, world, frame)? {
            use_region(state, world, level, events, clock, frame)?;
        }
        state.i2 += 1.0;
    }
    Some(())
}

/// The use rule of region `i2` holds for the character: the use key for
/// rules 1, 9 and 10, on foot or in a vehicle for 2 and 3, always for 4,
/// a living player for 6 and 7, a team for 13 and 14, a living bot for 17
/// and an enemy bot for 18. Short-circuits as the original does.
///
/// Original: condition in `$0Мpеol`, game/scripts/frame2.js:33727–33748
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn is_region_used(state: &State, world: &World, frame: &Frame) -> Option<bool> {
    let place = region(world, state.i2)?;
    let mover = character(state, world)?;
    let index = frame.player_index;
    let rule = place.use_on;
    let is_me = index == state.mp_myid && !state.mp_spectator;
    let on_foot = mover.incar == -1.0;
    let is_alive = mover.hea > 0.0;
    if rule == 1.0 && is_me && state.key_pick && on_foot {
        return Some(true);
    }
    if (rule == 2.0 && on_foot) || (rule == 3.0 && mover.incar != -1.0) || rule == 4.0 {
        return Some(true);
    }
    let is_local_or_single = !state.mp_mode || (index == state.mp_myid && !state.mp_spectator);
    if (rule == 6.0 || rule == 7.0) && mover.isplayer && is_local_or_single && is_alive {
        return Some(true);
    }
    if rule == 9.0 && is_me && state.key_pick && mover.team == 12.0 && on_foot {
        return Some(true);
    }
    if rule == 10.0 && is_me && state.key_pick && mover.team == 13.0 && on_foot {
        return Some(true);
    }
    if rule == 13.0 && is_me && mover.team == 12.0 && on_foot && is_alive {
        return Some(true);
    }
    if rule == 14.0 && is_me && mover.team == 13.0 && on_foot && is_alive {
        return Some(true);
    }
    if rule == 17.0 && !mover.isplayer && is_alive {
        return Some(true);
    }
    if rule == 18.0 && !mover.isplayer {
        let my_team = world.mens.get(slot(state.mp_myid)?)?.team;
        return Some(mover.team != my_team && is_alive);
    }
    Some(false)
}

/// Rule 7: `ok2` stays true only while every living teammate of the
/// character with model 1, 3 or 13 stands in the region; `i4` counts
/// them. The global `i3` is the loop variable.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33750–33768
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn count_team_in_region(state: &mut State, world: &World) -> Option<()> {
    state.ok2 = true;
    state.i4 = 0.0;
    state.i3 = 0.0;
    while state.i3 < state.playerstotal {
        let place = region(world, state.i2)?;
        let team = character(state, world)?.team;
        let other = world.mens.get(slot(state.i3)?)?;
        if other.team == team {
            if other.char == 1.0 || other.char == 3.0 || other.char == 13.0 {
                if is_inside(other, place) && !other.dying {
                    state.i4 += 1.0;
                } else {
                    state.ok2 = false;
                }
            }
        }
        state.i3 += 1.0;
    }
    Some(())
}

/// Use region `i2`: count a team for rule 7, then, when its rule allows
/// it and it has a target, play the switch sound and clear the use key,
/// tell the server, start the timer or the trigger, and show the button.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33749–33838
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::double_comparisons,
    reason = "Keep the original exact comparisons, nested tests and `==6||<6`"
)]
fn use_region(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    frame: &Frame,
) -> Option<()> {
    if region(world, state.i2)?.use_on == 7.0 {
        count_team_in_region(state, world)?;
    }
    let place = region(world, state.i2)?.clone();
    let rule = place.use_on;
    let is_allowed = rule == 6.0
        || rule < 6.0
        || state.ok2
        || rule == 9.0
        || rule == 10.0
        || rule == 13.0
        || rule == 14.0
        || rule == 17.0
        || rule == 18.0;
    if is_allowed {
        if place.use_target.is_set() {
            let is_button = rule == 1.0 || rule == 9.0 || rule == 10.0;
            if is_button {
                if place.play_sound {
                    let center_horizontal = place.position_horizontal + place.width / 2.0;
                    let center_vertical = place.position_vertical + place.height / 2.0;
                    let sound = if trigger(world, &place.use_target)?.is_callable() {
                        Sound::TSwitch2
                    } else {
                        Sound::TSwitchDenied
                    };
                    events.play_sound(sound, center_horizontal, center_vertical);
                }
                state.key_pick = false;
            }
            if state.mp_mode
                && frame.player_index == state.mp_myid
                && !state.mp_spectator
                && trigger(world, &place.use_target)?.is_callable()
            {
                events.send_exec_trigger(place.use_target.clone(), state.i2);
            }
            start_target(state, world, level, events, clock, frame, &place)?;
            if is_button {
                if place.has_button {
                    let button_frame = if trigger(world, &place.use_target)?.is_callable() {
                        2.0
                    } else {
                        3.0
                    };
                    events.region_button(state.i2, button_frame);
                }
            }
        }
    }
    Some(())
}

/// Record the initiator, then start the region's timer, report a missing
/// one, or run its trigger.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33801–33820
///
/// # Quirk
/// The report reads `e.stack` and `e.message` (frame2.js:14842) of the
/// function's local `e`, which only the effects loop at 36904 sets to a
/// number: before any player reached that loop, `e` is `undefined` and
/// the report throws. Pinned by `missing_timer_throws_while_e_is_undefined`.
fn start_target(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    frame: &Frame,
    place: &Region,
) -> Option<()> {
    state.trigger_player_initiator = frame.player_index;
    if place.uses_timer {
        let timer = place
            .use_target
            .slot()
            .and_then(|index| world.timers.get_mut(index))
            .and_then(Option::as_mut);
        if let Some(timer) = timer {
            timer.enabledd = true;
        } else {
            if frame.effect_index.is_loosely_null() {
                return None;
            }
            events.region_timer_missing(state.i2);
        }
        return Some(());
    }
    let target = place.use_target.clone();
    crate::trigger::exec_trigger(
        &mut crate::trigger::Game {
            state,
            world,
            level,
            events,
            clock: crate::trigger::Clock(clock),
        },
        &target,
    )?;
    Some(())
}

/// Mark the player active, keep its confirmed health, spawn it when due
/// and repair NaN atoms and health in multiplayer.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33355–33382
#[expect(clippy::float_cmp, reason = "The original compares the index strictly")]
fn activate(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame: &Frame,
) -> Option<()> {
    let index = frame.player_index;
    write(&mut world.atoms.aactive, index, ScriptValue::Boolean(true))?;
    state.mc = ClipRef::Character(slot(index)?);
    let character = player_mut(world, index)?;
    if !character.isplayer || (index == state.mp_myid && !state.mp_spectator) || !state.mp_mode {
        character.real_hea = character.hea;
    }
    if character.notspawned {
        spawn_player_immediately(state, world, events, index)?;
    }
    if state.mp_mode {
        verify_atoms(state, world, CHECKPOINT_BEFORE)?;
        let character = player_mut(world, index)?;
        if character.hea.is_nan() {
            character.hea = 0.0;
        }
        if character.real_hea.is_nan() {
            character.real_hea = character.hea;
        }
    }
    Some(())
}

/// `verift_mp` on the eight atoms of `mc`, in the original order.
///
/// Original: calls in `$0Мpеol`, game/scripts/frame2.js:33369–33376,
/// 33707–33714 and 34996–35003
fn verify_atoms(state: &State, world: &mut World, checkpoint: f64) -> Option<()> {
    let character = world.mens.get(state.mc.character()?)?;
    let atoms = [
        character.b_body,
        character.b_toe,
        character.b_leg1,
        character.b_leg2,
        character.b_arm1,
        character.b_arm2,
        character.b_head_start,
        character.b_head_end,
    ];
    for atom in atoms {
        verift_mp(world, atom, checkpoint)?;
    }
    Some(())
}

/// Turn and pull a player toward the position the network last sent.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33389–33703
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn correct_network_position(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame: &mut Frame,
) -> Option<()> {
    let character = player(world, frame.player_index)?;
    if character.isplayer {
        if character.mp_controlled {
            if !character.brk_body {
                turn_toward_network_span(state, world, frame)?;
            }
            pull_toward_network_position(state, world, events, frame)?;
        }
    }
    Some(())
}

/// Rotate the character about its middle toward the network body-to-toe
/// direction when it is more than a quarter turn off, then turn the arms
/// back about the body.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33397–33454
#[expect(
    clippy::manual_midpoint,
    reason = "The original adds and halves; midpoint rounds differently"
)]
fn turn_toward_network_span(state: &State, world: &mut World, frame: &mut Frame) -> Option<()> {
    let character = player(world, frame.player_index)?.clone();
    frame.network_span_horizontal = character.mp_x2.to_number() - character.mp_x;
    frame.network_span_vertical = character.mp_y2.to_number() - character.mp_y;
    frame.network_span_length = frame.network_span_horizontal * frame.network_span_horizontal
        + frame.network_span_vertical * frame.network_span_vertical;
    if frame.network_span_length > 1.0 {
        frame.network_span_length = js_sqrt(frame.network_span_length);
        let atoms = &world.atoms;
        frame.center.horizontal = ScriptValue::Number(
            (element(&atoms.ax, character.b_body)? + element(&atoms.ax, character.b_toe)?) / 2.0,
        );
        frame.center.vertical = ScriptValue::Number(
            (element(&atoms.ay, character.b_body)? + element(&atoms.ay, character.b_toe)?) / 2.0,
        );
        frame.turn = js_atan2(
            element(&atoms.ax, character.b_body)? - element(&atoms.ax, character.b_toe)?,
            element(&atoms.ay, character.b_body)? - element(&atoms.ay, character.b_toe)?,
        ) - js_atan2(frame.network_span_horizontal, frame.network_span_vertical);
        while frame.turn > PI {
            frame.turn -= PI * 2.0;
        }
        while frame.turn < -PI {
            frame.turn += PI * 2.0;
        }
        if math_abs(frame.turn) > PI * 0.25 {
            frame.turn *= 0.1 * state.gspeed;
            for atom in [
                character.b_toe,
                character.b_leg1,
                character.b_leg2,
                character.b_body,
                character.b_head_start,
                character.b_head_end,
                character.b_arm1,
                character.b_arm2,
            ] {
                rotate(world, frame, atom)?;
            }
            frame.center.horizontal =
                ScriptValue::Number(element(&world.atoms.ax, character.b_body)?);
            frame.center.vertical =
                ScriptValue::Number(element(&world.atoms.ay, character.b_body)?);
            frame.turn *= -1.0;
            rotate(world, frame, character.b_arm1)?;
            rotate(world, frame, character.b_arm2)?;
        }
    }
    Some(())
}

/// Rotate one atom by minus [`Frame::turn`] about the frame's center,
/// adding half the move to its speed.
///
/// Original: `rotate`, game/scripts/frame2.js:33423–33436
fn rotate(world: &mut World, frame: &Frame, atom: f64) -> Option<()> {
    let cosine = js_cos(-frame.turn);
    let sine = js_sin(-frame.turn);
    let atoms = &mut world.atoms;
    let horizontal = element(&atoms.ax, atom)?;
    let vertical = element(&atoms.ay, atom)?;
    let center_horizontal = frame.center.horizontal.to_number();
    let center_vertical = frame.center.vertical.to_number();
    let new_horizontal = (cosine * (horizontal - center_horizontal))
        + (sine * (vertical - center_vertical))
        + center_horizontal;
    let new_vertical = (cosine * (vertical - center_vertical))
        - (sine * (horizontal - center_horizontal))
        + center_vertical;
    *atom_mut(&mut atoms.atox, atom)? += (new_horizontal - element(&atoms.ax, atom)?) * 0.5;
    *atom_mut(&mut atoms.atoy, atom)? += (new_vertical - element(&atoms.ay, atom)?) * 0.5;
    *atom_mut(&mut atoms.ax, atom)? = new_horizontal;
    *atom_mut(&mut atoms.ay, atom)? = new_vertical;
    Some(())
}

/// Network corrections of the toe and the body, the dead extrapolation
/// test, the correction clock and the decision between pulling and
/// moving.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33458–33702
///
/// # Quirk
/// The extrapolation at frame2.js:33481–33497 sits under `if(false)`; it is
/// translated in [`extrapolate_network_position`] and never runs. The
/// glitch test's `u==undefined` and `v==undefined` (frame2.js:33522) are
/// kept and never hold: `u` and `v` are differences assigned at
/// 33458–33459, so always numbers.
///
/// The `mp_*2` values and `mp_time` are read with
/// [`ScriptValue::to_number`], which is the original's conversion; they
/// are numbers here, because this block runs only while `mp_controlled`
/// holds, and only the network handlers that parse them set it (see
/// [`Player::mp_controlled`]).
fn pull_toward_network_position(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame: &mut Frame,
) -> Option<()> {
    let index = frame.player_index;
    let character = player(world, index)?.clone();
    state.horizontal_contact = character.mp_x - element(&world.atoms.ax, character.b_toe)?;
    state.vertical_contact = character.mp_y - element(&world.atoms.ay, character.b_toe)?;
    state.u2 = character.mp_x2.to_number() - element(&world.atoms.ax, character.b_body)?;
    state.v2 = character.mp_y2.to_number() - element(&world.atoms.ay, character.b_body)?;
    let is_extrapolating = false;
    if is_extrapolating {
        extrapolate_network_position(state, &character);
    }
    let gspeed = state.gspeed;
    let character = player_mut(world, index)?;
    character.mp_time = ScriptValue::Number(character.mp_time.to_number() + gspeed / 30.0 * 1000.0);
    if character.mp_time.to_number() > character.ping {
        character.mp_controlled = false;
    }
    state.xx = vector_dist2_d(state.horizontal_contact, state.vertical_contact);
    state.xx2 = vector_dist2_d(state.u2, state.v2);
    if state.horizontal_contact.is_nan()
        || state.vertical_contact.is_nan()
        || ScriptValue::Number(state.horizontal_contact).is_loosely_null()
        || ScriptValue::Number(state.vertical_contact).is_loosely_null()
    {
        events.network_position_glitch(state.horizontal_contact, state.vertical_contact, index);
    }
    let character = player(world, index)?.clone();
    frame.is_toe_path_clear = state.xx < 30.0
        || trace_line_f_nopushers(
            state,
            character.mp_x,
            character.mp_y,
            element(&world.atoms.ax, character.b_toe)?,
            element(&world.atoms.ay, character.b_toe)?,
            ThinRectangles::Test,
        )?;
    frame.is_body_path_clear = state.xx2 < 30.0
        || trace_line_f_nopushers(
            state,
            character.mp_x2.to_number(),
            character.mp_y2.to_number(),
            element(&world.atoms.ax, character.b_body)?,
            element(&world.atoms.ay, character.b_body)?,
            ThinRectangles::Test,
        )?;
    let is_whole_close = !character.brk_body && state.xx < 400.0 && frame.is_toe_path_clear;
    let is_split_close = character.brk_body
        && state.xx < 100.0
        && state.xx2 < 100.0
        && frame.is_toe_path_clear
        && frame.is_body_path_clear;
    if is_whole_close || is_split_close {
        pull_atoms(state, world, frame, &character)
    } else {
        move_atoms(state, world, &character)
    }
}

/// Dead extrapolation by the network speed over the correction clock.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33483–33496
#[expect(
    clippy::if_not_else,
    clippy::manual_midpoint,
    reason = "Keep the original test order, sums and halving"
)]
fn extrapolate_network_position(state: &mut State, character: &Player) {
    let elapsed = js_min(250.0, 0.0 + character.mp_time.to_number());
    if !character.brk_body {
        state.horizontal_contact +=
            (character.mp_tox + character.mp_tox2.to_number()) / 2.0 * elapsed / 1000.0 * 30.0;
        state.vertical_contact +=
            (character.mp_toy + character.mp_toy2.to_number()) / 2.0 * elapsed / 1000.0 * 30.0;
        state.u2 +=
            (character.mp_tox + character.mp_tox2.to_number()) / 2.0 * elapsed / 1000.0 * 30.0;
        state.v2 +=
            (character.mp_toy + character.mp_toy2.to_number()) / 2.0 * elapsed / 1000.0 * 30.0;
    } else {
        state.horizontal_contact += character.mp_tox * elapsed / 1000.0 * 30.0;
        state.vertical_contact += character.mp_toy * elapsed / 1000.0 * 30.0;
        state.u2 += character.mp_tox2.to_number() * elapsed / 1000.0 * 30.0;
        state.v2 += character.mp_toy2.to_number() * elapsed / 1000.0 * 30.0;
    }
}

/// Pull the legs and then the upper body toward the network position, or
/// slow them where the correction is short.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33533–33614
fn pull_atoms(
    state: &mut State,
    world: &mut World,
    frame: &mut Frame,
    character: &Player,
) -> Option<()> {
    frame.correction_share = 0.75 / 2.0;
    frame.correction_distance = 10.0;
    if character.brk_body {
        frame.correction_share *= 0.5 / 2.0;
        frame.correction_distance = 20.0;
    }
    let lower = [character.b_toe, character.b_leg1, character.b_leg2];
    if state.xx > frame.correction_distance {
        for (atom, weight) in [
            (character.b_toe, 0.2),
            (character.b_leg1, 0.1),
            (character.b_leg2, 0.1),
        ] {
            let pull = NetworkPull {
                offset_horizontal: state.horizontal_contact,
                offset_vertical: state.vertical_contact,
                speed_horizontal: character.mp_tox,
                speed_vertical: character.mp_toy,
                power: state.gspeed * weight * frame.correction_share,
            };
            turn_mp_bone2(state, world, atom, &pull)?;
        }
        for atom in lower {
            wake_up_atom(world, atom, SleepTimer::Reset)?;
        }
    } else {
        slow_atoms(world, &lower)?;
    }
    let upper = [
        character.b_body,
        character.b_head_start,
        character.b_head_end,
        character.b_arm1,
        character.b_arm2,
    ];
    if vector_dist2_d(state.u2, state.v2) > frame.correction_distance {
        for (atom, weight) in [
            (character.b_body, 0.2),
            (character.b_head_start, 0.1),
            (character.b_head_end, 0.1),
            (character.b_arm1, 0.1),
            (character.b_arm2, 0.1),
        ] {
            let pull = NetworkPull {
                offset_horizontal: state.u2,
                offset_vertical: state.v2,
                speed_horizontal: character.mp_tox2.to_number(),
                speed_vertical: character.mp_toy2.to_number(),
                power: state.gspeed * weight * frame.correction_share,
            };
            turn_mp_bone2(state, world, atom, &pull)?;
        }
        for atom in upper {
            wake_up_atom(world, atom, SleepTimer::Reset)?;
        }
    } else {
        slow_atoms(world, &upper)?;
    }
    Some(())
}

/// Multiply the speed of each atom by 0.8, horizontal then vertical.
///
/// Original: blocks in `$0Мpеol`, game/scripts/frame2.js:33574–33581 and
/// 33597–33612
fn slow_atoms(world: &mut World, atoms: &[f64]) -> Option<()> {
    for atom in atoms {
        *atom_mut(&mut world.atoms.atox, *atom)? *= 0.8;
        *atom_mut(&mut world.atoms.atoy, *atom)? *= 0.8;
    }
    Some(())
}

/// Wake every atom and move it by the whole correction, the split atoms
/// too, and the reduced-physics positions with them.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33616–33701
fn move_atoms(state: &State, world: &mut World, character: &Player) -> Option<()> {
    for atom in [
        character.b_toe,
        character.b_leg1,
        character.b_leg2,
        character.b_body,
        character.b_head_start,
        character.b_head_end,
        character.b_arm1,
        character.b_arm2,
    ] {
        wake_up_atom(world, atom, SleepTimer::Reset)?;
    }
    let atoms = &mut world.atoms;
    move_by_correction(state, &mut atoms.ax, &mut atoms.ay, character)?;
    if get_lite_phys(state.lite_phys) {
        move_by_correction(state, &mut atoms.lax, &mut atoms.lay, character)?;
    }
    Some(())
}

/// Add the toe correction to the leg atoms and the body correction to the
/// upper atoms, in the original order, on one pair of position arrays.
///
/// Original: blocks in `$0Мpеol`, game/scripts/frame2.js:33626–33659 and
/// 33665–33698
#[expect(
    clippy::float_cmp,
    reason = "The original compares atom indices strictly"
)]
fn move_by_correction(
    state: &State,
    horizontal: &mut [f64],
    vertical: &mut [f64],
    character: &Player,
) -> Option<()> {
    let toe = (state.horizontal_contact, state.vertical_contact);
    let body = (state.u2, state.v2);
    for (atom, correction) in [
        (character.b_toe, toe),
        (character.b_leg1, toe),
        (character.b_leg2, toe),
        (character.b_body, body),
        (character.b_head_start, body),
        (character.b_head_end, body),
        (character.b_arm1, body),
        (character.b_arm2, body),
    ] {
        *atom_mut(horizontal, atom)? += correction.0;
        *atom_mut(vertical, atom)? += correction.1;
    }
    if character.b_brk1 != character.b_body {
        *atom_mut(horizontal, character.b_brk1)? += body.0;
        *atom_mut(vertical, character.b_brk1)? += body.1;
    }
    if character.b_brk2 != character.b_toe {
        *atom_mut(horizontal, character.b_brk2)? += toe.0;
        *atom_mut(vertical, character.b_brk2)? += toe.1;
    }
    Some(())
}
