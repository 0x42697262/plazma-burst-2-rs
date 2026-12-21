//! Field coverage for unarmed authored worlds.
extern crate std;

use crate::Level;
use serde_json::Value;
use std::{boxed::Box, error::Error, format};

/// Dry, single-owner player points in game/scripts/frame2.js:7012–7059,7785–7802
/// and `flash/pb2_re34_fla/MainTimeline.as:9551–9566,9909–9918`.
/// The unused link array at frame2.js:4674 and MainTimeline.as:2333,43625
/// has no entries in this build.
pub(crate) fn fixed(
    simulation: &crate::World,
    level: &Level,
    world: &Value,
    loaded: &Value,
) -> Result<(), Box<dyn Error>> {
    let tick = world.get("counter").ok_or("counter")?;
    coverage(level, world)?;
    let owners = world
        .get("active")
        .and_then(Value::as_object)
        .ok_or("active")?;
    for (owner, active) in simulation.active_owners() {
        assert_eq!(
            owners.get(&format!("{owner}")).and_then(Value::as_bool),
            Some(active),
            "tick {tick} active[{owner}]"
        );
    }
    assert_eq!(owners.len(), simulation.active_owners().count());
    let status = simulation.status();
    let (charge, phase) = simulation.blades();
    let (firing, ready, melee_timer) = simulation.strike_state();
    assert_eq!(
        world.pointer("/player/$рoeсl").and_then(Value::as_bool),
        Some(firing),
        "tick {tick} firing"
    );
    let mut damage_source = -16_f64;
    if let Some(elapsed) = status.pain {
        if status.landing_injury {
            damage_source = -15.;
        }
        let origin = f64::from_bits(u64::from_str_radix(
            loaded
                .pointer("/clock/1")
                .and_then(Value::as_str)
                .ok_or("origin")?,
            16,
        )?);
        for (key, value) in [("$pсНoТ", origin + elapsed), ("$НHоАH", 3.)] {
            if key == "$НHоАH" && !status.landing_injury {
                assert!(world.pointer("/player/$НHоАH").is_none());
                continue;
            }
            assert_eq!(
                world
                    .get("player")
                    .and_then(|entry| entry.get(key))
                    .and_then(Value::as_str),
                Some(format!("{:016x}", value.to_bits()).as_str()),
                "tick {tick} {key}"
            );
        }
    } else {
        for key in ["$pсНoТ", "$НHоАH"] {
            assert!(
                world
                    .get("player")
                    .and_then(|entry| entry.get(key))
                    .is_none(),
                "tick {tick} unexpected {key}"
            );
        }
    }

    for (key, actual) in [
        ("pressure", status.pressure),
        ("$llIее", status.regeneration),
        ("$HAрH1", status.legs),
        ("$lMIсo", status.arms),
        ("$ААНММ", status.head),
        ("$оAAOО", status.pause),
        ("$сcoМH", phase),
        ("$сОНТH", melee_timer),
        ("$HрATo", ready),
        ("$1оеМp", charge),
        ("$0IHMT", status.previous_health),
        ("hea", status.health),
        ("$1МI0р", damage_source),
        ("$eoОpА", simulation.stability()),
    ] {
        let expected = world
            .get("player")
            .and_then(|player| player.get(key))
            .and_then(Value::as_str)
            .ok_or("status")?;
        if u64::from_str_radix(expected, 16)? != actual.to_bits() {
            return Err(format!(
                "tick {tick} player.{key} expected {expected} actual {:016x}",
                actual.to_bits()
            )
            .into());
        }
    }
    assert_eq!(
        world.pointer("/player/$eHоАeе").and_then(Value::as_bool),
        Some(status.unseen),
        "tick {tick} notseen"
    );
    assert_eq!(
        world.pointer("/player/$ОeНIpo").and_then(Value::as_bool),
        Some(simulation.limp()),
        "tick {tick} limp"
    );
    if let Some(shift) = world.get("shift") {
        let (active, latch, energy) = simulation.shift_state();
        assert_eq!(shift["active"], u8::from(active), "tick {tick} shift");
        assert_eq!(shift["ability"], 1);
        assert_eq!(shift["latch"], latch);
        assert_eq!(
            shift["energy"].as_f64().map(f64::to_bits),
            Some(energy.to_bits()),
            "tick {tick} energy"
        );
    }
    identifiers(level, world)?;
    let atoms = simulation.atoms();
    let player = world
        .get("player")
        .and_then(Value::as_object)
        .ok_or("player")?;
    for key in ["rand", "rand2", "rand3"] {
        assert_eq!(
            player.get(key),
            loaded.get("player").and_then(|fields| fields.get(key)),
            "tick {tick} {key}"
        );
    }
    let links = simulation.links();
    let points = world.get("atoms").ok_or("atoms")?;
    let joints = world.get("constraints").ok_or("constraints")?;
    let count = atoms.live.len();
    let total = links.live.len();
    for (source, key, values) in [
        (points, "arad", atoms.radius.as_slice()),
        (points, "amat", &atoms.material.map(f64::from)),
        (joints, "chP", &links.parent.map(u8::from).map(f64::from)),
        (joints, "chC", &links.child.map(u8::from).map(f64::from)),
        (joints, "chtypa", &links.kind.map(u8::from).map(f64::from)),
        (joints, "chdef", &links.rest),
        (joints, "chdamp", &links.damping),
    ] {
        let rows = source.get(key).and_then(Value::as_array).ok_or("slots")?;
        assert_eq!(rows.len(), values.len());
        for (slot, (row, value)) in rows.iter().zip(values).enumerate() {
            let expected = row.as_str().ok_or("slot word")?;
            if u64::from_str_radix(expected, 16)? != value.to_bits() {
                return Err(format!(
                    "tick {tick} {key}[{slot}] expected {expected} actual {:016x}",
                    value.to_bits()
                )
                .into());
            }
        }
    }
    for (source, key, length, value) in [
        (points, "around", count, Value::Bool(false)),
        (points, "ainwater", count, Value::Bool(false)),
        (
            points,
            "ainwater_shape",
            count,
            Value::from("bff0000000000000"),
        ),
        (points, "atim", count, Value::from("0000000000000000")),
        (points, "ablood", count, Value::from("0000000000000000")),
        (points, "aof", count, Value::from("0000000000000000")),
        (joints, "chtsilp", total, Value::from("absent")),
    ] {
        let rows = source.get(key).and_then(Value::as_array).ok_or("slots")?;
        assert_eq!(rows.len(), length);
        for (slot, row) in rows.iter().enumerate() {
            assert_eq!(*row, value, "tick {tick} {key}[{slot}]");
        }
    }
    assert_eq!(points.get("aio"), Some(&serde_json::to_value(atoms.live)?));
    assert_eq!(joints.get("chio"), Some(&serde_json::to_value(links.live)?));
    assert_eq!(
        world.get("vehicles").and_then(Value::as_u64),
        Some(u64::try_from(level.ledges().count())?)
    );
    crate::level::tests::compare_ledges(level, world)?;
    Ok(())
}

