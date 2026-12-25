//! A rail's wall hit (frame2.js:29489–29584): in a multiplayer match
//! other than team mode a rail loses power and bounces off the wall, or
//! stops with its hit effect once too weak; elsewhere it stops at the
//! wall with its hit effect.
use crate::atom::{Projectile, World};
use crate::bullet_logic::atoms::math_sign;
use crate::bullet_logic::kinds::RAIL;
use crate::bullet_logic::pass::Pass;
use crate::bullet_logic::wall_hit::{HALF_TURN_DEGREES, MIN_POWER, ROTATION_OFFSET};
use crate::bullet_logic::walls::{BOTTOM_SIDE, INSIDE, LEFT_SIDE, RIGHT_SIDE, TOP_SIDE};
use crate::contact::{Events, State};
use crate::effect::effect;
use crate::physics::math_abs;
use crate::projectile::{projectile, projectile_mut, tracked};
use crate::swim::TEAM_MODE;
use core::f64::consts::PI;
use pb2_js_number::js_atan2;

/// Effect kind `$1cМоо.$oН1оI`: the plain rail's hit.
///
/// Original: `$1cМоо.$oН1оI`, game/scripts/frame2.js:6059–6059
const RAIL_KIND: f64 = 5.0;

/// Effect kind `$1cМоо.$АI1рТ`: the mark a bouncing rail leaves where it
/// hit.
///
/// Original: `$1cМоо.$АI1рТ`, game/scripts/frame2.js:6060–6060
const RAIL_TARGET_KIND: f64 = 6.0;

/// Effect kind `$1cМоо.$оoоTО`: the hit of a rail of full power 5 or
/// more.
///
/// Original: `$1cМоо.$оoоTО`, game/scripts/frame2.js:6071–6071
const RAIL2_KIND: f64 = 17.0;

/// Effect kind `$1cМоо.$ОМA0I`: the hit of a frame 29 rail.
///
/// Original: `$1cМоо.$ОМA0I`, game/scripts/frame2.js:6075–6075
const RAIL3_KIND: f64 = 21.0;

/// Effect kind `$1cМоо.$оpOOT`: the hit of a frame 40 rail.
///
/// Original: `$1cМоо.$оpOOT`, game/scripts/frame2.js:6076–6076
const RAIL4_KIND: f64 = 22.0;

/// Effect kind `$1cМоо.$о0IcM`: the hit of a frame 48 or 22 rail.
///
/// Original: `$1cМоо.$о0IcM`, game/scripts/frame2.js:6077–6077
const RAIL5_KIND: f64 = 23.0;

/// Effect kind `$1cМоо.$0Мосс`: the hit of a frame 51 rail.
///
/// Original: `$1cМоо.$0Мосс`, game/scripts/frame2.js:6078–6078
const RAIL6_KIND: f64 = 24.0;

/// Rail frame with the [`RAIL3_KIND`] hit.
///
/// Original: literal in `$оMeAeH`, game/scripts/frame2.js:32165–32165
const RAIL3_FRAME: f64 = 29.0;

/// Rail frame with the [`RAIL6_KIND`] hit.
///
/// Original: literal in `$оMeAeH`, game/scripts/frame2.js:32168–32168
const RAIL6_FRAME: f64 = 51.0;

/// Rail frame with the [`RAIL4_KIND`] hit.
///
/// Original: literal in `$оMeAeH`, game/scripts/frame2.js:32171–32171
const RAIL4_FRAME: f64 = 40.0;

/// First rail frame with the [`RAIL5_KIND`] hit.
///
/// Original: literal in `$оMeAeH`, game/scripts/frame2.js:32174–32174
const RAIL5_FRAME: f64 = 48.0;

/// Second rail frame with the [`RAIL5_KIND`] hit.
///
/// Original: literal in `$оMeAeH`, game/scripts/frame2.js:32174–32174
const RAIL5_SECOND_FRAME: f64 = 22.0;

/// Full power from which a rail of another frame has the [`RAIL2_KIND`]
/// hit.
///
/// Original: literal in `$оMeAeH`, game/scripts/frame2.js:32178–32178
const STRONG_RAIL_POWER: f64 = 5.0;

/// Power a rail keeps at each bounce in a multiplayer match.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29491–29491
const BOUNCE_POWER_KEPT: f64 = 0.35;

/// Share of the speed the hit effect shows before the hit point and the
/// rail moves on past it.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:29498–29580
const HALF_STEP: f64 = 0.5;

