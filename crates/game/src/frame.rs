//! The tick handler `onEnterFrame`, translated in source order.
//!
//! [`on_enter_frame`] calls one private function per contiguous block of
//! the original, each citing its line range; the blocks after the per-tick
//! systems live in [`crate::camera`] and the later modules. The original
//! runs its body inside `try`: a `throw` there is caught, reported, and the
//! respawn logic still runs (frame2.js:42075–42089).
use crate::atom::{AtomPosition, World, element, slot};
use crate::contact::{Event, Events, State};
use crate::integration::physics;
use crate::map_load::level::Level;
use crate::physics::{dist2_d, get_lite_phys};
use crate::player_logic::player_logic;
use crate::script_value::ScriptValue;
use alloc::vec::Vec;

/// Frame of the main timeline while a level plays.
///
/// Original: literal in `$pМоcT`, game/scripts/frame2.js:38017–38017
const LEVEL_TIMELINE_FRAME: f64 = 18.0;

/// Milliseconds without a server answer after which the dead reconnect
/// check would ask again.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38318–38318
const RECONNECT_AFTER: f64 = 3500.0;

/// The condition `if(false)` around the reconnect check.
///
/// Original: literal in `$cHIIH`, game/scripts/frame2.js:38316–38316
const RECONNECT_CHECK: bool = false;

/// Margin around the screen, horizontal and vertical, within which
/// entities keep running while `FREEZE_OFFSCREEN_ENTITIES` holds.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38402–38405
const RENDER_MARGIN: (f64, f64) = (300.0, 200.0);

/// Render bounds without freezing.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38409–38412
const RENDER_UNBOUNDED: f64 = 100_000.0;

/// Energy gained and spent per tick of `GSPEED2` by the time shift.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38436–38442
const TIMESHIFT_ENERGY: (f64, f64) = (0.2, 0.4);

/// Opacity the overlay fades in to, and its step per tick of `GSPEED2`.
///
/// Original: literals in `$cHIIH`, game/scripts/frame2.js:38447–38449
const OVERLAY_FADE: (f64, f64) = (0.9, 0.01);

/// Milliseconds after which a cached atom position is retaken whole, and
/// the distance beyond which it is.
///
/// Original: literals in `$IАрlсl`, game/scripts/frame2.js:18030–18031
const PATH_CACHE_LIMITS: (f64, f64) = (200.0, 250.0);

/// How the `try` body of the frame ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FrameEnd {
    /// It ran to its end.
    Finished,
    /// It threw: `throw new Error()` while a server answer waits
    /// (frame2.js:38308).
    Thrown,
}

/// Locals of `onEnterFrame` declared with `var` (hoisted to the whole
/// function) that its blocks share; `None` while `undefined`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameLocals {
    /// Loop variable `i` (`var` at frame2.js:38554).
    pub loop_index: Option<f64>,
    /// Loop variable `i2` (`var` at frame2.js:40540).
    pub second_loop_index: Option<f64>,
    /// Where the death camera looks, horizontal, `$HIсооо` (38543).
    pub look_horizontal: Option<f64>,
    /// Where the death camera looks, vertical, `$pО0АIp` (38544).
    pub look_vertical: Option<f64>,
    /// `game.x` before the death camera moved, `old_x` (38546).
    pub old_horizontal: Option<f64>,
    /// `game.y` before the death camera moved, `old_y` (38547).
    pub old_vertical: Option<f64>,
    /// Rounding step of the death camera, horizontal, `$оpМ1IМ` (38569).
    pub discretion_horizontal: Option<f64>,
    /// Rounding step of the death camera, vertical, `$MМeОpA` (38570).
    pub discretion_vertical: Option<f64>,
    /// Horizontal speed of a ledge's door, `$ерoеoТ` (40150).
    pub door_speed_horizontal: Option<f64>,
    /// Vertical speed of a ledge's door, `$HH1eeр` (40151).
    pub door_speed_vertical: Option<f64>,
    /// A ledge's move along its door, horizontal, `dx` (40155).
    pub ledge_move_horizontal: Option<f64>,
    /// A ledge's move along its door, vertical, `dy` (40156).
    pub ledge_move_vertical: Option<f64>,
    /// A ledge's speed along its door, `$cТеМM` (40174).
    pub ledge_speed: Option<f64>,
    /// Whether an unheld gun of a multiplayer match may be made anew,
    /// `$AH0cоI` (`var` at 40539).
    pub allow_reload: Option<bool>,
    /// Loop variable `e` over the local player's effects (`var` at
    /// 41277).
    pub effect_index: Option<f64>,
    /// The opacity a chat line fades toward, `$НАpОА1` (`var` at 41910).
    pub chat_target_alpha: Option<f64>,
}