/// HTML5 buckets are sampled before prediction in game/scripts/frame2.js:6909–6918,25123–25135.
/// The Flash pass in `flash/pb2_re34_fla/MainTimeline.as:23038–23088` has no buckets.
pub(crate) fn cells(motion: &crate::World, world: &Value) -> Result<(), Box<dyn Error>> {
    let points = motion.atoms().cells;
    let cells = world
        .get("atomCells")
        .and_then(Value::as_array)
        .ok_or("cells")?;
    assert_eq!(cells.len(), points.len());
    for (slot, (actual, cell)) in points.iter().zip(cells).enumerate() {
        let expected = cell.as_str().ok_or("cell")?;
        if actual.to_bits() != u64::from_str_radix(expected, 16)? {
            return Err(format!(
                "tick {} atomCells[{slot}] expected {expected} actual {:016x}",
                world.get("counter").ok_or("counter")?,
                actual.to_bits()
            )
            .into());
        }
    }
    Ok(())
}

pub(crate) fn contacts(
    motion: &crate::World,
    world: &Value,
    active: bool,
) -> Result<(), Box<dyn Error>> {
    let rows = world
        .pointer("/atoms/acollided")
        .and_then(Value::as_array)
        .ok_or("contacts")?;
    let states = motion.contact_states();
    assert_eq!(rows.len(), states.len());
    for (slot, (row, state)) in rows.iter().zip(states).enumerate() {
        let mut actual = format!("{:016x}", f64::from(state).to_bits());
        if !active {
            actual = "absent".into();
        }
        assert_eq!(
            row.as_str(),
            Some(actual.as_str()),
            "tick {:?} acollided[{slot}]",
            world.get("counter")
        );
    }
    Ok(())
}

