//! Water, facing and aim of a living character (frame2.js:36300–36385), the
//! second block inside `if(mc.hea>0)` of `PlayerLogic`: the first water
//! its toe is in makes it stand or float, unstable, and hurts it with the
//! water's damage; then the network check, the side it faces and the
//! angle of its aim.
use crate::atom::{World, element};
use crate::bone::verift_mp;
use crate::contact::{Events, Hit, Player, State};
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::script_value::{ScriptValue, read};
use crate::trace::{ThinRectangles, trace_line_f_nopushers, trace_point_no_ragdolls};
use pb2_js_number::js_atan2;

/// Checkpoint number `verift_mp` receives after the water.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36349–36356
const CHECKPOINT_WATER: f64 = -1.0;

/// `lastshotbygun` of a character hurt by water, `$1сс0М`; Flash writes
/// `"acid"` at the same statement (MainTimeline.as:32509), and
/// `lastshotbygun_name` (frame2.js:8349) reads it by name.
///
/// Original: `$1сс0М`, game/scripts/frame2.js:4791–4791
const ACID: f64 = -14.0;

/// Margin around a water's sides and top within which the toe is in it.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36304–36306
const WATER_MARGIN: f64 = 10.0;

/// Margin below a water's bottom within which the toe is in it.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36307–36307
const WATER_BOTTOM_MARGIN: f64 = 40.0;

/// Depth below a water's top, besides the crouch, within which the toe
/// stands.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36313–36313
const STANDING_DEPTH: f64 = 50.0;

/// Stability of a character in water, at most.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36319–36320
const WATER_STABILITY: f64 = -0.1;

/// A draw above this makes the water's damage hurt.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36336–36336
const HURT_CHANCE: f64 = 0.95;

/// Share of the water's damage each of the four screen edges shows.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36340–36343
const EDGE_SHARE: f64 = 4.0;

/// Stability above which a player faces its aim.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36361–36361
const PLAYER_FACING_STABILITY: f64 = -0.1;

/// Stability from which any character faces its aim.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36361–36361
const FACING_STABILITY: f64 = 0.3;

/// `ax[mc.b_p2]` and `ay[mc.b_p2]` of a character: only guns and vehicles
/// have a `b_p2` (frame2.js:9126, 15239), so the read is `undefined`,
/// which compares and adds as NaN.
///
/// Original: reads in `$0Мpеol`, game/scripts/frame2.js:36373–36373
const NO_ATOM_POSITION: f64 = f64::NAN;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Water, network check, facing and aim of `mc`, player `player_index`.
/// `water_friction` is the function's local `$0с0Мlс` (`var` at
/// frame2.js:36301), which later blocks read (36937, 37312). `clock`
/// is `getTimer()`, passed to `hurt`. `None` where the original throws.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36300–36385
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn update_water_and_aim(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
    water_friction: &mut ScriptValue,
) -> Option<()> {
    character_mut(state, world)?.inwater = false;
    *water_friction = ScriptValue::Boolean(true);
    state.i2 = 0.0;
    while state.i2 < state.watertotal && !character(state, world)?.inwater {
        wade(state, world, events, player_index, clock, water_friction)?;
        state.i2 += 1.0;
    }
    if state.mp_mode {
        let mover = character(state, world)?.clone();
        for atom in [
            mover.b_body,
            mover.b_toe,
            mover.b_leg1,
            mover.b_leg2,
            mover.b_arm1,
            mover.b_arm2,
            mover.b_head_start,
            mover.b_head_end,
        ] {
            verift_mp(world, atom, CHECKPOINT_WATER)?;
        }
    }
    let mover = character(state, world)?;
    let faces_aim = (mover.stability > PLAYER_FACING_STABILITY && mover.isplayer)
        || mover.stability >= FACING_STABILITY
        || mover.inwater;
    if faces_aim {
        if !mover.dying {
            let side = if mover.tarx > mover.position_horizontal {
                1.0
            } else {
                -1.0
            };
            character_mut(state, world)?.side = side;
        }
    }
    aim(state, world, player_index)
}