/// What the frame reads from the page besides the game state.
#[derive(Debug, Clone, Copy, Default)]
pub struct FrameInput {
    /// The stage's `mouseX` and `mouseY`.
    pub stage_mouse: (f64, f64),
}

/// Run one frame of the game. `clock` is `getTimer()` (which is
/// `Date.now()`, flash.js:3625): it is called once per read of the
/// original, in source order; [`player_logic`] and [`physics`], which take
/// the time as a value, get one call each. `None` where the original would
/// throw outside its `try`, or reaches code not translated yet.
///
/// # Incomplete
/// Not translated, so this returns `None` where the original runs them:
/// - the anti-tamper checks of multiplayer, frame2.js:38031–38122 (in
///   [`var_change_prevent_start`]), the stack test of its getter,
///   16725–16726, and its stores, 38160–38253 (in
///   [`var_change_prevent_end`]);
/// - the lag display of multiplayer, 38354–38389;
/// - the moving branch of `door_logic`, 28201–28270;
/// - a visible projectile in `bullet_logic`, 28398–31023;
/// - a flake in `think_of_flakes`, 5852–5979;
/// - an effect slot in use in `effects_logic`, 33007–33264;
/// - in the vehicle loop ([`crate::vehicle::update_vehicles`]), the health
///   fix of multiplayer, 38768–38774, and the kinds other than the ledge,
///   38776–40147;
/// - in the gun loop ([`crate::gun_loop::update_guns`]), the remaking of
///   an unheld gun in a multiplayer app (`$еАеО1`, 8574–9134), a gun's
///   `onreload` trigger, a gun hung on the body, and the gun frame
///   scripts of [`crate::gun_frame`] not translated;
/// - a timer's trigger in the timer loop
///   ([`crate::timer_loop::update_timers`]), 41104;
/// - in the barrel loop ([`crate::barrel_loop::update_barrels`]), what
///   the explosion of a breaking barrel reaches untranslated (see
///   [`crate::explosion::physics_explosion_no_sprite`]);
/// - in the thrown grenade ([`crate::held_grenade::update_held_grenade`]),
///   an `arm_nade` that is not a number;
/// - the co-op timer of a multiplayer HUD (in
///   [`crate::frame_close::close_frame`]);
/// - `handle_respawn_and_level_end` (`$АрH0рс`, 42163–43096), called at
///   42083.
///
/// A callee's `None` is never caught as the original catches a throw
/// inside its `try`: where a callee would throw there, this returns
/// `None` too.
///
/// Original: `$cHIIH`, game/scripts/frame2.js:38276–38281
/// Original: end of `$cHIIH`, game/scripts/frame2.js:42075–42104
/// Flash: `onEnterFrame`, `flash/pb2_re34_fla/MainTimeline.as:34146`
pub fn on_enter_frame(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    input: FrameInput,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    var_change_prevent_start(state, world)?;
    take_pressed_buttons(state);
    let mut locals = FrameLocals::default();
    let end = run_frame(state, world, level, events, &mut locals, input, clock)?;
    if end == FrameEnd::Thrown {
        events.push(Event::FrameError);
    }
    handle_respawn_and_level_end()?;
    release_pressed_buttons(state);
    var_change_prevent_end(state, world, events)
}