pub(crate) fn grid(level: &Level) -> Result<Value, Box<dyn Error>> {
    use std::vec::Vec;
    let (left, top) = level.grid().origin();
    let (side, columns, rows) = level.grid().dimensions();
    let mut cells = Vec::new();
    for column in 0..columns {
        let mut entries = Vec::new();
        for row in 0..rows {
            let horizontal = left + f64::from(column) * f64::from(side);
            let vertical = top + f64::from(row) * f64::from(side);
            entries.push(
                level
                    .candidates(horizontal, vertical)
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>(),
            );
        }
        cells.push(entries);
    }
    Ok(
        serde_json::json!({"origin":[format!("{left}").parse::<i32>()?,format!("{top}").parse::<i32>()?],"size":side,"cells":cells}),
    )
}

const OUT_OF_SCOPE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/frozen-field-exclusions.list"
));

fn coverage(level: &Level, world: &Value) -> Result<(), Box<dyn Error>> {
    use std::collections::BTreeSet;
    const PLAYER: [&str; 38] = [
        "pressure",
        "$рoeсl",
        "$HрATo",
        "$ОeНIpo",
        "$0IHMT",
        "hea",
        "$НHоАH",
        "$pсНoТ",
        "$1МI0р",
        "$1оеМp",
        "$eoОpА",
        "$HAрH1",
        "$eHоАeе",
        "$lMIсo",
        "$llIее",
        "$ААНММ",
        "$оAAOО",
        "$сcoМH",
        "$сОНТH",
        "x",
        "y",
        "tox",
        "toy",
        "sit",
        "waiting",
        "$AМIМ1",
        "$TНесe",
        "stand",
        "$еМIMО",
        "$сlОI0",
        "$AА11с",
        "$ееоАН",
        "$pМсМе",
        "tarx",
        "tary",
        "rand",
        "rand2",
        "rand3",
    ];
    const LEDGE: [&str; 17] = [
        "x",
        "y",
        "$ееоАН",
        "$оeoТе",
        "$МАMНMМ",
        "io",
        "$peрНo",
        "$MeсНе",
        "$eрlсe",
        "$OOHAТ",
        "$рeО0pA",
        "$АoОcIT",
        "$TОpHер",
        "$TAесс",
        "$Ae0lTр",
        "hea",
        "hmax",
    ];
    let player = world
        .get("player")
        .and_then(Value::as_object)
        .ok_or("player")?;
    let mut missing = BTreeSet::new();

    let fixed = fixed_values(level.spawn());
    for key in player.keys().filter(|key| {
        !PLAYER.contains(&key.as_str())
            && !POINT_NAMES.contains(&key.as_str())
            && !LINK_NAMES.contains(&key.as_str())
            && !fixed.iter().any(|(name, _)| name == key)
            && !DEFAULTS
                .iter()
                .any(|(keys, _)| keys.contains(&key.as_str()))
    }) {
        missing.insert(format!("player.{key}"));
    }
    for ledge in world
        .get("ledges")
        .and_then(Value::as_array)
        .ok_or("ledges")?
    {
        for key in ledge
            .as_object()
            .ok_or("ledge")?
            .keys()
            .filter(|key| !LEDGE.contains(&key.as_str()))
        {
            missing.insert(format!("ledges[].{key}"));
        }
    }
    let expected: BTreeSet<_> = OUT_OF_SCOPE.lines().collect();
    let actual: BTreeSet<_> = missing.iter().map(std::string::String::as_str).collect();
    assert_eq!(actual, expected, "out-of-scope fields changed");
    Ok(())
}

