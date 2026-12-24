//! One atom against one world box or door: crossing, impact sounds and
//! damage by material, then the bounce.
use crate::alert::p_alert;
use crate::atom::{ElementKey, Projectile, World, slot};
use crate::contact::{
    Events, FIRST_REDUCED_MODE, Hit, SECOND_REDUCED_MODE, Sound, State, js_max, js_min,
};
use crate::effect::{METAL_EFFECT, effect};
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::physics::math_abs;
use crate::trace::{check_cross_simple, trace_point_no_ragdolls};
use pb2_js_number::{js_pow, parse_int_of_number};

/// Arguments of one call, in the original parameter order.
#[derive(Debug, Clone, PartialEq)]
pub struct Obstacle {
    /// Atom index, the original `i`.
    pub atom_index: f64,
    /// Left edge of the box or door.
    pub left: f64,
    /// Top edge.
    pub top: f64,
    /// Width.
    pub width: f64,
    /// Height.
    pub height: f64,
    /// Horizontal speed of the surface; zero for world boxes.
    pub surface_horizontal: f64,
    /// Vertical speed of the surface; zero for world boxes.
    pub surface_vertical: f64,
    /// Point the atom is held at, from frame2.js:25621. Not read here.
    pub anchor: Option<(f64, f64)>,
    /// Horizontal start of the swept segment.
    pub previous_horizontal: f64,
    /// Vertical start of the swept segment.
    pub previous_vertical: f64,
    /// Test the swept segment against the box edges first.
    pub uses_sweep: bool,
    /// Left edge of the atom.
    pub atom_left: f64,
    /// Top edge of the atom.
    pub atom_top: f64,
    /// Right edge of the atom.
    pub atom_right: f64,
    /// Bottom edge of the atom, one unit lower.
    pub atom_bottom: f64,
    /// Left edge of the swept bounds.
    pub sweep_left: f64,
    /// Top edge of the swept bounds.
    pub sweep_top: f64,
    /// Right edge of the swept bounds.
    pub sweep_right: f64,
    /// Bottom edge of the swept bounds.
    pub sweep_bottom: f64,
}

fn value(list: &[f64], index: usize) -> Option<f64> {
    list.get(index).copied()
}

fn is_zero(flag: Option<&Option<f64>>) -> bool {
    matches!(flag, Some(Some(number)) if *number == 0.0)
}

