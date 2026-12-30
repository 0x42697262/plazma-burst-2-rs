//! The original's keyboard and mouse handlers, for the statements a level
//! runs.
//!
//! The key-down handler `key_down_handler`, the key-up handler `k_up`, the
//! mouse-down handler `mouse_down`, `m_release` and `mouseMoveHandler`.
//! The chat's keys are [`crate::chat_input`]'s; the branch translated here
//! is the one a level takes while the chat is closed and the key is no
//! chat key, with the key binds of triggers before it and the handler's
//! start ([`crate::key_start`]) before them. Left out, because
//! they touch only screens or run before a level: the anti-tamper calls at
//! each handler's start and end, the menu keys and the sounds
//! the slow motion keys play. Each handler returns `None` where the
//! original reaches code not translated yet: an action of a trigger the
//! key is bound to that [`crate::trigger::exec_trigger`] does not
//! translate, and the grenade keys of a multiplayer match.
use crate::atom::{World, element, slot};
use crate::contact::{Event, Events, LevelEnd, Player, State};
use crate::main_timeline::events::ScreenEvent;
use crate::map_load::level::{ClipRef, Level};
use crate::physics::dist2_d;
use crate::script_value::{ScriptValue, string_to_number};
use alloc::string::String;

/// Energy one use of slow motion costs, and the least it needs.
const TIMESHIFT_COST: f64 = 10.0;

/// Opacity above which the death screen counts as shown.
const DARKNESS_SHOWN: f64 = 0.02;

/// Atoms smaller than this the kinetic arm can take.
const KINETIC_RADIUS: f64 = 16.0;

/// Reach of the kinetic arm beyond an atom's radius.
const KINETIC_REACH: f64 = 40.0;

/// An atom whose owner is active with this value is held by nothing.
const ACTIVE_HELD: f64 = 1000.0;

/// Slots `remember_slot` remembers.
const REMEMBERED_SLOTS: usize = 20;

/// `char` values of the first hero: 1, and 40 to 49.
const FIRST_HERO: (f64, f64, f64) = (1.0, 40.0, 49.0);

/// `char` of the second hero.
const SECOND_HERO: f64 = 3.0;

/// Key codes the weapon keys read besides 48 to 57: `§`, `` ` `` and an
/// unknown key.
const NO_WEAPON_KEYS: [u32; 3] = [167, 192, 0];

/// A key went down.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn key_down(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    press: &crate::chat_input::KeyPress,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let code = press.code;
    crate::key_start::key_down_start(state, world, level, events, code, clock)?;
    let mut is_t_key = code == crate::chat_input::T_KEY;
    let mut is_enter = code == crate::chat_input::ENTER_KEY;
    let start = &state.main_timeline.level_start;
    let bound = bound_trigger(&start.trigger_to_key_binds_down, code);
    if !start.mp_chat_input {
        if let Some(trigger) = bound {
            is_t_key = false;
            is_enter = false;
            crate::trigger::shared_clock(clock, |now| {
                run_bound_trigger(state, world, level, events, now, trigger)
            })?;
        }
    }
    let actions = crate::chat_input::chat_actions(state, is_t_key, is_enter);
    let (opens, opens_team) = actions;
    let is_chat_open = state.main_timeline.level_start.mp_chat_input;
    let is_chat_key = is_enter
        || ((state.mp_mode || state.chat_input.dev_mode) && (opens || opens_team) && !is_chat_open);
    if is_chat_key {
        return crate::trigger::shared_clock(clock, |now| {
            crate::chat_input::enter(state, world, level, events, code, actions, now)
        });
    }
    if is_chat_open {
        return crate::chat_input::type_key(state, events, press);
    }
    play_keys(state, world, events, code, clock)
}