#[test]
fn lists_out_of_scope_fields() {
    std::println!("Out-of-scope fields\n{OUT_OF_SCOPE}");
    assert!(!OUT_OF_SCOPE.is_empty());
}

/// Original slot references from game/scripts/frame2.js:7785–7802 and
/// `flash/pb2_re34_fla/MainTimeline.as:9909–9918`.
const POINT_NAMES: [&str; 8] = [
    "$MОеМ1",
    "$НТсМТ",
    "$р1eНM",
    "$оОlТМ",
    "$1O1lM",
    "$рсOОА",
    "$pМHHo",
    "$e1IOМ",
];
/// Original link references from game/scripts/frame2.js:7804–7834 and
/// `flash/pb2_re34_fla/MainTimeline.as:9919–9938`.
const LINK_NAMES: [&str; 20] = [
    "$оМНеI",
    "$lТОАM",
    "$рeOоо",
    "$AТеОо",
    "$о1еlО",
    "$ооОcI",
    "$сН0АА",
    "$Ooс01",
    "$1HоAA",
    "$leOе0",
    "$TIеce",
    "$Т0pTp",
    "$НА1eО",
    "$Н10op",
    "$HeTсM",
    "$TAHII",
    "$сMepо",
    "$MсoTO",
    "$1I0el",
    "$ToрlI",
];

