//! Replay the paired Chrome fixtures through the translated functions.
#![cfg(all(feature = "physics", not(target_family = "wasm")))]

mod evidence;
mod names;
#[expect(
    dead_code,
    reason = "The sample reader serves replays that read the parsed samples too"
)]
mod sample_reader;

use sample_reader::SampleLines;
use std::error::Error;

fn samples(root: &str) -> Result<Rows, Box<dyn Error>> {
    samples_from(root, &[])
}

/// Samples of the root named `root` (`mapping/<build>/roots.json`), read while they are
/// replayed; `options` are passed on to replay-values.ts, such as
/// `physics` to read a player line from the physics captures.
fn samples_from(root: &str, options: &[&str]) -> Result<Rows, Box<dyn Error>> {
    let mut arguments = vec![root];
    arguments.extend_from_slice(options);
    Ok(Rows {
        lines: SampleLines::spawn(sample_reader::command(&arguments))?,
        root: root.to_owned(),
        count: 0,
    })
}

/// The rows of a root's samples, read one at a time.
#[derive(Debug)]
struct Rows {
    lines: SampleLines,
    root: String,
    /// The rows read so far.
    count: usize,
}

impl Iterator for Rows {
    type Item = std::io::Result<String>;

    fn next(&mut self) -> Option<Self::Item> {
        let row = self.lines.next()?;
        self.count += 1;
        Some(row)
    }
}

impl Rows {
    /// Wait for the reader's end ([`SampleLines::finish`]); a root that
    /// exists but gave no row fails.
    fn finish(self) -> Result<(), Box<dyn Error>> {
        let Self { lines, root, count } = self;
        lines.finish()?;
        assert!(count > 0 || evidence::skipped(), "No samples for {root}");
        Ok(())
    }
}

fn replay_unary(root: &str, function: fn(f64) -> f64) -> Result<(), Box<dyn Error>> {
    let mut rows = samples(root)?;
    for row in &mut rows {
        let row = &row?;
        let mut fields = row.split_whitespace();
        let sample = fields.next().ok_or("missing sample")?;
        let argument = u64::from_str_radix(fields.next().ok_or("missing argument")?, 16)?;
        let expected = u64::from_str_radix(fields.next().ok_or("missing result")?, 16)?;
        let actual = function(f64::from_bits(argument)).to_bits();
        assert_eq!(
            expected, actual,
            "{sample} return expected {expected:016x}, actual {actual:016x}"
        );
    }
    rows.finish()?;
    Ok(())
}

#[test]
fn replay_math_abs() -> Result<(), Box<dyn Error>> {
    replay_unary("math_abs", pb2_game::physics::math_abs)
}

#[test]
fn replay_math_pow2() -> Result<(), Box<dyn Error>> {
    replay_unary("math_pow2", pb2_game::physics::math_pow2)
}

use pb2_game::spatial::SpatialIndex;
use serde_json::Value;

type ReplayResult<Item> = Result<Item, Box<dyn Error>>;

/// An atom id property: `None` for a recorded `undefined`.
fn atom_id(value: &Value) -> ReplayResult<Option<f64>> {
    if value == &serde_json::json!(["undefined"]) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
}

fn number(value: &Value) -> ReplayResult<f64> {
    Ok(f64::from_bits(u64::from_str_radix(
        value.as_str().ok_or("expected binary64")?,
        16,
    )?))
}

fn list<Item>(
    value: &Value,
    read: impl Fn(&Value) -> ReplayResult<Item>,
) -> ReplayResult<Vec<Item>> {
    value
        .as_array()
        .ok_or("expected array")?
        .iter()
        .map(read)
        .collect()
}

fn indices(value: &Value) -> ReplayResult<Vec<usize>> {
    list(value, |element| {
        let original = number(element)?;
        let index = original.to_string().parse::<u32>()?;
        assert_eq!(original.to_bits(), f64::from(index).to_bits());
        Ok(usize::try_from(index)?)
    })
}

#[test]
fn replay_get_near_box_bsp_at() -> ReplayResult<()> {
    let mut rows = samples("get_near_box_bsp_at")?;
    for row in &mut rows {
        let row = &row?;
        let sample: Value = names::readable(serde_json::from_str(row)?)?;
        let globals = sample.get("globals").ok_or("missing globals")?;
        let label = sample.get("label").ok_or("missing label")?;
        let grid = SpatialIndex {
            near_box_bsp_left: number(
                globals
                    .get("near_box_bsp_left")
                    .ok_or("missing near_box_bsp_left")?,
            )?,
            near_box_bsp_top: number(
                globals
                    .get("near_box_bsp_top")
                    .ok_or("missing near_box_bsp_top")?,
            )?,
            near_box_bsp_stepsize: number(
                globals
                    .get("near_box_bsp_stepsize")
                    .ok_or("missing near_box_bsp_stepsize")?,
            )?,
            near_box_bsp_width: number(
                globals
                    .get("near_box_bsp_width")
                    .ok_or("missing near_box_bsp_width")?,
            )?,
            near_box_bsp_height: number(
                globals
                    .get("near_box_bsp_height")
                    .ok_or("missing near_box_bsp_height")?,
            )?,
            near_box_bsp: list(
                globals.get("near_box_bsp").ok_or("missing near_box_bsp")?,
                |column| list(column, indices),
            )?,
            near_box_bsp_empty: indices(
                globals
                    .get("near_box_bsp_empty")
                    .ok_or("missing near_box_bsp_empty")?,
            )?,
            ..SpatialIndex::default()
        };
        let mut horizontal = number(sample.pointer("/args/0").ok_or("missing coordinate")?)?;
        let mut vertical = number(sample.pointer("/args/1").ok_or("missing coordinate")?)?;
        let actual = grid
            .get_near_box_bsp_at(&mut horizontal, &mut vertical)
            .flatten()
            .ok_or("missing grid cell")?;
        for (index, value) in [horizontal, vertical].into_iter().enumerate() {
            assert_eq!(
                number(
                    sample
                        .pointer(&format!("/exit/{index}"))
                        .ok_or("missing exit")?
                )?
                .to_bits(),
                value.to_bits(),
                "{label} argument {index}"
            );
        }
        let expected = indices(sample.get("returned").ok_or("missing result")?)?;
        assert_eq!(expected, actual, "{label} return");
    }
    rows.finish()?;
    Ok(())
}

#[test]
fn trace_point_only_boxes_checks_inclusive_edges() {
    let grid = SpatialIndex {
        near_box_bsp_stepsize: 10.0,
        near_box_bsp_width: 1.0,
        near_box_bsp_height: 1.0,
        near_box_bsp: vec![vec![vec![0, 1]]],
        boxx: vec![0.0, 2.0],
        boxy: vec![0.0, 2.0],
        boxw: vec![1.0, 3.0],
        boxh: vec![1.0, 3.0],
        ..SpatialIndex::default()
    };
    let mut tracep = 0;
    assert_eq!(
        grid.trace_point_only_boxes(5.0, 5.0, &mut tracep),
        Some(false)
    );
    assert_eq!(tracep, 1);
    assert_eq!(
        grid.trace_point_only_boxes(5.1, 5.0, &mut tracep),
        Some(true)
    );
}

use pb2_game::contact::{Contact, Events, Hit, Player, State, collision};
use pb2_game::last_shot_by_gun::LastShotByGun;

fn field<'data>(object: &'data Value, key: &str) -> ReplayResult<&'data Value> {
    object
        .get(key)
        .ok_or_else(|| format!("missing {key}").into())
}

fn flag(value: &Value) -> ReplayResult<bool> {
    value.as_bool().ok_or_else(|| "expected boolean".into())
}

fn hit(value: &Value) -> ReplayResult<Hit> {
    let text = value.as_str().ok_or("missing hit")?;
    if text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(Hit::Number(number(value)?));
    }
    Ok(Hit::Name(text.to_owned()))
}

/// A recorded `lastshotbygun`: a number in hex, or an explosion's source
/// text. The text lives as long as the test.
fn last_gun(value: &Value) -> ReplayResult<LastShotByGun> {
    let text = value.as_str().ok_or("missing lastshotbygun")?;
    if text.len() == 16 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(LastShotByGun::Number(number(value)?));
    }
    Ok(LastShotByGun::Text(Box::leak(
        text.to_owned().into_boxed_str(),
    )))
}