/// The keys of play, while the chat is closed and the key is no chat key.
fn play_keys(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    code: u32,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if code == 65 || code == 37 {
        state.key_left = true;
    }
    if code == 68 || code == 39 {
        state.key_right = true;
    }
    if code == 32 || code == 82 {
        restart(state);
    }
    if code == 87 || code == 38 || code == 32 {
        state.key_up = true;
        state.key_up_pending = true;
    }
    if state.system_non_stop && !state.mp_spectator {
        grenade_keys(state, world, code)?;
    }
    if state.system_non_stop && !state.mp_spectator && (code == 86 || code == 8) {
        state.key_grab = true;
    }
    if code == 81 {
        switch_back(state, world, events)?;
    }
    if !state.mp_mode && code == 80 {
        pause(state, world, events, clock)?;
    }
    if code == 83 || code == 40 {
        state.key_down = true;
    }
    if code == 71 || code == 96 || code == 13 {
        state.key_grenade = true;
    }
    if code == 69 || code == 45 {
        state.key_pick = true;
    }
    if code == 88 {
        state.key_fall = true;
    }
    slow_motion(state, world, code);
    if code == 16 {
        state.key_shift = true;
    }
    if state.kinetic_module_enabled && code == 67 && !state.key_kinetic {
        state.key_kinetic = true;
        state.cinetic_target = -1.0;
        take_kinetic_target(state, world);
    }
    weapon_keys(state, world, events, code)
}

/// Space or R after a failed level asks for its restart.
fn restart(state: &mut State) {
    let is_over = !matches!(
        state.level_end_force,
        LevelEnd::Continue | LevelEnd::Complete | LevelEnd::Credits
    );
    if is_over && !state.mp_mode && state.darkness_alpha > DARKNESS_SHOWN {
        state.darkness_visible = true;
        state.darkness_alpha = 1.0;
        if state.level_end_force == LevelEnd::Failed {
            state.level_end_force = LevelEnd::Restart;
        }
    }
}

/// G or numpad 0 starts a frag grenade throw in single player
/// (`start_mini_scenario(0)`, the kind 1 pressed). `None` in a
/// multiplayer match, whose grenade keys read the connection's match
/// details, not translated.
fn grenade_keys(state: &mut State, world: &World, code: u32) -> Option<()> {
    if state.mp_mode {
        return None;
    }
    if (code == 71 || code == 96) && crate::held_grenade::start_mini_scenario(state, world, 0.0)? {
        state.held_grenade.pressed_grenade_kind = 1.0;
    }
    Some(())
}

/// The gun of weapon slot `slot` the local player owns, `-1` for
/// none.
fn slot_gun(player: &Player, slot_number: f64) -> Option<f64> {
    let gun = player.weapon_slots.get(slot(slot_number)?)?;
    Some(gun.unwrap_or(-1.0))
}

/// Q: with `Q_KEY_ACTION` 1, the local player takes the most recently
/// chosen slot other than the current gun's that holds a gun (slot 0, the
/// bare hands, always does); otherwise the gun held before the last
/// switch and the current one change places, if the player still holds
/// that gun and it is not a grenade without a slot. A missing character or
/// gun is the original's `TypeError`: `None`.
#[expect(
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "The original compares with `===` and `==` and keeps its branch order"
)]
fn switch_back(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let myid = state.mp_myid;
    if state.q_key_action == 1.0 {
        let player = world.mens.get(slot(myid)?)?;
        let current = if player.curwea == -1.0 {
            0.0
        } else {
            match world.guns.get(slot(player.curwea)?) {
                Some(gun) => gun.wep,
                None => 0.0,
            }
        };
        let order = state.weapon_slot_order.clone();
        for chosen in order {
            if chosen != current {
                let is_held =
                    chosen == 0.0 || slot_gun(world.mens.get(slot(myid)?)?, chosen)? != -1.0;
                if is_held {
                    remember_slot(state, chosen);
                    let gun = if chosen == 0.0 {
                        -1.0
                    } else {
                        slot_gun(world.mens.get(slot(myid)?)?, chosen)?
                    };
                    world.mens.get_mut(slot(myid)?)?.curwea = gun;
                    crate::weapon::changed_gun(state, world, events, myid)?;
                    break;
                }
            }
        }
        return Some(());
    }
    if state.last_gun_b4_psi != -1.0 {
        if state.last_gun_b4_psi < state.gunstotal {
            let index = slot(state.last_gun_b4_psi)?;
            state.mc = ClipRef::Gun(index);
            let gun = world.guns.get(index)?;
            if gun.picken_by == myid
                && !gun.forcars
                && (gun.model != GRENADE_MODEL || gun.wep >= 0.0)
            {
                swap_with_last(state, world, events)?;
            }
        }
    } else {
        swap_with_last(state, world, events)?;
    }
    Some(())
}

