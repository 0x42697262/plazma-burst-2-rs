//! Read the static portion of an authored map boundary.
extern crate std;

use crate::Level;
use serde::Deserialize;
use std::{env, format, fs, path::PathBuf, string::String, vec::Vec};

const MAPS: [&str; 6] = ["floor", "corridor", "wall", "ceiling", "edge", "corner"];
const SCHEMA: u8 = 2;
const RADIX: u32 = 16;
pub(crate) const SAMPLE: &str = r#"<box x="-800" y="0" w="1600" h="160" m="1" />
<player x="0" y="-240" tox="0" toy="0" hea="100" hmax="100" team="0" botaction="0" side="1" incar="-1" char="0" ondeath="-1" />"#;

#[test]
fn rejects_unsupported_elements_and_invalid_coordinates() {
    assert!(Level::load(SAMPLE).is_some());
    for invalid in [
        SAMPLE.replace("box", "door"),
        SAMPLE.replace("1600", "NaN"),
        SAMPLE.replace("1600", "0"),
        SAMPLE.replace("player", "enemy"),
        SAMPLE.repeat(2),
    ] {
        assert!(Level::load(&invalid).is_none());
    }
}

#[derive(Deserialize)]
struct Trace {
    schema: u8,
    start: Start,
}
#[derive(Deserialize)]
struct Start {
    loaded: serde_json::Value,
    world: World,
}
#[derive(Deserialize)]
struct World {
    grid: Grid,
    player: Player,
}
#[derive(Deserialize)]
struct Player {
    #[serde(rename = "$Тссес")]
    horizontal: String,
    #[serde(rename = "$I0IНA")]
    vertical: String,
}
#[derive(Deserialize)]
struct Grid {
    origin: (f64, f64),
    size: i32,
    cells: Vec<Vec<Vec<usize>>>,
}

#[test]
#[ignore = "requires local schema 2 recordings and authored maps"]
fn authored_grid() -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    let captures = PathBuf::from(env::var("PB2_CAPTURE")?);
    let maps = PathBuf::from(env::var("PB2_MAPS")?);
    for name in MAPS {
        let source = fs::read_to_string(maps.join(format!("{name}.xml")))?;
        let level = Level::load(&source).ok_or("invalid authored map")?;
        let bytes = fs::read(captures.join(name).join("entry.pb2trace"))?;
        let trace: Trace = serde_json::from_slice(&bytes)?;
        assert_eq!(trace.schema, SCHEMA, "expected authored trace schema 2");
        let world = trace.start.world;
        let spawn = level.spawn();
        compare_slots(spawn, &trace.start.loaded)?;
        compare_ledges(&level, &trace.start.loaded)?;
        assert_eq!(
            spawn.horizontal.to_bits(),
            u64::from_str_radix(&world.player.horizontal, RADIX)?,
            "{name}"
        );
        assert_eq!(
            spawn.vertical.to_bits(),
            u64::from_str_radix(&world.player.vertical, RADIX)?,
            "{name}"
        );
        let (left, top) = level.grid().origin();
        let (side, columns, rows) = level.grid().dimensions();
        assert_eq!(left.to_bits(), world.grid.origin.0.to_bits(), "{name}");
        assert_eq!(top.to_bits(), world.grid.origin.1.to_bits(), "{name}");
        assert_eq!(side, world.grid.size, "{name}");
        assert_eq!(usize::try_from(columns)?, world.grid.cells.len());
        for (column, cells) in (0..columns).zip(world.grid.cells) {
            assert_eq!(usize::try_from(rows)?, cells.len());
            for (row, expected) in (0..rows).zip(cells) {
                let horizontal = left + f64::from(column) * f64::from(side);
                let vertical = top + f64::from(row) * f64::from(side);
                let actual: Vec<_> = level
                    .candidates(horizontal, vertical)
                    .map(|(index, _)| index)
                    .collect();
                assert_eq!(actual, expected, "{name} column {column} row {row}");
            }
        }
    }
    Ok(())
}

pub(crate) fn compare_slots(
    spawn: crate::Spawn,
    loaded: &serde_json::Value,
) -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    let atoms = spawn.atoms();
    let constraints = crate::Constraints::default();
    assert_eq!(
        loaded.get("counter").and_then(serde_json::Value::as_u64),
        Some(0)
    );
    let points = loaded.get("atoms").ok_or("missing atom arrays")?;
    let links = loaded.get("constraints").ok_or("missing constraints")?;
    for (source, key, actual) in [
        (points, "ax", atoms.horizontal.as_slice()),
        (points, "ay", &atoms.vertical),
        (points, "lax", &atoms.previous_horizontal),
        (points, "lay", &atoms.previous_vertical),
        (points, "atox", &atoms.speed_horizontal),
        (points, "atoy", &atoms.speed_vertical),
        (points, "arad", &atoms.radius),
        (points, "amat", &atoms.material.map(f64::from)),
        (loaded, "atomCells", &atoms.cells),
        (
            links,
            "chP",
            &constraints.parent.map(u8::from).map(f64::from),
        ),
        (
            links,
            "chC",
            &constraints.child.map(u8::from).map(f64::from),
        ),
        (
            links,
            "chtypa",
            &constraints.kind.map(u8::from).map(f64::from),
        ),
        (links, "chdef", &constraints.rest),
        (links, "chdamp", &constraints.damping),
    ] {
        let expected = source
            .get(key)
            .and_then(serde_json::Value::as_array)
            .ok_or("missing slots")?;
        assert_eq!(expected.len(), actual.len(), "{key}");
        for (slot, (bits, value)) in expected.iter().zip(actual).enumerate() {
            let observed = u64::from_str_radix(bits.as_str().ok_or("missing bits")?, RADIX)?;
            assert_eq!(observed, value.to_bits(), "tick 0 {key} slot {slot}");
        }
    }
    assert_eq!(points.get("aio"), Some(&serde_json::to_value(atoms.live)?));
    assert_eq!(
        links.get("chio"),
        Some(&serde_json::to_value(constraints.live)?)
    );
    Ok(())
}

