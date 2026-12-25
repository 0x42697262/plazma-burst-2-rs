//! The part of `PlayerLogic` before a shot: a pending shot without a gun,
//! dropping the gun and the sword's recovery.
use crate::atom::{ElementKey, World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::contact::{Event, Events, Player, State, Subject, js_min};
use crate::script_value::ScriptValue;
use crate::weapon::changed_gun;
use pb2_js_number::{js_cos, js_sin};

/// Factor of the speeds `RELIABLE_THROW_GUN` sends: `$ММ.$MеМMА`.
///
/// Original: `$ММ.$MеМMА`, game/scripts/libs/flash.js:178–178
const NETWORK_SPEED_SCALE: f64 = 5.0;

/// Milliseconds a shot the server announced is still fired.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35505–35505
const MUST_SHOOT_TIME: f64 = 500.0;

/// One entry of `temp_ignore_gun_pick` (`$1pTМc`, frame2.js:2192): a
/// gun the local player dropped and the `getTimer()` of the drop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IgnoredGunPick {
    /// Index of the gun in `guns`, the object the entry's `mc` holds.
    pub gun: usize,
    /// `getTimer()` when it was dropped.
    pub timer: f64,
}

fn character(state: &State, world: &World) -> Option<Player> {
    world.mens.get(state.mc.character()?).cloned()
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Keep the local player from picking `gun` up again for a second.
///
/// Original: `$OOcoA`, game/scripts/frame2.js:2193–2206
/// Flash: `IgnoreGunPickTemp`, `flash/pb2_re34_fla/MainTimeline.as:6908`
pub(crate) fn ignore_gun_pick_temp(state: &mut State, gun: usize, clock: &dyn Fn() -> f64) {
    for entry in &mut state.temp_ignore_gun_pick {
        if entry.gun == gun {
            entry.timer = clock();
            return;
        }
    }
    state.temp_ignore_gun_pick.push(IgnoredGunPick {
        gun,
        timer: clock(),
    });
}

/// From the pending shot to the sword's recovery, for `mc`, player
/// `index`. `clock` is `getTimer()`. Returns whether the original goes
/// on to the fire block at frame2.js:35510, which sits in the same
/// `if(!brk_arms)` block as the recovery. `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35427–35509
///
/// # Quirk
/// `fire_pending` (`$pо1НО`) is only ever set `false` (frame2.js:7312,
/// 8903, 35431), so the shot at 35427–35432 never fires: a
/// `dead_candidate`, translated as it stands.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparisons and nested tests"
)]
pub fn prepare_shot(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<bool> {
    let mut reaches_fire = false;
    let mover = character_mut(state, world)?;
    if mover.fire_pending {
        if mover.curwea == -1.0 {
            mover.act_fire = true;
            mover.fire_pending = false;
        }
    }
    let mover = character(state, world)?;
    if (mover.real_hea > 0.0 || mover.last_shoot_chance) && mover.stability > -1.0 {
        let wants_drop =
            (index == state.mp_myid && !state.mp_spectator && state.key_grab) || mover.brk_arms;
        if wants_drop {
            if mover.incar == -1.0 {
                if mover.curwea != -1.0 {
                    if mover.can_drop_guns {
                        if may_drop(state, world, &mover)? {
                            drop_gun(state, world, events, index, clock)?;
                        }
                    }
                }
            }
        }
        if !mover.brk_arms {
            recover_sword(state, world, clock)?;
            reaches_fire = true;
        }
    }
    Some(reaches_fire)
}

/// `!mc2.isplayer||(guns[mc.curwea].picken_by===mp_myid&&!mp_spectator)
/// ||!mp_mode`, where `mc2` is whatever the global holds: a gun or a
/// barrel has no `isplayer`. `None` while `mc2` holds a value this crate does not
/// model, where reading `isplayer` of `undefined` would throw.
///
/// Original: condition in `$0Мpеol`, game/scripts/frame2.js:35441–35441
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn may_drop(state: &State, world: &World, mover: &Player) -> Option<bool> {
    let subject_is_player = match state.mc2? {
        Subject::Character(other) => world.mens.get(other)?.isplayer,
        Subject::Gun(_) | Subject::Barrel(_) | Subject::Vehicle(_) | Subject::Decor(_) => false,
    };
    if !subject_is_player {
        return Some(true);
    }
    let held = world.guns.get(slot(mover.curwea)?)?;
    Some((held.picken_by == state.mp_myid && !state.mp_spectator) || !state.mp_mode)
}

/// Let go of the gun in hand, throwing it along the aim unless the arms
/// are cut off, and tell the server when it is the local player's.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35442–35488
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn drop_gun(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mover = character(state, world)?;
    let gun_slot = slot(mover.curwea)?;
    state.mc2 = Some(Subject::Gun(gun_slot));
    crate::gun_pickup::set_picken_by(state, world, events, gun_slot, -1.0)?;
    let gun = world.guns.get(gun_slot)?;
    let (first, second, gun_id) = (gun.b_p1, gun.b_p2, gun.idd);
    if index == state.mp_myid && state.key_grab {
        ignore_gun_pick_temp(state, gun_slot, clock);
    }
    if !mover.brk_arms {
        let atoms = &mut world.atoms;
        add(&mut atoms.atox, first, js_sin(mover.ang) * 7.0)?;
        add(&mut atoms.atoy, first, js_cos(mover.ang) * 7.0 - 2.0)?;
        add(&mut atoms.atox, second, js_sin(mover.ang) * 1.0)?;
        add(&mut atoms.atoy, second, js_cos(mover.ang) * 1.0 + 2.0)?;
        add(&mut atoms.ax, first, mover.side * 20.0)?;
        add(&mut atoms.ax, second, mover.side * 20.0)?;
        if index == state.mp_myid {
            events.push(Event::SendThrowGun(
                gun_id,
                [
                    element(&atoms.ax, first)?,
                    element(&atoms.ay, first)?,
                    element(&atoms.atox, first)? * NETWORK_SPEED_SCALE,
                    element(&atoms.atoy, first)? * NETWORK_SPEED_SCALE,
                    element(&atoms.ax, second)?,
                    element(&atoms.ay, second)?,
                    element(&atoms.atox, second)? * NETWORK_SPEED_SCALE,
                    element(&atoms.atoy, second)? * NETWORK_SPEED_SCALE,
                ],
            ));
        }
    }
    wake_up_atom(world, first, SleepTimer::Reset)?;
    wake_up_atom(world, second, SleepTimer::Reset)?;
    character_mut(state, world)?.curwea = -1.0;
    changed_gun(state, world, events, index)
}

fn add(list: &mut [f64], atom: impl ElementKey, amount: f64) -> Option<()> {
    *list.get_mut(slot(atom)?)? += amount;
    Some(())
}

/// Recharge the sword swing, faster in single player, and fire a shot
/// the server announced in the last half second.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35492–35508
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn recover_sword(state: &State, world: &mut World, clock: &dyn Fn() -> f64) -> Option<()> {
    let speed = state.thispulspeed;
    let mover = character_mut(state, world)?;
    if mover.sword_spam_strength < 1.0 {
        if state.mp_mode {
            mover.sword_spam_strength = js_min(1.0, mover.sword_spam_strength + speed * 0.3);
        } else {
            mover.sword_spam_strength = js_min(1.0, mover.sword_spam_strength + speed * 0.65);
        }
    }
    if let ScriptValue::Number(announced) = mover.mp_must_shoot_once {
        if announced > clock() - MUST_SHOOT_TIME {
            mover.act_fire = true;
        }
    }
    Some(())
}
