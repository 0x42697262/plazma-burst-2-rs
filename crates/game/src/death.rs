//! The death of a character in `PlayerLogic`: its last line, the April
//! grenades, the casual switch to a teammate or the failed level, the
//! death report, the badges and the death trigger.
use crate::atom::{World, element, slot};
use crate::contact::{Event, Events, LevelEnd, Player, State, VoiceList};
use crate::level_variables::set_hint;
use crate::map_load::level::Level;
use crate::physics::dist2_d;
use crate::projectile::{projectile_mut, spawn_held_grenade};
use crate::script_value::ScriptValue;
use alloc::vec::Vec;
use core::f64::consts::PI;
use pb2_js_number::{js_cos, js_floor, js_sin};

/// Gun index `lastshotbygun` holds after a sword kill: `$TрTМM`, Flash
/// `"swords"`.
///
/// Original: `$TрTМM`, game/scripts/frame2.js:4788–4788
pub(crate) const SWORDS: f64 = -11.0;

/// Milliseconds after a hit within which its shooter gets the kill.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35273–35273
const KILL_CREDIT_TIME: f64 = 7000.0;

/// Number of April grenades.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35133–35133
const APRIL_GRENADES: f64 = 3.0;

/// Highest limb health kept at death.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:35248–35258
const LIMB_HEALTH_LIMIT: f64 = 100.0;

/// Text `$lНoMА`.
const YOUR_TEAM_IS_DEAD: &str = "YOUR TEAM IS DEAD.";
/// Text `$оOоеe`.
const HINT_TEAM_IS_DEAD: &str = "Your team is dead.";
/// Text `$ОoО1О`.
const BAD_LUCK: &str = "BAD LUCK, YOU DIED.";
/// Text `$MМОAI`.
const HINT_BAD_LUCK: &str = "Try not to kill yourself.";
/// Text `$1eMМI`.
const YOU_ARE_DEAD: &str = "YOU ARE DEAD.";
/// Text `$TМНОc`.
const HINT_YOU_ARE_DEAD: &str = "You are dead.";

fn character(state: &State, world: &World) -> Option<Player> {
    world.mens.get(state.mc.character()?).cloned()
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

fn player(world: &World, index: f64) -> Option<&Player> {
    world.mens.get(slot(index)?)
}

/// Kill `mc` (player `index`) when its confirmed health ran out and it is
/// not dead yet. `clock` is `getTimer()`. `None` where the original
/// throws, and where the trigger runner [`crate::trigger::exec_trigger`]
/// stops in the death trigger `ondeath` (frame2.js:35405).
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35007–35411
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn update_death(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    index: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    if mover.real_hea <= 0.0 {
        if !mover.dead {
            die(state, world, level, events, clock, index)?;
        }
    }
    Some(())
}

#[expect(
    clippy::float_cmp,
    clippy::if_not_else,
    reason = "Keep the original comparisons and test order"
)]
fn die(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    index: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    if mover.hmax > 0.0 && (!state.mp_mode || !state.spawn) {
        say_death_line(state, world, events, index, clock)?;
    }
    if index == state.mp_myid {
        if state.casual_mode {
            switch_to_teammate(state, world, events, index)?;
        } else {
            fail_level(state, world, events)?;
        }
    }
    cap_limb_health(character_mut(state, world)?);
    if state.mp_mode && state.mp_myid == index && !state.mp_spectator {
        if !state.spawn {
            report_death(state, world, events, index, clock)?;
        } else {
            character_mut(state, world)?.alpha = 0.0;
            state.spawn = false;
        }
    }
    let mover = character_mut(state, world)?;
    mover.dead = true;
    if mover.is_ghost {
        mover.alpha = 1.0;
    }
    count_kill(state, world, events, clock)?;
    let mover = character_mut(state, world)?;
    mover.dying = true;
    mover.stability = -2.0;
    mover.arm1_psi_visible = false;
    mover.arm2_psi_visible = false;
    run_death_trigger(state, world, level, events, clock, index)
}

/// The death line, and on the April build three grenades around the
/// local player.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35120–35150
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn say_death_line(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mover = character(state, world)?;
    if mover.voice_death_lines > 0.0 {
        let is_remote_player =
            mover.isplayer && state.mp_mode && (state.mp_myid != index || state.mp_spectator);
        if is_remote_player {
        } else {
            let line = js_floor(state.random()? * mover.voice_death_lines);
            crate::positioned_sound::say(
                state,
                world,
                events,
                (index, VoiceList::Death, line),
                clock(),
                crate::positioned_sound::Speech::Always,
            )?;
            if state.april_2025 {
                if index == state.mp_myid {
                    throw_april_grenades(state, world, events)?;
                }
            }
        }
    }
    Some(())
}

