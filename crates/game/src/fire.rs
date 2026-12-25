//! The fire block of `PlayerLogic` (frame2.js:35510–35911): a held gun
//! shoots, a defibrillator heals, the psi blade boosts and swings, and
//! the weapon pause runs down while the trigger is up.
use crate::alert::p_alert;
use crate::atom::{ElementKey, World, element, slot};
use crate::contact::{Event, Events, Player, Sound, State, Subject, js_max, js_min};
use crate::death::SWORDS;
use crate::heal::heal_gun_applied;
use crate::map_load::level::Level;
use crate::physics::{dist2_d, get_lite_phys};
use crate::projectile::go_to_and_stop;
use crate::projectile::{
    ChildPlace, ClipLayer, ProjectileBatch, dispose_projectile, ignore_character, inwater_at,
    new_bullet, nextpul, projectile_mut, put, tracked,
};
use crate::script_value::ScriptValue;
use crate::shot::{Aim, apply_recoil, is_fast_firing, shoot_bullet};
use crate::trace::{ThinRectangles, trace_line_f_nopushers};
use alloc::vec;
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_sin};

/// `curwea` of a character holding no gun.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35512–35512
const NO_GUN: f64 = -1.0;

/// `netcode` from which a remote player's shots are not simulated here.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35520–35520
const SYNCED_NETCODE: f64 = 3.0;

/// `stat_class` of the defibrillator.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35521–35521
const DEFIBRILLATOR: f64 = 7.0;

/// Milliseconds a shot correction from the server stays usable.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35589–35589
const SHOT_CORRECTION_AGE: f64 = 1000.0;

/// Milliseconds between the start points tried along the shooter's path.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35606–35606
const CORRECTION_STEP: f64 = 16.0;

/// Multiplier of a heal's power in its network message, `$ММ.$Мссe1o`.
///
/// Original: `$ММ.$Мссe1o`, game/scripts/libs/flash.js:191–191
const NETWORK_POWER_SCALE: f64 = 100.0;

/// Frame a gun's clip shows after a shot.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35726–35727
const FIRED_FRAME: f64 = 2.0;

/// Lifetime of a sword swing in ticks.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35871–35871
const SWORD_LIFE: f64 = 6.0;

/// Projectile class of a sword swing.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35876–35876
const SWORD_CLASS: f64 = 3.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

fn atom_speed(list: &mut [f64], atom: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// The fire block for `mc`, player `player_index`. `clock` is
/// `getTimer()`, read where the original reads it. `None` where the original throws, and where the trigger
/// runner [`crate::trigger::exec_trigger`] stops in a gun's `onshot`
/// trigger (frame2.js:35540).
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35510–35911
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparisons and nested tests"
)]
pub fn update_fire(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    player_index: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    if mover.act_fire && mover.wep_pause <= 0.0 {
        let is_unarmed = mover.curwea == NO_GUN;
        if !is_unarmed {
            fire_gun(state, world, level, events, clock, player_index)?;
        }
        let mover = character(state, world)?;
        if is_unarmed && mover.incar == -1.0 {
            if mover.arm1_psi_visible {
                swing_psi_blade(state, world, events, player_index)?;
            }
        }
    } else {
        let speed = state.thispulspeed;
        let mover = character_mut(state, world)?;
        mover.melee_ani += PI / 2.0;
        mover.melee_tim = PI * 2.0 + 1.0;
        if mover.wep_pause > 0.0 {
            mover.wep_pause -= 0.4 * speed;
        }
    }
    Some(())
}

/// `!mp_mode||netcode<3||!isplayer||(idd===mp_myid&&!mp_spectator)`:
/// the shot is simulated here, as the original tests it at
/// frame2.js:35520 and 35677.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn is_simulated_here(state: &State, mover: &Player) -> bool {
    !state.mp_mode
        || state.netcode < SYNCED_NETCODE
        || !mover.isplayer
        || (mover.idd == state.mp_myid && !state.mp_spectator)
}