/// Model of a frag grenade lying in the level, `grenade_model`.
const GRENADE_MODEL: &str = "item_grenade";

/// The current gun and [`State::last_gun_b4_psi`] change places through
/// the global `i4`.
fn swap_with_last(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let myid = state.mp_myid;
    let player = world.mens.get_mut(slot(myid)?)?;
    state.i4 = player.curwea;
    player.curwea = state.last_gun_b4_psi;
    state.last_gun_b4_psi = state.i4;
    crate::weapon::changed_gun(state, world, events, myid)
}

/// `remember_slot(slot)`: the slot moves to the front of the remembered
/// order, which keeps 20 slots.
#[expect(clippy::float_cmp, reason = "indexOf compares with `===`")]
fn remember_slot(state: &mut State, chosen: f64) {
    let order = &mut state.weapon_slot_order;
    if let Some(found) = order.iter().position(|entry| *entry == chosen) {
        order.remove(found);
    }
    order.insert(0, chosen);
    if order.len() > REMEMBERED_SLOTS {
        order.truncate(REMEMBERED_SLOTS);
    }
}

/// P pauses or resumes a single-player level: the pause panel shows while
/// the local player lives, and a resume restarts the frame clock.
fn pause(
    state: &mut State,
    world: &World,
    events: &mut Events,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.system_non_stop {
        state.system_non_stop = false;
        if !world.mens.get(slot(state.mp_myid)?)?.dead {
            state.esc_menu.pause_panel_shown = true;
            events.push(Event::Screen(ScreenEvent::PausePanelShown(true)));
            events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
        }
    } else {
        state.system_non_stop = true;
        crate::map_load::finish::start_frame_clock(state, &mut *clock);
        if !world.mens.get(slot(state.mp_myid)?)?.dead {
            state.esc_menu.pause_panel_shown = false;
            events.push(Event::Screen(ScreenEvent::PausePanelShown(false)));
            events.push(Event::Screen(ScreenEvent::UpdateGlobalVolume));
        }
    }
    state.main_timeline.level_start.stoped_by_focus = false;
    Some(())
}

/// `update_cur_gun()`: the hero's current gun model, `curA` for the
/// first hero and `curB` for the second, `""` for the bare hands.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn update_cur_gun(state: &mut State, world: &World) -> Option<()> {
    let player = world.mens.get(slot(state.mp_myid)?)?;
    let (first, low, high) = FIRST_HERO;
    let is_first = player.char == first || (player.char >= low && player.char <= high);
    if is_first {
        state.cur_a = gun_model(world, player.curwea)?;
    }
    if player.char == SECOND_HERO {
        state.cur_b = gun_model(world, player.curwea)?;
    }
    Some(())
}

/// The model of gun `index`, `""` when `index` is not above 0.
fn gun_model(world: &World, index: f64) -> Option<String> {
    if index > 0.0 {
        return Some(world.guns.get(slot(index)?)?.model.clone());
    }
    Some(String::new())
}

