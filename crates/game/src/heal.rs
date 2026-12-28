//! The defibrillator: reviving or hurting a character it touches, the
//! dying state a revived character starts in, and the health floor kept
//! for a character until the server confirms it.
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::character_redraw::redraw_character;
use crate::contact::{Event, Events, Hit, State, VoiceList, js_max, js_min};
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::site::Site;
use crate::weapon::changed_gun;
use pb2_js_number::js_floor;

/// Milliseconds after a dying line during which pain lines are quiet.
const DYING_LINE_QUIET: f64 = 64.0;

/// Revivals after which a revival in the multiplayer app may fail.
const FREE_REVIVALS: f64 = 7.0;

/// Health below which a revival sets a fixed health.
const LOW_HEALTH: f64 = 5.0;

/// Health of a revival from low health, times the power when above one.
const REVIVED_HEALTH: f64 = 10.0;

/// Health a revival adds per unit of power.
const HEALTH_PER_POWER: f64 = 15.0;

/// Damage the defibrillator deals an enemy per unit of power.
const DAMAGE_PER_POWER: f64 = 30.0;

/// Health below which a shocked enemy starts dying.
const SHOCK_DYING_HEALTH: f64 = 200.0;

/// One entry of [`State::temp_keep_dmg_belows`]: `{mc, timer, hea,
/// min_hp, dying}`, with the character's index for `mc`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptHealth {
    /// Index of the character in `mens`.
    pub character: f64,
    /// `getTimer()` of the last update.
    pub timer: f64,
    /// Health ceiling, `hea`.
    pub hea: f64,
    /// Health floor, `min_hp`.
    pub min_hp: f64,
    /// The character was dying, `dying`.
    pub dying: bool,
}

/// Forget every kept health of character `character`: each entry of
/// [`State::temp_keep_dmg_belows`] for it leaves the list, in order.
#[expect(clippy::float_cmp, reason = "The original compares objects strictly")]
pub fn forget_kept_health(state: &mut State, character: f64) {
    let mut index = 0;
    while index < state.temp_keep_dmg_belows.len() {
        let is_its = state
            .temp_keep_dmg_belows
            .get(index)
            .is_some_and(|entry| entry.character == character);
        if is_its {
            state.temp_keep_dmg_belows.remove(index);
            continue;
        }
        index += 1;
    }
}

/// Lower the kept health of character `character` to `hea`, raise its
/// floor to `min_hp` but not above `hea`, and keep a dying flag; add an
/// entry when it has none. `clock` is `getTimer()`, read at the write.
#[expect(clippy::float_cmp, reason = "The original compares objects strictly")]
pub fn apply_lowered_hp(
    state: &mut State,
    character: f64,
    kept: (f64, bool, f64),
    clock: &dyn Fn() -> f64,
) {
    let (hea, dying, min_hp) = kept;
    for entry in &mut state.temp_keep_dmg_belows {
        if entry.character == character {
            entry.timer = clock();
            entry.hea = js_min(hea, entry.hea);
            entry.min_hp = js_max(min_hp, entry.min_hp);
            if entry.min_hp > hea {
                entry.min_hp = hea;
            }
            if dying {
                entry.dying = dying;
            }
            return;
        }
    }
    state.temp_keep_dmg_belows.push(KeptHealth {
        character,
        timer: clock(),
        hea,
        min_hp,
        dying,
    });
}

/// How long a kept health lasts past its last update, in milliseconds,
/// before the round trips are added.
const KEPT_HEALTH_LIFE: f64 = 150.0;

/// The times each round trip (the character's and the local player's)
/// lengthens a kept health's life.
const KEPT_HEALTH_PINGS: f64 = 3.0;

/// The place in [`State::temp_keep_dmg_belows`] of the kept health of
/// character `character` while it lasts; one that has run out leaves the
/// list. `clock` is `getTimer()`, read once per entry of the character.
/// `None` (outer) where the original throws: the character is missing.
#[expect(clippy::float_cmp, reason = "The original compares objects strictly")]
pub fn kept_health_of(
    state: &mut State,
    world: &World,
    character: f64,
    clock: &dyn Fn() -> f64,
) -> Option<Option<usize>> {
    let mut index = 0;
    while index < state.temp_keep_dmg_belows.len() {
        let entry = state.temp_keep_dmg_belows.get(index)?;
        if entry.character == character {
            let own_ping = world.mens.get(slot(character)?)?.ping;
            let my_ping = slot(state.mp_myid)
                .and_then(|me| world.mens.get(me))
                .map_or(0.0, |me| me.ping);
            let lasts_until = entry.timer
                + KEPT_HEALTH_LIFE
                + own_ping * KEPT_HEALTH_PINGS
                + my_ping * KEPT_HEALTH_PINGS;
            if clock() < lasts_until {
                return Some(Some(index));
            }
            state.temp_keep_dmg_belows.remove(index);
            break;
        }
        index += 1;
    }
    Some(None)
}