/// The held gun `guns[curwea]`, now `mc2`, fires when it is ready, its
/// script allows it, it suits being on foot or in a vehicle, the shot is
/// simulated here and a defibrillator's holder lives.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35515–35733
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn fire_gun(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    player_index: f64,
) -> Option<()> {
    let weapon = slot(character(state, world)?.curwea)?;
    state.mc2 = Some(Subject::Gun(weapon));
    let gun = world.guns.get(weapon)?;
    let mover = character(state, world)?;
    if gun.ready {
        let is_allowed = gun
            .can_shoot
            .is_none_or(|script| crate::gun_script::can_shoot(script, gun));
        if is_allowed {
            let suits =
                (gun.forcars && mover.incar != -1.0) || (!gun.forcars && mover.incar == -1.0);
            if suits {
                if is_simulated_here(state, mover) || is_fast_firing(state, gun) {
                    let holder_lives = slot(gun.picken_by)
                        .and_then(|holder| world.mens.get(holder))
                        .is_some_and(|holder| !holder.dead);
                    let is_usable = gun.stat_class != DEFIBRILLATOR
                        || (gun.stat_class == DEFIBRILLATOR && holder_lives);
                    if is_usable {
                        shoot(state, world, level, events, clock, (player_index, weapon))?;
                    }
                }
            }
        }
    }
    Some(())
}

/// The shot: wake bots near the muzzle, run the gun's trigger, spread the
/// aim, fire each bullet, send them, recoil, heal for a defibrillator,
/// and start the reload with the firing sound.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35522–35731
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons, nested tests and its test without effect"
)]
fn shoot(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    owners: (f64, usize),
) -> Option<()> {
    let (player_index, weapon) = owners;
    let muzzle = world.guns.get(weapon)?.b_p2;
    let (muzzle_horizontal, muzzle_vertical) = (
        element(&world.atoms.ax, muzzle)?,
        element(&world.atoms.ay, muzzle)?,
    );
    p_alert(state, world, muzzle_horizontal, muzzle_vertical)?;
    let mover = character(state, world)?;
    if mover.hea <= 0.0 {
        if mover.idd == state.mp_myid {}
    }
    if world.guns.get(weapon)?.onshot.is_not_strictly_minus_one() {
        state.trigger_player_initiator = player_index;
        if player_index == state.mp_myid || !character(state, world)?.isplayer {
            let onshot = world.guns.get(weapon)?.onshot.clone();
            let ran = crate::trigger::exec_trigger(
                &mut crate::trigger::Game {
                    state,
                    world,
                    level,
                    events,
                    clock: crate::trigger::Clock(clock),
                },
                &onshot,
            )?;
            if ran {
                if player_index == state.mp_myid && state.mp_mode {
                    events.push(Event::Trigger(
                        crate::trigger::events::TriggerEvent::SendGunTrigger(onshot),
                    ));
                }
            }
        }
    }
    let gun = world.guns.get(weapon)?;
    state.horizontal_contact = (state.random()? * 2.0 - 1.0) * gun.av * gun.av * 2.0;
    let gun = world.guns.get_mut(weapon)?;
    gun.av += gun.stat_averange_add;
    let gun = world.guns.get(weapon)?.clone();
    let mover = character(state, world)?;
    if mover.stability < 0.5 {
        state.xx = state.horizontal_contact - PI / 2.0 - gun.rotation / 180.0 * PI;
    } else {
        state.xx = state.horizontal_contact + mover.ang + PI;
    }
    character_mut(state, world)?.mp_must_shoot_once = ScriptValue::Undefined;
    let mover = character(state, world)?.clone();
    let is_synced =
        mover.idd == state.mp_myid && !state.mp_spectator && !is_fast_firing(state, &gun);
    let mut batch = ProjectileBatch {
        is_named: true,
        values: vec![mover.curwea],
    };
    let shooter = state.mc.character()?;
    let mut bullet = 0.0;
    while bullet < gun.stat_count {
        let (horizontal, vertical) = bullet_start(state, world, player_index, &gun, clock)?;
        let angle = state.xx
            + gun.stat_averange / gun.stat_count * bullet
            + state.random()? * gun.stat_averange / gun.stat_count
            - gun.stat_averange / 2.0;
        let aim = Aim {
            angle,
            horizontal,
            vertical,
        };
        shoot_bullet(
            state,
            world,
            events,
            (weapon, shooter),
            aim,
            (Some(&mut batch), is_synced),
            clock,
        )?;
        bullet += 1.0;
    }
    if is_synced {
        events.push(Event::SendProjectileBatch(batch.values));
    }
    if is_simulated_here(state, &mover) {
        let angle = state.xx;
        apply_recoil(world, shooter, weapon, angle)?;
    }
    if gun.stat_class == DEFIBRILLATOR {
        heal_touched(state, world, events, weapon, clock)?;
    }
    let gun = world.guns.get_mut(weapon)?;
    gun.ready = false;
    gun.floatframe = FIRED_FRAME;
    crate::gun_frame::goto_and_stop(state, world, events, weapon, FIRED_FRAME)?;
    let gun = world.guns.get(weapon)?;
    if gun.has_sound {
        let (horizontal, vertical) = (gun.position_horizontal, gun.position_vertical);
        crate::positioned_sound::place_sound(
            state,
            events,
            horizontal,
            vertical,
            crate::positioned_sound::Listing::Listed,
        )?;
        events.push(Event::PlayGunSound(
            crate::atom::index_value(weapon)?,
            horizontal,
            vertical,
        ));
    }
    Some(())
}