/// The start of the anti-tamper check: only while a level plays, in
/// multiplayer outside forced custom maps, and not right after the values
/// were stored. The protected property `$рeOTМ.$рАIpН` is a getter
/// (frame2.js:16722–16728) that returns `undefined` in single player and
/// forced custom maps and 0 otherwise, so it never equals the boolean
/// `vc_fresh`.
///
/// Original: `$pМоcT`, game/scripts/frame2.js:38010–38030
/// Original: end of `$pМоcT`, game/scripts/frame2.js:38123–38123
/// Flash: `VarChangePreventStart`
///
/// # Incomplete
/// The multiplayer checks `var_change_check` of 47 values,
/// frame2.js:38031–38122, are not translated: where they run this returns
/// `None`. The getter's stack test (16725–16726) looks for a cheat tool
/// in the page's call stack, which this crate has no equivalent of.
pub(crate) fn var_change_prevent_start(state: &mut State, world: &World) -> Option<()> {
    if state.main_timeline_frame != LEVEL_TIMELINE_FRAME || world.mens.is_empty() {
        return Some(());
    }
    let protected_equals =
        protected_vc_fresh(state).strictly_equals(ScriptValue::Boolean(state.vc_fresh));
    if protected_equals || state.vc_fresh {
        state.vc_fresh = false;
        return Some(());
    }
    if !state.mp_mode || state.force_custom_map {
        return Some(());
    }
    None
}

/// The getter of `$рeOTМ.$рАIpН`: `undefined` in single player and forced
/// custom maps, else 0.
///
/// Original: anonymous getter, game/scripts/frame2.js:16722–16724
/// Original: end of the getter, game/scripts/frame2.js:16727–16728
fn protected_vc_fresh(state: &State) -> ScriptValue {
    if !state.mp_mode || state.force_custom_map {
        return ScriptValue::Undefined;
    }
    ScriptValue::Number(0.0)
}

/// A fire button or jump key pressed and released between two frames
/// still counts as held for this frame.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38282–38296
pub fn take_pressed_buttons(state: &mut State) {
    if state.fire_press_pending {
        if state.is_fire_held {
            state.fire_press_pending = false;
        } else {
            state.is_fire_held = true;
        }
    }
    if state.key_up_pending {
        if state.key_up {
            state.key_up_pending = false;
        } else {
            state.key_up = true;
        }
    }
}

/// The `try` body: the frame start, then the simulation while it runs.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38298–38299
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38393–38394
fn run_frame(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    locals: &mut FrameLocals,
    input: FrameInput,
    clock: &mut impl FnMut() -> f64,
) -> Option<FrameEnd> {
    let Some(frame_time) = start_frame(state, events, input, clock)? else {
        return Some(FrameEnd::Thrown);
    };
    if state.system_non_stop {
        step_world(state, world, events, frame_time, clock)?;
        crate::camera::update_camera(state, world, events, locals, clock)?;
        crate::camera::update_view(state, world, events, locals, frame_time)?;
        crate::vehicle::update_vehicles(state, world, events, locals, frame_time)?;
        crate::gun_loop::update_guns(state, world, events, locals, frame_time, clock)?;
        crate::timer_loop::update_timers(state, world, events, locals)?;
        crate::barrel_loop::update_barrels(state, world, events, locals, frame_time)?;
        crate::flare::update_flares(state, world, events, locals, frame_time)?;
        crate::flare::record_interpolation(state, world, events, frame_time)?;
        crate::hud::update_bars(state, world, locals)?;
        crate::held_grenade::update_held_grenade(state, world, events)?;
        crate::frame_end::end_world_step(state, world, clock)?;
    }
    crate::frame_tail::show_my_player(state, world)?;
    crate::frame_tail::measure_simulation(state, clock);
    if crate::crosshair::update_crosshair(state, world)? {
        crate::tooltip::update_tooltip(state, world, level, locals)?;
    }
    crate::chat::update_chat(state, locals)?;
    crate::hint::update_hint(state, events);
    crate::frame_close::close_frame(state, world, level, events, clock)?;
    Some(FrameEnd::Finished)
}