/// `current` held within the kept health of character `character`
/// (at most its `hea`, at least its `min_hp`) while one lasts.
///
/// # Errors
/// `None` where the original throws: the character is missing.
pub fn adjust_to_player_allowed_hp(
    state: &mut State,
    world: &World,
    character: f64,
    current: f64,
    clock: &dyn Fn() -> f64,
) -> Option<f64> {
    let Some(index) = kept_health_of(state, world, character, clock)? else {
        return Some(current);
    };
    let kept = state.temp_keep_dmg_belows.get(index)?;
    let mut current = current;
    if current > kept.hea {
        current = kept.hea;
    }
    if current < kept.min_hp {
        current = kept.min_hp;
    }
    Some(current)
}

/// Whether the server's limb health and stability may change character
/// `character`: only while it has no kept health.
///
/// # Errors
/// `None` where the original throws: the character is missing.
pub fn get_player_allow_limb_hp_stab_change(
    state: &mut State,
    world: &World,
    character: f64,
    clock: &dyn Fn() -> f64,
) -> Option<bool> {
    Some(kept_health_of(state, world, character, clock)?.is_none())
}

/// A living character that is not dying yet starts dying, with a dying
/// line when its voice has one. `clock` is `Date.now()`, read by `say`
/// and at 16689. `None` where the original reads a missing character
/// or a draw is missing.
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn make_dying(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let character = world.mens.get(slot(index)?)?;
    if character.hea > 0.0 {
        if !character.dying {
            if !character.voice_held.has_lists() {
                return crate::thrown::throw(state, Site::DyingVoiceLines);
            }
            if character.voice_dying_lines > 0.0 {
                let line = js_floor(state.random()? * character.voice_dying_lines);
                crate::positioned_sound::say(
                    state,
                    world,
                    events,
                    (index, VoiceList::Dying, line),
                    clock(),
                    crate::positioned_sound::Speech::Always,
                )?;
                world.mens.get_mut(slot(index)?)?.voice_quiet_until = clock() + DYING_LINE_QUIET;
            }
            world.mens.get_mut(slot(index)?)?.dying = true;
        }
    }
    Some(())
}

/// The health a revival gives: a fixed health from low health, else the
/// added health up to the ceiling.
fn revived_health(hea: f64, power: f64, ceiling: f64) -> f64 {
    if hea < LOW_HEALTH {
        REVIVED_HEALTH * js_max(1.0, power)
    } else {
        js_min(hea + HEALTH_PER_POWER * power, ceiling)
    }
}

/// The ceiling of a revival: all of `hmax` when forced, else half.
fn revival_ceiling(hmax: f64, is_forced: bool) -> f64 {
    let divisor = if is_forced {
        1.0
    } else {
        2.0
    };
    hmax / divisor
}

/// The touch of a defibrillator held by character `healer` (a slot of
/// `mens`) on character `target`: a downed or dying teammate is revived
/// as its broken limbs allow and pushed up, an enemy is shocked, and in
/// favor-the-shooter matches the health is kept for the server. `power`
/// is the gun's `stat_power`, `is_forced` revives a living teammate too,
/// `gun` is the shooter's gun for `lastshotbygun` and `clock` is
/// `getTimer()`. `None` where the original reads a missing object.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    reason = "Keep the original exact comparisons, nested tests and statement order"
)]
pub fn heal_gun_applied(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    target: f64,
    healer: usize,
    shot: (f64, bool, f64),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (mut power, is_forced, gun) = shot;
    if power < 0.0 {
        power = 0.0;
    }
    if power.is_nan() {
        power = 1.0;
    }
    let healer_idd = world.mens.get(healer)?.idd;
    let healer_team = world.mens.get(healer)?.team;
    let index = slot(target)?;
    if state.mp_mode {
        if healer_idd == state.mp_myid {
            if target != state.mp_myid {
                let patient = world.mens.get(index)?;
                if patient.isplayer {
                    if patient.hea <= 0.0 {
                        if patient.team == healer_team {
                            events.push(Event::ExpTrackMyHealing(target));
                        }
                    }
                }
            }
        }
    }
    let patient = world.mens.get(index)?;
    if !state.mp_mode || target == state.mp_myid || !patient.isplayer || state.mp_favor_the_shooter
    {
        if patient.team == healer_team {
            if patient.hea <= 0.0 || (patient.dying && patient.hea > 0.0) || is_forced {
                let may_revive = !patient.dead
                    || !state.mp_app
                    || target != state.mp_myid
                    || patient.defih < FREE_REVIVALS
                    || state.random()? * (patient.defih - FREE_REVIVALS) < 0.1;
                if may_revive {
                    revive(state, world, events, target, (power, is_forced, clock))?;
                }
                let body = world.mens.get(index)?.b_body;
                let atoy = world.atoms.atoy.get_mut(slot(body)?)?;
                *atoy -= 8.0;
                *atoy -= 4.0;
                wake_up_atom(world, body, SleepTimer::Reset)?;
            }
        } else {
            if !patient.dead {
                world.mens.get_mut(index)?.hea -= DAMAGE_PER_POWER * power;
                hurt(state, world, events, target, DEFAULT_HURT_POWER, clock)?;
                if world.mens.get(index)?.hea < SHOCK_DYING_HEALTH {
                    make_dying(state, world, events, target, clock)?;
                }
                let body_hit = state.body_hit;
                let patient = world.mens.get_mut(index)?;
                patient.lastshot = Hit::Number(body_hit);
                patient.lastshotby = healer_idd;
                patient.whenlastshot = clock();
                patient.lastshotbygun = crate::last_shot_by_gun::LastShotByGun::Number(gun);
            }
        }
    }
    if state.mp_favor_the_shooter {
        if !state.mp_allow_client_side_kills {
            let patient = world.mens.get_mut(index)?;
            if !patient.dead {
                patient.hea = js_max(10.0, patient.hea);
            }
        }
        let patient = world.mens.get(index)?;
        let kept = (patient.hea, patient.dying, patient.hea);
        apply_lowered_hp(state, target, kept, clock);
    }
    Some(())
}