/// Water `i2`: with the toe inside it, the character is in water, takes
/// its friction, stands where its toe is shallow above ground, loses its
/// stability, and takes the water's damage.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36304–36346
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    clippy::needless_bool_assign,
    reason = "Keep the original exact comparisons, nested tests and if-else"
)]
fn wade(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
    water_friction: &mut ScriptValue,
) -> Option<()> {
    let water = &world.water;
    let toe = character(state, world)?.b_toe;
    let toe_horizontal = element(&world.atoms.ax, toe)?;
    let toe_vertical = element(&world.atoms.ay, toe)?;
    let left = element(&water.wax, state.i2)?;
    if toe_horizontal > left - WATER_MARGIN {
        if toe_horizontal < left + element(&water.waw, state.i2)? + WATER_MARGIN {
            let top = element(&water.way, state.i2)?;
            if toe_vertical > top - WATER_MARGIN {
                if toe_vertical < top + element(&water.wah, state.i2)? + WATER_BOTTOM_MARGIN {
                    character_mut(state, world)?.inwater = true;
                    *water_friction = read(&world.water.wa_friction, state.i2);
                    let sit = character(state, world)?.sit;
                    let is_standing = toe_vertical < top + sit * state.sitmax + STANDING_DEPTH
                        && trace_point_no_ragdolls(state, toe_horizontal, top - WATER_MARGIN)?;
                    let mover = character_mut(state, world)?;
                    if is_standing {
                        mover.stand = true;
                    } else {
                        mover.stand = false;
                    }
                    if !state.mp_mode || !mover.isplayer || state.mp_myid == player_index {
                        if mover.stability > WATER_STABILITY {
                            mover.stability = WATER_STABILITY;
                        }
                    }
                    let damage = element(&world.water.wadamage, state.i2)?;
                    if damage > 0.0 {
                        take_damage(state, world, events, player_index, clock, damage)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// The water's damage: health, the hit and its cause, unless another
/// client controls the player; the regeneration restarts; one tick in
/// twenty a pain reaction; the local player's screen edges.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36323–36345
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn take_damage(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
    damage: f64,
) -> Option<()> {
    let speed = state.thispulspeed;
    let body_hit = state.body_hit;
    let mover = character_mut(state, world)?;
    if !state.mp_mode || state.mp_myid == player_index || !mover.isplayer {
        mover.hea -= damage * speed;
        mover.lastshot = Hit::Number(body_hit);
        mover.lastshotbygun = crate::last_shot_by_gun::LastShotByGun::Number(ACID);
    }
    mover.regentim = 0.0;
    if state.random()? > HURT_CHANCE {
        hurt(
            state,
            world,
            events,
            player_index,
            DEFAULT_HURT_POWER,
            clock,
        )?;
    }
    if player_index == state.mp_myid {
        let power = damage / EDGE_SHARE * speed;
        crate::hurt_feedback::hurt_my_player(state, world, events, (-1.0, 0.0), power)?;
        let power = damage / EDGE_SHARE * speed;
        crate::hurt_feedback::hurt_my_player(state, world, events, (1.0, 0.0), power)?;
        let power = damage / EDGE_SHARE * speed;
        crate::hurt_feedback::hurt_my_player(state, world, events, (0.0, -1.0), power)?;
        let power = damage / EDGE_SHARE * speed;
        crate::hurt_feedback::hurt_my_player(state, world, events, (0.0, 1.0), power)?;
    }
    Some(())
}

/// The aim angle from the body to the aim point; a remote player's aim
/// is moved by its network offset, which is dropped when a wall lies
/// along it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36371–36383
///
/// # Quirk
/// The wall test traces from `ax[mc.b_p2]`, which a character does not
/// have (see [`NO_ATOM_POSITION`]): every bound is NaN, so no rectangle
/// is hit and the offset is always kept.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn aim(state: &mut State, world: &mut World, player_index: f64) -> Option<()> {
    let mover = character(state, world)?;
    if mover.isplayer && player_index != state.mp_myid && !state.mp_favor_the_shooter {
        let offset_horizontal = mover.mp_offset_x;
        let offset_vertical = mover.mp_offset_y;
        let is_clear = trace_line_f_nopushers(
            state,
            NO_ATOM_POSITION,
            NO_ATOM_POSITION,
            NO_ATOM_POSITION - offset_horizontal,
            NO_ATOM_POSITION - offset_vertical,
            ThinRectangles::Test,
        )?;
        if !is_clear {
            let mover = character_mut(state, world)?;
            mover.mp_offset_x = 0.0;
            mover.mp_offset_y = 0.0;
        }
        let mover = character(state, world)?;
        let angle = js_atan2(
            mover.tarx - element(&world.atoms.ax, mover.b_body)? + mover.mp_offset_x,
            mover.tary - element(&world.atoms.ay, mover.b_body)? + mover.mp_offset_y,
        );
        character_mut(state, world)?.ang = angle;
    } else {
        let mover = character(state, world)?;
        let angle = js_atan2(
            mover.tarx - element(&world.atoms.ax, mover.b_body)?,
            mover.tary - element(&world.atoms.ay, mover.b_body)?,
        );
        character_mut(state, world)?.ang = angle;
    }
    Some(())
}
