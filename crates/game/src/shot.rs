//! One gun shot: the bullets it makes and the recoil on the shooter.
use crate::atom::{ElementKey, World, element, slot};
use crate::atom_life::set_atom_original_position;
use crate::contact::{Event, Events, State, js_max};
use crate::integration::Gun;
use crate::physics::math_abs;
use crate::projectile::go_to_and_stop;
use crate::projectile::{
    ChildPlace, ClipLayer, PointShape, ProjectileBatch, create_point, dispose_projectile,
    ignore_character, inwater_at, new_bullet, nextpul, projectile, projectile_mut, put,
    sync_projectile_create, tracked,
};
use crate::script_value::{ScriptValue, write};
use crate::trace::{ThinRectangles, trace_line_f_nopushers};
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_round, js_sin};

/// Models whose reload counts as one frame for [`is_fast_firing`].
///
/// Original: `$eО1oT`, `$рcTeH` and `$A0OсМ`, game/_strings.js
const BEAM_MODELS: [&str; 3] = [
    "lazyrain_alien_laser_rifle",
    "lazyrain_alien_laser_rifle2",
    "ditzy_focus_beam",
];

/// Frames per bullet below which a gun counts as fast firing.
///
/// Original: literal in `$0lMMpH`, game/scripts/frame2.js:31644–31644
const FAST_FIRING_FRAMES: f64 = 5.0;

/// Gun classes whose projectile clip goes to `graphics_3d_front`, in the
/// order the original tests them; any other goes to `game`.
///
/// Original: literals in `$I0cAoс`, game/scripts/frame2.js:31704–31704
const FRONT_CLIP_CLASSES: [f64; 3] = [0.0, 5.0, 2.0];

/// Projectile frame (`stat_bullets`) whose clip goes to
/// `graphics_3d_front` whatever the gun class.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31704–31704
const FRONT_CLIP_BULLETS: f64 = 9.0;

/// `stat_class` of a grenade launcher, whose bullets carry no lag.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31713–31713
const GRENADE_CLASS: f64 = 4.0;

/// Milliseconds a debug line of a bullet's start stays.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31781–31782
const DEBUG_LINE_TIME: f64 = 2000.0;

/// Distance from the body beyond which a bullet starts at the body.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31832–31833
const START_LIMIT: f64 = 350.0;

/// Milliseconds between two announced first bullets.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31850–31850
const CLEAR_SHOT_INTERVAL: f64 = 150.0;

/// `netcode` from which projectiles are synchronized one by one.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31848–31848
const SYNCED_NETCODE: f64 = 3.0;

/// `aactive` of an atom that is always active.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31968–31968
const ALWAYS_ACTIVE: f64 = 1000.0;

/// `stat_bullets` of a fast rocket.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31704–31704
const FAST_ROCKET: f64 = 9.0;

/// `stat_bullets` of a bouncing grenade.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31955–31955
const BOUNCING_GRENADE: f64 = 14.0;

/// `stat_bullets` of a sticky grenade.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31978–31978
const STICKY_GRENADE: f64 = 19.0;

/// `stat_bullets` of a long-lived grenade.
///
/// Original: literal in `$I0cAoс`, game/scripts/frame2.js:31994–31994
const LONG_GRENADE: f64 = 45.0;

fn gun(world: &World, index: usize) -> Option<&Gun> {
    world.guns.get(index)
}

fn atom_speed(list: &mut [f64], atom: impl ElementKey) -> Option<&mut f64> {
    list.get_mut(slot(atom)?)
}