/// The frame start: the frame's time stamp, a server answer that throws,
/// the mouse, the simulation timer, the first frame's switch and the lag
/// display. Returns the time stamp, or `None` inside for the throw.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38300–38353
///
/// # Incomplete
/// The lag display of multiplayer, frame2.js:38354–38389, is not
/// translated: in multiplayer this returns `None`.
///
/// # Quirk
/// `$МOpТI1(mp_get_done_str)` follows `throw new Error()` (38308–38309)
/// and never runs: it is not translated. The reconnect check sits inside
/// `if(false)` (38316) and is translated behind [`RECONNECT_CHECK`].
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn start_frame(
    state: &mut State,
    events: &mut Events,
    input: FrameInput,
    clock: &mut impl FnMut() -> f64,
) -> Option<Option<f64>> {
    state.allow_unlag_fps = true;
    let frame_time = clock();
    if state.mp_get_done_hap {
        return Some(None);
    }
    if state.mp_mode {
        if !state.mp_force_disconnect {
            check_reconnect(state, events, clock);
        }
    }
    let (stage_mouse_x, stage_mouse_y) = input.stage_mouse;
    if stage_mouse_x != 0.0 || stage_mouse_y != 0.0 {
        state.mouse_x = stage_mouse_x;
        state.mouse_y = stage_mouse_y;
    }
    state.c_sim_rt = clock();
    state.c_sim_rt2 = clock() - state.c_sim_rt2;
    if state.firstframe {
        state.system_non_stop = true;
    }
    if state.mp_mode {
        return None;
    }
    Some(Some(frame_time))
}

/// The reconnect check inside `if(false)`: never runs.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38316–38323
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn check_reconnect(state: &State, events: &mut Events, clock: &mut impl FnMut() -> f64) {
    if RECONNECT_CHECK {
        if state.reconnect_on_lost_connection {
            if clock() - state.mp_ping1 > RECONNECT_AFTER {
                events.push(Event::MpGet);
            }
        }
    }
}

/// The world step: render bounds, the time shift's energy, the overlay,
/// then physics and the per-tick systems up to the effects.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38395–38499
fn step_world(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    frame_time: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    prepare_world_step(state, world, events)?;
    if get_lite_phys(state.lite_phys) {
        physics(state, world, events, frame_time, clock())?;
        state.lite_phys_tim = !state.lite_phys_tim;
    } else {
        physics(state, world, events, frame_time, clock())?;
    }
    update_atom_path_cache(state, world, clock())?;
    door_logic(state)?;
    animate_region_buttons(state, world, events)?;
    bullet_logic(state, world)?;
    player_logic(state, world, events, clock(), frame_time)?;
    think_of_flakes(state)?;
    effects_logic(state)
}

/// The render bounds, the time shift's energy and the overlay.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38395–38450
pub fn prepare_world_step(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    set_render_bounds(state);
    update_timeshift(state, world, events)?;
    fade_overlay(state);
    Some(())
}

/// The screen and render bounds in world units, and the play time.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38395–38415
fn set_render_bounds(state: &mut State) {
    state.screen_min_x = (-state.game_horizontal) / state.game_scale;
    state.screen_min_y = (-state.game_vertical) / state.game_scale;
    state.screen_max_x = (-state.game_horizontal + state.screen_x) / state.game_scale;
    state.screen_max_y = (-state.game_vertical + state.screen_y) / state.game_scale;
    if state.freeze_offscreen_entities {
        let (margin_horizontal, margin_vertical) = RENDER_MARGIN;
        state.render_min_x = (-state.game_horizontal - margin_horizontal) / state.game_scale;
        state.render_min_y = (-state.game_vertical - margin_vertical) / state.game_scale;
        state.render_max_x =
            (-state.game_horizontal + state.screen_x + margin_horizontal) / state.game_scale;
        state.render_max_y =
            (-state.game_vertical + state.screen_y + margin_vertical) / state.game_scale;
    } else {
        state.render_min_x = -RENDER_UNBOUNDED;
        state.render_min_y = -RENDER_UNBOUNDED;
        state.render_max_x = RENDER_UNBOUNDED;
        state.render_max_y = RENDER_UNBOUNDED;
    }
    state.fun_time_spend += state.wspeed;
}