/// `lastshotbygun` compared bit for bit when it is a number.
fn compare_last_gun(label: &str, actual: LastShotByGun, expected: LastShotByGun) {
    match (actual, expected) {
        (LastShotByGun::Number(actual), LastShotByGun::Number(expected)) => assert_eq!(
            actual.to_bits(),
            expected.to_bits(),
            "{label} lastshotbygun expected {expected}, actual {actual}"
        ),
        (actual, expected) => assert_eq!(actual, expected, "{label} lastshotbygun"),
    }
}

fn optional_number(value: &Value) -> ReplayResult<Option<f64>> {
    if value == &serde_json::json!(["undefined"]) {
        return Ok(None);
    }
    Ok(Some(number(value)?))
}

fn key_of(sample: &Value) -> ReplayResult<(String, u64)> {
    Ok((
        field(sample, "directory")?
            .as_str()
            .ok_or("missing directory")?
            .to_owned(),
        field(sample, "tick")?.as_u64().ok_or("missing tick")?,
    ))
}

fn compare_number(
    label: &str,
    field_name: &str,
    actual: f64,
    expected: &Value,
) -> ReplayResult<()> {
    let actual = actual.to_bits();
    let expected = number(expected)?.to_bits();
    assert_eq!(
        actual, expected,
        "{label} {field_name} expected {expected:016x}, actual {actual:016x}"
    );
    Ok(())
}

/// Samples of the root named `root` keyed by directory and tick, in call order.
fn by_tick(mut rows: Rows) -> ReplayResult<BTreeMap<(String, u64), Vec<Value>>> {
    let mut groups: BTreeMap<(String, u64), Vec<Value>> = BTreeMap::new();
    for row in &mut rows {
        let sample: Value = names::readable(serde_json::from_str(&row?)?)?;
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("missing directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        groups.entry(key).or_default().push(sample);
    }
    rows.finish()?;
    Ok(groups)
}

fn same_number(value: &Value, expected: f64) -> bool {
    number(value).is_ok_and(|actual| actual.to_bits() == expected.to_bits())
}

/// The state Collision's own snapshot leaves out, for the calls that reach
/// `hurt` or `turn_bone`: the `hurt` sample of the same tick and player
/// and the two `turn_bone` calls on the legs with strength 1, recorded by
/// the physics captures.
struct Callees<'data> {
    hurt: Option<&'data Value>,
    legs: Option<(&'data Value, &'data Value)>,
}

impl<'data> Callees<'data> {
    fn find(
        hurts: &'data BTreeMap<(String, u64), Vec<Value>>,
        bones: &'data BTreeMap<(String, u64), Vec<Value>>,
        key: &(String, u64),
        player: &Player,
        player_index: f64,
    ) -> Self {
        let hurt = hurts.get(key).and_then(|calls| {
            calls.iter().find(|call| {
                call.pointer("/input/args/0")
                    .is_some_and(|index| same_number(index, player_index))
            })
        });
        let is_leg = |call: &Value, atom: f64| {
            call.pointer("/input/args/0")
                .is_some_and(|value| same_number(value, atom))
                && call
                    .pointer("/input/args/4")
                    .is_some_and(|value| same_number(value, 1.0))
        };
        let legs = bones.get(key).and_then(|calls| {
            calls.windows(2).find_map(|pair| match pair {
                [first, second]
                    if is_leg(first, pb2_game::atom::id_number(player.b_leg1))
                        && is_leg(second, pb2_game::atom::id_number(player.b_leg2)) =>
                {
                    Some((first, second))
                }
                _ => None,
            })
        });
        Self { hurt, legs }
    }
}

fn numbers_of(globals: &Value, key: &str) -> ReplayResult<Vec<f64>> {
    list(field(globals, key)?, number)
}

/// `maxef`, the number of effect slots, by its snapshot name.
const EFFECT_SLOTS: &str = "@maxef";

/// Fill the globals `flow_at` and `effect` read, which Collision's own
/// snapshot leaves out, from the first calls of the tick: its hard
/// landings call `flow_at`. They change nothing a call without a flow
/// reads.
fn load_flow(
    flows: &BTreeMap<(String, u64), Vec<Value>>,
    shown: &BTreeMap<(String, u64), Vec<Value>>,
    key: &(String, u64),
    state: &mut State,
) -> ReplayResult<()> {
    if let Some(flow) = flows.get(key).and_then(|calls| calls.first()) {
        let globals = field(field(flow, "input")?, "globals")?;
        state.violence = flag(field(globals, "violence")?)?;
        state.game_scale = number(field(globals, "game_scale")?)?;
    }
    if let Some(effect) = shown.get(key).and_then(|calls| calls.first()) {
        let globals = field(field(effect, "input")?, "globals")?;
        let view = field(globals, "game")?;
        state.game_horizontal = number(field(view, "position_horizontal")?)?;
        state.game_vertical = number(field(view, "position_vertical")?)?;
        state.game_scale = number(field(globals, "game_scale")?)?;
        state.screen_x = number(field(globals, "screen_x")?)?;
        state.screen_y = number(field(globals, "screen_y")?)?;
        state.maxef = number(field(globals, EFFECT_SLOTS)?)?;
        state.plazma_game = flag(field(globals, "plazma_game")?)?;
    }
    Ok(())
}

/// Fill the world and the globals `hurt` and `turn_bone` read.
fn load_callees(
    callees: &Callees,
    state: &mut State,
    world: &mut World,
    character: usize,
) -> ReplayResult<()> {
    if let Some((first, _)) = callees.legs {
        let globals = field(field(first, "input")?, "globals")?;
        let atoms = &mut world.atoms;
        for (key, target) in [
            ("ax", &mut atoms.ax),
            ("ay", &mut atoms.ay),
            ("atox", &mut atoms.atox),
            ("atoy", &mut atoms.atoy),
            ("lax", &mut atoms.lax),
            ("lay", &mut atoms.lay),
        ] {
            *target = numbers_of(globals, key)?;
        }
    }
    let Some(hurt) = callees.hurt else {
        return Ok(());
    };
    let globals = field(field(hurt, "input")?, "globals")?;
    let atoms = &mut world.atoms;
    for (key, target) in [
        ("ax", &mut atoms.ax),
        ("ay", &mut atoms.ay),
        ("atox", &mut atoms.atox),
        ("atoy", &mut atoms.atoy),
    ] {
        *target = numbers_of(globals, key)?;
    }
    state.apply_remote_impulses = flag(field(globals, "apply_remote_impulses")?)?;
    state.pro_bots = flag(field(globals, "pro_bots")?)?;
    state.dying_after = number(field(globals, "dying_after")?)?;
    state.head_hit = number(field(globals, "head_hit")?)?;
    state.arms_hit = number(field(globals, "arms_hit")?)?;
    state.legs_hit = number(field(globals, "legs_hit")?)?;
    let values = field(globals, "mens")?
        .get(character)
        .ok_or("missing hurt character")?;
    let player = world.mens.get_mut(character).ok_or("missing character")?;
    for (key, target) in [
        ("regentim", &mut player.regentim),
        ("last_contact", &mut player.last_contact),
        ("alpha", &mut player.alpha),
        ("voice_quiet_until", &mut player.voice_quiet_until),
        ("side", &mut player.side),
    ] {
        *target = number(field(values, key)?)?;
    }
    for (key, target) in [
        ("b_head_end", &mut player.b_head_end),
        ("b_head_start", &mut player.b_head_start),
        ("b_arm1", &mut player.b_arm1),
        ("b_arm2", &mut player.b_arm2),
        ("b_toe", &mut player.b_toe),
        ("b_body", &mut player.b_body),
    ] {
        *target = atom_id(field(values, key)?)?;
    }
    for (key, target) in [
        ("notspawned", &mut player.notspawned),
        ("is_ghost", &mut player.is_ghost),
        ("dying", &mut player.dying),
    ] {
        *target = flag(field(values, key)?)?;
    }
    let lines = field(field(values, "voice")?, "hurt")?
        .as_array()
        .ok_or("missing pain lines")?;
    player.voice_hurt_lines = f64::from(u32::try_from(lines.len())?);
    Ok(())
}