/// Keys 0 to 9 (and `§`, `` ` ``): 0 puts the gun away, a digit takes the
/// held gun of that weapon slot, while the local player lives and the
/// game runs. The loop variable is the global `i`
/// ([`State::loop_index`]) and the gun the global `mc`.
#[expect(
    clippy::float_cmp,
    reason = "The original compares with `===` and `==`"
)]
fn weapon_keys(state: &mut State, world: &mut World, events: &mut Events, code: u32) -> Option<()> {
    let myid = state.mp_myid;
    let is_alive = world.mens.get(slot(myid)?)?.hea > 0.0;
    let is_weapon_key = (48..=57).contains(&code) || NO_WEAPON_KEYS.contains(&code);
    if !(is_alive && state.system_non_stop && !state.mp_spectator && is_weapon_key) {
        return Some(());
    }
    if code == 48 || NO_WEAPON_KEYS.contains(&code) {
        let player = world.mens.get_mut(slot(myid)?)?;
        if player.curwea != -1.0 {
            state.last_gun_b4_psi = player.curwea;
            remember_slot(state, 0.0);
            world.mens.get_mut(slot(myid)?)?.curwea = -1.0;
            crate::weapon::changed_gun(state, world, events, myid)?;
            update_cur_gun(state, world)?;
        }
        return Some(());
    }
    let wanted = f64::from(code) - 48.0;
    state.loop_index = 0.0;
    while state.loop_index < state.gunstotal {
        let index = slot(state.loop_index)?;
        if world.guns.get(index)?.io {
            state.mc = ClipRef::Gun(index);
            let gun = world.guns.get(index)?;
            let is_mine = gun.picken_by == myid && !gun.forcars;
            let weapon = gun.wep;
            if is_mine
                && weapon == wanted
                && world.mens.get(slot(myid)?)?.curwea != state.loop_index
            {
                state.last_gun_b4_psi = world.mens.get(slot(myid)?)?.curwea;
                remember_slot(state, weapon);
                world.mens.get_mut(slot(myid)?)?.curwea = state.loop_index;
                crate::weapon::changed_gun(state, world, events, myid)?;
                update_cur_gun(state, world)?;
            }
        }
        state.loop_index += 1.0;
    }
    Some(())
}

/// Z toggles slow motion; Page Down ends it and Page Up starts it.
fn slow_motion(state: &mut State, world: &World, code: u32) {
    if code == 90 && !state.key_alt && !state.mp_mode {
        state.key_alt = true;
        if state.timeshift > 0.0 {
            state.timeshift = 0.0;
            flash(state);
        } else {
            start_timeshift(state, world);
        }
    }
    if code == 34 && !state.key_alt && !state.mp_mode {
        state.key_alt = true;
        if state.timeshift > 0.0 {
            state.timeshift = 0.0;
            flash(state);
        }
    }
    if code == 33 && !state.key_alt && !state.mp_mode {
        state.key_alt = true;
        if state.timeshift <= 0.0 {
            start_timeshift(state, world);
        }
    }
}

/// Slow motion starts when it is allowed, the energy suffices and the
/// player lives. A missing player is the original's `TypeError`, which
/// ends the handler: nothing more changes.
fn start_timeshift(state: &mut State, world: &World) {
    if !state.allow_timeshift || state.energy <= TIMESHIFT_COST {
        return;
    }
    let Some(player) = slot(state.mp_myid).and_then(|index| world.mens.get(index)) else {
        return;
    };
    if !player.dead {
        state.energy -= TIMESHIFT_COST;
        state.timeshift = 1.0;
        flash(state);
    }
}

/// The white flash of a slow motion change on high quality.
fn flash(state: &mut State) {
    if state.hq && state.screen_effects {
        state.whitness_alpha += 1.0;
        state.whitness_visible = true;
    }
}

