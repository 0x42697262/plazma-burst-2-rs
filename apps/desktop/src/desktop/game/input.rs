//! The original's keyboard and mouse handlers, for the statements that
//! write simulation state.
//!
//! The key-down handler `$M10eAо` (frame2.js:26125–27620), the key-up
//! handler `k_up` (27768–27837), the mouse-down handler `$1ТoОH`
//! (27839–28107), `m_release` (28108–28112) and `mouseMoveHandler`
//! (3808–3811). The branch translated here is the one a level takes while
//! the chat is closed (27182). Left out, because they are not translated
//! or touch only screens: the anti-tamper calls at each handler's start and
//! end (`$pМоcT`, `$oеeес`), the key binds of triggers (26352–26357,
//! 27788–27791), the grenade start `$HpООАA` (27221–27249), the Q weapon
//! switch (27306–27362), the pause key P (27364–27390), the weapon keys
//! 0 to 9 (27552–27613), and the sounds the slow motion keys play.
use pb2_game::atom::{World, element, slot};
use pb2_game::contact::{LevelEnd, Player, State};
use pb2_game::physics::dist2_d;
use pb2_game::script_value::string_to_number;
use winit::keyboard::KeyCode;

/// Globals the handlers write that [`State`] does not hold.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Keys {
    /// `$eO1Мс`: a slow motion key is down, so holding it toggles once.
    pub(crate) key_alt: bool,
    /// `$MрAОО`: the grenade key is down.
    pub(crate) key_grenade: bool,
}

/// The browser's `keyCode` of a key, as the handlers compare it.
pub(crate) fn key_code(key: KeyCode) -> Option<u32> {
    let code = match key {
        KeyCode::Backspace => 8,
        KeyCode::Enter | KeyCode::NumpadEnter => 13,
        KeyCode::ShiftLeft | KeyCode::ShiftRight => 16,
        KeyCode::Space => 32,
        KeyCode::PageUp => 33,
        KeyCode::PageDown => 34,
        KeyCode::ArrowLeft => 37,
        KeyCode::ArrowUp => 38,
        KeyCode::ArrowRight => 39,
        KeyCode::ArrowDown => 40,
        KeyCode::Insert => 45,
        KeyCode::KeyA => 65,
        KeyCode::KeyC => 67,
        KeyCode::KeyD => 68,
        KeyCode::KeyE => 69,
        KeyCode::KeyG => 71,
        KeyCode::KeyR => 82,
        KeyCode::KeyS => 83,
        KeyCode::KeyV => 86,
        KeyCode::KeyW => 87,
        KeyCode::KeyX => 88,
        KeyCode::KeyZ => 90,
        KeyCode::Numpad0 => 96,
        _ => return None,
    };
    Some(code)
}

/// Energy one use of slow motion costs, and the least it needs.
///
/// Original: literals in `$M10eAо`, game/scripts/frame2.js:27427–27430
const TIMESHIFT_COST: f64 = 10.0;

/// Opacity above which the death screen counts as shown.
///
/// Original: literal in `$M10eAо`, game/scripts/frame2.js:27200
const DARKNESS_SHOWN: f64 = 0.02;

/// Atoms smaller than this the kinetic arm can take.
///
/// Original: literal in `$M10eAо`, game/scripts/frame2.js:27511
const KINETIC_RADIUS: f64 = 16.0;

/// Reach of the kinetic arm beyond an atom's radius.
///
/// Original: literal in `$M10eAо`, game/scripts/frame2.js:27516
const KINETIC_REACH: f64 = 40.0;

/// An atom whose owner is active with this value is held by nothing.
///
/// Original: literal in `$M10eAо`, game/scripts/frame2.js:27519
const ACTIVE_HELD: f64 = 1000.0;

/// A key went down.
///
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27189–27219
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27302–27303
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27396–27403
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27487–27488
pub(crate) fn key_down(state: &mut State, world: &World, keys: &mut Keys, code: u32) {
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
    if state.system_non_stop && !state.mp_spectator && (code == 86 || code == 8) {
        state.key_grab = true;
    }
    if code == 83 || code == 40 {
        state.key_down = true;
    }
    if code == 71 || code == 96 || code == 13 {
        keys.key_grenade = true;
    }
    if code == 69 || code == 45 {
        state.key_pick = true;
    }
    if code == 88 {
        state.key_fall = true;
    }
    slow_motion(state, world, keys, code);
    if code == 16 {
        state.key_shift = true;
    }
    if state.kinetic_module_enabled && code == 67 && !state.key_kinetic {
        state.key_kinetic = true;
        state.cinetic_target = -1.0;
        take_kinetic_target(state, world);
    }
}

/// Space or R after a failed level asks for its restart.
///
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27196–27211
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

/// Z toggles slow motion; Page Down ends it and Page Up starts it.
///
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27405–27486
fn slow_motion(state: &mut State, world: &World, keys: &mut Keys, code: u32) {
    if code == 90 && !keys.key_alt && !state.mp_mode {
        keys.key_alt = true;
        if state.timeshift > 0.0 {
            state.timeshift = 0.0;
            flash(state);
        } else {
            start_timeshift(state, world);
        }
    }
    if code == 34 && !keys.key_alt && !state.mp_mode {
        keys.key_alt = true;
        if state.timeshift > 0.0 {
            state.timeshift = 0.0;
            flash(state);
        }
    }
    if code == 33 && !keys.key_alt && !state.mp_mode {
        keys.key_alt = true;
        if state.timeshift <= 0.0 {
            start_timeshift(state, world);
        }
    }
}

/// Slow motion starts when it is allowed, the energy suffices and the
/// player lives. A missing player is the original's `TypeError`, which
/// ends the handler: nothing more changes.
///
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27425–27439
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
///
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27417–27420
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
///
/// Original: block in `$M10eAо`, game/scripts/frame2.js:27500–27550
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

/// A key went up.
///
/// Original: block in `k_up`, game/scripts/frame2.js:27793–27815
/// Original: block in `k_up`, game/scripts/frame2.js:27825–27833
pub(crate) fn key_up(state: &mut State, keys: &mut Keys, code: u32) {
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
        keys.key_grenade = false;
    }
    if code == 69 || code == 45 {
        state.key_pick = false;
    }
    if code == 88 {
        state.key_fall = false;
    }
    if code == 90 || code == 34 || code == 33 {
        keys.key_alt = false;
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
}

/// The fire button went down.
///
/// Original: block in `$1ТoОH`, game/scripts/frame2.js:27857–27861
pub(crate) fn mouse_down(state: &mut State) {
    state.is_fire_held = true;
    state.fire_press_pending = true;
}

/// The fire button went up.
///
/// Original: `m_release`, game/scripts/frame2.js:28108–28112
pub(crate) fn mouse_up(state: &mut State) {
    state.is_fire_held = false;
}

/// The pointer moved.
///
/// Original: `mouseMoveHandler`, game/scripts/frame2.js:3808–3811
pub(crate) fn mouse_move(state: &mut State) {
    pb2_game::main_timeline::mouse_move_handler(state);
}