/// The gun fires every few frames: its reload, one frame for the beam
/// guns, per speed multiplier and bullet is below five frames. Always
/// `false` while the connection flag is set, which nothing sets.
///
/// Original: `$0lMMpH`, game/scripts/frame2.js:31628–31645
#[must_use]
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn is_fast_firing(state: &State, gun: &Gun) -> bool {
    if let Some(flag) = state.connection_flag {
        if flag {
            return false;
        }
    }
    let mut frames = gun.total_frames - 2.0;
    if BEAM_MODELS.contains(&gun.model.as_str()) {
        frames = 1.0;
    }
    frames / gun.speed_multiplier / js_max(gun.stat_count, 1.0) < FAST_FIRING_FRAMES
}

/// Push the shooter `shooter` (a slot of `mens`) back from a shot at
/// `angle` and cut its stability, unless it stands and the gun is weak
/// for its mobility.
///
/// Original: `$MAНрOA`, game/scripts/frame2.js:31646–31686
#[expect(
    clippy::unnecessary_semicolon,
    reason = "The semicolon marks a statement"
)]
pub fn apply_recoil(world: &mut World, shooter: usize, weapon: usize, angle: f64) -> Option<()> {
    let weapon = gun(world, weapon)?.clone();
    let mut vertical = js_cos(angle);
    let mut horizontal = js_sin(angle);
    let character = world.mens.get_mut(shooter)?;
    if character.stability > 0.0
        && (!character.stand || weapon.stat_power * weapon.stat_count > 5.0 / character.mobility)
    {
        horizontal *= weapon.recoil_multiplier;
        vertical *= weapon.recoil_multiplier;
        if character.sit > 0.5 && character.stand {
            character.tox +=
                horizontal * 0.2 * weapon.stat_power * weapon.stat_count * character.mobility;
            character.toy +=
                vertical * 0.2 * weapon.stat_power * weapon.stat_count * character.mobility;
        } else {
            character.tox +=
                horizontal * 0.5 * weapon.stat_power * weapon.stat_count * character.mobility;
            character.toy +=
                vertical * 0.5 * weapon.stat_power * weapon.stat_count * character.mobility;
        }
        if weapon.recoil_multiplier > 0.0 {
            let loss = weapon.stat_power * weapon.stat_count * character.mobility * 0.1;
            if character.stand {
                if character.sit > 0.5 {
                    character.stability = js_max(0.5, character.stability - loss);
                } else {
                    character.stability = js_max(0.2, character.stability - loss);
                };
            } else {
                character.stability -= loss;
                if character.stability <= 0.0 {
                    character.stability = -1.0;
                }
            }
        }
    }
    Some(())
}

/// Where and how one bullet starts: its angle in radians and position.
#[derive(Debug, Clone, Copy)]
pub struct Aim {
    /// Angle, the parameter `$сНc0OМ`.
    pub angle: f64,
    /// Horizontal start, `$TMОHp0`.
    pub horizontal: f64,
    /// Vertical start, `$eТp1OO`.
    pub vertical: f64,
}