/// Compare what `hurt` and `turn_bone` wrote with their own exit snapshots.
fn compare_callees(
    label: &str,
    callees: &Callees,
    world: &World,
    character: usize,
) -> ReplayResult<()> {
    if let Some(hurt) = callees.hurt {
        let globals = field(field(hurt, "output")?, "globals")?;
        let values = field(globals, "mens")?
            .get(character)
            .ok_or("missing hurt character")?;
        let player = world.mens.get(character).ok_or("missing character")?;
        compare_number(
            label,
            "regentim",
            player.regentim,
            field(values, "regentim")?,
        )?;
        compare_number(
            label,
            "last_contact",
            player.last_contact,
            field(values, "last_contact")?,
        )?;
        if callees.legs.is_none() {
            compare_list(label, "atox", &world.atoms.atox, field(globals, "atox")?)?;
            compare_list(label, "atoy", &world.atoms.atoy, field(globals, "atoy")?)?;
        }
    }
    if let Some((_, second)) = callees.legs {
        let globals = field(field(second, "output")?, "globals")?;
        let atoms = &world.atoms;
        for (key, actual) in [
            ("ax", &atoms.ax),
            ("ay", &atoms.ay),
            ("atox", &atoms.atox),
            ("atoy", &atoms.atoy),
            ("lax", &atoms.lax),
            ("lay", &atoms.lay),
        ] {
            compare_list(label, key, actual, field(globals, key)?)?;
        }
    }
    Ok(())
}