/// C takes the nearest atom the kinetic arm can hold: one of a character
/// on foot that is not the player, of a barrel, of a gun for the hands
/// that is shown, or of a projectile; small enough and within reach of
/// the player's aim; and not a gun the player or a character of another
/// team holds, unless the atom's owner is marked held. A missing element is the original's
/// `TypeError`, which ends the handler: the target found so far stays.
///
/// The loop variable `i` is the global `i`, which [`State`] does not hold;
/// it is left aside.
#[expect(clippy::float_cmp, reason = "The original compares with `==` and `!=`")]
fn take_kinetic_target(state: &mut State, world: &World) -> Option<()> {
    let player = world.mens.get(slot(state.mp_myid)?)?;
    let mut nearest = -1.0;
    let mut atom = 0.0;
    while atom < state.atotal {
        let index = slot(atom)?;
        let alive = world.atoms.aio.get(index).copied().unwrap_or_default();
        if alive.loosely_equals_boolean(true) || alive.loosely_equals_boolean(false) {
            let owner = element(&world.atoms.aof, atom)?;
            let is_in = |base: f64| owner >= base && owner < base + state.owner_range;
            let is_player = is_in(state.owner_base_players);
            let is_barrel = is_in(state.owner_base_barrels);
            let is_gun = is_in(state.owner_base_guns);
            let is_projectile = is_in(state.owner_base_projectiles);
            let is_target =
                (is_player && on_foot(world.mens.get(slot(owner)?)?) && owner != state.mp_myid)
                    || is_barrel
                    || (is_gun && {
                        let gun = world.guns.get(slot(owner - state.owner_base_guns)?)?;
                        !gun.forcars && gun.clip.alpha > 0.0
                    })
                    || is_projectile;
            let radius = element(&world.atoms.arad, atom)?;
            if is_target && radius < KINETIC_RADIUS && radius > 0.0 {
                let distance = dist2_d(
                    element(&world.atoms.ax, atom)?,
                    element(&world.atoms.ay, atom)?,
                    player.tarx,
                    player.tary,
                );
                if distance < radius + KINETIC_REACH {
                    let mut is_free = true;
                    let active = world.atoms.aactive.get(index).copied().unwrap_or_default();
                    if !active.strictly_equals_number(ACTIVE_HELD) && is_gun {
                        let gun = world.guns.get(slot(owner - state.owner_base_guns)?)?;
                        if gun.picken_by != -1.0 && !gun.forcars {
                            let is_mine = gun.picken_by == state.mp_myid;
                            if is_mine || world.mens.get(slot(gun.picken_by)?)?.team != player.team
                            {
                                is_free = false;
                            }
                        }
                    }
                    state.ok = is_free;
                    if is_free && (distance < nearest || nearest == -1.0) {
                        state.cinetic_target = atom;
                        nearest = distance;
                    }
                }
            }
        }
        atom += 1.0;
    }
    Some(())
}

/// `incar==-1`: the character is in no vehicle. A text `incar` compares
/// as the number it reads as.
#[expect(clippy::float_cmp, reason = "The original compares with `==`")]
fn on_foot(character: &Player) -> bool {
    let incar = match &character.incar_text {
        Some(text) => string_to_number(text),
        None => character.incar,
    };
    incar == -1.0
}

/// `trigger_to_key_binds[keyCode]`, where it is not `undefined`: the
/// trigger a key runs. The object holds only numbers and `undefined`.
#[expect(clippy::float_cmp, reason = "A property key matches exactly")]
fn bound_trigger(
    binds: &[(crate::main_timeline::level_start::BindKey, ScriptValue)],
    code: u32,
) -> Option<f64> {
    let (_, value) = binds.iter().find(|(key, _)| {
        matches!(key, crate::main_timeline::level_start::BindKey::Code(bound) if *bound == f64::from(code))
    })?;
    match value {
        ScriptValue::Number(trigger) => Some(*trigger),
        ScriptValue::Undefined | ScriptValue::Null | ScriptValue::Boolean(_) => None,
    }
}

/// `exec_trigger(trigger_to_key_binds[keyCode])`: the trigger a key is
/// bound to runs. The key-down handler first clears its locals
/// `is_t_key` and `is_enter_key`, which only open the chat, a screen
/// this handler leaves out.
fn run_bound_trigger(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    trigger: f64,
) -> Option<()> {
    crate::trigger::exec_trigger(
        &mut crate::trigger::Game {
            state,
            world,
            level,
            events,
            clock: crate::trigger::Clock(clock, None),
        },
        &crate::region::UseTarget::Index(trigger),
    )?;
    Some(())
}