/// Fire one bullet of gun `weapon` (a slot of `guns`) held by `shooter`
/// (a slot of `mens`) in slot `pulscur`: place it, pull its start back to
/// a point the body can see, set its damage, kind and speed by class,
/// push the shooter's atoms, number it for the server and move
/// `pulscur` on. `batch` and `is_synced` are the shot's message and the
/// parameter `sync`; `clock` is `getTimer()`. `None` where the original
/// throws.
///
/// Original: `$I0cAoс`, game/scripts/frame2.js:31688–32050
#[expect(
    clippy::float_cmp,
    clippy::too_many_lines,
    reason = "Keep the original exact comparisons and statement order"
)]
pub fn shoot_bullet(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    owners: (usize, usize),
    aim: Aim,
    sending: (Option<&mut ProjectileBatch>, bool),
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (weapon, shooter) = owners;
    let shooter_idd = world.mens.get(shooter)?.idd;
    let horizontal = js_round(aim.horizontal);
    let vertical = js_round(aim.vertical);
    let angle = js_round(aim.angle * 1000.0) / 1000.0;
    let index = state.pulscur;
    dispose_projectile(state, world, events, index)?;
    let fired = gun(world, weapon)?;
    let is_front =
        FRONT_CLIP_CLASSES.contains(&fired.stat_class) || fired.stat_bullets == FRONT_CLIP_BULLETS;
    let layer = if is_front {
        ClipLayer::Front
    } else {
        ClipLayer::Game
    };
    events.push(Event::AddProjectileClip(index, layer, ChildPlace::Top));
    put(&mut world.puls, slot(index)?, None, Some(new_bullet()))?;
    let stat_class = gun(world, weapon)?.stat_class;
    let isplayer = world.mens.get(shooter)?.isplayer;
    if state.mp_mode && isplayer && stat_class != GRENADE_CLASS {
        if shooter_idd == state.mp_myid {
            projectile_mut(world, index)?.lag = state.mp_ping2 / state.c_sim_rt2;
        } else {
            projectile_mut(world, index)?.lag = -state.mp_ping2 / state.c_sim_rt2;
        }
    } else {
        projectile_mut(world, index)?.lag = 0.0;
    }
    if state.mp_favor_the_shooter {
        projectile_mut(world, index)?.lag = 0.0;
    }
    if shooter_idd == state.mp_myid {
        state.fun_spent_bullets += 1.0;
    }
    let direction = angle;
    let weapon_data = gun(world, weapon)?.clone();
    let character = world.mens.get(shooter)?.clone();
    let body = (
        element(&world.atoms.ax, character.b_body)?,
        element(&world.atoms.ay, character.b_body)?,
    );
    let bullet = projectile_mut(world, index)?;
    bullet.position_horizontal = tracked(state, horizontal)?;
    bullet.position_vertical = tracked(state, vertical)?;
    bullet.attached = -1.0;
    events.push(Event::HideProjectileClip(index));
    let bullet = projectile_mut(world, index)?;
    bullet.thisis = weapon_data.idd;
    bullet.cclass = weapon_data.stat_class;
    bullet.nx = tracked(state, body.0)?;
    bullet.ny = tracked(state, body.1)?;
    pull_start_into_view(state, world, events, index)?;
    let inwater = inwater_at(world, character.b_arm1)?;
    let bullet = projectile_mut(world, index)?;
    bullet.power = weapon_data.stat_power;
    bullet.maxpower = weapon_data.stat_power;
    bullet.knockback_multiplier = weapon_data.knockback_multiplier;
    bullet.inwater = inwater;
    if math_abs(bullet.position_horizontal - bullet.nx) > START_LIMIT
        || math_abs(bullet.position_vertical - bullet.ny) > START_LIMIT
    {
        bullet.position_horizontal = tracked(state, bullet.nx)?;
        bullet.position_vertical = tracked(state, bullet.ny)?;
    }
    announce_clear_shot(state, world, events, (index, shooter_idd), angle, clock)?;
    ignore_character(state, world, index, shooter_idd)?;
    let boxes = state.boxestotal;
    let bullet = projectile_mut(world, index)?;
    bullet.lastinbox = boxes;
    bullet.master = shooter_idd;
    bullet.network_kind = ScriptValue::Number(weapon_data.idd);
    go_to_and_stop(bullet, weapon_data.stat_bullets)?;
    bullet.rotation = 90.0 - direction / PI * 180.0;
    let vertical_part = js_cos(direction);
    let horizontal_part = js_sin(direction);
    let mut kick = weapon_data.stat_power;
    if kick > 3.0 / weapon_data.stat_count {
        kick = 3.0 / weapon_data.stat_count;
    }
    kick *= weapon_data.recoil_multiplier;
    bullet.scale = weapon_data.projectile_scale;
    kick_atoms(world, &character, (horizontal_part, vertical_part), kick)?;
    let maxbulletlife = state.maxbulletlife;
    let bullet = projectile_mut(world, index)?;
    bullet.life = 0.0;
    bullet.maxbulletlife = maxbulletlife;
    bullet.spx = 0.0;
    bullet.spy = 0.0;
    launch(
        state,
        world,
        (index, shooter),
        &weapon_data,
        (horizontal_part, vertical_part),
    )?;
    let bullet = projectile_mut(world, index)?;
    if weapon_data.custom_life != -1.0 {
        bullet.maxbulletlife *= weapon_data.custom_life;
    }
    if weapon_data.custom_speed != -1.0 {
        bullet.spx *= weapon_data.custom_speed;
        bullet.spy *= weapon_data.custom_speed;
    }
    sync_projectile_create(
        state,
        world,
        events,
        index,
        (angle, horizontal, vertical),
        sending,
    )?;
    nextpul(state, world, events)
}

