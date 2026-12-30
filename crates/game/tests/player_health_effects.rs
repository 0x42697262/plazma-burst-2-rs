//! Health effects of `PlayerLogic` on worlds built by hand, for the
//! branches no finished scene capture reaches: no capture has a damage
//! over time effect or a dying character, runs bots that regenerate
//! (`pro_bots`, 37015–37025) or plays in multiplayer (the `verift_mp`
//! checks at 37057–37067). The expected values are worked out from the
//! original's statements.
#![cfg(feature = "physics")]
#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "Hand-built worlds of fixed size, compared exactly as the original computes"
)]

use pb2_game::atom::{Atoms, World};
use pb2_game::contact::{EffectKind, Event, Events, Hit, Player, State, StatusEffect};
use pb2_game::health_effects::update_health_effects;
use pb2_game::map_load::level::ClipRef;
use pb2_game::script_value::ScriptValue;
use pb2_js_number::{js_cos, js_sin};
use std::collections::VecDeque;

/// Character `index` at (`horizontal`, `vertical`), alive, of team
/// `index`, with atoms `8*index` to `8*index+7` (body, toe, legs, arms,
/// head); never hit, so `hurt` jolts no limb.
fn character(index: u8, horizontal: f64, vertical: f64) -> Player {
    let first = f64::from(index) * 8.0;
    Player {
        io: true,
        isplayer: true,
        idd: f64::from(index),
        team: f64::from(index),
        hea: 100.0,
        stability: 1.0,
        scale: pb2_game::level_variables::VariableValue::Number(1.0),
        side: 1.0,
        lastshot: Hit::Number(-9.0),
        position_horizontal: horizontal,
        position_vertical: vertical,
        b_body: Some(first),
        b_toe: Some(first + 1.0),
        b_leg1: Some(first + 2.0),
        b_leg2: Some(first + 3.0),
        b_arm1: Some(first + 4.0),
        b_arm2: Some(first + 5.0),
        b_head_start: Some(first + 6.0),
        b_head_end: Some(first + 7.0),
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    }
}

/// The atoms of each character around its position, asleep, with their
/// sleep timers at 5.
fn world(mens: Vec<Player>) -> World {
    let mut atoms = Atoms::default();
    for player in &mens {
        for offset in [-30.0, -34.0, -3.0, -3.0, -40.0, -40.0, -55.0, -60.0] {
            atoms.ax.push(player.position_horizontal);
            atoms.ay.push(player.position_vertical + offset);
            atoms.atox.push(0.0);
            atoms.atoy.push(0.0);
            atoms.aio.push(ScriptValue::Boolean(false));
            atoms.atim.push(ScriptValue::Number(5.0));
        }
    }
    World {
        atoms,
        mens,
        ..World::default()
    }
}

fn state(draws: &[f64]) -> State {
    State {
        mc: ClipRef::Character(0),
        mp_myid: 0.0,
        playerstotal: 1.0,
        thispulspeed: 1.0,
        head_hit: 0.0,
        body_hit: 1.0,
        arms_hit: 2.0,
        legs_hit: 3.0,
        draws: VecDeque::from(draws.to_vec()),
        ..State::default()
    }
}

fn run(
    state: &mut State,
    world: &mut World,
    water_friction: ScriptValue,
    effect_index: &mut ScriptValue,
) -> Events {
    let mut events = Events::default();
    let index = state.mc.character().map_or(f64::NAN, |slot| {
        f64::from(u32::try_from(slot).unwrap_or(u32::MAX))
    });
    assert_eq!(
        update_health_effects(
            state,
            world,
            &mut events,
            index,
            &|| 0.0,
            water_friction,
            effect_index
        ),
        Some(())
    );
    assert!(state.draws.is_empty(), "draws left: {:?}", state.draws);
    events
}

fn dot(power: f64, duration: f64) -> StatusEffect {
    StatusEffect {
        kind: EffectKind::Dot,
        power: pb2_game::level_variables::VariableValue::Number(power),
        duration: pb2_game::level_variables::VariableValue::Number(duration),
    }
}

