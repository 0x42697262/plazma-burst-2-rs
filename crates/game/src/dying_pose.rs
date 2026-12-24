//! A dying character (frame2.js:36936–37002), part of the health effects
//! of `PlayerLogic` ([`crate::health_effects`]): it bubbles at the head in
//! water, bleeds health (a player down to 1 in a match of the second
//! reduced mode, a bot faster away from the local player's team), stays
//! fallen, and writhes on the ground, turning to face along its body.
use crate::atom::{ElementKey, World, element, slot};
use crate::contact::{Events, Player, State};
use crate::effect::{BUBBLE_EFFECT, effect};
use crate::script_value::ScriptValue;
use pb2_js_number::{js_cos, js_sin};

/// A draw above this bubbles at the head of a dying character in water.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36938–36938
const BUBBLE_CHANCE: f64 = 0.8;

/// Health a dying player loses per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36944–36944
const PLAYER_BLEED: f64 = 0.1;

/// Match state while the match runs, `$ММ.$ОeрoT`.
///
/// Original: `$ММ.$ОeрoT`, game/scripts/libs/flash.js:41–41
const MATCH_RUNNING: f64 = 0.0;

/// Game mode `$ММ.$eHTНT`, in which a dying player keeps 1 health once
/// the match is not running.
///
/// Original: `$ММ.$eHTНT`, game/scripts/libs/flash.js:39–39
const SECOND_REDUCED_MODE: f64 = 3.0;

/// Health a dying player keeps in that mode.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36948–36949
const KEPT_HEALTH: f64 = 1.0;

/// Distance from the local player, each way, beyond which a dying ally
/// bot bleeds.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36955–36955
const ALLY_BLEED_DISTANCE: f64 = 600.0;

/// Health a dying ally bot far from the local player loses per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36956–36956
const ALLY_BLEED: f64 = 0.01;

/// Health a dying enemy bot loses per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36959–36959
const ENEMY_BLEED: f64 = 0.05;

/// Stability of a dying character, at most.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36962–36963
const DYING_STABILITY: f64 = -0.2;

/// Push of the toe against the side, and of each leg and the body with
/// it, per tick.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36968–36978
const SIDE_PUSH: (f64, f64, f64) = (0.2, 0.1, 0.2);

/// Lift of the body and drop of the toe per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36972–36973
const BODY_LIFT: f64 = 0.8;

/// Terms of the head's lift, written `0.7-0.5-Math.sin(hea*0.3)`.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36975–36976
const HEAD_LIFT: (f64, f64) = (0.7, 0.5);

/// Rate of the head's lift per unit of health.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36975–36976
const HEAD_LIFT_RATE: f64 = 0.3;

/// Rate of the arms' and the toe's writhing per unit of health.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36980–36987
const WRITHE_RATE: f64 = 0.9;

/// Horizontal and vertical swing of each arm, and the toe's vertical
/// swing, per tick.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36980–36987
const WRITHE_SWING: (f64, f64, f64) = (0.7, 0.4, 0.8);

/// Height of the feet above the body, at least, for the character to
/// face along its body.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36989–36990
const LYING_HEIGHT: f64 = 20.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// The atoms of a character the writhing moves.
#[derive(Debug, Clone, Copy)]
struct Bones {
    body: Option<f64>,
    toe: Option<f64>,
    first_leg: Option<f64>,
    second_leg: Option<f64>,
    first_arm: Option<f64>,
    second_arm: Option<f64>,
    head_end: Option<f64>,
}

impl Bones {
    fn of(mover: &Player) -> Self {
        Self {
            body: mover.b_body,
            toe: mover.b_toe,
            first_leg: mover.b_leg1,
            second_leg: mover.b_leg2,
            first_arm: mover.b_arm1,
            second_arm: mover.b_arm2,
            head_end: mover.b_head_end,
        }
    }
}

fn add(list: &mut [f64], atom: impl ElementKey, amount: f64) -> Option<()> {
    *list.get_mut(slot(atom)?)? += amount;
    Some(())
}

fn subtract(list: &mut [f64], atom: impl ElementKey, amount: f64) -> Option<()> {
    *list.get_mut(slot(atom)?)? -= amount;
    Some(())
}