/// A start the line to the body does not reach is moved to the first
/// corner of their box from which both legs are clear, drawing both
/// legs for debugging.
///
/// Original: block in `$I0cAoс`, game/scripts/frame2.js:31769–31823
fn pull_start_into_view(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    let bullet = projectile(world, index)?;
    let start = (bullet.position_horizontal, bullet.position_vertical);
    let body = (bullet.nx, bullet.ny);
    if !trace_line_f_nopushers(
        state,
        start.0,
        start.1,
        body.0,
        body.1,
        ThinRectangles::Test,
    )? {
        for horizontal_share in [0.0, 1.0] {
            for vertical_share in [0.0, 1.0] {
                let bullet = projectile(world, index)?;
                let corner_horizontal = bullet.position_horizontal * horizontal_share
                    + bullet.nx * (1.0 - horizontal_share);
                let corner_vertical =
                    bullet.position_vertical * vertical_share + bullet.ny * (1.0 - vertical_share);
                let start = (bullet.position_horizontal, bullet.position_vertical);
                let body = (bullet.nx, bullet.ny);
                let is_first_clear = trace_line_f_nopushers(
                    state,
                    start.0,
                    start.1,
                    corner_horizontal,
                    corner_vertical,
                    ThinRectangles::Test,
                )?;
                if is_first_clear
                    && trace_line_f_nopushers(
                        state,
                        corner_horizontal,
                        corner_vertical,
                        body.0,
                        body.1,
                        ThinRectangles::Test,
                    )?
                {
                    events.push(Event::DebugLine(
                        start.0,
                        start.1,
                        corner_horizontal,
                        corner_vertical,
                        DEBUG_LINE_TIME,
                    ));
                    events.push(Event::DebugLine(
                        corner_horizontal,
                        corner_vertical,
                        body.0,
                        body.1,
                        DEBUG_LINE_TIME,
                    ));
                    let bullet = projectile_mut(world, index)?;
                    bullet.nx = tracked(state, corner_horizontal)?;
                    bullet.ny = tracked(state, corner_vertical)?;
                    return Some(());
                }
            }
        }
    }
    Some(())
}

/// The local player's first bullet in a favor-the-shooter match with an
/// old netcode is announced at most every 150 ms.
///
/// Original: block in `$I0cAoс`, game/scripts/frame2.js:31847–31863
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
fn announce_clear_shot(
    state: &mut State,
    world: &World,
    events: &mut Events,
    bullet: (f64, f64),
    angle: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let (index, shooter_idd) = bullet;
    if state.mp_mode && state.mp_favor_the_shooter && shooter_idd == state.mp_myid {
        if state.netcode < SYNCED_NETCODE {
            if clock() > state.mp_last_clear_shot_time + CLEAR_SHOT_INTERVAL {
                state.mp_last_clear_shot_time = clock();
                let bullet = projectile(world, index)?;
                events.push(Event::AnnounceClearShot(
                    state.mp_myid,
                    bullet.position_horizontal,
                    bullet.position_vertical,
                    angle,
                ));
            }
        }
    }
    Some(())
}

