//! Legs of a stable character on foot (frame2.js:36743–36847), the
//! `if(mc.stand)` branch at the end of the standing block of
//! `PlayerLogic` ([`crate::standing`]): the legs swing with `idle_phase`
//! or step apart while crouched, the jump key throws the character up,
//! and the walk ([`crate::walk`]) moves it with step sounds.
use crate::atom::{World, element};
use crate::contact::{Events, Player, State, js_min};
use crate::physics::math_abs;
use crate::standing::turn;
use crate::walk::walk;
use pb2_js_number::{js_cos, js_sin};

/// Offset of the idle swing's phase.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36746–36746
const IDLE_OFFSET: f64 = 0.3;

/// Pull of each leg on foot at no stability and per unit of stability.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36751–36771
const FOOT_PULL: (f64, f64) = (0.4, 0.2);

/// Spread of the legs per unit of lost stability, in units of the scale;
/// the global `xx`.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36750–36750
const UNSTEADY_SPREAD: f64 = 10.0;

/// Swing of a standing leg, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36751–36752
const STANDING_SWING: f64 = 13.0;

/// Height of a foot above the position, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36751–36771
const FOOT_HEIGHT: f64 = 3.0;

/// Lift of a foot per unit of walking speed, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36751–36771
const FOOT_LIFT: f64 = 5.0;

/// Stance of the crouched legs at rest, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36765–36766
const CROUCH_STANCE: f64 = 15.0;

/// Swing and lead of the front crouched leg, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36770–36771
const CROUCH_SWING: f64 = 10.0;

/// Lead of the back crouched leg, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36771–36771
const CROUCH_BACK_LEAD: f64 = 5.0;

/// Jump speed per unit of stability, mobility, scale and jump scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36778–36778
const JUMP_SPEED: f64 = 8.0;

/// Fastest jump of the mobility.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36778–36778
const MOBILITY_LIMIT: f64 = 2.0;

/// Extra jump speed of a player without a gun.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36787–36787
const UNARMED_JUMP: f64 = 2.0;

/// Horizontal speed, along the walk, above which a jump adds the
/// walking speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36790–36790
const RUNNING_JUMP_SPEED: f64 = 0.3;

/// Spread of the legs in a jump, in units of the scale.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36795–36796
const JUMP_SPREAD: f64 = 5.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Legs of `mc` on foot, the jump and the walk; `events` receives the
/// step sounds. `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36744–36847
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
pub(crate) fn stride_on_foot(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
) -> Option<()> {
    let speed = state.thispulspeed;
    let mover = character_mut(state, world)?;
    if mover.moving_speed == 0.0 {
        mover.idle_phase += js_sin(mover.idle_phase - IDLE_OFFSET) * 0.5 * speed;
    }
    if mover.sit == 0.0 {
        swing_legs(state, world)?;
    } else {
        spread_crouched_legs(state, world)?;
    }
    if character(state, world)?.act_movey == -1.0 && !state.hup {
        jump(state, world)?;
    }
    if character(state, world)?.moving_speed != 0.0 {
        walk(state, world, events)?;
    }
    Some(())
}

/// Standing legs swing with `idle_phase`, spread by lost stability (`xx`)
/// and lifted by the walking speed.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36749–36753
fn swing_legs(state: &mut State, world: &mut World) -> Option<()> {
    let sitmax = state.sitmax;
    state.xx = (1.0 - character(state, world)?.stability) * UNSTEADY_SPREAD;
    let spread = state.xx;
    let mover = character(state, world)?;
    let lift = js_cos(mover.idle_phase) * FOOT_LIFT * math_abs(mover.moving_speed / mover.scale);
    let target = (
        mover.position_horizontal
            + (spread + js_sin(mover.idle_phase) * STANDING_SWING) * mover.scale,
        mover.position_vertical + (-FOOT_HEIGHT + lift * 2.0 - mover.sit * sitmax) * mover.scale,
    );
    let (leg, power) = (mover.b_leg1, FOOT_PULL.0 + FOOT_PULL.1 * mover.stability);
    turn(state, world, leg, target, power)?;
    let mover = character(state, world)?;
    let lift = js_cos(mover.idle_phase) * FOOT_LIFT * math_abs(mover.moving_speed / mover.scale);
    let target = (
        mover.position_horizontal
            + (-spread - js_sin(mover.idle_phase) * STANDING_SWING) * mover.scale,
        mover.position_vertical + (-FOOT_HEIGHT - lift * 2.0 - mover.sit * sitmax) * mover.scale,
    );
    let (leg, power) = (mover.b_leg2, FOOT_PULL.0 + FOOT_PULL.1 * mover.stability);
    turn(state, world, leg, target, power)
}