/// Collision draws for its `flow_at` arguments from the tick's queue, and
/// for the pain line of the `hurt` it calls, in call order, so every call
/// of a tick must be sampled. A call that reaches `hurt` or `turn_bone`
/// needs the atoms and the character fields Collision's snapshot leaves
/// out: it is replayed again with them from the callees' own snapshots of
/// the same tick (see [`Callees`]), and their exit snapshots are compared
/// too. `hurt_my_player`, `inc_badge` and `say` only touch the screen, the
/// achievements and the sound; they are counted, as are the other events
/// of `hurt`.
#[test]
fn replay_collision() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut with_callees = 0_usize;
    let mut external = BTreeMap::<String, usize>::new();
    let mut owed = BTreeMap::<String, usize>::new();
    let hurts = by_tick(samples("hurt")?)?;
    let bones = by_tick(samples_from("turn_bone", &["physics"])?)?;
    let flows = by_tick(samples("flow_at")?)?;
    let shown = by_tick(samples("effect")?)?;
    let mut rows = samples("collision")?;
    for row in &mut rows {
        let row = &row?;
        let sample: Value = names::readable(serde_json::from_str(row)?)?;
        let label = field(&sample, "label")?
            .as_str()
            .ok_or("missing sample label")?;
        assert!(
            flag(field(&sample, "complete")?)?,
            "{label} belongs to a partly sampled run; its draws cannot be placed"
        );
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("missing directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        let draws = field(&sample, "draws")?;
        let recorded_draws = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let geometry = field(&sample, "world")?;
        let input = field(&sample, "input")?;
        let output = field(&sample, "output")?;

        let values = field(input, "globals")?;
        let mut state = State {
            sitmax: number(field(values, "sitmax")?)?,
            hup: flag(field(values, "hup")?)?,
            ok: flag(field(values, "ok")?)?,
            mp_mode: flag(field(values, "mp_mode")?)?,
            gspeed2: number(field(values, "gspeed2")?)?,
            mp_myid: number(field(values, "mp_myid")?)?,
            gspeed: number(field(values, "gspeed")?)?,
            ok2: flag(field(values, "ok2")?)?,
            horizontal_contact: number(field(values, "horizontal_contact")?)?,
            vertical_contact: number(field(values, "vertical_contact")?)?,
            player_width: number(field(values, "player_width")?)?,
            fall_impact_stability: flag(field(values, "fall_impact_stability")?)?,
            fall_impact_height: number(field(values, "fall_impact_height")?)?,
            global_fall_sensitivity_mult: number(field(values, "global_fall_sensitivity_mult")?)?,
            mp_spectator: flag(field(values, "mp_spectator")?)?,
            effcolor: optional_number(field(values, "effcolor")?)?,
            game_mode: number(field(values, "game_mode")?)?,
            global_fall_damage_mult: number(field(values, "global_fall_damage_mult")?)?,
            global_fall_damage_mult_limbs: number(field(values, "global_fall_damage_mult_limbs")?)?,
            body_hit: number(field(values, "body_hit")?)?,
            wall_hit: number(field(values, "wall_hit")?)?,
            rx: number(field(values, "rx")?)?,
            retux: number(field(values, "retux")?)?,
            thispulspeed: number(field(values, "thispulspeed")?)?,
            gravity: number(field(values, "gravity")?)?,
            retuy: number(field(values, "retuy")?)?,
            ry: number(field(values, "ry")?)?,
            spatial: spatial_index(geometry)?,
            draws: std::mem::take(queue),
            ..State::default()
        };
        let values = field(input, "player")?;
        let mut player = Player {
            inwater: flag(field(values, "inwater")?)?,
            position_horizontal: number(field(values, "position_horizontal")?)?,
            position_vertical: number(field(values, "position_vertical")?)?,
            scale: pb2_game::level_variables::VariableValue::Number(number(field(
                values, "scale",
            )?)?),
            sit: number(field(values, "sit")?)?,
            tox: number(field(values, "tox")?)?,
            toy: number(field(values, "toy")?)?,
            mobility: number(field(values, "mobility")?)?,
            stability: number(field(values, "stability")?)?,
            isplayer: flag(field(values, "isplayer")?)?,
            hea: number(field(values, "hea")?)?,
            hp_body: number(field(values, "hp_body")?)?,
            hp_legs: number(field(values, "hp_legs")?)?,
            lastshot: hit(field(values, "lastshot")?)?,
            lastshotbygun: last_gun(field(values, "lastshotbygun")?)?,
            act_movey: number(field(values, "act_movey")?)?,
            act_movex: number(field(values, "act_movex")?)?,
            jump_scale: number(field(values, "jump_scale")?)?,
            b_leg1: Some(number(field(values, "b_leg1")?)?),
            b_leg2: Some(number(field(values, "b_leg2")?)?),
            hp_head: number(field(values, "hp_head")?)?,
            stand: flag(field(values, "stand")?)?,
            b_toe: Some(0.0),
            b_body: Some(0.0),
            b_arm1: Some(0.0),
            b_arm2: Some(0.0),
            b_head_start: Some(0.0),
            b_head_end: Some(0.0),
            b_brk1: Some(0.0),
            b_brk2: Some(0.0),
            ..Player::default()
        };
        let values = field(input, "args")?;
        let mut contact = Contact {
            player_index: number(values.get(0).ok_or("missing argument 0")?)?,
            left: number(values.get(1).ok_or("missing argument 1")?)?,
            right: number(values.get(2).ok_or("missing argument 2")?)?,
            top: number(values.get(3).ok_or("missing argument 3")?)?,
            bottom: number(values.get(4).ok_or("missing argument 4")?)?,
            width: number(values.get(5).ok_or("missing argument 5")?)?,
            height: number(values.get(6).ok_or("missing argument 6")?)?,
            resolve_contact: flag(values.get(7).ok_or("missing argument 7")?)?,
            surface_horizontal: number(values.get(8).ok_or("missing argument 8")?)?,
            surface_vertical: number(values.get(9).ok_or("missing argument 9")?)?,
        };
        let date_now = number(field(&sample, "clock")?)?;
        let player_index = contact.player_index;
        let character = usize::try_from(player_index.to_string().parse::<u32>()?)?;
        player.idd = player_index;
        load_flow(&flows, &shown, &key_of(&sample)?, &mut state)?;
        let entry = (state.clone(), player.clone(), contact);
        let mut world = World::default();
        world.mens.resize(character, Player::default());
        world.mens.push(player);
        let mut events = Events::default();
        let mut result = collision(
            &mut state,
            &mut world,
            character,
            &mut contact,
            &mut events,
            &|| date_now,
        );
        let callees = Callees::find(&hurts, &bones, &key_of(&sample)?, &entry.1, player_index);
        if result.is_none() && (callees.hurt.is_some() || callees.legs.is_some()) {
            (state, player, contact) = entry;
            world = World::default();
            world.mens.resize(character, Player::default());
            world.mens.push(player);
            state.lite_phys = label.contains("-lite/");
            load_callees(&callees, &mut state, &mut world, character)?;
            events = Events::default();
            result = collision(
                &mut state,
                &mut world,
                character,
                &mut contact,
                &mut events,
                &|| date_now,
            );
            result.ok_or_else(|| format!("{label} missing atoms, geometry or draws"))?;
            compare_callees(label, &callees, &world, character)?;
            with_callees += 1;
        }
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label} missing world geometry or random draws"))?;
        let player = world.mens.get(character).ok_or("missing character")?;
        for event in &events.0 {
            if is_replayed_boundary(event) {
                continue;
            }
            let name = format!("{event:?}");
            let kind = name.split('(').next().unwrap_or_default().to_owned();
            if matches!(event, Event::HurtMyPlayer(..) | Event::Say(..)) {
                *external.entry(kind).or_default() += 1;
                continue;
            }
            *owed.entry(kind).or_default() += 1;
        }
        let values = field(output, "globals")?;
        compare_number(label, "sitmax", state.sitmax, field(values, "sitmax")?)?;
        assert_eq!(state.hup, flag(field(values, "hup")?)?, "{label} hup");
        assert_eq!(state.ok, flag(field(values, "ok")?)?, "{label} ok");
        assert_eq!(
            state.mp_mode,
            flag(field(values, "mp_mode")?)?,
            "{label} mp_mode"
        );
        compare_number(label, "gspeed2", state.gspeed2, field(values, "gspeed2")?)?;
        compare_number(label, "mp_myid", state.mp_myid, field(values, "mp_myid")?)?;
        compare_number(label, "gspeed", state.gspeed, field(values, "gspeed")?)?;
        assert_eq!(state.ok2, flag(field(values, "ok2")?)?, "{label} ok2");
        compare_number(
            label,
            "horizontal_contact",
            state.horizontal_contact,
            field(values, "horizontal_contact")?,
        )?;
        compare_number(
            label,
            "vertical_contact",
            state.vertical_contact,
            field(values, "vertical_contact")?,
        )?;
        compare_number(
            label,
            "player_width",
            state.player_width,
            field(values, "player_width")?,
        )?;
        assert_eq!(
            state.fall_impact_stability,
            flag(field(values, "fall_impact_stability")?)?,
            "{label} fall_impact_stability"
        );
        compare_number(
            label,
            "fall_impact_height",
            state.fall_impact_height,
            field(values, "fall_impact_height")?,
        )?;
        compare_number(
            label,
            "global_fall_sensitivity_mult",
            state.global_fall_sensitivity_mult,
            field(values, "global_fall_sensitivity_mult")?,
        )?;
        assert_eq!(
            state.mp_spectator,
            flag(field(values, "mp_spectator")?)?,
            "{label} mp_spectator"
        );
        assert_eq!(
            state.effcolor,
            optional_number(field(values, "effcolor")?)?,
            "{label} effcolor"
        );
        compare_number(
            label,
            "game_mode",
            state.game_mode,
            field(values, "game_mode")?,
        )?;
        compare_number(
            label,
            "global_fall_damage_mult",
            state.global_fall_damage_mult,
            field(values, "global_fall_damage_mult")?,
        )?;
        compare_number(
            label,
            "global_fall_damage_mult_limbs",
            state.global_fall_damage_mult_limbs,
            field(values, "global_fall_damage_mult_limbs")?,
        )?;
        compare_number(
            label,
            "body_hit",
            state.body_hit,
            field(values, "body_hit")?,
        )?;
        compare_number(
            label,
            "wall_hit",
            state.wall_hit,
            field(values, "wall_hit")?,
        )?;
        compare_number(label, "rx", state.rx, field(values, "rx")?)?;
        compare_number(label, "retux", state.retux, field(values, "retux")?)?;
        compare_number(
            label,
            "thispulspeed",
            state.thispulspeed,
            field(values, "thispulspeed")?,
        )?;
        compare_number(label, "gravity", state.gravity, field(values, "gravity")?)?;
        compare_number(label, "retuy", state.retuy, field(values, "retuy")?)?;
        compare_number(label, "ry", state.ry, field(values, "ry")?)?;
        let values = field(output, "player")?;
        assert_eq!(
            player.inwater,
            flag(field(values, "inwater")?)?,
            "{label} inwater"
        );
        compare_number(
            label,
            "position_horizontal",
            player.position_horizontal,
            field(values, "position_horizontal")?,
        )?;
        compare_number(
            label,
            "position_vertical",
            player.position_vertical,
            field(values, "position_vertical")?,
        )?;
        compare_number(
            label,
            "scale",
            player.scale_number(&[]),
            field(values, "scale")?,
        )?;
        compare_number(label, "sit", player.sit, field(values, "sit")?)?;
        compare_number(label, "tox", player.tox, field(values, "tox")?)?;
        compare_number(label, "toy", player.toy, field(values, "toy")?)?;
        compare_number(
            label,
            "mobility",
            player.mobility,
            field(values, "mobility")?,
        )?;
        compare_number(
            label,
            "stability",
            player.stability,
            field(values, "stability")?,
        )?;
        assert_eq!(
            player.isplayer,
            flag(field(values, "isplayer")?)?,
            "{label} isplayer"
        );
        compare_number(label, "hea", player.hea, field(values, "hea")?)?;
        compare_number(label, "hp_body", player.hp_body, field(values, "hp_body")?)?;
        compare_number(label, "hp_legs", player.hp_legs, field(values, "hp_legs")?)?;
        assert_eq!(
            player.lastshot,
            hit(field(values, "lastshot")?)?,
            "{label} lastshot"
        );
        compare_last_gun(
            label,
            player.lastshotbygun,
            last_gun(field(values, "lastshotbygun")?)?,
        );
        compare_number(
            label,
            "act_movey",
            player.act_movey,
            field(values, "act_movey")?,
        )?;
        compare_number(
            label,
            "act_movex",
            player.act_movex,
            field(values, "act_movex")?,
        )?;
        compare_number(
            label,
            "jump_scale",
            player.jump_scale,
            field(values, "jump_scale")?,
        )?;
        compare_number(
            label,
            "b_leg1",
            pb2_game::atom::id_number(player.b_leg1),
            field(values, "b_leg1")?,
        )?;
        compare_number(
            label,
            "b_leg2",
            pb2_game::atom::id_number(player.b_leg2),
            field(values, "b_leg2")?,
        )?;
        compare_number(label, "hp_head", player.hp_head, field(values, "hp_head")?)?;
        assert_eq!(
            player.stand,
            flag(field(values, "stand")?)?,
            "{label} stand"
        );
        let values = field(output, "args")?;
        compare_number(
            label,
            "player_index",
            contact.player_index,
            values.get(0).ok_or("missing argument 0")?,
        )?;
        compare_number(
            label,
            "left",
            contact.left,
            values.get(1).ok_or("missing argument 1")?,
        )?;
        compare_number(
            label,
            "right",
            contact.right,
            values.get(2).ok_or("missing argument 2")?,
        )?;
        compare_number(
            label,
            "top",
            contact.top,
            values.get(3).ok_or("missing argument 3")?,
        )?;
        compare_number(
            label,
            "bottom",
            contact.bottom,
            values.get(4).ok_or("missing argument 4")?,
        )?;
        compare_number(
            label,
            "width",
            contact.width,
            values.get(5).ok_or("missing argument 5")?,
        )?;
        compare_number(
            label,
            "height",
            contact.height,
            values.get(6).ok_or("missing argument 6")?,
        )?;
        assert_eq!(
            contact.resolve_contact,
            flag(values.get(7).ok_or("missing argument 7")?)?,
            "{label} resolve_contact"
        );
        compare_number(
            label,
            "surface_horizontal",
            contact.surface_horizontal,
            values.get(8).ok_or("missing argument 8")?,
        )?;
        compare_number(
            label,
            "surface_vertical",
            contact.surface_vertical,
            values.get(9).ok_or("missing argument 9")?,
        )?;
        count += 1;
    }
    rows.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0 || evidence::skipped());
    eprintln!(
        "replay_collision: {count} samples replayed, {with_callees} with hurt or turn_bone, \
         external events {external:?}, other events of hurt {owed:?}"
    );
    Ok(())
}