/// Bubble, bleed, stay fallen and writhe. `water_friction` is the local
/// `$0с0Мlс` the water block set (frame2.js:36301, 36311); `events`
/// receives the bubble. `None` where the original throws or a draw is
/// missing.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36936–37002
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    reason = "Keep the original nested tests and exact comparisons"
)]
pub(crate) fn pose_dying(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    water_friction: ScriptValue,
) -> Option<()> {
    if character(state, world)?.inwater {
        if water_friction.is_truthy() {
            if state.random()? > BUBBLE_CHANCE {
                let head = character(state, world)?.b_head_start;
                let horizontal = element(&world.atoms.ax, head)?;
                let vertical = element(&world.atoms.ay, head)?;
                effect(
                    state,
                    world,
                    events,
                    horizontal,
                    vertical,
                    BUBBLE_EFFECT,
                    0.0,
                    0.0,
                )?;
            }
        }
    }
    let speed = state.thispulspeed;
    if character(state, world)?.isplayer {
        let mover = character_mut(state, world)?;
        mover.hea -= PLAYER_BLEED * speed;
        if state.mp_gamestate != MATCH_RUNNING {
            if state.game_mode == SECOND_REDUCED_MODE {
                if mover.hea < KEPT_HEALTH {
                    mover.hea = KEPT_HEALTH;
                }
            }
        }
    } else {
        let local = world.mens.get(slot(state.mp_myid)?)?;
        let (local_team, local_horizontal, local_vertical) = (
            local.team,
            local.position_horizontal,
            local.position_vertical,
        );
        let mover = character_mut(state, world)?;
        if mover.team == local_team {
            let is_far = mover.position_horizontal < local_horizontal - ALLY_BLEED_DISTANCE
                || mover.position_horizontal > local_horizontal + ALLY_BLEED_DISTANCE
                || mover.position_vertical < local_vertical - ALLY_BLEED_DISTANCE
                || mover.position_vertical > local_vertical + ALLY_BLEED_DISTANCE;
            if is_far {
                mover.hea -= ALLY_BLEED * speed;
            }
        } else {
            mover.hea -= ENEMY_BLEED * speed;
        }
    }
    let mover = character_mut(state, world)?;
    if mover.stability > DYING_STABILITY {
        mover.stability = DYING_STABILITY;
    }
    writhe(state, world)
}

/// Push the toe, legs and body against the side, lift the body and the
/// head, swing the arms and the toe with the health, and face along the
/// body while the feet are not well below it.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36966–36997
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn writhe(state: &State, world: &mut World) -> Option<()> {
    let speed = state.thispulspeed;
    let mover = character(state, world)?;
    let bones = Bones::of(mover);
    let (side, health) = (mover.side, mover.hea);
    let (toe_push, leg_push, body_push) = SIDE_PUSH;
    let atoms = &mut world.atoms;
    subtract(&mut atoms.atox, bones.toe, side * toe_push * speed)?;
    add(&mut atoms.atox, bones.first_leg, side * leg_push * speed)?;
    add(&mut atoms.atox, bones.second_leg, side * leg_push * speed)?;
    subtract(&mut atoms.atoy, bones.body, BODY_LIFT * speed)?;
    add(&mut atoms.atoy, bones.toe, BODY_LIFT * speed)?;
    let (lift, lift_offset) = HEAD_LIFT;
    subtract(
        &mut atoms.atoy,
        bones.head_end,
        (lift - lift_offset - js_sin(health * HEAD_LIFT_RATE)) * speed,
    )?;
    add(
        &mut atoms.atoy,
        bones.toe,
        (lift - lift_offset - js_sin(health * HEAD_LIFT_RATE)) * speed,
    )?;
    add(&mut atoms.atox, bones.body, side * body_push * speed)?;
    let (arm_horizontal, arm_vertical, toe_vertical) = WRITHE_SWING;
    add(
        &mut atoms.atox,
        bones.first_arm,
        js_sin(health * WRITHE_RATE) * arm_horizontal * side * speed,
    )?;
    add(
        &mut atoms.atoy,
        bones.first_arm,
        js_cos(health * WRITHE_RATE) * arm_vertical * speed,
    )?;
    subtract(
        &mut atoms.atox,
        bones.second_arm,
        js_sin(health * WRITHE_RATE) * arm_horizontal * side * speed,
    )?;
    subtract(
        &mut atoms.atoy,
        bones.second_arm,
        js_cos(health * WRITHE_RATE) * arm_vertical * speed,
    )?;
    add(
        &mut atoms.atoy,
        bones.toe,
        js_cos(health * WRITHE_RATE) * toe_vertical * speed,
    )?;
    let body_vertical = element(&atoms.ay, bones.body)?;
    if body_vertical > element(&atoms.ay, bones.first_leg)? - LYING_HEIGHT {
        if body_vertical > element(&atoms.ay, bones.second_leg)? - LYING_HEIGHT {
            let side = if element(&atoms.ax, bones.body)? > element(&atoms.ax, bones.toe)? {
                1.0
            } else {
                -1.0
            };
            character_mut(state, world)?.side = side;
        }
    }
    Some(())
}
