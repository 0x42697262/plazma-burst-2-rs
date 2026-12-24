//! Health effects of a living character (frame2.js:36901–37070), the
//! fourth block inside `if(mc.hea>0)` of `PlayerLogic`: damage over time
//! effects take health and hurt, the health bar shows whether one runs, a
//! dying character bleeds and writhes ([`crate::dying_pose`]) while a
//! healthy ally regains its limbs' health, and every atom of the character
//! wakes up.
use crate::atom::{World, index_value, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::contact::{EffectKind, Events, Player, State, js_max};
use crate::dying_pose::pose_dying;
use crate::hurt::{DEFAULT_HURT_POWER, hurt};
use crate::script_value::ScriptValue;
use crate::standing::verify_character_atoms;

/// A draw above this makes a damage over time effect hurt in a tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:36913–36913
const HURT_CHANCE: f64 = 0.95;

/// Frame of the health bar without and with a damage over time effect.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:36928–36930
const GUI_FRAMES: (f64, f64) = (1.0, 2.0);

/// Share of the health and the amount below it that a limb's health
/// regains to, written `hea*0.9-30`.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37008–37022
const LIMB_HEALTH: (f64, f64) = (0.9, 30.0);

/// Weight of a bot's limb health against its regained value, written
/// `(regained+limb*20)/21`.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37019–37022
const BOT_LIMB_WEIGHT: (f64, f64) = (20.0, 21.0);

/// Checkpoint number `verift_mp` receives after the wake-up.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37059–37066
const CHECKPOINT_AWAKE: f64 = 3.0;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// Effects, health bar, dying or limb health, and the wake-up of `mc`,
/// player `player_index`, while it has health. `water_friction` is the
/// local `$0с0Мlс` (frame2.js:36301); `effect_index` is the local `e` of
/// the effects loop (`var` at 36904), which a later region reads
/// (14842). `clock` is `getTimer()`, passed to `hurt`. `None` where
/// the original throws or a draw is missing.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36901–37070
pub fn update_health_effects(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
    water_friction: ScriptValue,
    effect_index: &mut ScriptValue,
) -> Option<()> {
    if character(state, world)?.hea > 0.0 {
        let has_dot = apply_effects(state, world, events, player_index, clock, effect_index)?;
        let (healthy_frame, dot_frame) = GUI_FRAMES;
        let mut target_frame = healthy_frame;
        if has_dot {
            target_frame = dot_frame;
        }
        events.gui_frame(player_index, target_frame);
        if character(state, world)?.dying {
            pose_dying(state, world, events, water_friction)?;
        } else {
            regain_limbs(state, world)?;
        }
        wake_character(state, world)?;
    }
    Some(())
}

/// Each damage over time effect takes its power from the health per tick
/// and hurts one tick in twenty; when it runs out or the character has
/// no health left, it hurts and is removed. Returns whether one ran (the
/// local `$lHIOНА`, Flash `dot_effects`).
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:36903–36927
fn apply_effects(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
    effect_index: &mut ScriptValue,
) -> Option<bool> {
    let mut has_dot = false;
    let mut index = 0.0;
    *effect_index = ScriptValue::Number(index);
    while index < index_value(character(state, world)?.effects.len())? {
        let position = slot(index)?;
        match character(state, world)?.effects.get(position)?.kind {
            EffectKind::Dot => {
                has_dot = true;
                let speed = state.thispulspeed;
                let mover = character_mut(state, world)?;
                let power = mover.effects.get(position)?.power;
                mover.hea -= power * speed;
                if state.random()? > HURT_CHANCE {
                    hurt_character(state, world, events, player_index, clock)?;
                }
                let mover = character_mut(state, world)?;
                let effect = mover.effects.get_mut(position)?;
                effect.duration -= speed;
                if effect.duration <= 0.0 || mover.hea <= 0.0 {
                    hurt_character(state, world, events, player_index, clock)?;
                    let effects = &mut character_mut(state, world)?.effects;
                    if position < effects.len() {
                        effects.remove(position);
                    }
                    index -= 1.0;
                }
            }
        }
        index += 1.0;
        *effect_index = ScriptValue::Number(index);
    }
    Some(has_dot)
}

/// `hurt(i)` with its default power.
fn hurt_character(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    hurt(
        state,
        world,
        events,
        player_index,
        DEFAULT_HURT_POWER,
        clock,
    )
}

/// The limbs of a character on the local player's team, or of a player,
/// regain health up to `hea*0.9-30` at once; an enemy bot's regain a
/// twenty-first of the way while bots regenerate (`pro_bots`).
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37005–37026
#[expect(clippy::float_cmp, reason = "The original compares the teams strictly")]
fn regain_limbs(state: &State, world: &mut World) -> Option<()> {
    let local_team = world.mens.get(slot(state.mp_myid)?)?.team;
    let pro_bots = state.pro_bots;
    let mover = character_mut(state, world)?;
    let (share, below) = LIMB_HEALTH;
    if mover.team == local_team || mover.isplayer {
        mover.hp_head = js_max(mover.hea * share - below, mover.hp_head);
        mover.hp_body = js_max(mover.hea * share - below, mover.hp_body);
        mover.hp_legs = js_max(mover.hea * share - below, mover.hp_legs);
        mover.hp_arms = js_max(mover.hea * share - below, mover.hp_arms);
    } else if pro_bots {
        let (kept, total) = BOT_LIMB_WEIGHT;
        mover.hp_head =
            (js_max(mover.hea * share - below, mover.hp_head) + mover.hp_head * kept) / total;
        mover.hp_body =
            (js_max(mover.hea * share - below, mover.hp_body) + mover.hp_body * kept) / total;
        mover.hp_legs =
            (js_max(mover.hea * share - below, mover.hp_legs) + mover.hp_legs * kept) / total;
        mover.hp_arms =
            (js_max(mover.hea * share - below, mover.hp_arms) + mover.hp_arms * kept) / total;
    }
    Some(())
}

/// Wake the eight atoms of the character, then the network check.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37028–37068
fn wake_character(state: &State, world: &mut World) -> Option<()> {
    let mover = character(state, world)?;
    let atoms = [
        mover.b_body,
        mover.b_toe,
        mover.b_leg1,
        mover.b_leg2,
        mover.b_arm1,
        mover.b_arm2,
        mover.b_head_start,
        mover.b_head_end,
    ];
    for atom in atoms {
        wake_up_atom(world, atom, SleepTimer::Reset)?;
    }
    if state.mp_mode {
        verify_character_atoms(state, world, CHECKPOINT_AWAKE)?;
    }
    Some(())
}
