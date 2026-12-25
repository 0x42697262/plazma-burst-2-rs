//! Limbs whose health ran out break, and broken limbs whose health came
//! back mend: the atoms' radii, the constraints, the body's split into two
//! halves joined by new atoms, the blood, and the failed level of a hero
//! in strict mode.
use crate::atom::{ElementKey, World, slot};
use crate::constraint::{Link, NOT_GIVEN, connect};
use crate::contact::{Event, Events, LevelEnd, LimbChange, Player, Sound, State};
use crate::heal::make_dying;
use crate::projectile::{PointShape, create_point};
use crate::script_value::{ScriptValue, write};
use crate::spawn::spawn_player_immediately;

/// `armored` of a robot, which breaks with a metal sound.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16283–16283
const ROBOT: f64 = 2.0;

/// Radius factor of a broken leg's atoms.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16317–16317
const BROKEN_LEG_RADIUS: f64 = 0.3;

/// Length of a broken leg's constraint per unit of scale.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16320–16320
const BROKEN_LEG_LENGTH: f64 = 20.0;

/// Length of a whole leg's constraint per unit of scale.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16358–16358
const WHOLE_LEG_LENGTH: f64 = 31.0;

/// `chio` of a removed constraint and `aio` of a disposed atom.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16323–16323
const REMOVED: f64 = -1.0;

/// Factor of the body's angle constraints while the legs are broken.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16326–16326
const BROKEN_LEG_BODY_ANGLE: f64 = 0.6;

/// Effect kind of `flow_at`'s blood.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16329–16329
const BLOOD_FLOW: f64 = 0.0;

/// Height over which a broken leg's blood starts.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16329–16329
const LEG_BLOOD_HEIGHT: f64 = 20.0;

/// Lowest speed of a broken limb's blood.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16329–16329
const LIMB_BLOOD_SPEED: f64 = -2.0;

/// Spread of a broken limb's blood speed.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16329–16329
const LIMB_BLOOD_SPREAD: f64 = 4.0;

/// Drops of a broken leg's or arm's blood.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16329–16329
const LIMB_BLOOD_DROPS: f64 = 6.0;

/// `exp_task`'s task of breaking an enemy's legs.
///
/// Original: `$lТeо0H`, game/scripts/frame2.js:16339–16339
const LEGS_TASK: f64 = 19.0;

/// `exp_task`'s task of breaking an enemy's arms.
///
/// Original: `$lAHНIH`, game/scripts/frame2.js:16433–16433
const ARMS_TASK: f64 = 20.0;

/// Radius factor of a broken arm's atoms.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16400–16400
const BROKEN_ARM_RADIUS: f64 = 0.4;

/// Badge of splitting an enemy's body.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16470–16470
const SPLIT_BADGE: f64 = 15.0;

/// Radius of the atoms between a broken body's halves.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16498–16498
const SPLIT_ATOM_RADIUS: f64 = 7.0;

/// Material of the atoms between a broken body's halves.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16498–16498
const SPLIT_ATOM_MATERIAL: f64 = 1.0;

/// Kind of a broken body's constraints, both ways.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16503–16503
const SPLIT_LINK_KIND: f64 = 0.0;

/// Length of a broken body's constraints as a share of the body's.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16503–16503
const SPLIT_LINK_LENGTH: f64 = 0.75;

/// Height over which a broken body's blood starts.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16518–16518
const BODY_BLOOD_HEIGHT: f64 = 15.0;

/// Lowest speed of a broken body's blood.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16518–16518
const BODY_BLOOD_SPEED: f64 = -6.0;

/// Spread of a broken body's blood speed.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16518–16518
const BODY_BLOOD_SPREAD: f64 = 12.0;

/// Drops of a broken body's blood and of the head's last spurt.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16518–16518
const BODY_BLOOD_DROPS: f64 = 7.0;

/// Health of a character whose body or head broke.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16525–16525
const GIBBED_HEALTH: f64 = -1000.0;

