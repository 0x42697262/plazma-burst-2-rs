//! The per-player update `PlayerLogic`, translated in source order.
//!
//! The loop body is split into private functions, one per contiguous
//! block of the original, each citing its line range. Locals the original
//! declares with `var` anywhere in the function live in [`Frame`], because
//! they keep their values from one player to the next.
use crate::atom::{World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::bone::{NetworkPull, turn_mp_bone2, verift_mp};
use crate::contact::{Events, Player, State, js_min};
use crate::physics::{get_lite_phys, math_abs, vector_dist2_d};
use crate::script_value::{ScriptValue, read, write};
use crate::trace::{ThinRectangles, trace_line_f_nopushers};
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_cos, js_sin, js_sqrt};

/// Match state in which dead players are not corrected.
///
/// Original: `$ММ.$оорoсH`, game/scripts/libs/flash.js:42–42
const MATCH_STATE_ONE: f64 = 1.0;

/// Checkpoint number `verift_mp` receives before the network correction.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33369–33376
const CHECKPOINT_BEFORE: f64 = -7.0;

/// Checkpoint number `verift_mp` receives after the network correction.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:33707–33714
const CHECKPOINT_AFTER: f64 = -6.0;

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
    /// Center of rotation, horizontal; the local `cx`, `var` at 33405 and
    /// reassigned at 33446 before the second turn; read only by `rotate`,
    /// called after both.
    center_horizontal: f64,
    /// Center of rotation, vertical; the local `cy`, as
    /// [`Frame::center_horizontal`].
    center_vertical: f64,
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
}

impl Frame {
    fn new() -> Self {
        Self {
            player_index: f64::NAN,
            network_span_horizontal: f64::NAN,
            network_span_vertical: f64::NAN,
            network_span_length: f64::NAN,
            center_horizontal: f64::NAN,
            center_vertical: f64::NAN,
            turn: f64::NAN,
            is_toe_path_clear: false,
            is_body_path_clear: false,
            correction_share: f64::NAN,
            correction_distance: f64::NAN,
        }
    }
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
/// throw on a missing object.
///
/// # Incomplete
/// Lines 33717–37835 of the visible branch are not translated yet: each
/// visible player runs lines 33276–33715 and then nothing further.
///
/// Original: `$0Мpеol`, game/scripts/frame2.js:33269–37846
/// Flash: `PlayerLogic`, `flash/pb2_re34_fla/MainTimeline.as:29656`
pub fn player_logic(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let mut frame = Frame::new();
    frame.player_index = 0.0;
    while frame.player_index < state.playerstotal {
        if player(world, frame.player_index)?.io {
            update_player(state, world, events, &mut frame)?;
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
    events: &mut Events,
    frame: &mut Frame,
) -> Option<()> {
    regenerate(state, world, events, frame)?;
    if is_in_view(state, world, frame)? {
        update_visible_player(state, world, events, frame)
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
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33836–33844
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

/// Visible branch, translated up to frame2.js:33715.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:33352–37835
fn update_visible_player(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame: &mut Frame,
) -> Option<()> {
    activate(state, world, events, frame)?;
    if state.mp_gamestate != MATCH_STATE_ONE || !player(world, frame.player_index)?.dead {
        correct_network_position(state, world, events, frame)?;
    }
    if state.mp_mode {
        verify_atoms(state, world, CHECKPOINT_AFTER)?;
    }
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
    state.mc = Some(slot(index)?);
    let character = player_mut(world, index)?;
    if !character.isplayer || (index == state.mp_myid && !state.mp_spectator) || !state.mp_mode {
        character.real_hea = character.hea;
    }
    if character.notspawned {
        events.spawn_player_immediately(index);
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
/// Original: calls in `$0Мpеol`, game/scripts/frame2.js:33369–33376 and
/// 33707–33714
fn verify_atoms(state: &State, world: &mut World, checkpoint: f64) -> Option<()> {
    let character = world.mens.get(state.mc?)?;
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
        frame.center_horizontal =
            (element(&atoms.ax, character.b_body)? + element(&atoms.ax, character.b_toe)?) / 2.0;
        frame.center_vertical =
            (element(&atoms.ay, character.b_body)? + element(&atoms.ay, character.b_toe)?) / 2.0;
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
            frame.center_horizontal = element(&world.atoms.ax, character.b_body)?;
            frame.center_vertical = element(&world.atoms.ay, character.b_body)?;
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
    let new_horizontal = (cosine * (horizontal - frame.center_horizontal))
        + (sine * (vertical - frame.center_vertical))
        + frame.center_horizontal;
    let new_vertical = (cosine * (vertical - frame.center_vertical))
        - (sine * (horizontal - frame.center_horizontal))
        + frame.center_vertical;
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