/// The revival itself: count it and clear the effects of a dead
/// character, give health as the broken limbs allow, and show the
/// character's name again.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::if_same_then_else,
    reason = "Keep the original exact comparisons and its empty branches"
)]
fn revive(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    target: f64,
    shot: (f64, bool, &dyn Fn() -> f64),
) -> Option<()> {
    let (power, is_forced, clock) = shot;
    let index = slot(target)?;
    let patient = world.mens.get_mut(index)?;
    if patient.dead {
        if state.mp_mode {
            patient.defih += 1.0;
        }
        patient.effects.clear();
    }
    let patient = world.mens.get(index)?;
    if patient.brk_head {
    } else if patient.brk_body {
    } else if patient.brk_legs {
        revive_broken(state, world, events, target, (power, is_forced, clock))?;
    } else if patient.brk_arms {
        revive_broken(state, world, events, target, (power, is_forced, clock))?;
    } else {
        revive_whole(state, world, events, target, (power, is_forced, clock))?;
    }
    let patient = world.mens.get(index)?;
    let my_team = world.mens.get(slot(state.mp_myid)?)?.team;
    if patient.isplayer || patient.team == my_team {
        if patient.hea > 0.0 {
            if state.anonymous_mode {
                if target == state.mp_myid {
                    events.push(Event::ShowGui(target));
                }
            } else {
                events.push(Event::ShowGui(target));
            }
            world.mens.get_mut(index)?.hunt = -1.0;
        }
    }
    Some(())
}

/// Broken legs or broken arms, the same statements: health, then a living
/// character is no longer dead, starts dying and redraws its gun.
fn revive_broken(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    target: f64,
    shot: (f64, bool, &dyn Fn() -> f64),
) -> Option<()> {
    let (power, is_forced, clock) = shot;
    let index = slot(target)?;
    let patient = world.mens.get_mut(index)?;
    patient.hea = revived_health(patient.hea, power, revival_ceiling(patient.hmax, is_forced));
    if patient.hea > 0.0 {
        patient.dead = false;
        make_dying(state, world, events, target, clock)?;
        changed_gun(state, world, events, target)?;
    }
    Some(())
}

/// An unbroken character: a dead one is set on its feet at its toe and
/// redrawn at the clock (`redraw_character()` takes `Date.now()` by
/// default), then health never lower than before, and a living one is
/// neither dead nor dying and redraws its gun.
fn revive_whole(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    target: f64,
    shot: (f64, bool, &dyn Fn() -> f64),
) -> Option<()> {
    let (power, is_forced, clock) = shot;
    let index = slot(target)?;
    let toe = world.mens.get(index)?.b_toe;
    let atoms = &world.atoms;
    let toe_speed = (*atoms.atox.get(slot(toe)?)?, *atoms.atoy.get(slot(toe)?)?);
    let toe_position = (*atoms.ax.get(slot(toe)?)?, *atoms.ay.get(slot(toe)?)?);
    let patient = world.mens.get_mut(index)?;
    if patient.dead {
        patient.stability = 0.01;
        patient.sit = 1.0;
        patient.tox = toe_speed.0;
        patient.toy = toe_speed.1;
        patient.position_horizontal = toe_position.0;
        patient.position_vertical = toe_position.1;
        redraw_character(state, world, events, index, clock())?;
    }
    let patient = world.mens.get_mut(index)?;
    if patient.hea < LOW_HEALTH {
        patient.hea = REVIVED_HEALTH * js_max(1.0, power);
    } else {
        patient.hea = js_max(
            js_min(
                patient.hea + HEALTH_PER_POWER * power,
                revival_ceiling(patient.hmax, is_forced),
            ),
            patient.hea,
        );
    }
    if patient.hea > 0.0 {
        patient.dead = false;
        patient.dying = false;
        changed_gun(state, world, events, target)?;
    }
    Some(())
}