/// Radius factor of a broken head's first atom.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16602–16602
const BROKEN_HEAD_RADIUS: f64 = 0.5;

/// Radius factor of a broken head's second atom.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16603–16603
const BROKEN_HEAD_END_RADIUS: f64 = 0.1;

/// Height over which a broken head's blood starts.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16606–16606
const HEAD_BLOOD_HEIGHT: f64 = 5.0;

/// Lowest speed of a broken head's first two spurts.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16606–16606
const HEAD_BLOOD_SPEED: f64 = -30.0;

/// Spread of a broken head's first two spurts.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16606–16606
const HEAD_BLOOD_SPREAD: f64 = 60.0;

/// Upward lift of the head's first spurt.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16606–16606
const HEAD_BLOOD_LIFT: f64 = 5.0;

/// Upward lift of the head's second and third spurts.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16607–16607
const HEAD_BLOOD_HIGH_LIFT: f64 = 10.0;

/// Drops of the head's first two spurts.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16606–16606
const HEAD_BLOOD_DROPS: f64 = 6.0;

/// Lowest speed of the head's third spurt.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16608–16608
const HEAD_LAST_SPEED: f64 = -40.0;

/// Spread of the head's third spurt.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16608–16608
const HEAD_LAST_SPREAD: f64 = 80.0;

/// Drops of the head's third spurt.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16608–16608
const HEAD_LAST_DROPS: f64 = 8.0;

/// Draw above which a sound is the first of two.
///
/// Original: literal in `$IHcоТ`, game/scripts/frame2.js:16463–16463
const FIRST_SOUND_CHANCE: f64 = 0.5;

/// The heroes whose broken limbs fail a level in strict mode (`char` 1,
/// 3, 13 and 38).
///
/// Original: literals in `$IHcоТ`, game/scripts/frame2.js:16629–16629
const STRICT_HEROES: [f64; 4] = [1.0, 3.0, 13.0, 38.0];

/// `LAST_ERROR` when a hero teammate died.
///
/// Original: `$OТclА`, game/_strings.js
const TEAMMATE_DIED: &str = "YOUR TEAMMATE DIED.";

/// Hint when a hero teammate died.
///
/// Original: `$eННHl`, game/_strings.js
const HINT_TEAMMATE_DIED: &str = "Your teammate died.";

/// `LAST_ERROR` when a hero teammate lost a limb.
///
/// Original: `$lATpI`, game/_strings.js
const TEAMMATE_INJURED: &str = "YOUR TEAMMATE IS CRITICALLY INJURED.";

/// Hint when a hero teammate lost a limb.
///
/// Original: `$0OТрО`, game/_strings.js
const HINT_TEAMMATE_INJURED: &str = "Your teammate is critically injured.";

/// Debug text of the disabled `exp_task`.
///
/// Original: `$oeТAО`, game/_strings.js
const EXP_TASKS_DISABLED: &str = "Experience tasks are currently disabled";

/// `mens[n].team!==mens[mp_myid]` (frame2.js:16337, 16431) compares a
/// number with a character object strictly, which never holds equal.
const TEAM_IS_NOT_A_CHARACTER: bool = true;

/// `exp_task` (`$ОpOc0`): it logs once (`traceOnce`, a debug output) that
/// experience tasks are disabled and returns; its task and name are
/// unused.
///
/// Original: `$ОpOc0`, game/scripts/frame2.js:44146–44213
/// Flash: `ExpTask`, `flash/pb2_re34_fla/MainTimeline.as:38985`
///
/// # Quirk
/// Every statement after the unconditional `return` at frame2.js:44149
/// (44153–44212) never runs.
pub(crate) fn exp_task(events: &mut Events, _task: f64) {
    events.debug_trace(EXP_TASKS_DISABLED);
}

/// The experience task of a level done, `$рНоlep`.
///
/// Original: `$рНоlep`, game/scripts/frame2.js:43791–43791
const LEVEL_DONE_TASK: f64 = 4.0;

