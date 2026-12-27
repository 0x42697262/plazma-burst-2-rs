//! `apply_limb_damage_to_player`: a projectile's hit on one part of a
//! character. It plays the hit sound, takes the health of the part,
//! bleeds, pushes the character and its atoms, reports the hit, alerts
//! the victim's allies and returns what is left of the projectile's
//! power. The parts: [`parts`] takes the health, [`impact`] bleeds and
//! pushes, [`aftermath`] runs what follows every hit, [`sound`] holds the
//! small callees.
use crate::atom::World;
use crate::atom::slot;
use crate::barrel::number_at;
use crate::contact::{Events, Hit, State};
use crate::last_shot_by_gun::LastShotByGun;
use crate::physics::dist2_d;
use crate::wave_damage::{BulletCheck, is_bullet_here_possible};

pub(crate) mod aftermath;
pub(crate) mod impact;
pub(crate) mod parts;
pub(crate) mod sound;

/// The head, `str` value `head`.
pub(crate) const HEAD: f64 = 0.0;

/// The arms, `str` value `arms`.
pub(crate) const ARMS: f64 = 1.0;

/// The legs, `str` value `legs`.
pub(crate) const LEGS: f64 = 2.0;

/// The body, `str` value `body`.
pub(crate) const BODY: f64 = 3.0;

/// Milliseconds after the hit during which a hit the server would refuse
/// is tried again, `maximum_hit_delay_time`, a global never written
/// again.
const MAXIMUM_HIT_DELAY_TIME: f64 = 125.0;

/// The most power and knockback a hit takes.
const MOST_POWER: f64 = 100_000.0;

/// The heal gun's projectile frame, which does no damage.
pub(crate) const HEAL_FRAME: f64 = 41.0;

/// Share of the projectile's speed in the speed difference `u`.
const SPEED_SHARE: f64 = 0.3;

/// A speed difference above the first adds it times the second to the
/// damage: times 0, so nothing.
const FAST_HIT: (f64, f64) = (25.0, 0.00);

/// Damage factor on a player holding no gun.
const UNARMED_FACTOR: f64 = 1.5;

/// Damage factor on a teammate in multiplayer.
const TEAMMATE_FACTOR: f64 = 0.1;

/// Health above which a character still counts as a target.
pub(crate) const LEAST_TARGET_HEALTH: f64 = -50.0;

/// Milliseconds after a hit by another during which a hit by oneself
/// does not take the credit.
const CREDIT_TIME: f64 = 7000.0;

/// Least damage of a hit.
const LEAST_DAMAGE: f64 = 0.01;

/// A projectile's hit on one part of a character, the arguments of
/// `apply_limb_damage_to_player` in order. The first argument, the
/// character object `mens[i2]`, is `mens[character]`.
#[derive(Debug, Clone, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Each flag is an argument of the original"
)]
pub(crate) struct LimbHit {
    /// `i2`, the character's slot in `mens`; the first argument
    /// `character` is `mens[i2]`.
    pub character: f64,
    /// `str`: the part hit, [`HEAD`], [`ARMS`], [`LEGS`] or [`BODY`].
    pub part: f64,
    /// `owner` (Flash `puls_i_master`): the shooter's slot in `mens`.
    pub owner: f64,
    /// `power` (Flash `puls_power`): the projectile's power, NaN where
    /// the caller passes `undefined`.
    pub power: f64,
    /// `knockback_multiplier` (Flash `puls_knockback_multiplier`): the
    /// projectile's value as it is, 1 where it reads as NaN, 100000 where
    /// it reads above that.
    pub knockback_multiplier: crate::level_variables::VariableValue,
    /// `frame` (Flash `puls_frame`): the projectile's frame.
    pub frame: f64,
    /// `position`, `puls_y` (Flash `puls_x`, `puls_y`): where it hit.
    pub position: (f64, f64),
    /// `speed`, `puls_spy` (Flash `puls_spx`, `puls_spy`): its speed.
    pub speed: (f64, f64),
    /// `cclass` (Flash `puls_cclass`): its class.
    pub cclass: f64,
    /// `thisis` (Flash `puls_thisis`): the gun that fired it, kept as
    /// `lastshotbygun`.
    pub thisis: f64,
    /// `applies_hit` (Flash `show_damage`): the hit takes effect
    /// here.
    pub is_applied: bool,
    /// `target_was_alive`: the victim was alive.
    pub was_alive: bool,
    /// `local_player_hit` (Flash `send_admit_damage_event`): passed to
    /// `flow_at` as its `sync`, so the blood flow is sent to the
    /// server.
    pub is_mine: bool,
    /// `atom` (Flash `i3`): the atom hit.
    pub atom: f64,
    /// `apply_hitpoint_damage=true` (Flash `apply_hitpoint_damage`):
    /// the health is taken.
    pub flag: bool,
    /// `event_time=-1` (Flash `event_time`): the `getTimer()` of the
    /// hit, -1 for now.
    pub time: f64,
}