/// The time shift ends when the energy is out or the local player is
/// dead; its energy refills while it is off and drains while it runs.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38418–38443
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn update_timeshift(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    if state.plazma_game && state.allow_timeshift {
        let (gain, drain) = TIMESHIFT_ENERGY;
        if state.energy <= 0.0 || world.mens.get(slot(state.mp_myid)?)?.dead {
            if state.timeshift != 0.0 {
                state.timeshift = 0.0;
                events.push(Event::TimeshiftEnd);
                if state.hq && state.screen_effects {
                    state.whitness_alpha += 1.0;
                    state.whitness_visible = true;
                }
            }
        }
        if state.timeshift == 0.0 {
            if state.energy < state.energy_max {
                state.energy += gain * state.gspeed2;
            }
            if state.energy >= state.energy_max {
                state.energy = state.energy_max;
            }
        } else {
            state.energy -= drain * state.gspeed2;
        }
    }
    Some(())
}

/// The overlay `globalThis.$OTIoMc` fades in to 0.9 while shown.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:38446–38450
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn fade_overlay(state: &mut State) {
    let (most, step) = OVERLAY_FADE;
    if state.overlay_visible {
        if state.overlay_alpha < most {
            state.overlay_alpha =
                crate::contact::js_min(most, state.overlay_alpha + state.gspeed2 * step);
        }
    }
}

/// Keep each atom's position and the one before it, with the time it was
/// taken; a stale entry, or one farther than 250 units from the atom, is
/// retaken whole.
///
/// Original: `$IАрlсl`, game/scripts/frame2.js:18019–18052
/// Flash: `UpdateAtomPathCache`
pub fn update_atom_path_cache(state: &State, world: &mut World, time: f64) -> Option<()> {
    let (stale_after, jump) = PATH_CACHE_LIMITS;
    let mut atom = 0.0;
    while atom < state.atotal {
        let index = slot(atom)?;
        let horizontal = element(&world.atoms.ax, atom)?;
        let vertical = element(&world.atoms.ay, atom)?;
        let cache = world.atom_pos_buffer.get(index).cloned().flatten();
        let is_retaken = match &cache {
            None => true,
            Some(entry) => {
                time > entry.time + stale_after
                    || dist2_d(
                        entry.position_horizontal,
                        entry.position_vertical,
                        horizontal,
                        vertical,
                    ) > jump
            }
        };
        let entry = match cache {
            Some(mut entry) if is_retaken => {
                entry.position_horizontal = horizontal;
                entry.position_vertical = vertical;
                entry.lx = horizontal;
                entry.ly = vertical;
                entry.time = time;
                entry
            }
            Some(mut entry) => {
                entry.lx = entry.position_horizontal;
                entry.ly = entry.position_vertical;
                entry.position_horizontal = horizontal;
                entry.position_vertical = vertical;
                entry.time = time;
                entry
            }
            None => AtomPosition {
                position_horizontal: horizontal,
                position_vertical: vertical,
                lx: horizontal,
                ly: vertical,
                time,
            },
        };
        put_entry(&mut world.atom_pos_buffer, index, entry)?;
        atom += 1.0;
    }
    Some(())
}

/// `list[index]=entry`, growing the array with holes as a script array
/// grows.
fn put_entry(
    list: &mut Vec<Option<AtomPosition>>,
    index: usize,
    entry: AtomPosition,
) -> Option<()> {
    if index >= list.len() {
        list.resize(index.checked_add(1)?, None);
    }
    *list.get_mut(index)? = Some(entry);
    Some(())
}

/// Move each moving door toward its target.
///
/// Original: `$O11cоc`, game/scripts/frame2.js:28196–28200
/// Original: end of `$O11cоc`, game/scripts/frame2.js:28271–28272
/// Flash: `DoorLogic`
///
/// # Incomplete
/// The body for a moving door, frame2.js:28201–28270, is not translated:
/// where a door moves this returns `None`.
fn door_logic(state: &State) -> Option<()> {
    let mut door = 0.0;
    while door < state.doorstotal {
        if state.doors.get(slot(door)?)?.moving {
            return None;
        }
        door += 1.0;
    }
    Some(())
}

