//! The antigravity field of a character (frame2.js:37650–37750): a living
//! character whose `antigravity` is set pushes the bodies of the living
//! characters on foot within its `antigravity_radius` away and is pushed
//! back, throws the grenades in it off their atoms, turns the other
//! projectiles in it away and makes them its own when they belong to the
//! other team.
use crate::atom::{ElementKey, World, element, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::contact::{Events, Player, State};
use crate::effect::{CINETIC_EFFECT, effect};
use crate::map_load::level::ClipRef;
use crate::physics::dist2_d;
use crate::script_value::ScriptValue;
use core::f64::consts::PI;
use pb2_js_number::js_atan2;

/// Factor of the separation's distance before it divides the push.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37675 and 37706
const DISTANCE_FACTOR: f64 = 1.5;

/// Divisor of a projectile's separation distance.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37707–37707
const PROJECTILE_DISTANCE_DIVISOR: f64 = 7.5;

/// Factor of the push on the two bodies over the push on the characters.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37676–37679
const BODY_PUSH: f64 = 6.0;

/// A draw above this shows the kinetic sparks of a push.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37686, 37721
/// and 37736
const SPARK_CHANCE: f64 = 0.7;

/// The `cclass` values of the projectiles that ride an atom, `$НТIТo`
/// and `$АМeеM`: the separation pushes their atom.
///
/// Original: game/scripts/frame2.js:4785 and 4783
const RIDING_KINDS: (f64, f64) = (6.0, 4.0);

/// Share of a riding projectile's and of another projectile's push the
/// character takes.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37716 and 37733
const RECOIL_SHARES: (f64, f64) = (0.2, 0.1);

/// Rotation of a projectile clip, in degrees, of the direction 0.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37731–37731
const ROTATION_OFFSET: f64 = 270.0;

/// Degrees in a half turn.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37731–37731
const HALF_TURN_DEGREES: f64 = 180.0;

/// The `var` locals `dx`, `dy` and `$cТеМM` (Flash `di`) of
/// `PlayerLogic` (frame2.js:37664–37666, 37700–37702): the separation of
/// the body from the other body or the projectile, and its distance. Each
/// is `undefined` until a player's field first reaches them and keeps its
/// value for the next players; every read follows a write in the same
/// pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Separation {
    /// `dx`.
    pub horizontal: ScriptValue,
    /// `dy`.
    pub vertical: ScriptValue,
    /// `$cТеМM`.
    pub distance: ScriptValue,
}

impl Default for Separation {
    fn default() -> Self {
        Self {
            horizontal: ScriptValue::Undefined,
            vertical: ScriptValue::Undefined,
            distance: ScriptValue::Undefined,
        }
    }
}

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