/// A key went up, while a level plays. `None` where the trigger the key
/// is bound to stops the trigger runner.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn key_up(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    code: u32,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    let is_gaming = crate::main_timeline::FrameLabel::from_frame(state.main_timeline_frame)
        == Some(crate::main_timeline::FrameLabel::Gaming);
    if !is_gaming {
        return Some(());
    }
    let start = &state.main_timeline.level_start;
    let bound = bound_trigger(&start.trigger_to_key_binds_up, code);
    if !start.mp_chat_input {
        if let Some(trigger) = bound {
            crate::trigger::shared_clock(clock, |now| {
                run_bound_trigger(state, world, level, events, now, trigger)
            })?;
        }
    }
    if code == 65 || code == 37 {
        state.key_left = false;
    }
    if code == 68 || code == 39 {
        state.key_right = false;
    }
    if code == 87 || code == 38 || code == 32 {
        state.key_up = false;
    }
    if code == 83 || code == 40 {
        state.key_down = false;
    }
    if code == 71 || code == 96 || code == 13 {
        state.key_grenade = false;
    }
    if code == 69 || code == 45 {
        state.key_pick = false;
    }
    if code == 88 {
        state.key_fall = false;
    }
    if code == 90 || code == 34 || code == 33 {
        state.key_alt = false;
    }
    if code == 16 {
        state.key_shift = false;
    }
    if code == 67 {
        state.key_kinetic = false;
    }
    if code == 86 || code == 8 {
        state.key_grab = false;
    }
    Some(())
}

/// The fire button went down: nothing while a confirm dialog, the menu,
/// the log panel, the settings, the second panel or the sticker panel
/// shows; else, inside the anti-tamper check
/// ([`crate::frame::var_change_prevent_start`],
/// [`crate::frame::var_change_prevent_end`]), the fire button counts as
/// pressed unless the click only closes the pause panel
/// (`Disable_next_click`, set where the page regains the focus) or a
/// mouse down was seen, and the next click counts again. The block of a
/// click near the stage's top is empty in the original. `None` where the
/// original throws (no log panel) or the check stops.
///
/// # Incomplete
/// In a multiplayer match, the loop over the hero slots while the second
/// panel shows (a `dead_candidate`: the handler returned at its start
/// while that panel shows) and the team buttons of game mode 3, which
/// hit-test their clips at the mouse, stop.
#[expect(
    clippy::collapsible_else_if,
    reason = "Keep the original nested tests and empty branch"
)]
pub fn mouse_down(
    state: &mut State,
    world: &World,
    level: &Level,
    events: &mut Events,
) -> Option<()> {
    if state.esc_menu.confirm_shown
        || state.frame_close.menu_shown
        || state.main_timeline.mp_logs_shown?
        || state.respawn.settings_shown
        || state.frame_close.panel_shown
        || state.main_timeline.sticker_panel == Some(true)
    {
        return Some(());
    }
    crate::frame::var_change_prevent_start(state, world, level)?;
    let start = &mut state.main_timeline.level_start;
    if start.disable_next_click && state.esc_menu.pause_panel_shown {
    } else {
        if !start.mouse_down_seen {
            state.is_fire_held = true;
            state.fire_press_pending = true;
        }
    }
    state.main_timeline.level_start.disable_next_click = false;
    if state.mp_mode {
        if state.frame_close.panel_shown {
            return None;
        }
        if state.game_mode == TEAM_BUTTONS_MODE {
            return None;
        }
    }
    crate::frame::var_change_prevent_end(state, world, level, events)
}

/// The game mode whose HUD shows the team buttons a click can press.
const TEAM_BUTTONS_MODE: f64 = 3.0;

/// The fire button went up.
pub fn mouse_up(state: &mut State) {
    state.is_fire_held = false;
}

/// The pointer moved.
pub fn mouse_move(state: &mut State) {
    crate::main_timeline::mouse_move_handler(state);
}