/// The recoil of one bullet on the arms, body, toe and head.
///
/// Original: block in `$I0cAoс`, game/scripts/frame2.js:31885–31898
fn kick_atoms(
    world: &mut World,
    character: &crate::contact::Player,
    direction: (f64, f64),
    kick: f64,
) -> Option<()> {
    let (horizontal, vertical) = direction;
    let atoms = &mut world.atoms;
    *atom_speed(&mut atoms.atox, character.b_arm1)? += horizontal * 5.0 * kick;
    *atom_speed(&mut atoms.atoy, character.b_arm1)? += vertical * 5.0 * kick - 3.0 * kick;
    *atom_speed(&mut atoms.atox, character.b_arm2)? += horizontal * 5.0 * kick;
    *atom_speed(&mut atoms.atoy, character.b_arm2)? += vertical * 5.0 * kick;
    *atom_speed(&mut atoms.atox, character.b_body)? += horizontal * 2.0 * kick;
    *atom_speed(&mut atoms.atoy, character.b_body)? += vertical * 2.0 * kick;
    *atom_speed(&mut atoms.atox, character.b_toe)? += horizontal * 1.0 * kick;
    *atom_speed(&mut atoms.atoy, character.b_toe)? += vertical * 1.0 * kick;
    *atom_speed(&mut atoms.atox, character.b_head_start)? += horizontal * 1.0 * kick;
    *atom_speed(&mut atoms.atoy, character.b_head_start)? += vertical * 1.0 * kick;
    *atom_speed(&mut atoms.atox, character.b_head_end)? += horizontal * 1.0 * kick;
    *atom_speed(&mut atoms.atoy, character.b_head_end)? += vertical * 1.0 * kick;
    Some(())
}

/// Speed and lifetime by gun class: bullets and shotgun pellets fly at
/// `pspeed` from 25 units ahead, plasma and rockets at their speeds, and
/// grenades ride a new atom.
///
/// Original: block in `$I0cAoс`, game/scripts/frame2.js:31911–32029
#[expect(
    clippy::float_cmp,
    reason = "The original compares the class and frame exactly"
)]
fn launch(
    state: &mut State,
    world: &mut World,
    owners: (f64, usize),
    weapon: &Gun,
    direction: (f64, f64),
) -> Option<()> {
    let (index, shooter) = owners;
    let (horizontal, vertical) = direction;
    let maxbulletlife = state.maxbulletlife;
    let bullet = projectile_mut(world, index)?;
    if weapon.stat_class == 0.0 || weapon.stat_class == 2.0 {
        bullet.spx = -horizontal * state.pspeed;
        bullet.spy = -vertical * state.pspeed;
        bullet.position_horizontal =
            tracked(state, bullet.position_horizontal + horizontal * 25.0)?;
        bullet.position_vertical = tracked(state, bullet.position_vertical + vertical * 25.0)?;
    } else if weapon.stat_class == 5.0 {
        bullet.spx = -horizontal * 30.0 * state.plasma_speed_mult;
        bullet.spy = -vertical * 30.0 * state.plasma_speed_mult;
        bullet.maxbulletlife = maxbulletlife * 1.5;
    } else if weapon.stat_class == 1.0 {
        bullet.spx = -horizontal * 25.0 * state.rocket_speed_mult;
        bullet.spy = -vertical * 25.0 * state.rocket_speed_mult;
        bullet.maxbulletlife = maxbulletlife * 1.4;
        if weapon.stat_bullets == FAST_ROCKET {
            bullet.spx = -horizontal * 35.0 * state.rocket_speed_mult;
            bullet.spy = -vertical * 35.0 * state.rocket_speed_mult;
            bullet.maxbulletlife = 180.0;
        }
    } else if weapon.stat_class == 4.0 || weapon.stat_class == 6.0 {
        throw_grenade(state, world, owners, weapon, direction)?;
        let body = world.mens.get(shooter)?.b_body;
        let attached = projectile(world, index)?.attached;
        let (body_horizontal, body_vertical) = (
            element(&world.atoms.ax, body)?,
            element(&world.atoms.ay, body)?,
        );
        set_atom_original_position(world, attached, body_horizontal, body_vertical);
    }
    Some(())
}