/// Where a bullet starts: at the muzzle, moved by the network offset for
/// a remote player, or in favor-the-shooter matches at the position the
/// server sent when the shooter could have been there.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35580–35662
///
/// # Quirk
/// Where the shooter is a remote player with a fresh correction and
/// both health values are above zero, the original reads the loop's
/// `let $сНc0OМ` (frame2.js:35640) before its declaration at 35664 and
/// throws a `ReferenceError`; this returns `None` there.
#[expect(
    clippy::float_cmp,
    clippy::unnecessary_semicolon,
    reason = "Keep the original exact comparisons; the semicolon marks a statement"
)]
fn bullet_start(
    state: &mut State,
    world: &World,
    player_index: f64,
    gun: &crate::integration::Gun,
    clock: &dyn Fn() -> f64,
) -> Option<(f64, f64)> {
    let mover = character(state, world)?.clone();
    let muzzle = (
        element(&world.atoms.ax, gun.b_p2)?,
        element(&world.atoms.ay, gun.b_p2)?,
    );
    let mut start = (0.0, 0.0);
    if state.mp_mode && player_index != state.mp_myid && mover.isplayer {
        if state.mp_favor_the_shooter {
            let fresh = mover
                .mp_shot_correct
                .filter(|correction| correction.time > clock() - SHOT_CORRECTION_AGE);
            if let Some(correction) = fresh {
                let body = (
                    element(&world.atoms.ax, mover.b_body)?,
                    element(&world.atoms.ay, mover.b_body)?,
                );
                let sent = (correction.position_horizontal, correction.position_vertical);
                let thin = ThinRectangles::Test;
                let is_seen =
                    trace_line_f_nopushers(state, sent.0, sent.1, muzzle.0, muzzle.1, thin)?
                        || trace_line_f_nopushers(state, sent.0, sent.1, body.0, body.1, thin)?
                        || (trace_line_f_nopushers(state, body.0, sent.1, body.0, body.1, thin)?
                            && trace_line_f_nopushers(
                                state, body.0, sent.1, sent.0, sent.1, thin,
                            )?)
                        || mover.hea <= 0.0;
                if is_seen {
                    state.xx = correction.angle;
                    start = start_on_path(state, world, &mover, gun, correction)?;
                }
                if mover.real_hea > 0.0 && mover.hea > 0.0 {
                    return None;
                };
            } else {
                start = muzzle;
            }
        } else {
            start = (muzzle.0 - mover.mp_offset_x, muzzle.1 - mover.mp_offset_y);
        }
    } else {
        start = muzzle;
    }
    Some(start)
}