#[test]
fn replay_dist2_d() -> ReplayResult<()> {
    let mut rows = samples("dist2_d")?;
    for row in &mut rows {
        let row = &row?;
        let mut fields = row.split_whitespace();
        let label = fields.next().ok_or("missing label")?;
        let mut argument = || -> ReplayResult<f64> {
            Ok(f64::from_bits(u64::from_str_radix(
                fields.next().ok_or("missing argument")?,
                16,
            )?))
        };
        let actual = pb2_game::physics::dist2_d(argument()?, argument()?, argument()?, argument()?)
            .to_bits();
        let expected = argument()?.to_bits();
        assert_eq!(
            actual, expected,
            "{label} return expected {expected:016x}, actual {actual:016x}"
        );
    }
    rows.finish()?;
    Ok(())
}

#[test]
fn replay_get_lite_phys() -> ReplayResult<()> {
    let mut rows = samples("get_lite_phys")?;
    for row in &mut rows {
        let row = &row?;
        let mut fields = row.split_whitespace();
        let label = fields.next().ok_or("missing sample")?;
        let setting = fields.next().ok_or("missing setting")?.parse()?;
        let expected: bool = fields.next().ok_or("missing result")?.parse()?;
        assert_eq!(
            pb2_game::physics::get_lite_phys(setting),
            expected,
            "{label} return"
        );
    }
    rows.finish()?;
    Ok(())
}

use pb2_game::atom::{Atoms, Barrel, Projectile, Vehicle, World};
use pb2_game::contact::Event;
use pb2_game::phys_hit::{Obstacle, phys_hit};
use pb2_game::script_value::ScriptValue;
use pb2_game::spatial::Door;
use pb2_game::trace::{check_cross_simple, trace_point_no_ragdolls};
use std::collections::{BTreeMap, VecDeque};

fn argument(values: &Value, index: usize) -> ReplayResult<&Value> {
    values
        .get(index)
        .ok_or_else(|| format!("missing argument {index}").into())
}

fn compare_list(label: &str, name: &str, actual: &[f64], expected: &Value) -> ReplayResult<()> {
    let expected = list(expected, number)?;
    assert_eq!(actual.len(), expected.len(), "{label} {name} length");
    for (index, (actual, expected)) in actual.iter().zip(expected).enumerate() {
        compare_number(
            label,
            &format!("{name}[{index}]"),
            *actual,
            &json!(format!("{:016x}", expected.to_bits())),
        )?;
    }
    Ok(())
}

use serde_json::json;

fn spatial_index(world: &Value) -> ReplayResult<SpatialIndex> {
    Ok(SpatialIndex {
        boxx: list(field(world, "boxx")?, number)?,
        boxy: list(field(world, "boxy")?, number)?,
        boxw: list(field(world, "boxw")?, number)?,
        boxh: list(field(world, "boxh")?, number)?,
        near_box_bsp_left: number(field(world, "near_box_bsp_left")?)?,
        near_box_bsp_top: number(field(world, "near_box_bsp_top")?)?,
        near_box_bsp_stepsize: number(field(world, "near_box_bsp_stepsize")?)?,
        near_box_bsp_width: number(field(world, "near_box_bsp_width")?)?,
        near_box_bsp_height: number(field(world, "near_box_bsp_height")?)?,
        near_box_bsp: list(field(world, "near_box_bsp")?, |column| {
            list(column, indices)
        })?,
        near_box_bsp_empty: indices(field(world, "near_box_bsp_empty")?)?,
    })
}

fn doors(world: &Value) -> ReplayResult<Vec<Door>> {
    list(field(world, "doors")?, |door| {
        Ok(Door {
            position_horizontal: number(field(door, "position_horizontal")?)?,
            position_vertical: number(field(door, "position_vertical")?)?,
            width: number(field(door, "w")?)?,
            height: number(field(door, "h")?)?,
            ..Door::default()
        })
    })
}

#[test]
fn replay_check_cross_simple() -> ReplayResult<()> {
    let mut rows = samples("check_cross_simple")?;
    for row in &mut rows {
        let row = &row?;
        let sample: Value = names::readable(serde_json::from_str(row)?)?;
        let label = field(&sample, "label")?.as_str().ok_or("missing label")?;
        let values = field(field(&sample, "input")?, "globals")?;
        let mut state = State {
            vertical_contact: number(field(values, "vertical_contact")?)?,
            retux: number(field(values, "retux")?)?,
            retuy: number(field(values, "retuy")?)?,
            ..State::default()
        };
        let arguments = list(field(field(&sample, "input")?, "args")?, number)?;
        let [
            first_horizontal,
            first_vertical,
            second_horizontal,
            second_vertical,
            third_horizontal,
            third_vertical,
            fourth_horizontal,
            fourth_vertical,
        ] = arguments[..]
        else {
            return Err(format!("{label} expected eight arguments").into());
        };
        let returned = check_cross_simple(
            &mut state,
            first_horizontal,
            first_vertical,
            second_horizontal,
            second_vertical,
            third_horizontal,
            third_vertical,
            fourth_horizontal,
            fourth_vertical,
        );
        assert_eq!(
            returned,
            flag(field(&sample, "returned")?)?,
            "{label} return"
        );
        let output = field(&sample, "output")?;
        let values = field(output, "globals")?;
        compare_number(
            label,
            "v",
            state.vertical_contact,
            field(values, "vertical_contact")?,
        )?;
        compare_number(label, "retux", state.retux, field(values, "retux")?)?;
        compare_number(label, "retuy", state.retuy, field(values, "retuy")?)?;
        compare_list(label, "args", &arguments, field(output, "args")?)?;
    }
    rows.finish()?;
    Ok(())
}

#[test]
fn replay_trace_point_no_ragdolls() -> ReplayResult<()> {
    let mut rows = samples("trace_point_no_ragdolls")?;
    for row in &mut rows {
        let row = &row?;
        let sample: Value = names::readable(serde_json::from_str(row)?)?;
        let label = field(&sample, "label")?.as_str().ok_or("missing label")?;
        let input = field(&sample, "input")?;
        let values = field(input, "globals")?;
        let grid = field(&sample, "grid")?;
        let mut world = values.as_object().ok_or("missing globals")?.clone();
        world.extend(grid.as_object().ok_or("missing grid")?.clone());
        let world = Value::Object(world);
        let mut state = State {
            i3: number(field(values, "i3")?)?,
            doorstotal: number(field(values, "doorstotal")?)?,
            doors: doors(values)?,
            spatial: spatial_index(&world)?,
            ..State::default()
        };
        let arguments = list(field(input, "args")?, number)?;
        let [horizontal, vertical] = arguments[..] else {
            return Err(format!("{label} expected two arguments").into());
        };
        let returned = trace_point_no_ragdolls(&mut state, horizontal, vertical)
            .ok_or_else(|| format!("{label} missing geometry"))?;
        assert_eq!(
            returned,
            flag(field(&sample, "returned")?)?,
            "{label} return"
        );
        let output = field(&sample, "output")?;
        let values = field(output, "globals")?;
        compare_number(label, "i3", state.i3, field(values, "i3")?)?;
        compare_number(
            label,
            "doorstotal",
            state.doorstotal,
            field(values, "doorstotal")?,
        )?;
        assert_eq!(state.doors, doors(values)?, "{label} doors");
        compare_list(label, "boxx", &state.spatial.boxx, field(values, "boxx")?)?;
        compare_list(label, "boxy", &state.spatial.boxy, field(values, "boxy")?)?;
        compare_list(label, "boxw", &state.spatial.boxw, field(values, "boxw")?)?;
        compare_list(label, "boxh", &state.spatial.boxh, field(values, "boxh")?)?;
        compare_list(label, "args", &arguments, field(output, "args")?)?;
    }
    rows.finish()?;
    Ok(())
}

fn optional_list(value: &Value) -> ReplayResult<Vec<Option<f64>>> {
    list(value, |element| {
        if element.is_null() {
            return Ok(None);
        }
        Ok(Some(number(element)?))
    })
}

fn flags(value: &Value) -> ReplayResult<Vec<bool>> {
    list(value, flag)
}