/// Three grenades in the local player's hand, each with a later fuse and
/// thrown in a random direction from the body.
///
/// Original: loop in `$0Мpеol`, game/scripts/frame2.js:35133–35147
fn throw_april_grenades(state: &mut State, world: &mut World, events: &mut Events) -> Option<()> {
    let mut grenade = 0.0;
    while grenade < APRIL_GRENADES {
        let slot_before = state.pulscur;
        let holder = state.mp_myid;
        spawn_held_grenade(state, world, events, 1.0, holder)?;
        projectile_mut(world, slot_before)?.life += grenade * 3.0;
        let angle = state.random()? * PI * 2.0;
        let push_horizontal = js_sin(angle) * 15.0;
        let push_vertical = js_cos(angle) * 15.0;
        let me = player(world, state.mp_myid)?.clone();
        let body_horizontal = element(&world.atoms.atox, me.b_body)?;
        set_arm_nade(
            &mut world.atoms.atox,
            &me.arm_nade,
            push_horizontal + body_horizontal,
        )?;
        let body_vertical = element(&world.atoms.atoy, me.b_body)?;
        set_arm_nade(
            &mut world.atoms.atoy,
            &me.arm_nade,
            push_vertical + body_vertical,
        )?;
        grenade += 1.0;
    }
    Some(())
}

/// `list[arm_nade]=value`. With `arm_nade` `undefined` the original sets
/// a property named `undefined` on the array, which is no atom.
fn set_arm_nade(list: &mut [f64], arm_nade: &ScriptValue, value: f64) -> Option<()> {
    if let ScriptValue::Number(atom) = arm_nade {
        *list.get_mut(slot(*atom)?)? = value;
    }
    Some(())
}

/// Casual rules: the local player takes over the nearest living teammate;
/// with none, the screen darkens and the level fails.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35156–35209
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn switch_to_teammate(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
) -> Option<()> {
    state.ok = true;
    let mut better_distance = 0.0;
    let mut better_index = -1.0;
    state.i4 = 0.0;
    while state.i4 < state.playerstotal && state.ok {
        let other = player(world, state.i4)?;
        let mover = character(state, world)?;
        if other.io {
            if other.team == mover.team {
                if other.hea > 0.0 {
                    if !other.dying {
                        let me = player(world, state.mp_myid)?;
                        let distance = dist2_d(
                            other.position_horizontal,
                            other.position_vertical,
                            me.position_horizontal,
                            me.position_vertical,
                        );
                        if better_index == -1.0 || better_distance > distance {
                            better_index = state.i4;
                            better_distance = distance;
                        }
                    }
                }
            }
        }
        state.i4 += 1.0;
    }
    if better_index != -1.0 {
        state.ok = false;
        state.mp_myid = better_index;
        state.gspeed = 0.01;
        events.push(Event::ShowNewActive);
        crate::positioned_sound::play_sound_full(state, events, crate::contact::Sound::TeamSwitch)?;
        world.mens.get_mut(slot(better_index)?)?.isplayer = true;
        world.mens.get_mut(slot(index)?)?.isplayer = false;
        crate::weapon_bar::update_weps(state, world, events)?;
    }
    if state.ok {
        state.darkness_visible = true;
        if !state.mp_spectator {
            shake_view(state, events)?;
        }
        if !state.mp_mode {
            state.level_end_force = LevelEnd::Failed;
            events.push(Event::LastError(YOUR_TEAM_IS_DEAD));
            if state.hints {
                set_hint(state, HINT_TEAM_IS_DEAD);
            }
        }
    }
    Some(())
}

/// Move the view by 200 units in a random direction, a tenth of a turn
/// wide in multiplayer; the global `xx` holds the angle. The move is an
/// event too ([`Event::ShakeView`]): sounds after it read the new place.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35196–35200 and
/// 35216–35220
fn shake_view(state: &mut State, events: &mut Events) -> Option<()> {
    state.xx = state.random()? * PI * 2.0;
    if state.mp_mode {
        state.xx *= 0.1;
    }
    state.game_horizontal += js_sin(state.xx) * 200.0;
    state.game_vertical += js_cos(state.xx) * 200.0;
    events.push(Event::ShakeView(state.game_horizontal, state.game_vertical));
    Some(())
}

/// The local player died: the screen darkens and a single player level
/// fails, with a text that depends on who shot last.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35212–35242
#[expect(clippy::float_cmp, reason = "The original compares the index")]
fn fail_level(state: &mut State, world: &World, events: &mut Events) -> Option<()> {
    state.darkness_visible = true;
    if !state.mp_spectator {
        shake_view(state, events)?;
        events.push(Event::ClearViewInterpolation);
    }
    if !state.mp_mode {
        state.level_end_force = LevelEnd::Failed;
        let shooter = player(world, state.mp_myid)?.lastshotby;
        if shooter == state.mp_myid || shooter == -1.0 {
            events.push(Event::LastError(BAD_LUCK));
            if state.hints {
                set_hint(state, HINT_BAD_LUCK);
            }
        } else {
            events.push(Event::LastError(YOU_ARE_DEAD));
            if state.hints {
                set_hint(state, HINT_YOU_ARE_DEAD);
            }
        }
    }
    Some(())
}