/// Crouched legs: the one toward the character's side is the front one
/// (`i3`), the other the back one (`i2`); at rest they stand apart, else
/// they step with `idle_phase`.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36755–36773
fn spread_crouched_legs(state: &mut State, world: &mut World) -> Option<()> {
    let sitmax = state.sitmax;
    let mover = character(state, world)?;
    state.i3 = mover.b_leg2?;
    state.i2 = mover.b_leg1?;
    let is_first_ahead = element(&world.atoms.ax, mover.b_leg1)? * mover.side
        > element(&world.atoms.ax, mover.b_leg2)? * mover.side;
    if is_first_ahead {
        state.i3 = mover.b_leg1?;
        state.i2 = mover.b_leg2?;
    }
    let power = FOOT_PULL.0 + FOOT_PULL.1 * mover.stability;
    if mover.act_movex == 0.0 {
        let target = (
            mover.position_horizontal + mover.side * CROUCH_STANCE * mover.scale,
            mover.position_vertical + (-FOOT_HEIGHT - mover.sit * sitmax) * mover.scale,
        );
        turn(state, world, state.i3, target, power)?;
        let mover = character(state, world)?;
        let target = (
            mover.position_horizontal - mover.side * CROUCH_STANCE * mover.scale,
            mover.position_vertical + (-FOOT_HEIGHT - mover.sit * sitmax) * mover.scale,
        );
        let power = FOOT_PULL.0 + FOOT_PULL.1 * mover.stability;
        turn(state, world, state.i2, target, power)
    } else {
        let lift = js_min(js_cos(mover.idle_phase), 0.0)
            * FOOT_LIFT
            * math_abs(mover.moving_speed / mover.scale);
        let target = (
            mover.position_horizontal
                + (js_sin(mover.idle_phase) * CROUCH_SWING + mover.side * CROUCH_SWING)
                    * mover.scale,
            mover.position_vertical + (-FOOT_HEIGHT + lift - mover.sit * sitmax) * mover.scale,
        );
        turn(state, world, state.i3, target, power)?;
        let mover = character(state, world)?;
        let lift = js_min(js_cos(mover.idle_phase), 0.0)
            * FOOT_LIFT
            * math_abs(mover.moving_speed / mover.scale);
        let target = (
            mover.position_horizontal
                + (-js_sin(mover.idle_phase) * CROUCH_SWING - mover.side * CROUCH_BACK_LEAD)
                    * mover.scale,
            mover.position_vertical + (-FOOT_HEIGHT - lift - mover.sit * sitmax) * mover.scale,
        );
        let power = FOOT_PULL.0 + FOOT_PULL.1 * mover.stability;
        turn(state, world, state.i2, target, power)
    }
}

/// The jump: an upward speed by stability, mobility, scale and jump
/// scale, more for a player without a gun, the walking speed added when
/// already running that way, and the legs spread below.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36777–36797
#[expect(
    clippy::float_cmp,
    clippy::manual_midpoint,
    reason = "Keep the original exact comparisons and its halving of mobility plus one"
)]
fn jump(state: &State, world: &mut World) -> Option<()> {
    let mover = character_mut(state, world)?;
    mover.toy = -JUMP_SPEED
        * mover.stability
        * js_min((mover.mobility + 1.0) / 2.0, MOBILITY_LIMIT)
        * mover.scale
        * mover.jump_scale;
    mover.position_vertical -= 1.0;
    if mover.curwea == -1.0 && mover.isplayer {
        mover.toy -= UNARMED_JUMP * mover.scale * mover.jump_scale;
    }
    let is_running_along = (mover.moving_speed > 0.0 && mover.tox > RUNNING_JUMP_SPEED)
        || (mover.moving_speed < 0.0 && mover.tox < -RUNNING_JUMP_SPEED);
    if is_running_along {
        mover.tox += mover.moving_speed * mover.scale * mover.jump_scale;
    }
    let mover = character(state, world)?;
    let target = (
        mover.position_horizontal + (-mover.tox - JUMP_SPREAD) * mover.scale,
        mover.position_vertical,
    );
    let (leg, power) = (mover.b_leg1, mover.stability);
    turn(state, world, leg, target, power)?;
    let mover = character(state, world)?;
    let target = (
        mover.position_horizontal + (-mover.tox + JUMP_SPREAD) * mover.scale,
        mover.position_vertical,
    );
    let (leg, power) = (mover.b_leg2, mover.stability);
    turn(state, world, leg, target, power)
}