fn character(value: &Value) -> ReplayResult<Player> {
    Ok(Player {
        stability: number(field(value, "stability")?)?,
        isplayer: flag(field(value, "isplayer")?)?,
        b_leg1: Some(number(field(value, "b_leg1")?)?),
        b_leg2: Some(number(field(value, "b_leg2")?)?),
        hp_legs: number(field(value, "hp_legs")?)?,
        b_body: Some(number(field(value, "b_body")?)?),
        b_toe: Some(number(field(value, "b_toe")?)?),
        hp_body: number(field(value, "hp_body")?)?,
        b_head_end: Some(number(field(value, "b_head_end")?)?),
        b_head_start: Some(number(field(value, "b_head_start")?)?),
        hp_head: number(field(value, "hp_head")?)?,
        b_arm1: Some(number(field(value, "b_arm1")?)?),
        b_arm2: Some(number(field(value, "b_arm2")?)?),
        hp_arms: number(field(value, "hp_arms")?)?,
        lastshot: hit(field(value, "lastshot")?)?,
        lastshotbygun: last_gun(field(value, "lastshotbygun")?)?,
        armored: number(field(value, "armored")?)?,
        hea: number(field(value, "hea")?)?,
        b_brk1: Some(0.0),
        b_brk2: Some(0.0),
        ..Player::default()
    })
}

fn projectile(value: &Value) -> ReplayResult<Option<Projectile>> {
    if value.is_null() {
        return Ok(None);
    }
    Ok(Some(Projectile {
        current_frame: number(field(value, "current_frame")?)?,
        life: number(field(value, "life")?)?,
        maxbulletlife: number(field(value, "maxbulletlife")?)?,
        ..Projectile::default()
    }))
}

fn world(values: &Value) -> ReplayResult<World> {
    Ok(World {
        atoms: Atoms {
            ax: list(field(values, "ax")?, number)?,
            ay: list(field(values, "ay")?, number)?,
            atox: list(field(values, "atox")?, number)?,
            atoy: list(field(values, "atoy")?, number)?,
            arad: list(field(values, "arad")?, number)?,
            around: flags(field(values, "around")?)?,
            amat: list(field(values, "amat")?, number)?,
            acollided: optional_list(field(values, "acollided")?)?,
            aof: list(field(values, "aof")?, number)?,
            lax: list(field(values, "lax")?, number)?,
            lay: list(field(values, "lay")?, number)?,
            ..Atoms::default()
        },
        mens: list(field(values, "mens")?, character)?,
        barrels: list(field(values, "barrels")?, |barrel| {
            Ok(Barrel {
                hea: number(field(barrel, "hea")?)?,
                ..Barrel::default()
            })
        })?
        .into(),
        vehicles: list(field(values, "vehicles")?, |vehicle| {
            Ok(Vehicle {
                hea: number(field(vehicle, "hea")?)?,
                ..Vehicle::default()
            })
        })?,
        puls: list(field(values, "puls")?, projectile)?,
        ..World::default()
    })
}

fn obstacle(label: &str, values: &Value) -> ReplayResult<Obstacle> {
    if !argument(values, 7)?.is_null() {
        return Err(format!("{label} has a held atom; its point is not recorded").into());
    }
    Ok(Obstacle {
        atom_index: number(argument(values, 0)?)?,
        left: number(argument(values, 1)?)?,
        top: number(argument(values, 2)?)?,
        width: number(argument(values, 3)?)?,
        height: number(argument(values, 4)?)?,
        surface_horizontal: number(argument(values, 5)?)?,
        surface_vertical: number(argument(values, 6)?)?,
        anchor: None,
        previous_horizontal: number(argument(values, 8)?)?,
        previous_vertical: number(argument(values, 9)?)?,
        uses_sweep: flag(argument(values, 10)?)?,
        atom_left: number(argument(values, 11)?)?,
        atom_top: number(argument(values, 12)?)?,
        atom_right: number(argument(values, 13)?)?,
        atom_bottom: number(argument(values, 14)?)?,
        sweep_left: number(argument(values, 15)?)?,
        sweep_top: number(argument(values, 16)?)?,
        sweep_right: number(argument(values, 17)?)?,
        sweep_bottom: number(argument(values, 18)?)?,
    })
}

fn compare_flag(label: &str, name: &str, actual: bool, expected: &Value) -> ReplayResult<()> {
    assert_eq!(actual, flag(expected)?, "{label} {name}");
    Ok(())
}

fn compare_world(label: &str, actual: &World, values: &Value) -> ReplayResult<()> {
    let atoms = &actual.atoms;
    compare_list(label, "ax", &atoms.ax, field(values, "ax")?)?;
    compare_list(label, "ay", &atoms.ay, field(values, "ay")?)?;
    compare_list(label, "atox", &atoms.atox, field(values, "atox")?)?;
    compare_list(label, "atoy", &atoms.atoy, field(values, "atoy")?)?;
    compare_list(label, "arad", &atoms.arad, field(values, "arad")?)?;
    assert_eq!(
        atoms.around,
        flags(field(values, "around")?)?,
        "{label} around"
    );
    compare_list(label, "amat", &atoms.amat, field(values, "amat")?)?;
    let expected = optional_list(field(values, "acollided")?)?;
    assert_eq!(
        atoms
            .acollided
            .iter()
            .map(|slot| slot.map(f64::to_bits))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|slot| slot.map(f64::to_bits))
            .collect::<Vec<_>>(),
        "{label} acollided"
    );
    compare_list(label, "aof", &atoms.aof, field(values, "aof")?)?;
    compare_list(label, "lax", &atoms.lax, field(values, "lax")?)?;
    compare_list(label, "lay", &atoms.lay, field(values, "lay")?)?;
    let mens = field(values, "mens")?.as_array().ok_or("missing mens")?;
    assert_eq!(actual.mens.len(), mens.len(), "{label} mens length");
    for (index, (player, expected)) in actual.mens.iter().zip(mens).enumerate() {
        let name = |key: &str| format!("mens[{index}].{key}");
        let expected_player = character(expected)?;
        for (key, actual, wanted) in [
            ("stability", player.stability, expected_player.stability),
            (
                "b_leg1",
                pb2_game::atom::id_number(player.b_leg1),
                pb2_game::atom::id_number(expected_player.b_leg1),
            ),
            (
                "b_leg2",
                pb2_game::atom::id_number(player.b_leg2),
                pb2_game::atom::id_number(expected_player.b_leg2),
            ),
            ("hp_legs", player.hp_legs, expected_player.hp_legs),
            (
                "b_body",
                pb2_game::atom::id_number(player.b_body),
                pb2_game::atom::id_number(expected_player.b_body),
            ),
            (
                "b_toe",
                pb2_game::atom::id_number(player.b_toe),
                pb2_game::atom::id_number(expected_player.b_toe),
            ),
            ("hp_body", player.hp_body, expected_player.hp_body),
            (
                "b_head_end",
                pb2_game::atom::id_number(player.b_head_end),
                pb2_game::atom::id_number(expected_player.b_head_end),
            ),
            (
                "b_head_start",
                pb2_game::atom::id_number(player.b_head_start),
                pb2_game::atom::id_number(expected_player.b_head_start),
            ),
            ("hp_head", player.hp_head, expected_player.hp_head),
            (
                "b_arm1",
                pb2_game::atom::id_number(player.b_arm1),
                pb2_game::atom::id_number(expected_player.b_arm1),
            ),
            (
                "b_arm2",
                pb2_game::atom::id_number(player.b_arm2),
                pb2_game::atom::id_number(expected_player.b_arm2),
            ),
            ("hp_arms", player.hp_arms, expected_player.hp_arms),
            ("armored", player.armored, expected_player.armored),
            ("hea", player.hea, expected_player.hea),
        ] {
            let actual = actual.to_bits();
            let wanted = wanted.to_bits();
            assert_eq!(
                actual,
                wanted,
                "{label} {} expected {wanted:016x}, actual {actual:016x}",
                name(key)
            );
        }
        compare_last_gun(label, player.lastshotbygun, expected_player.lastshotbygun);
        assert_eq!(
            player.isplayer,
            expected_player.isplayer,
            "{label} {}",
            name("isplayer")
        );
        assert_eq!(
            player.lastshot,
            expected_player.lastshot,
            "{label} {}",
            name("lastshot")
        );
    }
    let barrels = list(field(values, "barrels")?, |barrel| {
        number(field(barrel, "hea")?)
    })?;
    let actual_barrels: Vec<f64> = actual
        .barrels
        .iter()
        .flatten()
        .map(|barrel| barrel.hea)
        .collect();
    assert_eq!(
        actual_barrels
            .iter()
            .map(|hea| hea.to_bits())
            .collect::<Vec<_>>(),
        barrels.iter().map(|hea| hea.to_bits()).collect::<Vec<_>>(),
        "{label} barrels"
    );
    let vehicles = list(field(values, "vehicles")?, |vehicle| {
        number(field(vehicle, "hea")?)
    })?;
    let actual_vehicles: Vec<f64> = actual.vehicles.iter().map(|vehicle| vehicle.hea).collect();
    assert_eq!(
        actual_vehicles
            .iter()
            .map(|hea| hea.to_bits())
            .collect::<Vec<_>>(),
        vehicles.iter().map(|hea| hea.to_bits()).collect::<Vec<_>>(),
        "{label} vehicles"
    );
    assert_eq!(
        actual.puls,
        list(field(values, "puls")?, projectile)?,
        "{label} puls"
    );
    Ok(())
}