/// `exp_level_done` (`$сАсlО`): experience for the level is taken once,
/// `can_get_exp_for_level` set to false and [`exp_task`] called.
///
/// Original: `$сАсlО`, game/scripts/frame2.js:44451–44458
/// Flash: `ExpLevelDone`, `flash/pb2_re34_fla/MainTimeline.as:39244`
pub(crate) fn exp_level_done(state: &mut State, events: &mut Events) {
    if state.main_timeline.level_start.can_get_exp_for_level {
        state.main_timeline.level_start.can_get_exp_for_level = false;
        exp_task(events, LEVEL_DONE_TASK);
    }
}

/// Scale one element of an atom or constraint array; `None` where the
/// original would write a property that is not an element.
fn scale(list: &mut [f64], key: impl ElementKey, factor: f64) -> Option<()> {
    *list.get_mut(slot(key)?)? *= factor;
    Some(())
}

/// Divide one element of an atom or constraint array; `None` as for
/// [`scale`].
fn divide(list: &mut [f64], key: impl ElementKey, divisor: f64) -> Option<()> {
    *list.get_mut(slot(key)?)? /= divisor;
    Some(())
}

/// Set one element of a number array; `None` as for [`scale`].
fn set(list: &mut [f64], key: f64, value: f64) -> Option<()> {
    *list.get_mut(slot(key)?)? = value;
    Some(())
}

/// One element of a number array; `None` where the original reads
/// `undefined`.
fn at(list: &[f64], key: impl ElementKey) -> Option<f64> {
    list.get(slot(key)?).copied()
}

fn character(world: &World, index: f64) -> Option<&Player> {
    world.mens.get(slot(index)?)
}

fn character_mut(world: &mut World, index: f64) -> Option<&mut Player> {
    world.mens.get_mut(slot(index)?)
}