/// The effect kind of a rail's hit, by its frame and full power.
///
/// Original: `$оMeAeH`, game/scripts/frame2.js:32163–32183
fn rail_hit_kind(bullet: &Projectile) -> f64 {
    if bullet.current_frame == RAIL3_FRAME {
        return RAIL3_KIND;
    }
    if bullet.current_frame == RAIL6_FRAME {
        return RAIL6_KIND;
    }
    if bullet.current_frame == RAIL4_FRAME {
        return RAIL4_KIND;
    }
    if bullet.current_frame == RAIL5_FRAME || bullet.current_frame == RAIL5_SECOND_FRAME {
        return RAIL5_KIND;
    }
    if bullet.maxpower < STRONG_RAIL_POWER {
        return RAIL_KIND;
    }
    RAIL2_KIND
}

/// A rail hit a wall: part of the closure `$AeеolО` (see
/// [`crate::bullet_logic::wall_hit::run_wall_hit`], which cites it).
pub(crate) fn hit_rail(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let is_rail = projectile(world, pass.index)?.cclass == RAIL;
    if is_rail && state.mp_mode && state.game_mode != TEAM_MODE {
        projectile_mut(world, pass.index)?.power *= BOUNCE_POWER_KEPT;
        if projectile(world, pass.index)?.power < MIN_POWER {
            if pass.side != INSIDE {
                show_hit(state, world, events, pass)?;
                move_past(state, world, pass)?;
            }
            projectile_mut(world, pass.index)?.visible = false;
        } else {
            if pass.side != INSIDE {
                show_hit(state, world, events, pass)?;
                effect(
                    state,
                    world,
                    events,
                    pass.rx.to_number(),
                    pass.ry.to_number(),
                    RAIL_TARGET_KIND,
                    0.0,
                    0.0,
                )?;
            }
            bounce(state, world, pass)?;
        }
    } else if projectile(world, pass.index)?.cclass == RAIL {
        if pass.side != INSIDE {
            show_hit(state, world, events, pass)?;
            move_past(state, world, pass)?;
        }
        projectile_mut(world, pass.index)?.visible = false;
    }
    Some(())
}

/// `x, y` become half a step before the hit point, where the rail's hit
/// effect shows at its rotation (29498–29501, 29516–29519, 29574–29577).
fn show_hit(state: &mut State, world: &mut World, events: &mut Events, pass: &Pass) -> Option<()> {
    let speed_horizontal = projectile(world, pass.index)?.spx;
    projectile_mut(world, pass.index)?.position_horizontal =
        tracked(state, pass.rx.to_number() - speed_horizontal * HALF_STEP)?;
    let speed_vertical = projectile(world, pass.index)?.spy;
    projectile_mut(world, pass.index)?.position_vertical =
        tracked(state, pass.ry.to_number() - speed_vertical * HALF_STEP)?;
    let bullet = projectile(world, pass.index)?;
    let (horizontal, vertical) = (bullet.position_horizontal, bullet.position_vertical);
    let kind = rail_hit_kind(bullet);
    let rotation = bullet.rotation;
    effect(
        state, world, events, horizontal, vertical, kind, rotation, 0.0,
    )
}

/// `x, y` become half a step past the hit point (29503–29504,
/// 29579–29580).
fn move_past(state: &mut State, world: &mut World, pass: &Pass) -> Option<()> {
    let speed_horizontal = projectile(world, pass.index)?.spx;
    projectile_mut(world, pass.index)?.position_horizontal =
        tracked(state, pass.rx.to_number() + speed_horizontal * HALF_STEP)?;
    let speed_vertical = projectile(world, pass.index)?.spy;
    projectile_mut(world, pass.index)?.position_vertical =
        tracked(state, pass.ry.to_number() + speed_vertical * HALF_STEP)?;
    Some(())
}

/// The rail's speed into the wall turns back (a rail that started inside
/// vanishes), it moves on from one unit plus half a step past the hit
/// point, and the clip turns along its speed (29543–29565).
fn bounce(state: &mut State, world: &mut World, pass: &Pass) -> Option<()> {
    let bullet = projectile_mut(world, pass.index)?;
    if pass.side == TOP_SIDE {
        bullet.spy = -math_abs(bullet.spy);
    }
    if pass.side == BOTTOM_SIDE {
        bullet.spy = math_abs(bullet.spy);
    }
    if pass.side == RIGHT_SIDE {
        bullet.spx = math_abs(bullet.spx);
    }
    if pass.side == LEFT_SIDE {
        bullet.spx = -math_abs(bullet.spx);
    }
    if pass.side == INSIDE {
        bullet.visible = false;
    }
    bullet.position_horizontal = tracked(state, pass.rx.to_number() + math_sign(bullet.spx))?;
    bullet.position_vertical = tracked(state, pass.ry.to_number() + math_sign(bullet.spy))?;
    bullet.position_horizontal =
        tracked(state, bullet.position_horizontal + bullet.spx * HALF_STEP)?;
    bullet.position_vertical = tracked(state, bullet.position_vertical + bullet.spy * HALF_STEP)?;
    bullet.rotation = ROTATION_OFFSET - js_atan2(bullet.spx, bullet.spy) / PI * HALF_TURN_DEGREES;
    Some(())
}