/// Events with recorded outcomes elsewhere, or none at all: sounds and
/// visual effects.
fn is_replayed_boundary(event: &Event) -> bool {
    matches!(
        event,
        Event::PlaySound(..)
            | Event::EffectPlaced(..)
            | Event::Effect(..)
            | Event::RemoveEffect(..)
    )
}

/// What the `hurt`, `hurt_nopain`, `flow_at` and `hurt_my_player` of a
/// hard landing read and the `phys_hit` samples do not record: the
/// globals, chains, atom flags and character properties of the landing's
/// own `hurt` and `hurt_nopain` calls (`landing`), and the settings of the
/// tick's first `hurt_my_player` call. Without them limb breaking stays
/// off, and a broken leg keeps its radius where the original scales it
/// before `phys_hit` sets the atom on the surface with it.
fn load_landing(sample: &Value, state: &mut State, world: &mut World) -> ReplayResult<()> {
    let callees = field(sample, "callees")?;
    let landing = field(callees, "landing")?;
    if !landing.is_null() {
        for (key, target) in [
            ("violence", &mut state.violence),
            ("limb_breaking_allowed", &mut state.limb_breaking_allowed),
            ("casual_mode", &mut state.casual_mode),
            ("strict_mode", &mut state.strict_mode),
            ("hints", &mut state.hints),
            ("mp_app", &mut state.mp_app),
            ("apply_remote_impulses", &mut state.apply_remote_impulses),
            ("pro_bots", &mut state.pro_bots),
        ] {
            *target = flag(field(landing, key)?)?;
        }
        for (key, target) in [
            ("dying_after", &mut state.dying_after),
            ("head_hit", &mut state.head_hit),
            ("arms_hit", &mut state.arms_hit),
            ("legs_hit", &mut state.legs_hit),
            ("owner_base_players", &mut state.owner_base_players),
        ] {
            *target = number(field(landing, key)?)?;
        }
        for (key, target) in [
            ("hurt_x4", &mut state.hurt_x4),
            ("hurt_y4", &mut state.hurt_y4),
            ("hurt_xx2", &mut state.hurt_xx2),
            ("hurt_yy2", &mut state.hurt_yy2),
        ] {
            let value = field(landing, key)?;
            if *value != json!(["undefined"]) {
                *target = number(value)?;
            }
        }
        world.chains.chdef = numbers_of(landing, "chdef")?;
        world.chains.chio = list(field(landing, "chio")?, script_flag)?;
        world.atoms.aio = list(field(landing, "aio")?, script_flag)?;
        world.chains.chtotal = f64::from(u32::try_from(world.chains.chdef.len())?);
        state.atotal = f64::from(u32::try_from(world.atoms.ax.len())?);
        let characters = field(landing, "mens")?.as_array().ok_or("missing mens")?;
        for (player, values) in world.mens.iter_mut().zip(characters) {
            landing_character(player, values)?;
        }
    }
    let feedback = field(callees, "hurt_my_player")?;
    if !feedback.is_null() {
        state.screen_effects = flag(field(feedback, "screen_effects")?)?;
        state.global_regen_speed = number(field(feedback, "global_regen_speed")?)?;
        state.global_regen_delay = number(field(feedback, "global_regen_delay")?)?;
        state.hurt_feedback.psychoblood_mode = number(field(feedback, "psychoblood_mode")?)?;
        state.hurt_feedback.beep_on_death = flag(field(feedback, "BEEP_ON_DEATH")?)?;
        state.hurt_feedback.beep_on_low_health = flag(field(feedback, "BEEP_ON_LOW_HEALTH")?)?;
        state.hurt_feedback.hp_warn_max = number(field(feedback, "hp_warn_max")?)?;
    }
    Ok(())
}

/// A `chio` or `aio` entry: `true`, `false` or a number.
fn script_flag(value: &Value) -> ReplayResult<ScriptValue> {
    if let Some(boolean) = value.as_bool() {
        return Ok(ScriptValue::Boolean(boolean));
    }
    Ok(ScriptValue::Number(number(value)?))
}

/// The properties of a character that `hurt` and `hurt_nopain` read and
/// the `phys_hit` samples do not record.
fn landing_character(player: &mut Player, values: &Value) -> ReplayResult<()> {
    for (key, target) in [
        ("regentim", &mut player.regentim),
        ("last_contact", &mut player.last_contact),
        ("alpha", &mut player.alpha),
        ("voice_quiet_until", &mut player.voice_quiet_until),
        ("side", &mut player.side),
        ("lastshotby", &mut player.lastshotby),
        ("char", &mut player.char),
        ("team", &mut player.team),
        ("ch_leg1_max", &mut player.ch_leg1_max),
        ("ch_leg2_max", &mut player.ch_leg2_max),
        ("ch_leg1_damp", &mut player.ch_leg1_damp),
        ("ch_leg2_damp", &mut player.ch_leg2_damp),
        ("ch_body_ang1", &mut player.ch_body_ang1),
        ("ch_body_ang2", &mut player.ch_body_ang2),
        ("ch_body", &mut player.ch_body),
        ("ch_spine", &mut player.ch_spine),
        ("blood_red", &mut player.blood_red),
        ("blood_green", &mut player.blood_green),
        ("blood_blue", &mut player.blood_blue),
    ] {
        *target = number(field(values, key)?)?;
    }
    player.scale =
        pb2_game::level_variables::VariableValue::Number(number(field(values, "scale")?)?);
    for (key, target) in [
        ("b_brk1", &mut player.b_brk1),
        ("b_brk2", &mut player.b_brk2),
    ] {
        *target = atom_id(field(values, key)?)?;
    }
    for (key, target) in [
        ("notspawned", &mut player.notspawned),
        ("is_ghost", &mut player.is_ghost),
        ("inwater", &mut player.inwater),
        ("dead", &mut player.dead),
        ("dying", &mut player.dying),
        ("brk_legs", &mut player.brk_legs),
        ("brk_arms", &mut player.brk_arms),
        ("brk_body", &mut player.brk_body),
        ("brk_head", &mut player.brk_head),
    ] {
        *target = flag(field(values, key)?)?;
    }
    let lines = field(field(values, "voice")?, "hurt")?
        .as_array()
        .ok_or("missing pain lines")?;
    player.voice_hurt_lines = f64::from(u32::try_from(lines.len())?);
    Ok(())
}