/// Break the limbs of character `index` whose health is 0 or less and
/// mend broken ones whose health came back, while limbs may break and
/// violence, casual mode or multiplayer is on. `clock` is `Date.now()`
/// for `make_dying`. `None` where the original reads a missing character,
/// atom or constraint, writes outside an array, or a draw is missing.
///
/// The part clips go to the display as [`Event::LimbDisplay`].
///
/// Original: `$IHcоТ`, game/scripts/frame2.js:16273–16655
/// Flash: `Hurt_nopain`, `flash/pb2_re34_fla/MainTimeline.as:16083`
#[expect(
    clippy::collapsible_if,
    clippy::float_cmp,
    clippy::unnecessary_semicolon,
    reason = "Keep the original nested tests and exact comparisons"
)]
pub fn hurt_nopain(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.limb_breaking_allowed {
        if state.violence || state.casual_mode || state.mp_mode {
            break_legs(state, world, events, index, clock)?;
            break_arms(state, world, events, index, clock)?;
            break_body(state, world, events, index, clock)?;
            break_head(state, world, events, index)?;
            if state.strict_mode {
                let local_team = character(world, state.mp_myid)?.team;
                let hurt = character(world, index)?;
                if hurt.team == local_team {
                    if STRICT_HEROES.contains(&hurt.char) {
                        if hurt.brk_head || hurt.brk_arms || hurt.brk_legs || hurt.brk_body {
                            state.darkness_visible = true;
                            if !state.mp_mode {
                                state.level_end_force = LevelEnd::Failed;
                                if hurt.dead {
                                    events.push(Event::LastError(TEAMMATE_DIED));
                                    if state.hints {
                                        crate::level_variables::set_hint(state, HINT_TEAMMATE_DIED);
                                    };
                                } else {
                                    events.push(Event::LastError(TEAMMATE_INJURED));
                                    if state.hints {
                                        crate::level_variables::set_hint(
                                            state,
                                            HINT_TEAMMATE_INJURED,
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Some(())
}

/// The sound of a broken leg or arm at `atom`: metal for a robot at its
/// toe, else blood at `atom`.
fn limb_sound(
    state: &mut State,
    world: &World,
    events: &mut Events,
    index: f64,
    atom: impl ElementKey,
) -> Option<()> {
    let hurt = character(world, index)?;
    if hurt.armored == ROBOT {
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::MetalGib,
            at(&world.atoms.ax, hurt.b_toe)?,
            at(&world.atoms.ay, hurt.b_toe)?,
        )?;
    } else {
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::BloodLegArm,
            at(&world.atoms.ax, atom)?,
            at(&world.atoms.ay, atom)?,
        )?;
    }
    Some(())
}

/// `flow_at(ax[atom], ay[atom]-random*height, 0, low+random*spread,
/// low+random*spread, drops)`, the blood of a broken leg or body.
fn bleed_below(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    atom: impl ElementKey,
    spurt: (f64, f64, f64, f64),
) -> Option<()> {
    let (height, low, spread, drops) = spurt;
    let horizontal = at(&world.atoms.ax, atom)?;
    let vertical = at(&world.atoms.ay, atom)? - state.random()? * height;
    let speed_horizontal = low + state.random()? * spread;
    let speed_vertical = low + state.random()? * spread;
    crate::flow::flow_at(
        state,
        world,
        events,
        (horizontal, vertical),
        BLOOD_FLOW,
        (speed_horizontal, speed_vertical),
        drops,
        crate::flow::FlowSync::Quiet,
    )?;
    Some(())
}

/// The experience task of breaking an enemy's limb by the local player in
/// the multiplayer app, frame2.js:16333–16340 and 16427–16434.
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original strict comparison and nested tests"
)]
fn limb_task(
    state: &State,
    world: &World,
    events: &mut Events,
    index: f64,
    task: f64,
) -> Option<()> {
    let hurt = character(world, index)?;
    if state.mp_mode && state.mp_app {
        if hurt.hea > 0.0 {
            if hurt.isplayer {
                if hurt.lastshotby == state.mp_myid {
                    if TEAM_IS_NOT_A_CHARACTER {
                        exp_task(events, task);
                    }
                }
            }
        }
    }
    Some(())
}

/// The legs, frame2.js:16278–16369.
fn break_legs(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let hurt = character(world, index)?;
    if hurt.hp_legs <= 0.0 {
        if !hurt.brk_legs {
            limb_sound(state, world, events, index, hurt.b_toe)?;
            character_mut(world, index)?.brk_legs = true;
            if state.violence {
                events.push(Event::LimbDisplay(index, LimbChange::LegsBroken));
            }
            let hurt = character(world, index)?.clone();
            scale(&mut world.atoms.arad, hurt.b_leg1, BROKEN_LEG_RADIUS)?;
            scale(&mut world.atoms.arad, hurt.b_leg2, BROKEN_LEG_RADIUS)?;
            let chains = &mut world.chains;
            set(
                &mut chains.chdef,
                hurt.ch_leg1_max,
                BROKEN_LEG_LENGTH * hurt.scale,
            )?;
            set(
                &mut chains.chdef,
                hurt.ch_leg2_max,
                BROKEN_LEG_LENGTH * hurt.scale,
            )?;
            write(
                &mut chains.chio,
                hurt.ch_leg1_damp,
                ScriptValue::Number(REMOVED),
            )?;
            write(
                &mut chains.chio,
                hurt.ch_leg2_damp,
                ScriptValue::Number(REMOVED),
            )?;
            scale(&mut chains.chdef, hurt.ch_body_ang1, BROKEN_LEG_BODY_ANGLE)?;
            scale(&mut chains.chdef, hurt.ch_body_ang2, BROKEN_LEG_BODY_ANGLE)?;
            state.effcolor = Some(index);
            let spurt = (
                LEG_BLOOD_HEIGHT,
                LIMB_BLOOD_SPEED,
                LIMB_BLOOD_SPREAD,
                LIMB_BLOOD_DROPS,
            );
            bleed_below(state, world, events, hurt.b_leg1, spurt)?;
            bleed_below(state, world, events, hurt.b_leg1, spurt)?;
            make_dying(state, world, events, index, clock)?;
            limb_task(state, world, events, index, LEGS_TASK)?;
        }
    } else if hurt.brk_legs {
        character_mut(world, index)?.brk_legs = false;
        events.push(Event::LimbDisplay(index, LimbChange::LegsMended));
        let hurt = character(world, index)?.clone();
        divide(&mut world.atoms.arad, hurt.b_leg1, BROKEN_LEG_RADIUS)?;
        divide(&mut world.atoms.arad, hurt.b_leg2, BROKEN_LEG_RADIUS)?;
        let chains = &mut world.chains;
        set(
            &mut chains.chdef,
            hurt.ch_leg1_max,
            WHOLE_LEG_LENGTH * hurt.scale,
        )?;
        set(
            &mut chains.chdef,
            hurt.ch_leg2_max,
            WHOLE_LEG_LENGTH * hurt.scale,
        )?;
        write(
            &mut chains.chio,
            hurt.ch_leg1_damp,
            ScriptValue::Boolean(true),
        )?;
        write(
            &mut chains.chio,
            hurt.ch_leg2_damp,
            ScriptValue::Boolean(true),
        )?;
        divide(&mut chains.chdef, hurt.ch_body_ang1, BROKEN_LEG_BODY_ANGLE)?;
        divide(&mut chains.chdef, hurt.ch_body_ang2, BROKEN_LEG_BODY_ANGLE)?;
        spawn_player_immediately(state, world, events, index)?;
    }
    Some(())
}

/// The arms, frame2.js:16370–16451. Under violence the arms' psi blades
/// hide (16392–16395), as every character has them.
fn break_arms(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let hurt = character(world, index)?;
    if hurt.hp_arms <= 0.0 {
        if !hurt.brk_arms {
            limb_sound(state, world, events, index, hurt.b_body)?;
            character_mut(world, index)?.brk_arms = true;
            if state.violence {
                events.push(Event::LimbDisplay(index, LimbChange::ArmsBroken));
                let hurt = character_mut(world, index)?;
                hurt.arm1_psi_visible = false;
                hurt.arm2_psi_visible = false;
            }
            let hurt = character(world, index)?.clone();
            scale(&mut world.atoms.arad, hurt.b_arm1, BROKEN_ARM_RADIUS)?;
            scale(&mut world.atoms.arad, hurt.b_arm2, BROKEN_ARM_RADIUS)?;
            if state.violence {
                events.push(Event::LimbDisplay(index, LimbChange::ArmsBlood));
            }
            state.effcolor = Some(index);
            bleed_at(state, world, events, hurt.b_arm1)?;
            bleed_at(state, world, events, hurt.b_arm2)?;
            make_dying(state, world, events, index, clock)?;
            limb_task(state, world, events, index, ARMS_TASK)?;
        }
    } else if hurt.brk_arms {
        character_mut(world, index)?.brk_arms = false;
        let hurt = character(world, index)?.clone();
        divide(&mut world.atoms.arad, hurt.b_arm1, BROKEN_ARM_RADIUS)?;
        divide(&mut world.atoms.arad, hurt.b_arm2, BROKEN_ARM_RADIUS)?;
        events.push(Event::LimbDisplay(index, LimbChange::ArmsMended));
        spawn_player_immediately(state, world, events, index)?;
    }
    Some(())
}

/// `flow_at(ax[atom], ay[atom], 0, -2+random*4, -2+random*4, 6)`, the
/// blood of a broken arm, frame2.js:16420–16421.
fn bleed_at(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    atom: impl ElementKey,
) -> Option<()> {
    let horizontal = at(&world.atoms.ax, atom)?;
    let vertical = at(&world.atoms.ay, atom)?;
    let speed_horizontal = LIMB_BLOOD_SPEED + state.random()? * LIMB_BLOOD_SPREAD;
    let speed_vertical = LIMB_BLOOD_SPEED + state.random()? * LIMB_BLOOD_SPREAD;
    crate::flow::flow_at(
        state,
        world,
        events,
        (horizontal, vertical),
        BLOOD_FLOW,
        (speed_horizontal, speed_vertical),
        LIMB_BLOOD_DROPS,
        crate::flow::FlowSync::Quiet,
    )?;
    Some(())
}

/// A sound at the body: metal at the toe for a robot, else the first of
/// two blood sounds on a draw above one half.
fn split_sound(
    state: &mut State,
    world: &World,
    events: &mut Events,
    index: f64,
    sounds: (Sound, Sound),
) -> Option<()> {
    let hurt = character(world, index)?;
    if hurt.armored == ROBOT {
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::MetalGib,
            at(&world.atoms.ax, hurt.b_toe)?,
            at(&world.atoms.ay, hurt.b_toe)?,
        )?;
    } else {
        let (first, second) = sounds;
        let body_horizontal = at(&world.atoms.ax, hurt.b_body)?;
        let body_vertical = at(&world.atoms.ay, hurt.b_body)?;
        if state.random()? > FIRST_SOUND_CHANCE {
            crate::positioned_sound::play_sound(
                state,
                events,
                first,
                body_horizontal,
                body_vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                second,
                body_horizontal,
                body_vertical,
            )?;
        }
    }
    Some(())
}

/// The body, frame2.js:16452–16561. An enemy split in two counts badge 15
/// through [`crate::badge::inc_badge`], which reads `getTimer()` from
/// `clock`.
#[expect(
    clippy::float_cmp,
    clippy::manual_midpoint,
    reason = "Keep the original exact comparison and halved sums"
)]
fn break_body(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let hurt = character(world, index)?;
    if hurt.hp_body <= 0.0 {
        if !hurt.brk_body {
            character_mut(world, index)?.brk_body = true;
            split_sound(
                state,
                world,
                events,
                index,
                (Sound::BloodBody, Sound::BloodBody2),
            )?;
            let local_team = character(world, state.mp_myid)?.team;
            if character(world, index)?.team != local_team {
                crate::badge::inc_badge(state, events, clock, SPLIT_BADGE)?;
            }
            let hurt = character(world, index)?.clone();
            if state.violence || state.mp_mode {
                events.push(Event::LimbDisplay(index, LimbChange::BodyBroken));
                let chains = &mut world.chains;
                write(&mut chains.chio, hurt.ch_body, ScriptValue::Number(REMOVED))?;
                write(
                    &mut chains.chio,
                    hurt.ch_spine,
                    ScriptValue::Number(REMOVED),
                )?;
                write(
                    &mut chains.chio,
                    hurt.ch_body_ang1,
                    ScriptValue::Number(REMOVED),
                )?;
                write(
                    &mut chains.chio,
                    hurt.ch_body_ang2,
                    ScriptValue::Number(REMOVED),
                )?;
            }
            let atoms = &world.atoms;
            state.hurt_x4 = (at(&atoms.ax, hurt.b_toe)? + at(&atoms.ax, hurt.b_body)?) / 2.0;
            state.hurt_y4 = (at(&atoms.ay, hurt.b_toe)? + at(&atoms.ay, hurt.b_body)?) / 2.0;
            state.hurt_xx2 = (at(&atoms.atox, hurt.b_toe)? + at(&atoms.atox, hurt.b_body)?) / 2.0;
            state.hurt_yy2 = (at(&atoms.atoy, hurt.b_toe)? + at(&atoms.atoy, hurt.b_body)?) / 2.0;
            if state.violence || state.mp_mode {
                split_body(state, world, events, index)?;
            }
            state.effcolor = Some(index);
            let spurt = (
                BODY_BLOOD_HEIGHT,
                BODY_BLOOD_SPEED,
                BODY_BLOOD_SPREAD,
                BODY_BLOOD_DROPS,
            );
            bleed_below(state, world, events, hurt.b_toe, spurt)?;
            bleed_below(state, world, events, hurt.b_toe, spurt)?;
            bleed_below(state, world, events, hurt.b_toe, spurt)?;
            let hurt = character_mut(world, index)?;
            hurt.dying = true;
            if hurt.hea > 0.0 {
                hurt.hea = GIBBED_HEALTH;
            }
        }
    } else if hurt.brk_body {
        character_mut(world, index)?.brk_body = false;
        let hurt = character(world, index)?.clone();
        let chains = &mut world.chains;
        write(&mut chains.chio, hurt.ch_body, ScriptValue::Boolean(true))?;
        write(&mut chains.chio, hurt.ch_spine, ScriptValue::Boolean(true))?;
        write(
            &mut chains.chio,
            hurt.ch_body_ang1,
            ScriptValue::Boolean(true),
        )?;
        write(
            &mut chains.chio,
            hurt.ch_body_ang2,
            ScriptValue::Boolean(true),
        )?;
        write(
            &mut world.atoms.aio,
            hurt.b_brk1,
            ScriptValue::Number(REMOVED),
        )?;
        write(
            &mut world.atoms.aio,
            hurt.b_brk2,
            ScriptValue::Number(REMOVED),
        )?;
        let mended = character_mut(world, index)?;
        mended.b_brk2 = mended.b_toe;
        mended.b_brk1 = mended.b_body;
        let chains = &mut world.chains;
        write(&mut chains.chio, hurt.ch_brk1, ScriptValue::Number(REMOVED))?;
        write(&mut chains.chio, hurt.ch_brk2, ScriptValue::Number(REMOVED))?;
        let mended = character_mut(world, index)?;
        mended.ch_brk1 = mended.ch_spine;
        mended.ch_brk2 = mended.ch_spine;
        events.push(Event::LimbDisplay(index, LimbChange::BodyMended));
        spawn_player_immediately(state, world, events, index)?;
    }
    Some(())
}

/// The two atoms between a broken body's halves and their constraints,
/// frame2.js:16498–16508.
#[expect(clippy::manual_midpoint, reason = "Keep the original halved sums")]
fn split_body(state: &mut State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    let hurt = character(world, index)?.clone();
    let owner = state.owner_base_players + index;
    let lower = PointShape {
        speed_horizontal: (state.hurt_xx2 + at(&world.atoms.atox, hurt.b_body)?) / 2.0,
        speed_vertical: (state.hurt_yy2 + at(&world.atoms.atoy, hurt.b_body)?) / 2.0,
        radius: SPLIT_ATOM_RADIUS,
        round: false,
        material: SPLIT_ATOM_MATERIAL,
        owner,
    };
    let first = create_point(state, world, state.hurt_x4, state.hurt_y4, lower)?;
    character_mut(world, index)?.b_brk1 = Some(first);
    let upper = PointShape {
        speed_horizontal: (state.hurt_xx2 + at(&world.atoms.atox, hurt.b_toe)?) / 2.0,
        speed_vertical: (state.hurt_yy2 + at(&world.atoms.atoy, hurt.b_toe)?) / 2.0,
        radius: SPLIT_ATOM_RADIUS,
        round: false,
        material: SPLIT_ATOM_MATERIAL,
        owner,
    };
    let second = create_point(state, world, state.hurt_x4, state.hurt_y4, upper)?;
    character_mut(world, index)?.b_brk2 = Some(second);
    let link = Link {
        kind: SPLIT_LINK_KIND,
        length: at(&world.chains.chdef, hurt.ch_body)? * SPLIT_LINK_LENGTH,
        stiffness: NOT_GIVEN,
    };
    let toe_link = connect(state, world, hurt.b_toe, second, link)?;
    character_mut(world, index)?.ch_brk1 = toe_link;
    let link = Link {
        kind: SPLIT_LINK_KIND,
        length: at(&world.chains.chdef, hurt.ch_body)? * SPLIT_LINK_LENGTH,
        stiffness: NOT_GIVEN,
    };
    let body_link = connect(state, world, hurt.b_body, first, link)?;
    character_mut(world, index)?.ch_brk2 = body_link;
    events.push(Event::LimbDisplay(index, LimbChange::BodyBlood));
    Some(())
}

/// The head, frame2.js:16563–16625.
fn break_head(state: &mut State, world: &mut World, events: &mut Events, index: f64) -> Option<()> {
    let hurt = character(world, index)?;
    if hurt.hp_head <= 0.0 {
        if !hurt.brk_head {
            split_sound(
                state,
                world,
                events,
                index,
                (Sound::BloodHead, Sound::BloodHead2),
            )?;
            if state.violence {
                events.push(Event::LimbDisplay(index, LimbChange::HeadBroken));
            }
            let hurt = character_mut(world, index)?;
            hurt.brk_head = true;
            if hurt.hea > 0.0 {
                hurt.hea = GIBBED_HEALTH;
            }
            let hurt = character(world, index)?.clone();
            scale(&mut world.atoms.arad, hurt.b_head_start, BROKEN_HEAD_RADIUS)?;
            scale(
                &mut world.atoms.arad,
                hurt.b_head_end,
                BROKEN_HEAD_END_RADIUS,
            )?;
            state.effcolor = Some(index);
            let head = hurt.b_head_start;
            spurt(
                state,
                world,
                events,
                head,
                (
                    HEAD_BLOOD_SPEED,
                    HEAD_BLOOD_SPREAD,
                    HEAD_BLOOD_LIFT,
                    HEAD_BLOOD_DROPS,
                ),
            )?;
            spurt(
                state,
                world,
                events,
                head,
                (
                    HEAD_BLOOD_SPEED,
                    HEAD_BLOOD_SPREAD,
                    HEAD_BLOOD_HIGH_LIFT,
                    HEAD_BLOOD_DROPS,
                ),
            )?;
            spurt(
                state,
                world,
                events,
                head,
                (
                    HEAD_LAST_SPEED,
                    HEAD_LAST_SPREAD,
                    HEAD_BLOOD_HIGH_LIFT,
                    HEAD_LAST_DROPS,
                ),
            )?;
        }
    } else if hurt.brk_head {
        events.push(Event::LimbDisplay(index, LimbChange::HeadMended));
        character_mut(world, index)?.brk_head = false;
        let hurt = character(world, index)?.clone();
        divide(&mut world.atoms.arad, hurt.b_head_start, BROKEN_HEAD_RADIUS)?;
        divide(
            &mut world.atoms.arad,
            hurt.b_head_end,
            BROKEN_HEAD_END_RADIUS,
        )?;
        spawn_player_immediately(state, world, events, index)?;
    }
    Some(())
}

/// `flow_at(ax[head], ay[head]-random*5, 0, low+random*spread,
/// low+random*spread-lift, drops)`, a spurt of a broken head,
/// frame2.js:16606–16608.
fn spurt(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    head: impl ElementKey,
    shape: (f64, f64, f64, f64),
) -> Option<()> {
    let (low, spread, lift, drops) = shape;
    let horizontal = at(&world.atoms.ax, head)?;
    let vertical = at(&world.atoms.ay, head)? - state.random()? * HEAD_BLOOD_HEIGHT;
    let speed_horizontal = low + state.random()? * spread;
    let speed_vertical = low + state.random()? * spread - lift;
    crate::flow::flow_at(
        state,
        world,
        events,
        (horizontal, vertical),
        BLOOD_FLOW,
        (speed_horizontal, speed_vertical),
        drops,
        crate::flow::FlowSync::Quiet,
    )?;
    Some(())
}