/// The sent position when the shooter's path within its ping passes near
/// it with a clear line, else 60 units from the muzzle toward it. The
/// function's `var` locals (`step`, the side, the distance, the limit and
/// the flag) are written before they are read.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35600–35633
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn start_on_path(
    state: &mut State,
    world: &World,
    mover: &Player,
    gun: &crate::integration::Gun,
    correction: crate::contact::ShotCorrection,
) -> Option<(f64, f64)> {
    let atoms = &world.atoms;
    let muzzle = (element(&atoms.ax, gun.b_p2)?, element(&atoms.ay, gun.b_p2)?);
    let body_speed = (
        element(&atoms.atox, mover.b_body)?,
        element(&atoms.atoy, mover.b_body)?,
    );
    let sent = (correction.position_horizontal, correction.position_vertical);
    let mut start = (0.0, 0.0);
    let limit = js_min(mover.ping + state.mp_ping2, 400.0) + 32.0;
    let mut is_searching = true;
    let mut distance = f64::NAN;
    let mut step = 0.0;
    while step <= limit && is_searching {
        let mut side = -1.0;
        while side <= 1.0 && is_searching {
            if step > 0.0 || side == -1.0 {
                let point = (
                    muzzle.0 + body_speed.0 * step / 1000.0 * 30.0 * side,
                    muzzle.1 + body_speed.1 * step / 1000.0 * 30.0 * side,
                );
                distance = dist2_d(sent.0, sent.1, point.0, point.1);
                let reach = if mover.hea <= 0.0 {
                    400.0
                } else {
                    200.0
                };
                if distance < js_max(60.0, state.mp_ping2 + 60.0) + reach {
                    if step == 0.0
                        || mover.hea <= 0.0
                        || trace_line_f_nopushers(
                            state,
                            muzzle.0,
                            muzzle.1,
                            point.0,
                            point.1,
                            ThinRectangles::Test,
                        )?
                    {
                        start = sent;
                        is_searching = false;
                        break;
                    }
                }
            }
            side += 2.0;
        }
        step += CORRECTION_STEP;
    }
    if is_searching {
        start = (
            (sent.0 - muzzle.0) / distance * 60.0 + muzzle.0,
            (sent.1 - muzzle.1) / distance * 60.0 + muzzle.1,
        );
    }
    Some(start)
}

/// The defibrillator heals every character whose body is near the
/// shooter's first arm, and tells the server in multiplayer. The global
/// `i3` is the loop variable.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35680–35723
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn heal_touched(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    weapon: usize,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let shooter = state.mc.character()?;
    state.i3 = 0.0;
    while state.i3 < state.playerstotal {
        let other = world.mens.get(slot(state.i3)?)?;
        if other.io {
            if other.can_be_hit {
                let mover = world.mens.get(shooter)?;
                let atoms = &world.atoms;
                let arm = (
                    element(&atoms.ax, mover.b_arm1)?,
                    element(&atoms.ay, mover.b_arm1)?,
                );
                let body = (
                    element(&atoms.ax, other.b_body)?,
                    element(&atoms.ay, other.b_body)?,
                );
                let is_near = arm.0 > body.0 - 60.0
                    && arm.0 < body.0 + 60.0
                    && arm.1 > body.1 - 40.0
                    && arm.1 < body.1 + 80.0;
                if is_near {
                    heal_one(state, world, events, (weapon, shooter), clock)?;
                }
            }
        }
        state.i3 += 1.0;
    }
    Some(())
}