/// A tick whose calls were only partly sampled cannot place a sample in the tick's draw
/// queue, so its samples are skipped unless the tick drew nothing at the random sites of
/// `phys_hit`. A hard landing calls `flow_at`, `hurt` and `hurt_my_player`, whose inputs
/// come from the tick's other samples ([`load_landing`]); its draws are the tick's at
/// their sites. `hurt_my_player`'s screen edges and beeps are display and audio events,
/// counted. A hard hit calls `p_alert`, whose loop over the bots runs up to
/// `playerstotal`; these samples record neither it nor `p_alert`'s loop globals, and the
/// `p_alert` samples of these scenes hold one character, so the loop runs no bot and
/// `playerstotal` keeps its default.
#[test]
fn replay_phys_hit() -> ReplayResult<()> {
    let mut queues: BTreeMap<(String, u64), VecDeque<f64>> = BTreeMap::new();
    let mut count = 0_usize;
    let mut skipped = 0_usize;
    let mut owed_samples = 0_usize;
    let mut owed = BTreeMap::<String, usize>::new();
    let mut rows = samples("phys_hit")?;
    for row in &mut rows {
        let row = &row?;
        let sample: Value = names::readable(serde_json::from_str(row)?)?;
        let label = field(&sample, "label")?.as_str().ok_or("missing label")?;
        let draws = field(&sample, "draws")?;
        let draws_nothing = draws.as_array().is_some_and(Vec::is_empty);
        if !flag(field(&sample, "complete")?)? && !draws_nothing {
            skipped += 1;
            continue;
        }
        let key = (
            field(&sample, "directory")?
                .as_str()
                .ok_or("missing directory")?
                .to_owned(),
            field(&sample, "tick")?.as_u64().ok_or("missing tick")?,
        );
        let recorded_draws = if draws.is_null() {
            VecDeque::new()
        } else {
            list(draws, number)?.into()
        };
        let queue = queues.entry(key).or_insert(recorded_draws);
        let geometry = field(&sample, "world")?;
        let input = field(&sample, "input")?;
        let values = field(input, "globals")?;
        let mut state = State {
            retux: number(field(values, "retux")?)?,
            retuy: number(field(values, "retuy")?)?,
            pres_left: flag(field(values, "pres_left")?)?,
            pres_right: flag(field(values, "pres_right")?)?,
            pres_top: flag(field(values, "pres_top")?)?,
            pres_bottom: flag(field(values, "pres_bottom")?)?,
            pres_ok: flag(field(values, "pres_ok")?)?,
            xx: number(field(values, "xx")?)?,
            yy: number(field(values, "yy")?)?,
            thispulspeed: number(field(values, "thispulspeed")?)?,
            i3: number(field(values, "i3")?)?,
            owner_base_barrels: number(field(values, "owner_base_barrels")?)?,
            owner_base_vehicles: number(field(values, "owner_base_vehicles")?)?,
            owner_base_projectiles: number(field(values, "owner_base_projectiles")?)?,
            global_fall_sensitivity_mult: number(field(values, "global_fall_sensitivity_mult")?)?,
            mp_mode: flag(field(values, "mp_mode")?)?,
            mp_myid: number(field(values, "mp_myid")?)?,
            mp_spectator: flag(field(values, "mp_spectator")?)?,
            game_mode: number(field(values, "game_mode")?)?,
            global_fall_damage_mult: number(field(values, "global_fall_damage_mult")?)?,
            global_fall_damage_mult_limbs: number(field(values, "global_fall_damage_mult_limbs")?)?,
            body_hit: number(field(values, "body_hit")?)?,
            wall_hit: number(field(values, "wall_hit")?)?,
            effcolor: optional_number(field(values, "effcolor")?)?,
            gravity: number(field(values, "gravity")?)?,
            spatial: spatial_index(geometry)?,
            doors: doors(geometry)?,
            doorstotal: number(field(geometry, "doorstotal")?)?,
            draws: std::mem::take(queue),
            ..State::default()
        };
        let mut world = world(values)?;
        load_landing(&sample, &mut state, &mut world)?;
        let arguments = obstacle(label, field(input, "args")?)?;
        let mut events = Events::default();
        let date_now = number(field(&sample, "clock")?)?;
        let result = phys_hit(&mut state, &mut world, &arguments, &mut events, &|| {
            date_now
        });
        *queue = std::mem::take(&mut state.draws);
        result.ok_or_else(|| format!("{label} missing object, geometry or random draw"))?;
        let unreplayed: Vec<&Event> = events
            .0
            .iter()
            .filter(|event| !is_replayed_boundary(event))
            .collect();
        if !unreplayed.is_empty() {
            for event in unreplayed {
                assert!(
                    matches!(
                        event,
                        Event::HurtMyPlayer(..) | Event::HpBeep(..) | Event::LimbDisplay(..)
                    ),
                    "{label} lacks boundary evidence for {event:?}"
                );
                let name = format!("{event:?}");
                let kind = name.split('(').next().unwrap_or_default().to_owned();
                *owed.entry(kind).or_default() += 1;
            }
            owed_samples += 1;
        }
        assert_eq!(
            field(&sample, "returned")?,
            &json!(["undefined"]),
            "{label} return"
        );
        let output = field(&sample, "output")?;
        let values = field(output, "globals")?;
        compare_world(label, &world, values)?;
        compare_number(label, "retux", state.retux, field(values, "retux")?)?;
        compare_number(label, "retuy", state.retuy, field(values, "retuy")?)?;
        compare_flag(
            label,
            "pres_left",
            state.pres_left,
            field(values, "pres_left")?,
        )?;
        compare_flag(
            label,
            "pres_right",
            state.pres_right,
            field(values, "pres_right")?,
        )?;
        compare_flag(
            label,
            "pres_top",
            state.pres_top,
            field(values, "pres_top")?,
        )?;
        compare_flag(
            label,
            "pres_bottom",
            state.pres_bottom,
            field(values, "pres_bottom")?,
        )?;
        compare_flag(label, "pres_ok", state.pres_ok, field(values, "pres_ok")?)?;
        compare_number(label, "xx", state.xx, field(values, "xx")?)?;
        compare_number(label, "yy", state.yy, field(values, "yy")?)?;
        compare_number(
            label,
            "thispulspeed",
            state.thispulspeed,
            field(values, "thispulspeed")?,
        )?;
        compare_number(label, "i3", state.i3, field(values, "i3")?)?;
        compare_number(
            label,
            "owner_base_barrels",
            state.owner_base_barrels,
            field(values, "owner_base_barrels")?,
        )?;
        compare_number(
            label,
            "owner_base_vehicles",
            state.owner_base_vehicles,
            field(values, "owner_base_vehicles")?,
        )?;
        compare_number(
            label,
            "owner_base_projectiles",
            state.owner_base_projectiles,
            field(values, "owner_base_projectiles")?,
        )?;
        compare_number(
            label,
            "global_fall_sensitivity_mult",
            state.global_fall_sensitivity_mult,
            field(values, "global_fall_sensitivity_mult")?,
        )?;
        compare_flag(label, "mp_mode", state.mp_mode, field(values, "mp_mode")?)?;
        compare_number(label, "mp_myid", state.mp_myid, field(values, "mp_myid")?)?;
        compare_flag(
            label,
            "mp_spectator",
            state.mp_spectator,
            field(values, "mp_spectator")?,
        )?;
        compare_number(
            label,
            "game_mode",
            state.game_mode,
            field(values, "game_mode")?,
        )?;
        compare_number(
            label,
            "global_fall_damage_mult",
            state.global_fall_damage_mult,
            field(values, "global_fall_damage_mult")?,
        )?;
        compare_number(
            label,
            "global_fall_damage_mult_limbs",
            state.global_fall_damage_mult_limbs,
            field(values, "global_fall_damage_mult_limbs")?,
        )?;
        compare_number(
            label,
            "body_hit",
            state.body_hit,
            field(values, "body_hit")?,
        )?;
        compare_number(
            label,
            "wall_hit",
            state.wall_hit,
            field(values, "wall_hit")?,
        )?;
        assert_eq!(
            state.effcolor.map(f64::to_bits),
            optional_number(field(values, "effcolor")?)?.map(f64::to_bits),
            "{label} effcolor"
        );
        compare_number(label, "gravity", state.gravity, field(values, "gravity")?)?;
        let recorded = obstacle(label, field(output, "args")?)?;
        assert_eq!(
            format!("{arguments:?}"),
            format!("{recorded:?}"),
            "{label} arguments"
        );
        count += 1;
    }
    rows.finish()?;
    for ((directory, tick), queue) in &queues {
        assert!(
            queue.is_empty(),
            "{directory} tick {tick} left draws {queue:?}"
        );
    }
    assert!(count > 0 || evidence::skipped());
    eprintln!(
        "replay_phys_hit: {count} samples replayed, {skipped} skipped, \
         {owed_samples} of them with hurt_my_player {owed:?}"
    );
    Ok(())
}