/// Advance the animation of each region's button clip, a display step;
/// the loop leaves the global `i2` at the region count.
///
/// Original: `$оll0рА`, game/scripts/frame2.js:28274–28305
fn animate_region_buttons(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    state.i2 = 0.0;
    while state.i2 < state.regionstotal {
        if world.regions.get(slot(state.i2)?)?.has_button {
            events.push(Event::AnimateRegionButton(state.i2, state.gspeed));
        }
        state.i2 += 1.0;
    }
    Some(())
}

/// Move each visible projectile.
///
/// Original: `$еНcОсI`, game/scripts/frame2.js:28390–28397
/// Original: end of `$еНcОсI`, game/scripts/frame2.js:31024–31026
/// Flash: `BulletLogic`
///
/// # Incomplete
/// The body for a visible projectile, frame2.js:28398–31023, is not
/// translated: where one is visible this returns `None`.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn bullet_logic(state: &State, world: &World) -> Option<()> {
    let mut projectile = 0.0;
    while projectile <= state.pulsmax {
        if let Some(Some(slot_projectile)) = world.puls.get(slot(projectile)?) {
            if slot_projectile.visible {
                return None;
            }
        }
        projectile += 1.0;
    }
    Some(())
}

/// Move the flakes of snow or rain; the loop variable is the global `i`.
///
/// Original: `$cMcМT`, game/scripts/frame2.js:5848–5851
/// Original: end of `$cMcМT`, game/scripts/frame2.js:5980–5981
/// Flash: `ThinkOfFlakes`
///
/// # Incomplete
/// The body for a flake, frame2.js:5852–5979, is not translated: where
/// there is a flake this returns `None`.
fn think_of_flakes(state: &mut State) -> Option<()> {
    state.loop_index = 0.0;
    if state.loop_index < state.flakes_total {
        return None;
    }
    Some(())
}

/// Animate, move and release the effect slots; the loop variable is the
/// global `i`.
///
/// Original: `$роIсАА`, game/scripts/frame2.js:33002–33006
/// Original: end of `$роIсАА`, game/scripts/frame2.js:33265–33267
/// Flash: `EffectsLogic`
///
/// # Incomplete
/// The body for a slot in use, frame2.js:33007–33264, is not translated:
/// where one is in use this returns `None`.
fn effects_logic(state: &mut State) -> Option<()> {
    state.loop_index = 0.0;
    while state.loop_index < state.maxef {
        if let Some(Some(_)) = state.ef.get(slot(state.loop_index)?) {
            return None;
        }
        state.loop_index += 1.0;
    }
    Some(())
}

/// `handle_respawn_and_level_end`, not translated.
///
/// Not translated: `$АрH0рс` (frame2.js:42163–43096); this returns
/// `None`.
fn handle_respawn_and_level_end() -> Option<()> {
    None
}

/// A press still pending at the end of the frame is released.
///
/// Original: block in `$cHIIH`, game/scripts/frame2.js:42091–42101
fn release_pressed_buttons(state: &mut State) {
    if state.fire_press_pending {
        state.is_fire_held = false;
        state.fire_press_pending = false;
    }
    if state.key_up_pending {
        state.key_up = false;
        state.key_up_pending = false;
    }
}

/// The end of the anti-tamper check: the arrays' snapshot is refreshed
/// (`$oIeeol`, game/scripts/libs/tools.js:140–155, an event), then only
/// while a level plays and not right after the values were stored.
///
/// Original: `$oеeес`, game/scripts/frame2.js:38142–38159
/// Original: end of `$oеeес`, game/scripts/frame2.js:38254–38254
/// Flash: `VarChangePreventEnd`
///
/// # Incomplete
/// The stores of 47 values, frame2.js:38160–38254, are not translated:
/// where they run this returns `None`.
pub(crate) fn var_change_prevent_end(
    state: &State,
    world: &World,
    events: &mut Events,
) -> Option<()> {
    events.push(Event::TamperSnapshot);
    if state.main_timeline_frame != LEVEL_TIMELINE_FRAME || world.mens.is_empty() {
        return Some(());
    }
    if state.vc_fresh {
        return Some(());
    }
    None
}