/// Heal character `i3` and report the heal.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35689–35722
#[expect(
    clippy::float_cmp,
    clippy::nonminimal_bool,
    reason = "Keep the original exact comparisons and its four alternatives"
)]
fn heal_one(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    owners: (usize, usize),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (weapon, shooter) = owners;
    let gun = world.guns.get(weapon)?.clone();
    let mover = world.mens.get(shooter)?;
    let (shooter_idd, isplayer) = (mover.idd, mover.isplayer);
    let is_mine = shooter_idd == state.mp_myid;
    if (state.mp_mode && is_mine)
        || (state.mp_mode && !state.mp_favor_the_shooter)
        || !state.mp_mode
        || !isplayer
    {
        let target = state.i3;
        heal_gun_applied(
            state,
            world,
            events,
            target,
            shooter,
            (gun.stat_power, false, gun.idd),
            clock,
        )?;
    }
    if state.mp_mode && state.mp_favor_the_shooter && is_mine {
        let me_dying = world.mens.get(slot(state.mp_myid)?)?.dying;
        if state.i3 != state.mp_myid || me_dying {
            if state.netcode < SYNCED_NETCODE {
                events.push(Event::AnnounceHeal(state.i3, gun.stat_power, gun.idd));
            } else {
                let respawns = world.mens.get(slot(state.i3)?)?.respawns;
                events.push(Event::SendHealPlayer(
                    gun.stat_power * NETWORK_POWER_SCALE,
                    gun.idd,
                    state.i3,
                    respawns,
                ));
            }
        }
    }
    Some(())
}

/// The unarmed character's psi blade: a boost upward in the air, the
/// swing timers, and a swing when enough time has passed.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35739–35901
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn swing_psi_blade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
) -> Option<()> {
    state.xx = character(state, world)?.ang + PI;
    state.yy = js_cos(state.xx);
    state.xx = js_sin(state.xx);
    let mover = character(state, world)?;
    let is_boosting = !mover.stand
        && element(&world.atoms.atoy, mover.b_body)? < 0.0
        && !mover.dying
        && mover.boost > 0.0;
    if is_boosting {
        boost(state, world)?;
    }
    let speed = state.thispulspeed;
    let mover = character_mut(state, world)?;
    mover.melee_ani += 0.4 * speed;
    mover.melee_tim += 0.4 * speed;
    if mover.melee_ani > PI * 2.0 {
        mover.melee_ani -= PI * 2.0;
    }
    if mover.melee_tim > PI {
        if mover.sword_spam_strength >= 1.0 {
            mover.melee_tim = 0.0;
            swing(state, world, events, player_index)?;
        }
    }
    Some(())
}

/// The blade's boost: the charge pushes the character and its upper
/// atoms along the aim.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35748–35799
fn boost(state: &mut State, world: &mut World) -> Option<()> {
    let speed = state.thispulspeed;
    state.xx2 = 0.33;
    let mover = character_mut(state, world)?;
    state.xx2 *= mover.boost;
    mover.boost = js_max(0.0, mover.boost - 0.45 * speed * state.xx2);
    state.xx2 *= 2.0;
    state.xx2 *= js_min(1.0, mover.mobility);
    state.xx *= state.boost_mult;
    mover.tox -= state.xx * state.xx2 * speed;
    mover.toy -= state.yy * state.xx2 * speed;
    if get_lite_phys(state.lite_phys) {
        state.xx2 *= state.boost_low_physics;
    } else {
        state.xx2 *= state.boost_high_physics;
    }
    let mover = character(state, world)?.clone();
    let push = (state.xx * state.xx2 * speed, state.yy * state.xx2 * speed);
    let atoms = &mut world.atoms;
    for (atom, weight) in [
        (mover.b_body, 2.0),
        (mover.b_head_start, 2.0),
        (mover.b_head_end, 2.0),
    ] {
        *atom_speed(&mut atoms.atox, atom)? -= push.0 * weight;
        *atom_speed(&mut atoms.atoy, atom)? -= push.1 * weight;
    }
    for atom in [mover.b_arm1, mover.b_arm2] {
        *atom_speed(&mut atoms.atox, atom)? -= push.0;
        *atom_speed(&mut atoms.atoy, atom)? -= push.1;
    }
    Some(())
}