/// The hit `hit` on a character; returns the projectile's power left.
/// `clock` is `getTimer()`, called once per read; a callee that reads
/// the time gets one call. `None` where the original throws, a draw is
/// missing or it reaches code not translated.
///
/// # Incomplete
/// The retry of a hit the server would refuse, `set_timeout` scheduling
/// this function again after `retry_delay`=16 ms, needs a timer call of
/// [`crate::respawn::TimeoutCall`] that does not exist: there this
/// returns `None`.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::unnecessary_semicolon,
    reason = "Keep the original exact comparisons and nested tests; the semicolon marks a statement"
)]
pub(crate) fn apply_limb_damage_to_player(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    hit: LimbHit,
    clock: &dyn Fn() -> f64,
) -> Option<f64> {
    let mut hit = hit;
    let character = slot(hit.character)?;
    if hit.time == -1.0 {
        hit.time = clock();
    }
    if hit.power.is_nan() {
        hit.power = 1.0;
    } else if hit.power > MOST_POWER {
        hit.power = MOST_POWER;
    }
    let (mut speed_horizontal, mut speed_vertical) = hit.speed;
    if speed_horizontal.is_nan() {
        speed_horizontal = 0.0;
    }
    if speed_vertical.is_nan() {
        speed_vertical = 0.0;
    }
    hit.speed = (speed_horizontal, speed_vertical);
    let (mut horizontal, mut vertical) = hit.position;
    if horizontal.is_nan() {
        horizontal = 0.0;
    }
    if vertical.is_nan() {
        vertical = 0.0;
    }
    hit.position = (horizontal, vertical);
    let knockback = hit
        .knockback_multiplier
        .to_number(&state.level_variables.arrays);
    let is_undefined = matches!(
        hit.knockback_multiplier,
        crate::level_variables::VariableValue::Undefined
    );
    if knockback.is_nan() || is_undefined {
        hit.knockback_multiplier = crate::level_variables::VariableValue::Number(1.0);
    } else if knockback > MOST_POWER {
        hit.knockback_multiplier = crate::level_variables::VariableValue::Number(MOST_POWER);
    }
    if hit.is_applied {
        let check = BulletCheck {
            position: hit.position,
            owner: hit.owner,
            victim: hit.character,
            target: (
                number_at(&world.atoms.ax, hit.atom),
                number_at(&world.atoms.ay, hit.atom),
            ),
            current_frame: hit.frame,
            power: hit.power,
            is_recent_checked: true,
            source: LastShotByGun::Number(hit.thisis),
        };
        if !is_bullet_here_possible(state, world, check)? {
            if hit.time + MAXIMUM_HIT_DELAY_TIME > clock() {
                return None;
            }
            return Some(0.0);
        }
    }
    if hit.is_applied {
        let armored = world.mens.get(character)?.armored;
        if hit.cclass == crate::bullet_logic::kinds::SWORD {
            sound::sim_hit_sound(state, events, armored, hit.position, sound::HitSound::Sword)?;
        } else if hit.frame == sound::SILENT_FRAMES.0 || hit.frame == sound::SILENT_FRAMES.1 {
            sound::sim_hit_sound(
                state,
                events,
                armored,
                hit.position,
                sound::HitSound::Silent,
            )?;
        } else {
            sound::sim_hit_sound(
                state,
                events,
                armored,
                hit.position,
                sound::HitSound::Bullet,
            )?;
        }
    }
    let mut damage = hit.power;
    if hit.frame == HEAL_FRAME {
        damage = 0.0;
    }
    state.horizontal_contact = dist2_d(
        speed_horizontal * SPEED_SHARE,
        speed_vertical * SPEED_SHARE,
        -number_at(&world.atoms.atox, hit.atom),
        -number_at(&world.atoms.atoy, hit.atom),
    );
    let (fast_speed, fast_factor) = FAST_HIT;
    if state.horizontal_contact > fast_speed {
        damage += state.horizontal_contact * fast_factor;
    }
    let found = world.mens.get(character)?;
    if found.curwea == -1.0 && found.isplayer {
        damage *= UNARMED_FACTOR;
    }
    if state.mp_mode {
        let shooter = world.mens.get(slot(hit.owner)?)?;
        let found = world.mens.get(character)?;
        if shooter.team == found.team && (found.isplayer || shooter.isplayer) {
            damage *= TEAMMATE_FACTOR;
        }
    }
    if hit.owner == state.mp_myid {
        if world.mens.get(character)?.hea > LEAST_TARGET_HEALTH {
            state.fun_nice_bullets += 1.0;
        }
    }
    if hit.was_alive {
        if hit.frame != HEAL_FRAME
            || world.mens.get(slot(hit.owner)?)?.team != world.mens.get(character)?.team
        {
            world.mens.get_mut(character)?.lastshot = Hit::Number(hit.part);
            if hit.owner == hit.character {
                if world.mens.get(character)?.whenlastshot < clock() - CREDIT_TIME {
                    world.mens.get_mut(character)?.lastshotby = hit.owner;
                };
            } else {
                world.mens.get_mut(character)?.lastshotby = hit.owner;
            }
            world.mens.get_mut(character)?.whenlastshot = clock();
            world.mens.get_mut(character)?.lastshotbygun = LastShotByGun::Number(hit.thisis);
        }
    }
    let limb_share = parts::limb_share(state, world, character)?;
    if damage < LEAST_DAMAGE {
        damage = LEAST_DAMAGE;
    }
    if hit.is_applied {
        let damage_scale = parts::take_part_health(state, world, &hit, damage, limb_share)?;
        impact::bleed_and_push(state, world, events, &hit, damage, damage_scale)?;
    }
    let power = aftermath::after_hit(state, world, events, &hit, clock)?;
    Some(power)
}