/// The loader accepts only one fixed set of authored player attributes.
/// game/scripts/frame2.js:12253–12315,7797–7799 and
/// `flash/pb2_re34_fla/MainTimeline.as:13586–13628,9915–9916`.
/// HTML5 points the second break reference at the toe. Flash uses the torso.
fn fixed_values(spawn: crate::Spawn) -> [(&'static str, f64); 10] {
    use crate::skeleton::Point;
    [
        ("$Тссес", spawn.horizontal),
        ("$I0IНA", spawn.vertical),
        ("$Mo1OА", f64::from(u8::from(Point::Torso))),
        ("$AМеTo", f64::from(u8::from(Point::Toe))),
        ("team", 0.),
        ("botaction", 0.),
        ("armored", 0.),
        ("$1МOОM", -1.),
        ("$HНрНТ", -1.),
        ("hmax", 100.),
    ]
}

fn identifiers(level: &Level, world: &Value) -> Result<(), Box<dyn Error>> {
    let player = world.get("player").ok_or("player")?;
    for (names, scalar) in DEFAULTS {
        for name in *names {
            let observed = player
                .get(name)
                .ok_or_else(|| format!("missing player.{name}"))?;
            let expected = match scalar {
                Scalar::Flag(value) => Value::Bool(*value),
                Scalar::Number(value) => Value::String(format!("{:016x}", value.to_bits())),
            };
            if *observed != expected {
                return Err(format!(
                    "tick {} player.{name} expected {observed} actual {expected}",
                    world.get("counter").ok_or("counter")?
                )
                .into());
            }
        }
    }
    let points = POINT_NAMES
        .into_iter()
        .zip(0_u8..)
        .map(|(name, index)| (name, f64::from(index)));
    let links = LINK_NAMES
        .into_iter()
        .zip(0_u8..)
        .map(|(name, index)| (name, f64::from(index)));
    for (key, value) in points.chain(links).chain(fixed_values(level.spawn())) {
        let expected = player
            .get(key)
            .and_then(Value::as_str)
            .ok_or_else(|| format!("missing player.{key}"))?;
        if u64::from_str_radix(expected, 16)? != value.to_bits() {
            return Err(format!(
                "tick {} player.{key} expected {expected} actual {:016x}",
                world.get("counter").ok_or("counter")?,
                value.to_bits()
            )
            .into());
        }
    }
    Ok(())
}

enum Scalar {
    Flag(bool),
    Number(f64),
}

/// Single-player defaults and intact model parts. game/scripts/frame2.js:7295–7314,
/// 7533–7557,7594–7618,7652–7653,7691–7719,7744–7783,7841–7879,12408–12432 and
/// `flash/pb2_re34_fla/MainTimeline.as:9758–9908,9941–9967,13707–13731`.
/// The local player and empty slots follow game/scripts/frame2.js:7471–7481,
/// 12335–12445,24134–24155 and game/scripts/libs/flash.js:213–214,251.
/// See `flash/pb2_re34_fla/MainTimeline.as:13737–13744,22343` for player
/// flags. The HTML5 accessor and backing property have no Flash equivalent.
/// Last damage source sentinel at frame2.js:4793,7620 replaces the
/// string used at MainTimeline.as:9838.
const DEFAULTS: &[(&[&str], Scalar)] = &[
    (&["$HМ0М1"], Scalar::Flag(true)),
    (&["$lОеMlp", "$АеlОА"], Scalar::Flag(false)),
    (
        &[
            "slot0", "slot1", "slot2", "slot3", "slot4", "slot5", "slot6", "slot7", "slot8",
            "slot9", "_slot0", "_slot1", "_slot2", "_slot3", "_slot4", "_slot5", "_slot6",
            "_slot7", "_slot8", "_slot9",
        ],
        Scalar::Number(-1.0),
    ),
    (
        &[
            "$AIpAe",
            "$MТН0с",
            "$lTITl",
            "$loАoM",
            "$pо1НО",
            "$ААpес",
            "$ААpоTе",
            "$еТеAO",
            "$еТр1O",
            "$оeoТе",
            "$оlсTН",
            "$рAТTе",
            "$сllсl",
            "$соТМАc",
        ],
        Scalar::Flag(false),
    ),
    (
        &[
            "$MeсНе",
            "$MсАOl",
            "$OleMН",
            "$TОOе0",
            "$cAНТО",
            "$coоHр",
            "$eрoOlO",
            "$ooAOе",
            "$АTТМc",
            "$ОрОAA",
            "$Т10е1",
            "$ТcОeН",
            "$ТoHрM",
            "$оМcHM",
            "$оНeMТ",
            "$оОТеl",
            "$рoААA",
            "$рМMоО",
            "$сМelе1",
            "$сНoIА",
            "antigravity",
            "$lOeНc",
            "$AААH1",
            "$сТlAМ",
            "$ТIpec",
            "$НOоМO",
            "$ОIMОo",
            "$cHАoс",
            "$Hlppе",
            "$Аc01о",
            "$ТрH0c",
            "$ОАOрр",
            "$A0АоА",
            "$THMcM",
            "char",
            "deaths",
            "kills",
            "ping",
            "randtim",
            "respawns",
        ],
        Scalar::Number(0.0),
    ),
    (
        &["$AolОо", "$ОMррe", "$ОOсоH", "curwea", "hunt"],
        Scalar::Number(-1.0),
    ),
    (&["$cpOoe"], Scalar::Number(0.666)),
    (&["$oIМАp"], Scalar::Number(200.0)),
    (&["$AOсоМ", "$ОАpМО", "io"], Scalar::Flag(true)),
    (
        &["$Alр10", "$MAНIp", "$рOpMe", "scale"],
        Scalar::Number(1.0),
    ),
    (&["$AI0cАp"], Scalar::Number(-3.0)),
    (&["$НТcep"], Scalar::Number(60.0)),
];