/// The next swing sound: the one after `last_psi`, then the draw picks
/// which of the other two comes next.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35813–35837
#[expect(
    clippy::float_cmp,
    reason = "The original compares loosely, both numbers"
)]
fn swing_sound(state: &mut State, events: &mut Events, position: (f64, f64)) -> Option<()> {
    let (horizontal, vertical) = position;
    if state.last_psi == 1.0 {
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::Psi1,
            horizontal,
            vertical - 50.0,
        )?;
        if state.random()? > 0.5 {
            state.last_psi = 2.0;
        } else {
            state.last_psi = 3.0;
        }
    } else if state.last_psi == 2.0 {
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::Psi2,
            horizontal,
            vertical - 50.0,
        )?;
        if state.random()? > 0.5 {
            state.last_psi = 1.0;
        } else {
            state.last_psi = 3.0;
        }
    } else {
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::Psi3,
            horizontal,
            vertical - 50.0,
        )?;
        if state.random()? > 0.5 {
            state.last_psi = 1.0;
        } else {
            state.last_psi = 2.0;
        }
    }
    Some(())
}

/// A swing: the sound, and a short-lived sword projectile in slot
/// `pulscur` from the body along the aim.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35811–35899
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn swing(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    let position = (mover.position_horizontal, mover.position_vertical);
    swing_sound(state, events, position)?;
    let index = state.pulscur;
    dispose_projectile(state, world, events, index)?;
    events.push(Event::AddProjectileClip(
        index,
        ClipLayer::Game,
        ChildPlace::Bottom,
    ));
    put(&mut world.puls, slot(index)?, None, Some(new_bullet()))?;
    if state.mp_mode && player_index == state.mp_myid {
        projectile_mut(world, index)?.lag = state.mp_ping2 / state.c_sim_rt2 * 2.0;
        events.push(Event::SendSwordAttack);
    } else {
        projectile_mut(world, index)?.lag = 0.0;
    }
    if state.mp_favor_the_shooter {
        projectile_mut(world, index)?.lag = 0.0;
    }
    character_mut(state, world)?.mp_must_shoot_once = ScriptValue::Undefined;
    let mover = character(state, world)?.clone();
    let body = (
        element(&world.atoms.ax, mover.b_body)?,
        element(&world.atoms.ay, mover.b_body)?,
    );
    let inwater = inwater_at(world, mover.b_arm2)?;
    let bullet = projectile_mut(world, index)?;
    bullet.life = 0.0;
    bullet.thisis = SWORDS;
    bullet.maxbulletlife = SWORD_LIFE;
    if mover.sword_life != -1.0 {
        bullet.maxbulletlife = mover.sword_life;
    }
    bullet.cclass = SWORD_CLASS;
    bullet.position_horizontal = tracked(state, body.0)?;
    bullet.position_vertical = tracked(state, body.1)?;
    bullet.nx = tracked(state, body.0)?;
    bullet.ny = tracked(state, body.1)?;
    bullet.power = 3.5 * mover.scale * mover.sword_spam_strength;
    bullet.knockback_multiplier = 1.0;
    bullet.inwater = inwater;
    bullet.master = player_index;
    go_to_and_stop(bullet, 1.0)?;
    ignore_character(state, world, index, player_index)?;
    let boxes = state.boxestotal;
    let bullet = projectile_mut(world, index)?;
    bullet.lastinbox = boxes;
    bullet.spx = -state.xx * 10.0 * mover.scale;
    bullet.spy = -state.yy * 10.0 * mover.scale;
    nextpul(state, world, events)?;
    character_mut(state, world)?.sword_spam_strength = 0.0;
    Some(())
}