fn speed_mut(list: &mut [f64], atom: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// The field of `mc` while its `antigravity` is not 0, it is not dead and
/// the game is not the multiplayer app: the characters, then the
/// projectiles, with the global `i2` as the loop variable. `None` where
/// the original throws or a draw is missing.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37650–37750
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn push_by_antigravity(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    separation: &mut Separation,
) -> Option<()> {
    if character(state, world)?.antigravity != 0.0 {
        if !character(state, world)?.dead {
            if !state.mp_mode || !state.mp_app {
                state.i2 = 0.0;
                while state.i2 < state.playerstotal {
                    push_character(state, world, events, separation)?;
                    state.i2 += 1.0;
                }
                state.i2 = 0.0;
                while state.i2 <= state.pulsmax {
                    push_projectile(state, world, events, separation)?;
                    state.i2 += 1.0;
                }
            }
        }
    }
    Some(())
}

/// Character `i2`, when it is in use, not `mc`, on foot and alive, and
/// its body is within the radius but not on `mc`'s: both bodies and both
/// characters are pushed apart, with sparks three draws in ten.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37657–37691
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparison and nested tests"
)]
fn push_character(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    separation: &mut Separation,
) -> Option<()> {
    let index = slot(state.i2)?;
    let other = world.mens.get(index)?;
    if other.io {
        if ClipRef::Character(index) != state.mc {
            if other.incar == -1.0 {
                if other.hea > 0.0 {
                    let other_body = other.b_body;
                    let mover = character(state, world)?;
                    let (body, radius) = (mover.b_body, mover.antigravity_radius);
                    let atoms = &world.atoms;
                    let horizontal = element(&atoms.ax, body)? - element(&atoms.ax, other_body)?;
                    separation.horizontal = ScriptValue::Number(horizontal);
                    let vertical = element(&atoms.ay, body)? - element(&atoms.ay, other_body)?;
                    separation.vertical = ScriptValue::Number(vertical);
                    let mut distance = dist2_d(horizontal, vertical, 0.0, 0.0);
                    separation.distance = ScriptValue::Number(distance);
                    if distance < radius {
                        if distance >= 1.0 {
                            distance *= DISTANCE_FACTOR;
                            separation.distance = ScriptValue::Number(distance);
                            let speed = state.gspeed;
                            let atoms = &mut world.atoms;
                            *speed_mut(&mut atoms.atox, body)? +=
                                horizontal / distance * speed * BODY_PUSH;
                            *speed_mut(&mut atoms.atoy, body)? +=
                                vertical / distance * speed * BODY_PUSH;
                            *speed_mut(&mut atoms.atox, other_body)? -=
                                horizontal / distance * speed * BODY_PUSH;
                            *speed_mut(&mut atoms.atoy, other_body)? -=
                                vertical / distance * speed * BODY_PUSH;
                            let mover = character_mut(state, world)?;
                            mover.tox += horizontal / distance * speed;
                            mover.toy += vertical / distance * speed;
                            let other = world.mens.get_mut(index)?;
                            other.tox -= horizontal / distance * speed;
                            other.toy -= vertical / distance * speed;
                            if state.random()? > SPARK_CHANCE {
                                spark_at_atom(state, world, events, body)?;
                                spark_at_atom(state, world, events, other_body)?;
                            }
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// Projectile `i2`, when its slot holds one that is shown and it is within
/// the radius but not on the body: a grenade's atom is pushed away and
/// woken, another projectile turns away; `mc` takes a share of the push,
/// with sparks three draws in ten, and takes over a projectile of the
/// other team.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37696–37747
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparisons and nested tests"
)]
fn push_projectile(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    separation: &mut Separation,
) -> Option<()> {
    let position = slot(state.i2)?;
    let Some(bullet) = world.puls.get(position)?.as_ref() else {
        return Some(());
    };
    if bullet.visible {
        let mover = character(state, world)?;
        let (body, radius) = (mover.b_body, mover.antigravity_radius);
        let atoms = &world.atoms;
        let horizontal = element(&atoms.ax, body)? - bullet.position_horizontal;
        separation.horizontal = ScriptValue::Number(horizontal);
        let vertical = element(&atoms.ay, body)? - bullet.position_vertical;
        separation.vertical = ScriptValue::Number(vertical);
        let mut distance = dist2_d(horizontal, vertical, 0.0, 0.0);
        separation.distance = ScriptValue::Number(distance);
        if distance < radius {
            if distance >= 1.0 {
                distance *= DISTANCE_FACTOR;
                distance /= PROJECTILE_DISTANCE_DIVISOR;
                separation.distance = ScriptValue::Number(distance);
                let (first_kind, second_kind) = RIDING_KINDS;
                if bullet.cclass == first_kind || bullet.cclass == second_kind {
                    push_riding_atom(state, world, events, (horizontal, vertical, distance))?;
                } else {
                    turn_projectile(state, world, events, (horizontal, vertical, distance))?;
                }
                let master = world.puls.get(position)?.as_ref()?.master;
                let master_team = world.mens.get(slot(master)?)?.team;
                let mover = character(state, world)?;
                let (team, idd) = (mover.team, mover.idd);
                if master_team != team {
                    world.puls.get_mut(position)?.as_mut()?.master = idd;
                }
            }
        }
    }
    Some(())
}

/// The grenade's atom, the global `i3`, is pushed away and woken; `mc`
/// takes a fifth of the push.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37710–37726
fn push_riding_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    push: (f64, f64, f64),
) -> Option<()> {
    let (horizontal, vertical, distance) = push;
    let (riding_share, _) = RECOIL_SHARES;
    state.i3 = world.puls.get(slot(state.i2)?)?.as_ref()?.attached;
    let speed = state.gspeed;
    let atoms = &mut world.atoms;
    *speed_mut(&mut atoms.atox, state.i3)? -= horizontal / distance * speed;
    *speed_mut(&mut atoms.atoy, state.i3)? -= vertical / distance * speed;
    let mover = character_mut(state, world)?;
    mover.tox += horizontal / distance * speed * riding_share;
    mover.toy += vertical / distance * speed * riding_share;
    wake_up_atom(world, state.i3, SleepTimer::Reset)?;
    if state.random()? > SPARK_CHANCE {
        let body = character(state, world)?.b_body;
        spark_at_atom(state, world, events, body)?;
        let riding = state.i3;
        spark_at_atom(state, world, events, riding)?;
    }
    Some(())
}

/// Another projectile's speed is pushed away and its clip turned along
/// it; `mc` takes a tenth of the push.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37728–37741
fn turn_projectile(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    push: (f64, f64, f64),
) -> Option<()> {
    let (horizontal, vertical, distance) = push;
    let (_, other_share) = RECOIL_SHARES;
    let speed = state.gspeed;
    let position = slot(state.i2)?;
    let bullet = world.puls.get_mut(position)?.as_mut()?;
    bullet.spx -= horizontal / distance * speed;
    bullet.spy -= vertical / distance * speed;
    bullet.rotation = ROTATION_OFFSET - js_atan2(bullet.spx, bullet.spy) / PI * HALF_TURN_DEGREES;
    let mover = character_mut(state, world)?;
    mover.tox += horizontal / distance * speed * other_share;
    mover.toy += vertical / distance * speed * other_share;
    if state.random()? > SPARK_CHANCE {
        let body = character(state, world)?.b_body;
        spark_at_atom(state, world, events, body)?;
        let bullet = world.puls.get(position)?.as_ref()?;
        let (bullet_horizontal, bullet_vertical) =
            (bullet.position_horizontal, bullet.position_vertical);
        effect(
            state,
            world,
            events,
            bullet_horizontal,
            bullet_vertical,
            CINETIC_EFFECT,
            0.0,
            0.0,
        )?;
    }
    Some(())
}

/// `effect(ax[atom], ay[atom], 13, 0, 0)`.
fn spark_at_atom(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    atom: impl ElementKey,
) -> Option<()> {
    let horizontal = element(&world.atoms.ax, atom)?;
    let vertical = element(&world.atoms.ay, atom)?;
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        CINETIC_EFFECT,
        0.0,
        0.0,
    )
}