/// A running effect takes its power per tick, no draw above 0.95 hurts,
/// the bar shows frame 2 and `e` ends past the one effect; the player's
/// limbs regain `98*0.9-30` and its atoms wake with their timers reset.
#[test]
fn a_running_effect_takes_health_and_shows_the_bar() {
    let mut mover = character(0, 0.0, 100.0);
    mover.effects = vec![dot(2.0, 10.0)];
    mover.hp_legs = 70.0;
    let mut world = world(vec![mover]);
    let mut state = state(&[0.5]);
    let mut effect_index = ScriptValue::Undefined;
    let events = run(
        &mut state,
        &mut world,
        ScriptValue::Boolean(true),
        &mut effect_index,
    );
    assert_eq!(events.0, vec![Event::GuiFrame(0.0, 2.0)]);
    assert_eq!(effect_index, ScriptValue::Number(1.0));
    let mover = &world.mens[0];
    assert_eq!(mover.hea, 98.0);
    assert_eq!(mover.effects, vec![dot(2.0, 9.0)]);
    assert_eq!(mover.hp_head, 98.0 * 0.9 - 30.0);
    assert_eq!(mover.hp_body, 98.0 * 0.9 - 30.0);
    assert_eq!(mover.hp_legs, 70.0);
    assert_eq!(mover.hp_arms, 98.0 * 0.9 - 30.0);
    assert!(
        world
            .atoms
            .aio
            .iter()
            .all(|awake| *awake == ScriptValue::Boolean(true))
    );
    assert!(
        world
            .atoms
            .atim
            .iter()
            .all(|timer| *timer == ScriptValue::Number(0.0))
    );
}

/// A draw above 0.95 hurts; an effect that runs out hurts again and is
/// spliced out, `e` steps back, and the next effect takes its index.
#[test]
fn a_spent_effect_hurts_and_is_removed() {
    let mut mover = character(0, 0.0, 100.0);
    mover.effects = vec![dot(1.0, 1.0), dot(0.0, 5.0)];
    mover.regentim = 9.0;
    let mut world = world(vec![mover]);
    let mut state = state(&[0.96, 0.1]);
    let mut effect_index = ScriptValue::Undefined;
    let events = run(
        &mut state,
        &mut world,
        ScriptValue::Boolean(true),
        &mut effect_index,
    );
    assert_eq!(events.0, vec![Event::GuiFrame(0.0, 2.0)]);
    assert_eq!(effect_index, ScriptValue::Number(1.0));
    let mover = &world.mens[0];
    assert_eq!(mover.hea, 99.0);
    assert_eq!(mover.regentim, 0.0);
    assert_eq!(mover.effects, vec![dot(0.0, 4.0)]);
}

/// Without health the block does nothing: `e` keeps its value, no frame
/// is shown and no atom wakes.
#[test]
fn no_health_skips_the_block() {
    let mut mover = character(0, 0.0, 100.0);
    mover.hea = 0.0;
    mover.effects = vec![dot(1.0, 1.0)];
    let mut world = world(vec![mover]);
    let mut state = state(&[]);
    let mut effect_index = ScriptValue::Undefined;
    let events = run(
        &mut state,
        &mut world,
        ScriptValue::Boolean(true),
        &mut effect_index,
    );
    assert!(events.0.is_empty());
    assert_eq!(effect_index, ScriptValue::Undefined);
    assert_eq!(world.atoms.atim[0], ScriptValue::Number(5.0));
}