/// The grenade's speed and lifetime, its atom, and in favor-the-shooter
/// matches the thrower's speed added to it.
///
/// Original: block in `$I0cAoс`, game/scripts/frame2.js:31955–32020
fn throw_grenade(
    state: &mut State,
    world: &mut World,
    owners: (f64, usize),
    weapon: &Gun,
    direction: (f64, f64),
) -> Option<()> {
    let (index, shooter) = owners;
    let (horizontal, vertical) = direction;
    let side = world.mens.get(shooter)?.side;
    let material = if weapon.stat_bullets == BOUNCING_GRENADE {
        let life = 300.0 + state.random()? * 60.0;
        let speed_horizontal =
            -horizontal * 19.0 * (state.random()? * 0.3 + 0.7) * state.grenade_speed_mult;
        let speed_vertical =
            -vertical * 19.0 * (state.random()? * 0.3 + 0.7) * state.grenade_speed_mult - 2.0;
        let bullet = projectile_mut(world, index)?;
        bullet.maxbulletlife = life;
        bullet.spx = speed_horizontal;
        bullet.spy = speed_vertical;
        bullet.dead = false;
        10.0
    } else {
        let bullet = projectile_mut(world, index)?;
        bullet.spx = -horizontal * 19.0 * state.grenade_speed_mult;
        bullet.spy = -vertical * 19.0 * state.grenade_speed_mult;
        bullet.maxbulletlife = 90.0;
        if weapon.stat_bullets == STICKY_GRENADE {
            bullet.nadekind = 3.0;
            go_to_and_stop(bullet, 19.0)?;
            bullet.maxbulletlife = 60.0 + 30.0 * 60.0;
            bullet.hasexploded = false;
            bullet.radius = 0.0;
            bullet.hea = 10.0;
            bullet.heapo = 90.0;
            bullet.losthea = 0.0;
            bullet.spx = side * 0.5;
            bullet.spy = 4.0;
        }
        if weapon.stat_bullets == LONG_GRENADE {
            let life = 30.0 * 15.0 + state.random()? * 15.0;
            projectile_mut(world, index)?.maxbulletlife = life;
        }
        8.0
    };
    let bullet = projectile(world, index)?;
    let shape = PointShape {
        speed_horizontal: bullet.spx,
        speed_vertical: bullet.spy,
        radius: 6.0 * weapon.projectile_scale,
        round: true,
        material,
        owner: state.owner_base_projectiles + index,
    };
    let (start_horizontal, start_vertical) = (bullet.position_horizontal, bullet.position_vertical);
    let attached = create_point(state, world, start_horizontal, start_vertical, shape)?;
    projectile_mut(world, index)?.attached = attached;
    write(
        &mut world.atoms.aactive,
        attached,
        ScriptValue::Number(ALWAYS_ACTIVE),
    )?;
    write(
        &mut world.atoms.aactive,
        index + state.owner_base_projectiles,
        ScriptValue::Boolean(true),
    )?;
    let character = world.mens.get(shooter)?.clone();
    if state.mp_favor_the_shooter && character.isplayer {
        let atoms = &mut world.atoms;
        if character.stability < 0.5 {
            let speed = (
                element(&atoms.atox, character.b_body)?,
                element(&atoms.atoy, character.b_body)?,
            );
            *atom_speed(&mut atoms.atox, attached)? += speed.0;
            *atom_speed(&mut atoms.atoy, attached)? += speed.1;
        } else {
            *atom_speed(&mut atoms.atox, attached)? += character.tox;
            *atom_speed(&mut atoms.atoy, attached)? += character.toy;
        }
    }
    Some(())
}