/// Resolve one atom against one box. `clock` is passed to [`hurt`].
/// Returns `None` where the original
/// would throw on a missing object, or where geometry or random draws are
/// missing.
///
/// Original: `$pllсTc`, game/scripts/frame2.js:24281–24928
/// Flash: `PhysHit`, `flash/pb2_re34_fla/MainTimeline.as:22448`
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::float_cmp,
    clippy::unnecessary_semicolon,
    reason = "Preserve original nested tests, exact comparisons and assignment order"
)]
pub fn phys_hit(
    state: &mut State,
    world: &mut World,
    obstacle: &Obstacle,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let is_near = obstacle.sweep_right >= obstacle.left
        && obstacle.sweep_left <= obstacle.left + obstacle.width
        && obstacle.sweep_bottom >= obstacle.top
        && obstacle.sweep_top <= obstacle.top + obstacle.height;
    if !is_near {
        return Some(());
    }
    let atom = slot(obstacle.atom_index)?;
    let mut ok = false;
    let mut side_horizontal = 0.0;
    let mut side_vertical = 0.0;
    if obstacle.uses_sweep {
        if value(&world.atoms.atox, atom)? > 0.0 {
            if check_cross_simple(
                state,
                value(&world.atoms.ax, atom)?,
                value(&world.atoms.ay, atom)?,
                obstacle.previous_horizontal,
                obstacle.previous_vertical,
                obstacle.left,
                obstacle.top,
                obstacle.left,
                obstacle.top + obstacle.height,
            ) {
                *world.atoms.ax.get_mut(atom)? = state.retux;
                ok = true;
                side_horizontal = 1.0;
                if value(&world.atoms.ay, atom)?
                    >= obstacle.top + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ay, atom)?
                        <= obstacle.top - value(&world.atoms.arad, atom)? + obstacle.height - 30.0
                    {
                        state.pres_left = true;
                        state.pres_ok = true;
                    }
                }
            }
        } else {
            if check_cross_simple(
                state,
                value(&world.atoms.ax, atom)?,
                value(&world.atoms.ay, atom)?,
                obstacle.previous_horizontal,
                obstacle.previous_vertical,
                obstacle.left + obstacle.width,
                obstacle.top,
                obstacle.left + obstacle.width,
                obstacle.top + obstacle.height,
            ) {
                *world.atoms.ax.get_mut(atom)? = state.retux;
                ok = true;
                side_horizontal = -1.0;
                if value(&world.atoms.ay, atom)?
                    >= obstacle.top + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ay, atom)?
                        <= obstacle.top - value(&world.atoms.arad, atom)? + obstacle.height - 30.0
                    {
                        state.pres_right = true;
                        state.pres_ok = true;
                    }
                }
            }
        }
        if value(&world.atoms.atoy, atom)? > 0.0 {
            if check_cross_simple(
                state,
                value(&world.atoms.ax, atom)?,
                value(&world.atoms.ay, atom)?,
                obstacle.previous_horizontal,
                obstacle.previous_vertical,
                obstacle.left,
                obstacle.top,
                obstacle.left + obstacle.width,
                obstacle.top,
            ) {
                *world.atoms.ay.get_mut(atom)? = state.retuy;
                ok = true;
                side_vertical = 1.0;
                if value(&world.atoms.ax, atom)?
                    >= obstacle.left + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ax, atom)?
                        <= obstacle.left - value(&world.atoms.arad, atom)? + obstacle.width - 30.0
                    {
                        state.pres_top = true;
                        state.pres_ok = true;
                    }
                }
            }
        } else {
            if check_cross_simple(
                state,
                value(&world.atoms.ax, atom)?,
                value(&world.atoms.ay, atom)?,
                obstacle.previous_horizontal,
                obstacle.previous_vertical,
                obstacle.left,
                obstacle.top + obstacle.height,
                obstacle.left + obstacle.width,
                obstacle.top + obstacle.height,
            ) {
                *world.atoms.ay.get_mut(atom)? = state.retuy;
                ok = true;
                side_vertical = -1.0;
                if value(&world.atoms.ax, atom)?
                    >= obstacle.left + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ax, atom)?
                        <= obstacle.left - value(&world.atoms.arad, atom)? + obstacle.width - 30.0
                    {
                        state.pres_bottom = true;
                        state.pres_ok = true;
                    }
                }
            }
        }
    }
    if !ok {
        if obstacle.atom_right >= obstacle.left {
            if obstacle.atom_left <= obstacle.left + obstacle.width {
                if obstacle.atom_bottom >= obstacle.top {
                    if obstacle.atom_top <= obstacle.top + obstacle.height {
                        ok = true;
                    }
                }
            }
        }
    }
    if ok {
        state.xx = 0.0;
        if trace_point_no_ragdolls(
            state,
            value(&world.atoms.ax, atom)? - value(&world.atoms.atox, atom)? * state.thispulspeed,
            value(&world.atoms.ay, atom)? - value(&world.atoms.atoy, atom)? * state.thispulspeed,
        )? {
            state.xx = 1.0;
            if state.thispulspeed > 1.0 {
                state.xx *= state.thispulspeed;
            }
        }
        if side_horizontal == 0.0 && side_vertical == 0.0 {
            if obstacle.height < obstacle.width {
                side_horizontal = js_max(
                    obstacle.left + obstacle.height / 2.0,
                    js_min(
                        obstacle.left + obstacle.width - obstacle.height / 2.0,
                        value(&world.atoms.ax, atom)? - value(&world.atoms.atox, atom)? * state.xx,
                    ),
                );
                side_vertical = obstacle.top + obstacle.height / 2.0;
            } else {
                side_vertical = js_max(
                    obstacle.top + obstacle.width / 2.0,
                    js_min(
                        obstacle.top + obstacle.height - obstacle.width / 2.0,
                        value(&world.atoms.ay, atom)? - value(&world.atoms.atoy, atom)? * state.xx,
                    ),
                );
                side_horizontal = obstacle.left + obstacle.width / 2.0;
            }
            side_horizontal = side_horizontal - value(&world.atoms.ax, atom)?
                + value(&world.atoms.atox, atom)? * state.xx;
            side_vertical = side_vertical - value(&world.atoms.ay, atom)?
                + value(&world.atoms.atoy, atom)? * state.xx;
            if *world.atoms.around.get(atom)? {
                side_vertical -= value(&world.atoms.arad, atom)? / 2.0;
            }
        }
        if math_abs(side_horizontal) < math_abs(side_vertical) {
            state.xx = math_abs(value(&world.atoms.atox, atom)? - obstacle.surface_horizontal);
            state.yy = math_abs(value(&world.atoms.atoy, atom)? - obstacle.surface_vertical);
        } else {
            state.xx = math_abs(value(&world.atoms.atoy, atom)? - obstacle.surface_vertical);
            state.yy = math_abs(value(&world.atoms.atox, atom)? - obstacle.surface_horizontal);
        }
        if state.yy > 14.0 {
            p_alert(
                state,
                world,
                value(&world.atoms.ax, atom)? - value(&world.atoms.atox, atom)?,
                value(&world.atoms.ay, atom)? - value(&world.atoms.atoy, atom)?,
            )?;
        }
        if value(&world.atoms.amat, atom)? == 0.0 {
            if is_zero(world.atoms.acollided.get(atom)) {
                *world.atoms.acollided.get_mut(atom)? = Some(1.0);
                if state.yy > 7.0 {
                    state.i3 = parse_int_of_number(state.random()? * 4.0);
                    let horizontal = value(&world.atoms.ax, atom)?;
                    let vertical = value(&world.atoms.ay, atom)?;
                    if world
                        .mens
                        .get(slot(value(&world.atoms.aof, atom)?)?)?
                        .armored
                        == 2.0
                    {
                        if state.i3 == 0.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::RoboStep1,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.i3 == 1.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::RoboStep2,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.i3 == 2.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::RoboStep3,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.i3 == 3.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::RoboStep4,
                                horizontal,
                                vertical,
                            )?;
                        }
                    } else {
                        if state.i3 == 0.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::Step1,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.i3 == 1.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::Step2,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.i3 == 2.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::Step3,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.i3 == 3.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::Step4,
                                horizontal,
                                vertical,
                            )?;
                        }
                    };
                }
            }
        } else if value(&world.atoms.amat, atom)? == 1.0 {
            if is_zero(world.atoms.acollided.get(atom)) {
                *world.atoms.acollided.get_mut(atom)? = Some(1.0);
                let horizontal = value(&world.atoms.ax, atom)?;
                let vertical = value(&world.atoms.ay, atom)?;
                if world
                    .mens
                    .get(slot(value(&world.atoms.aof, atom)?)?)?
                    .armored
                    == 2.0
                {
                    if state.xx > state.yy + 2.0 {
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::MetalHor,
                            horizontal,
                            vertical,
                        )?;
                    } else if state.yy > 4.0 {
                        if state.yy < 6.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::MetalVer1,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.yy < 8.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::MetalVer2,
                                horizontal,
                                vertical,
                            )?;
                        } else {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::MetalVer3,
                                horizontal,
                                vertical,
                            )?;
                        }
                    }
                } else {
                    if state.xx > state.yy + 2.0 {
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::Body0,
                            horizontal,
                            vertical,
                        )?;
                    } else if state.yy > 4.0 {
                        if state.yy < 6.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::Body1,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.yy < 8.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::Body2,
                                horizontal,
                                vertical,
                            )?;
                        } else {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::Body3,
                                horizontal,
                                vertical,
                            )?;
                        }
                    }
                };
            }
        } else if value(&world.atoms.amat, atom)? == 2.0 {
            if is_zero(world.atoms.acollided.get(atom)) {
                *world.atoms.acollided.get_mut(atom)? = Some(1.0);
                if state.yy > 4.0 {
                    let horizontal = value(&world.atoms.ax, atom)?;
                    let vertical = value(&world.atoms.ay, atom)?;
                    if state.yy < 6.0 {
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::Wea1,
                            horizontal,
                            vertical,
                        )?;
                    } else {
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::Wea2,
                            horizontal,
                            vertical,
                        )?;
                    }
                }
            }
        } else if value(&world.atoms.amat, atom)? == 3.0 {
            if state.yy > 10.0 {
                if world
                    .barrels
                    .get(slot(
                        value(&world.atoms.aof, atom)? - state.owner_base_barrels,
                    )?)?
                    .hea
                    > 0.0
                {
                    let barrel = world.barrels.get_mut(slot(
                        value(&world.atoms.aof, atom)? - state.owner_base_barrels,
                    )?)?;
                    barrel.hea -= math_abs(value(&world.atoms.atoy, atom)?) * 1.0;
                    crate::barrel::hurt_barrel(
                        state,
                        world,
                        events,
                        value(&world.atoms.aof, atom)? - state.owner_base_barrels,
                        crate::barrel::BarrelSync::Send,
                        crate::barrel::BarrelBlow::Other,
                        clock,
                    )?;
                }
            }
        } else if value(&world.atoms.amat, atom)? == 4.0 {
            if is_zero(world.atoms.acollided.get(atom)) {
                *world.atoms.acollided.get_mut(atom)? = Some(1.0);
            }
        } else if value(&world.atoms.amat, atom)? == 5.0
            || value(&world.atoms.amat, atom)? == 6.0
            || value(&world.atoms.amat, atom)? == 7.0
        {
            if is_zero(world.atoms.acollided.get(atom)) {
                *world.atoms.acollided.get_mut(atom)? = Some(1.0);
                if state.xx > state.yy + 2.0 {
                    if value(&world.atoms.amat, atom)? == 5.0 {
                        let horizontal = value(&world.atoms.ax, atom)?;
                        let vertical = value(&world.atoms.ay, atom)?;
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::SteelHor,
                            horizontal,
                            vertical,
                        )?;
                        effect(
                            state,
                            world,
                            events,
                            horizontal,
                            vertical,
                            METAL_EFFECT,
                            0.0,
                            0.0,
                        )?;
                    }
                } else if state.yy > 3.0 {
                    let horizontal = value(&world.atoms.ax, atom)?;
                    let vertical = value(&world.atoms.ay, atom)?;
                    if value(&world.atoms.amat, atom)? == 5.0 {
                        if state.yy < 6.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::SteelLow,
                                horizontal,
                                vertical,
                            )?;
                        } else if state.yy < 14.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::SteelMed,
                                horizontal,
                                vertical,
                            )?;
                        } else {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::SteelHard,
                                horizontal,
                                vertical,
                            )?;
                        }
                    } else if value(&world.atoms.amat, atom)? == 6.0 {
                        if state.yy > 8.0 && value(&world.atoms.atoy, atom)? > 0.0 {
                            crate::positioned_sound::play_sound(
                                state,
                                events,
                                Sound::WalkerStep,
                                horizontal,
                                vertical,
                            )?;
                            *world.atoms.atoy.get_mut(atom)? = 1.0;
                        }
                    } else {
                        if state.yy > 11.0 {
                            if state.random()? > 0.5 {
                                crate::positioned_sound::play_sound(
                                    state,
                                    events,
                                    Sound::CapsuleHit1,
                                    horizontal,
                                    vertical,
                                )?;
                            } else {
                                crate::positioned_sound::play_sound(
                                    state,
                                    events,
                                    Sound::CapsuleHit2,
                                    horizontal,
                                    vertical,
                                )?;
                            }
                        }
                    };
                }
                if state.yy > 14.0 {
                    let horizontal = value(&world.atoms.ax, atom)?;
                    let vertical = value(&world.atoms.ay, atom)?;
                    effect(
                        state,
                        world,
                        events,
                        horizontal,
                        vertical,
                        METAL_EFFECT,
                        0.0,
                        0.0,
                    )?;
                    effect(
                        state,
                        world,
                        events,
                        horizontal,
                        vertical,
                        METAL_EFFECT,
                        0.0,
                        0.0,
                    )?;
                    effect(
                        state,
                        world,
                        events,
                        horizontal,
                        vertical,
                        METAL_EFFECT,
                        0.0,
                        0.0,
                    )?;
                    effect(
                        state,
                        world,
                        events,
                        horizontal,
                        vertical,
                        METAL_EFFECT,
                        0.0,
                        0.0,
                    )?;
                    effect(
                        state,
                        world,
                        events,
                        horizontal,
                        vertical,
                        METAL_EFFECT,
                        0.0,
                        0.0,
                    )?;
                    if value(&world.atoms.amat, atom)? != 6.0 {
                        let vehicle = world.vehicles.get_mut(slot(
                            value(&world.atoms.aof, atom)? - state.owner_base_vehicles,
                        )?)?;
                        vehicle.hea -= state.yy * state.yy / 13.0;
                    }
                }
            }
        } else if value(&world.atoms.amat, atom)? == 8.0 {
            let projectile_exists =
                slot(value(&world.atoms.aof, atom)? - state.owner_base_projectiles)
                    .and_then(|index| world.puls.get(index))
                    .is_some_and(Option::is_some);
            if !projectile_exists {
                let _: f64 = 8.0;
                events.throw_once(obstacle.atom_index, value(&world.atoms.aof, atom)?);
                return Some(());
            }
            if state.yy > 5.0 {
                let horizontal = value(&world.atoms.ax, atom)?;
                let vertical = value(&world.atoms.ay, atom)?;
                if value(&world.atoms.aof, atom)? != -1.0
                    && projectile_frame(&world.puls, value(&world.atoms.aof, atom)?, state)? == 52.0
                {
                    crate::positioned_sound::play_sound(
                        state,
                        events,
                        Sound::GrenadeWet,
                        horizontal,
                        vertical,
                    )?;
                } else {
                    crate::positioned_sound::play_sound(
                        state,
                        events,
                        Sound::Grenade,
                        horizontal,
                        vertical,
                    )?;
                }
            }
            if value(&world.atoms.aof, atom)? != -1.0 {
                let owner = value(&world.atoms.aof, atom)?;
                if projectile_frame(&world.puls, owner, state)? == 42.0
                    || projectile_frame(&world.puls, owner, state)? == 49.0
                    || projectile_frame(&world.puls, owner, state)? == 55.0
                {
                    let projectile = world
                        .puls
                        .get_mut(slot(owner - state.owner_base_projectiles)?)?
                        .as_mut()?;
                    projectile.life = projectile.maxbulletlife + 1.0;
                    *world.atoms.atox.get_mut(atom)? = 0.0;
                    *world.atoms.atoy.get_mut(atom)? = 0.0;
                }
                if projectile_frame(&world.puls, owner, state)? == 45.0
                    || projectile_frame(&world.puls, owner, state)? == 52.0
                {
                    *world.atoms.atox.get_mut(atom)? = 0.0;
                    *world.atoms.atoy.get_mut(atom)? = 0.0;
                    if math_abs(side_horizontal) > math_abs(side_vertical) {
                        let step = if side_horizontal > 0.0 {
                            1.0
                        } else {
                            -1.0
                        };
                        *world.atoms.ax.get_mut(atom)? += step;
                    } else {
                        let step = if side_vertical > 0.0 {
                            1.0
                        } else {
                            -1.0
                        };
                        *world.atoms.ay.get_mut(atom)? += step;
                    }
                }
            }
        } else if value(&world.atoms.amat, atom)? == 9.0 {
            if is_zero(world.atoms.acollided.get(atom)) {
                *world.atoms.acollided.get_mut(atom)? = Some(1.0);
                let horizontal = value(&world.atoms.ax, atom)?;
                let vertical = value(&world.atoms.ay, atom)?;
                if state.xx > state.yy + 2.0 {
                    crate::positioned_sound::play_sound(
                        state,
                        events,
                        Sound::BoxHor,
                        horizontal,
                        vertical,
                    )?;
                } else if state.yy > 3.0 {
                    if state.yy < 6.0 {
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::BoxVer1,
                            horizontal,
                            vertical,
                        )?;
                    } else if state.yy < 12.0 {
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::BoxVer2,
                            horizontal,
                            vertical,
                        )?;
                    } else {
                        crate::positioned_sound::play_sound(
                            state,
                            events,
                            Sound::BoxVer3,
                            horizontal,
                            vertical,
                        )?;
                    }
                }
                if state.yy > 12.0 {
                    let vehicle = world.vehicles.get_mut(slot(
                        value(&world.atoms.aof, atom)? - state.owner_base_vehicles,
                    )?)?;
                    vehicle.hea -= state.yy * state.yy / 13.0;
                }
            }
        } else if value(&world.atoms.amat, atom)? == 10.0 {
            if state.yy > 5.0 {
                crate::positioned_sound::play_sound(
                    state,
                    events,
                    Sound::RoboBugHit,
                    value(&world.atoms.ax, atom)?,
                    value(&world.atoms.ay, atom)?,
                )?;
            }
        }
        if value(&world.atoms.amat, atom)? == 1.0 || value(&world.atoms.amat, atom)? == 0.0 {
            let owner = value(&world.atoms.aof, atom)?;
            let player = world.mens.get_mut(slot(owner)?)?;
            if player.stability < 0.0 || player.hea <= 0.0 {
                if state.yy * state.global_fall_sensitivity_mult > 18.0 {
                    crate::positioned_sound::play_sound(
                        state,
                        events,
                        Sound::BodyFall,
                        value(&world.atoms.ax, atom)?,
                        value(&world.atoms.ay, atom)?,
                    )?;
                    if !state.mp_mode
                        || (state.mp_myid == owner && !state.mp_spectator)
                        || !player.isplayer
                    {
                        let is_reduced = state.mp_mode
                            && (state.game_mode == FIRST_REDUCED_MODE
                                || state.game_mode == SECOND_REDUCED_MODE);
                        if is_reduced {
                            player.hea -=
                                state.yy * state.yy * 0.05 * state.global_fall_damage_mult;
                        } else {
                            player.hea -= state.yy * state.yy * 0.1 * state.global_fall_damage_mult;
                        }
                        let atom_index = obstacle.atom_index;
                        if player.b_leg1.equals_number(atom_index)
                            || player.b_leg2.equals_number(atom_index)
                        {
                            player.hp_legs -= state.yy
                                * state.yy
                                * 0.05
                                * state.global_fall_damage_mult
                                * state.global_fall_damage_mult_limbs;
                        } else if player.b_body.equals_number(atom_index)
                            || player.b_toe.equals_number(atom_index)
                        {
                            player.hp_body -= state.yy
                                * state.yy
                                * 0.05
                                * state.global_fall_damage_mult
                                * state.global_fall_damage_mult_limbs;
                        } else if player.b_head_end.equals_number(atom_index)
                            || player.b_head_start.equals_number(atom_index)
                        {
                            player.hp_head -= state.yy
                                * state.yy
                                * 0.05
                                * state.global_fall_damage_mult
                                * state.global_fall_damage_mult_limbs;
                            let is_reduced = state.mp_mode
                                && (state.game_mode == FIRST_REDUCED_MODE
                                    || state.game_mode == SECOND_REDUCED_MODE);
                            if is_reduced {
                                player.hea -=
                                    state.yy * state.yy * 0.1 * state.global_fall_damage_mult;
                            } else {
                                player.hea -=
                                    state.yy * state.yy * 0.2 * state.global_fall_damage_mult;
                            }
                        } else if player.b_arm1.equals_number(atom_index)
                            || player.b_arm2.equals_number(atom_index)
                        {
                            player.hp_arms -= state.yy
                                * state.yy
                                * 0.05
                                * state.global_fall_damage_mult
                                * state.global_fall_damage_mult_limbs;
                        }
                        player.lastshot = Hit::Number(state.body_hit);
                        player.lastshotbygun =
                            crate::last_shot_by_gun::LastShotByGun::Number(state.wall_hit);
                        state.effcolor = Some(owner);
                        let origin = (value(&world.atoms.ax, atom)?, value(&world.atoms.ay, atom)?);
                        let speed = (
                            -value(&world.atoms.atox, atom)?,
                            -value(&world.atoms.atoy, atom)?,
                        );
                        let sync = crate::flow::FlowSync::from_flag(state.mp_myid == owner);
                        crate::flow::flow_at(state, world, events, origin, 0.0, speed, 3.0, sync)?;
                        hurt(state, world, events, owner, DEFAULT_HURT_POWER, clock)?;
                        if owner == state.mp_myid {
                            let direction = (
                                value(&world.atoms.atox, atom)?,
                                value(&world.atoms.atoy, atom)?,
                            );
                            let power = state.yy * state.yy * 0.05 * state.global_fall_damage_mult;
                            crate::hurt_feedback::hurt_my_player(
                                state, world, events, direction, power,
                            )?;
                        }
                    }
                }
            }
        }
        if math_abs(side_horizontal) > math_abs(side_vertical) {
            if *world.atoms.around.get(atom)? {
                *world.atoms.atoy.get_mut(atom)? *= js_pow(0.95, state.thispulspeed);
            } else {
                *world.atoms.atoy.get_mut(atom)? =
                    (obstacle.surface_vertical + value(&world.atoms.atoy, atom)? * 5.0) / 6.0;
                if value(&world.atoms.atoy, atom)? > obstacle.surface_vertical + state.gravity * 1.0
                {
                    *world.atoms.atoy.get_mut(atom)? -= state.gravity * 1.0;
                } else if value(&world.atoms.atoy, atom)?
                    < obstacle.surface_vertical - state.gravity * 1.0
                {
                    *world.atoms.atoy.get_mut(atom)? += state.gravity * 1.0;
                } else {
                    *world.atoms.atoy.get_mut(atom)? = obstacle.surface_vertical;
                }
            }
            if side_horizontal < 0.0 {
                *world.atoms.ax.get_mut(atom)? =
                    obstacle.left + obstacle.width + value(&world.atoms.arad, atom)?;
                *world.atoms.lax.get_mut(atom)? =
                    obstacle.left + obstacle.width + value(&world.atoms.arad, atom)?;
                *world.atoms.atox.get_mut(atom)? = math_abs(value(&world.atoms.atox, atom)?) * 0.5;
                if value(&world.atoms.ay, atom)?
                    >= obstacle.top + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ay, atom)?
                        <= obstacle.top - value(&world.atoms.arad, atom)? + obstacle.height - 30.0
                    {
                        state.pres_right = true;
                        state.pres_ok = true;
                    }
                }
            } else {
                *world.atoms.ax.get_mut(atom)? = obstacle.left - value(&world.atoms.arad, atom)?;
                *world.atoms.lax.get_mut(atom)? = obstacle.left - value(&world.atoms.arad, atom)?;
                *world.atoms.atox.get_mut(atom)? = -math_abs(value(&world.atoms.atox, atom)?) * 0.5;
                if value(&world.atoms.ay, atom)?
                    >= obstacle.top + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ay, atom)?
                        <= obstacle.top - value(&world.atoms.arad, atom)? + obstacle.height - 30.0
                    {
                        state.pres_left = true;
                        state.pres_ok = true;
                    }
                }
            };
        } else {
            if *world.atoms.around.get(atom)? {
                *world.atoms.atox.get_mut(atom)? *= js_pow(0.95, state.thispulspeed);
            } else {
                *world.atoms.atox.get_mut(atom)? =
                    (obstacle.surface_horizontal + value(&world.atoms.atox, atom)? * 5.0) / 6.0;
                if value(&world.atoms.amat, atom)? == 6.0 {
                    *world.atoms.atox.get_mut(atom)? = obstacle.surface_horizontal;
                }
                if value(&world.atoms.atox, atom)?
                    > obstacle.surface_horizontal + state.gravity * 1.0
                {
                    *world.atoms.atox.get_mut(atom)? -= state.gravity * 1.0;
                } else if value(&world.atoms.atox, atom)?
                    < obstacle.surface_horizontal - state.gravity * 1.0
                {
                    *world.atoms.atox.get_mut(atom)? += state.gravity * 1.0;
                } else {
                    *world.atoms.atox.get_mut(atom)? = obstacle.surface_horizontal;
                }
            }
            if side_vertical < 0.0 {
                *world.atoms.ay.get_mut(atom)? =
                    obstacle.top + value(&world.atoms.arad, atom)? + obstacle.height;
                *world.atoms.lay.get_mut(atom)? =
                    obstacle.top + value(&world.atoms.arad, atom)? + obstacle.height;
                *world.atoms.atoy.get_mut(atom)? = obstacle.surface_vertical
                    + math_abs(value(&world.atoms.atoy, atom)? - obstacle.surface_vertical) * 0.5;
                if value(&world.atoms.ax, atom)?
                    >= obstacle.left + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ax, atom)?
                        <= obstacle.left - value(&world.atoms.arad, atom)? + obstacle.width - 30.0
                    {
                        state.pres_bottom = true;
                        state.pres_ok = true;
                    }
                }
            } else {
                if value(&world.atoms.amat, atom)? == 6.0 {
                    *world.atoms.ay.get_mut(atom)? =
                        obstacle.top - value(&world.atoms.arad, atom)? + 2.0;
                    *world.atoms.lay.get_mut(atom)? =
                        obstacle.top - value(&world.atoms.arad, atom)? + 2.0;
                    if value(&world.atoms.atoy, atom)? > 0.0 {
                        *world.atoms.atoy.get_mut(atom)? = 1.0;
                    }
                } else {
                    *world.atoms.ay.get_mut(atom)? = obstacle.top - value(&world.atoms.arad, atom)?;
                    *world.atoms.lay.get_mut(atom)? =
                        obstacle.top - value(&world.atoms.arad, atom)?;
                    *world.atoms.atoy.get_mut(atom)? = obstacle.surface_vertical
                        - math_abs(value(&world.atoms.atoy, atom)? - obstacle.surface_vertical)
                            * 0.5;
                }
                if value(&world.atoms.ax, atom)?
                    >= obstacle.left + value(&world.atoms.arad, atom)? + 30.0
                {
                    if value(&world.atoms.ax, atom)?
                        <= obstacle.left - value(&world.atoms.arad, atom)? + obstacle.width - 30.0
                    {
                        state.pres_top = true;
                        state.pres_ok = true;
                    }
                }
            };
        }
    }
    Some(())
}

/// Display frame of the projectile that owns an atom; `None` where the
/// original would read a property of `undefined` or `null`.
fn projectile_frame(puls: &[Option<Projectile>], owner: f64, state: &State) -> Option<f64> {
    puls.get(slot(owner - state.owner_base_projectiles)?)?
        .as_ref()
        .map(|projectile| projectile.current_frame)
}