/// A dying player in water bubbles at the head on a draw above 0.8,
/// bleeds 0.1, keeps 1 health in the second reduced mode once the match
/// is not running, falls to stability -0.2 and writhes; lying with its
/// feet level, it faces from the toe to the body.
#[test]
fn a_dying_player_bleeds_and_writhes() {
    let mut mover = character(0, 0.0, 100.0);
    mover.dying = true;
    mover.inwater = true;
    mover.hea = 1.05;
    mover.side = 1.0;
    let mut world = world(vec![mover]);
    world.atoms.ay[0] = 100.0;
    world.atoms.ax[0] = -10.0;
    let mut state = state(&[0.9, 0.5, 0.25]);
    state.mp_mode = true;
    state.multiplayer.match_details = Some(pb2_game::multiplayer::MatchDetails {
        fields: vec![(
            String::from("coop_state"),
            pb2_game::map_load::first_pass::skin_properties::SkinValue::Number(1.0),
        )],
    });
    state.game_mode = 3.0;
    state.game_scale = 1.0;
    state.screen_x = 800.0;
    state.screen_y = 400.0;
    let mut effect_index = ScriptValue::Undefined;
    let events = run(
        &mut state,
        &mut world,
        ScriptValue::Number(0.5),
        &mut effect_index,
    );
    assert_eq!(
        events.0.len(),
        3,
        "the frame, the bubble added, then set up"
    );
    assert_eq!(events.0[0], Event::GuiFrame(0.0, 1.0));
    assert_eq!(
        events.0[1],
        Event::EffectPlaced(0.0, pb2_game::effect::EffectClass::Bubble)
    );
    let bubbles: Vec<(f64, f64, f64, f64, f64)> = events
        .0
        .iter()
        .filter_map(|event| match event {
            Event::Effect(slot, bubble) => Some((
                *slot,
                bubble.kind?,
                bubble.typ,
                bubble.position_horizontal,
                bubble.position_vertical,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(
        bubbles,
        vec![(0.0, 2.0, 2.0, 0.0, 40.0)],
        "the bubble drew its offset, -10+0.5*20 and -10+0.25*20"
    );
    assert!(state.draws.is_empty());
    assert_eq!(effect_index, ScriptValue::Number(0.0));
    let mover = &world.mens[0];
    assert_eq!(mover.hea, 1.0);
    assert_eq!(mover.stability, -0.2);
    assert_eq!(mover.side, -1.0);
    let lift = 0.7 - 0.5 - js_sin(0.3);
    let atoms = &world.atoms;
    assert_eq!(atoms.atox[1], -0.2);
    assert_eq!(atoms.atox[2], 0.1);
    assert_eq!(atoms.atox[3], 0.1);
    assert_eq!(atoms.atoy[0], -0.8);
    assert_eq!(atoms.atoy[7], -lift);
    assert_eq!(atoms.atoy[1], 0.8 + lift + js_cos(0.9) * 0.8);
    assert_eq!(atoms.atox[0], 0.2);
    assert_eq!(atoms.atox[4], js_sin(0.9) * 0.7);
    assert_eq!(atoms.atoy[4], js_cos(0.9) * 0.4);
    assert_eq!(atoms.atox[5], -(js_sin(0.9) * 0.7));
    assert_eq!(atoms.atoy[5], -(js_cos(0.9) * 0.4));
}

/// A dying bot of the local player's team bleeds 0.01 only more than 600
/// away from it, an enemy bot 0.05; out of water nothing bubbles and no
/// draw is taken; a body above its feet keeps its side.
#[test]
fn dying_bots_bleed_by_team_and_distance() {
    let mut near_ally = character(1, 100.0, 100.0);
    near_ally.isplayer = false;
    near_ally.dying = true;
    near_ally.team = 0.0;
    let mut far_ally = character(2, 700.0, 100.0);
    far_ally.isplayer = false;
    far_ally.dying = true;
    far_ally.team = 0.0;
    let mut enemy = character(3, 100.0, 100.0);
    enemy.isplayer = false;
    enemy.dying = true;
    let mut world = world(vec![character(0, 0.0, 100.0), near_ally, far_ally, enemy]);
    for (slot, lost) in [(1, 0.0), (2, 0.01), (3, 0.05)] {
        let mut state = state(&[]);
        state.mc = ClipRef::Character(slot);
        let mut effect_index = ScriptValue::Undefined;
        run(
            &mut state,
            &mut world,
            ScriptValue::Boolean(true),
            &mut effect_index,
        );
        let bot = &world.mens[slot];
        assert_eq!(bot.hea, 100.0 - lost);
        assert_eq!(bot.side, 1.0);
        assert_eq!(bot.hp_head, 0.0);
    }
}

/// While bots regenerate, an enemy bot's limbs regain a twenty-first of
/// the way to `hea*0.9-30`; without `pro_bots` they keep their health.
#[test]
fn enemy_bots_regain_limbs_only_with_pro_bots() {
    let mut enemy = character(1, 100.0, 100.0);
    enemy.isplayer = false;
    enemy.hp_head = 10.0;
    enemy.hp_body = 80.0;
    let mut world = world(vec![character(0, 0.0, 100.0), enemy]);
    let mut state = state(&[]);
    state.mc = ClipRef::Character(1);
    let mut effect_index = ScriptValue::Undefined;
    run(
        &mut state,
        &mut world,
        ScriptValue::Boolean(true),
        &mut effect_index,
    );
    assert_eq!(world.mens[1].hp_head, 10.0);
    state.pro_bots = true;
    run(
        &mut state,
        &mut world,
        ScriptValue::Boolean(true),
        &mut effect_index,
    );
    let regained = 100.0 * 0.9 - 30.0;
    assert_eq!(world.mens[1].hp_head, (regained + 10.0 * 20.0) / 21.0);
    assert_eq!(world.mens[1].hp_body, (80.0 + 80.0 * 20.0) / 21.0);
}

/// In multiplayer an atom with a NaN speed is zeroed after the
/// wake-up.
#[test]
fn multiplayer_zeroes_broken_atoms() {
    let mut world = world(vec![character(0, 0.0, 100.0)]);
    world.atoms.atoy[3] = f64::NAN;
    let mut state = state(&[]);
    state.mp_mode = true;
    let mut effect_index = ScriptValue::Undefined;
    run(
        &mut state,
        &mut world,
        ScriptValue::Boolean(true),
        &mut effect_index,
    );
    assert_eq!(world.atoms.ax[3], 0.0);
    assert_eq!(world.atoms.ay[3], 0.0);
    assert_eq!(world.atoms.atoy[3], 0.0);
}