/// Type-six owner records in game/scripts/frame2.js:15158–15181,15456–15468
/// and `flash/pb2_re34_fla/MainTimeline.as:15685–15699,15886–15897`.
pub(crate) fn compare_ledges(
    level: &Level,
    loaded: &serde_json::Value,
) -> Result<(), std::boxed::Box<dyn std::error::Error>> {
    let expected = loaded
        .get("ledges")
        .and_then(serde_json::Value::as_array)
        .ok_or("missing ledges")?;
    assert_eq!(level.ledges().count(), expected.len());
    for (index, (ledge, row)) in level.ledges().zip(expected).enumerate() {
        for (key, flag) in [
            ("$оeoТе", false),
            ("$МАMНMМ", false),
            ("io", true),
            ("$peрНo", true),
        ] {
            assert_eq!(
                row.get(key).and_then(serde_json::Value::as_bool),
                Some(flag),
                "ledge {index} {key}"
            );
        }
        for (key, value) in [
            ("$MeсНе", f64::from(u32::try_from(index)?)),
            ("$eрlсe", 6.),
            ("$OOHAТ", -1.),
            ("$рeО0pA", -1.),
            ("$АoОcIT", -1.),
            ("$TОpHер", -1.),
            ("$TAесс", -1.),
            ("$Ae0lTр", 0.),
            ("hea", 70.),
            ("hmax", 70.),
            ("x", ledge.horizontal),
            ("y", ledge.vertical),
            ("$ееоАН", f64::from(ledge.side)),
        ] {
            let bits = row
                .get(key)
                .and_then(serde_json::Value::as_str)
                .ok_or("missing ledge field")?;
            assert_eq!(
                value.to_bits(),
                u64::from_str_radix(bits, RADIX)?,
                "tick {:?} ledge {index} {key}",
                loaded.get("counter")
            );
        }
    }
    Ok(())
}

#[test]
fn rejects_second_spawn_and_unsupported_wall_material() {
    let duplicate = SAMPLE.repeat(2).replace("/><", "/>\n<");
    assert!(Level::load(&duplicate).is_none());
    assert!(Level::load(&SAMPLE.replace("m=\"1\"", "m=\"2\"")).is_none());
}

#[test]
fn ledge_probes_cover_both_clearance_intervals() -> Result<(), &'static str> {
    const WALL: crate::Rectangle = crate::Rectangle {
        left: 100.,
        top: 100.,
        width: 100.,
        height: 100.,
    };
    let mut level = Level::load(SAMPLE).ok_or("floor")?;
    for (left, top, clear) in [
        (85., 69., false),
        (85., 68., true),
        (85., 175., false),
        (85., 176., true),
        (105., 49., false),
        (105., 48., true),
        (105., 95., false),
        (105., 96., true),
    ] {
        let obstacle = crate::Rectangle {
            left,
            top,
            width: 1.,
            height: 1.,
        };
        level.walls.clear();
        level.walls.extend([WALL, obstacle]);
        let present = level.ledges().any(|ledge| {
            ledge.horizontal.to_bits() == WALL.left.to_bits()
                && ledge.vertical.to_bits() == WALL.top.to_bits()
        });
        assert_eq!(present, clear, "probe {left} {top}");
    }
    Ok(())
}

#[test]
fn zero_width_in_a_larger_map_is_invalid() {
    let source = format!("<box x=\"20\" y=\"0\" w=\"0\" h=\"30\" m=\"1\" />\n{SAMPLE}");
    assert!(Level::load(&source).is_none());
}

#[test]
fn zero_height_in_a_larger_map_is_invalid() {
    let source = format!("<box x=\"20\" y=\"0\" w=\"30\" h=\"0\" m=\"1\" />\n{SAMPLE}");
    assert!(Level::load(&source).is_none());
}

#[test]
fn positive_first_corner_has_additive_extent() -> Result<(), &'static str> {
    let level = Level::load(
        &SAMPLE
            .replace("-800", "800")
            .replace("y=\"0\" w=", "y=\"400\" w="),
    )
    .ok_or("map")?;
    let expected = crate::WallGrid::new(
        crate::Rectangle {
            left: 800.,
            top: 400.,
            width: 1600.,
            height: 160.,
        },
        1,
    )
    .ok_or("grid")?;
    assert_eq!(level.grid().dimensions(), expected.dimensions());
    Ok(())
}