/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35248–35258
fn cap_limb_health(mover: &mut Player) {
    if mover.hp_legs > LIMB_HEALTH_LIMIT {
        mover.hp_legs = LIMB_HEALTH_LIMIT;
    }
    if mover.hp_arms > LIMB_HEALTH_LIMIT {
        mover.hp_arms = LIMB_HEALTH_LIMIT;
    }
    if mover.hp_body > LIMB_HEALTH_LIMIT {
        mover.hp_body = LIMB_HEALTH_LIMIT;
    }
    if mover.hp_head > LIMB_HEALTH_LIMIT {
        mover.hp_head = LIMB_HEALTH_LIMIT;
    }
}

/// The local player's death in multiplayer: count it, forget an old
/// shooter, send the pose of the body when the server is in step, and
/// hide the death screen.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35263–35344
///
/// # Quirk
/// The two `try` blocks (35271–35282, 35304–35316) hold a number
/// comparison and an assignment, which cannot throw, so their `catch`
/// blocks are `dead_candidate`s and not translated as reachable code.
#[expect(clippy::float_cmp, reason = "The original compares strictly")]
fn report_death(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    if state.mp_enc_deaths >= 0.0 {
        state.mp_enc_deaths += 1.0;
    }
    state.mp_gbd = character(state, world)?.curwea;
    let mover = character_mut(state, world)?;
    if clock() - mover.whenlastshot > KILL_CREDIT_TIME {
        mover.lastshotby = -1.0;
    }
    state.mp_kills_in_a_row = 0.0;
    if state.mp_real_deaths == state.mp_enc_deaths - 1.0 && !state.mp_favor_the_shooter {
        let mover = character(state, world)?;
        let mut pose = Vec::new();
        for atom in [
            mover.b_leg1,
            mover.b_leg2,
            mover.b_arm1,
            mover.b_arm2,
            mover.b_body,
            mover.b_toe,
            mover.b_head_start,
            mover.b_head_end,
            mover.b_brk1,
            mover.b_brk2,
        ] {
            let atoms = &world.atoms;
            pose.push(element(&atoms.ax, atom)?);
            pose.push(element(&atoms.ay, atom)?);
            pose.push(element(&atoms.atox, atom)?);
            pose.push(element(&atoms.atoy, atom)?);
        }
        events.push(Event::AnnounceDeathPose(index, pose));
    } else {
        state.mp_enc_deaths = -1.0;
    }
    state.darkness_alpha = 0.0;
    events.push(Event::GcTime);
    Some(())
}

/// An enemy of the local player died: count it, and award the badges of
/// a kill by the local player.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35359–35388
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn count_kill(
    state: &mut State,
    world: &World,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let mover = character(state, world)?;
    if mover.hmax > 0.0 {
        let me = player(world, state.mp_myid)?;
        if mover.team != me.team {
            state.fun_eliminated += 1.0;
            if mover.lastshotby == state.mp_myid {
                crate::badge::inc_badge(state, events, clock, 0.0)?;
                if state.pro_bots {
                    crate::badge::inc_badge(state, events, clock, 19.0)?;
                }
                if mover.lastshotbygun.loosely_equals_number(SWORDS) {
                    crate::badge::inc_badge(state, events, clock, 1.0)?;
                    if mover.char == 12.0 {
                        crate::badge::inc_badge(state, events, clock, 18.0)?;
                    }
                }
                if me.dead {
                    crate::badge::inc_badge(state, events, clock, 3.0)?;
                } else if me.dying {
                    crate::badge::inc_badge(state, events, clock, 4.0)?;
                }
                if !me.dead {
                    if me.stability <= 0.0 {
                        crate::badge::inc_badge(state, events, clock, 5.0)?;
                    }
                }
            }
        }
    }
    Some(())
}

/// Run the death trigger, then let a bot of a multiplayer match report
/// its health.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:35397–35409
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original comparisons and nested tests"
)]
fn run_death_trigger(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
    clock: &dyn Fn() -> f64,
    index: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    if mover.ondeath.is_not_strictly_minus_one() {
        if !mover.isplayer || (index == state.mp_myid && !state.mp_spectator) || !state.mp_mode {
            state.trigger_player_initiator = index;
            state.trigger_player_killer = mover.lastshotby;
            crate::trigger::exec_trigger(
                &mut crate::trigger::Game {
                    state,
                    world,
                    level,
                    events,
                    clock: crate::trigger::Clock(clock),
                },
                &mover.ondeath,
            )?;
        }
    }
    let mover = character(state, world)?;
    if !mover.isplayer && state.mp_mode {
        events.push(Event::ReportBotHealth(index));
    }
    Some(())
}
