//! Read the frozen schema two matrix without filesystem access.
extern crate std;

use crate::level::fall::compare;
use flate2::read::ZlibDecoder;
use serde_json::Value;
use std::{boxed::Box, error::Error, format, io::Read, vec::Vec};

type ResultOf<Output> = Result<Output, Box<dyn Error>>;
const MAGIC: &[u8] = b"PB2B02";
const WORD: u8 = 0xff;
const MAX_RECORD: u64 = 8 * 1024 * 1024;

fn block<'data>(bytes: &mut &'data [u8]) -> ResultOf<&'data [u8]> {
    let size = bytes.split_off(..4).ok_or("missing block size")?;
    let length = usize::try_from(u32::from_be_bytes(size.try_into()?))?;
    bytes
        .split_off(..length)
        .ok_or_else(|| "incomplete block".into())
}

fn decode(mut bytes: &[u8]) -> ResultOf<Value> {
    let mut json = Vec::with_capacity(bytes.len());
    while let Some(offset) = bytes.iter().position(|byte| *byte == WORD) {
        json.extend_from_slice(bytes.split_off(..offset).ok_or("text")?);
        bytes.split_off_first().ok_or("marker")?;
        let bits = bytes.split_off(..8).ok_or("short binary64")?;
        json.extend_from_slice(
            format!("\"{:016x}\"", u64::from_be_bytes(bits.try_into()?)).as_bytes(),
        );
    }
    json.extend_from_slice(bytes);
    Ok(serde_json::from_slice(&json)?)
}

fn unpack(bytes: &[u8], scene: &str, map: &str, rate: u64, lite: bool) -> ResultOf<Value> {
    let mut data = Vec::new();
    let mut decoder = ZlibDecoder::new(bytes);
    decoder.by_ref().take(MAX_RECORD).read_to_end(&mut data)?;
    assert_eq!(decoder.total_in(), u64::try_from(bytes.len())?);
    let mut record = data.as_slice();
    let source = core::str::from_utf8(block(&mut record)?)?;
    assert_eq!(source, map, "map changed since capture");
    let mut input = decode(block(&mut record)?)?;
    let mut trace = decode(block(&mut record)?)?;
    assert!(record.is_empty());
    assert_eq!(trace.get("scene").and_then(Value::as_str), Some(scene));
    assert_eq!(
        trace.get("build").and_then(Value::as_str),
        Some("v1769098419")
    );
    assert_eq!(
        trace.get("browser").and_then(Value::as_str),
        Some("156.0.8078.4")
    );
    assert_eq!(
        trace.pointer("/initial/rate").and_then(Value::as_u64),
        Some(rate)
    );
    assert_eq!(
        trace.pointer("/initial/lite").and_then(Value::as_bool),
        Some(lite)
    );
    let start = trace
        .get_mut("start")
        .and_then(Value::as_object_mut)
        .ok_or("start")?;
    for key in ["firstInput", "startup"] {
        assert!(
            start
                .insert(
                    key.into(),
                    input.get_mut(key).ok_or("startup input")?.take()
                )
                .is_none()
        );
    }
    let inputs = input
        .get_mut("inputs")
        .and_then(Value::as_array_mut)
        .ok_or("inputs")?;
    assert_eq!(
        trace.get("count").and_then(Value::as_u64),
        Some(u64::try_from(inputs.len())?)
    );
    let ticks = trace
        .get_mut("ticks")
        .and_then(Value::as_array_mut)
        .ok_or("ticks")?;
    assert_eq!(ticks.len(), inputs.len());
    for (tick, controls) in ticks.iter_mut().zip(inputs) {
        assert!(
            tick.as_object_mut()
                .ok_or("tick")?
                .insert("input".into(), controls.take())
                .is_none()
        );
    }
    Ok(trace)
}

fn replay(bytes: &[u8], scene: &str, source: &str, rate: u64, lite: bool) -> ResultOf<()> {
    let mut trace = unpack(bytes, scene, source, rate, lite)?;
    compare(&trace, source)?;
    if scene == "floor-entry" {
        crate::level::fall::reject_changed_bit(&mut trace, source)?;
    }
    Ok(())
}

fn settings(bytes: &[u8], scene: &str, map: &str) -> ResultOf<()> {
    let mut records = bytes.strip_prefix(MAGIC).ok_or("unsupported archive")?;
    for (rate, hertz) in [(1, 20), (2, 30), (3, 60)] {
        for lite in [false, true] {
            replay(block(&mut records)?, scene, map, rate, lite)
                .map_err(|error| format!("{scene} {hertz} Hz lite={lite} {error}"))?;
        }
    }
    assert!(records.is_empty());
    Ok(())
}

macro_rules! scene {
    ($name:ident, $map:literal, $file:literal) => {
        #[test]
        fn $name() -> ResultOf<()> {
            settings(
                include_bytes!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/tests/fixtures/whole/",
                    $file,
                    ".pb2"
                )),
                $file,
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../maps/test/",
                    $map,
                    ".xml"
                )),
            )
        }
    };
}

scene!(floor, "floor", "floor-entry");
scene!(walk, "corridor", "corridor-walk");
scene!(jump, "corridor", "corridor-jump");
scene!(crouch, "corridor", "corridor-crouch");
scene!(wall, "wall", "wall-wall");
scene!(ceiling, "ceiling", "ceiling-jump");
scene!(edge, "edge", "edge-walk");
scene!(corner, "corner", "corner-walk");
scene!(rebound, "rebound", "rebound-jump");
scene!(deep, "deep", "deep-entry");
scene!(tie, "tie", "tie-entry");
scene!(lip, "lip", "lip-entry");
scene!(pointer, "pointer", "pointer-entry");
scene!(pinch, "pinch", "pinch-entry");
scene!(squeeze, "squeeze", "squeeze-entry");
scene!(strike, "strike", "strike-entry");
scene!(headhit, "headhit", "headhit-entry");
scene!(overlap, "overlap", "overlap-entry");
scene!(shelves, "shelves", "shelves-entry");
scene!(stagger, "stagger", "stagger-entry");

#[test]
fn rejects_unknown_archive_and_incomplete_records() {
    assert!(settings(b"PB2B01", "", "").is_err());
    assert!(settings(MAGIC, "", "").is_err());
    assert!(block(&mut &[0, 0, 0, 2, 1][..]).is_err());
    assert!(decode(&[WORD, 0]).is_err());
}

#[cfg(not(target_family = "wasm"))]
#[test]
#[ignore = "explicit release benchmark with an idle host"]
fn benchmark_world_ticks() -> ResultOf<()> {
    use criterion::{Criterion, Throughput};
    use std::{hint::black_box, time::Duration};
    let mut criterion = Criterion::default()
        .sample_size(20)
        .warm_up_time(Duration::from_millis(350))
        .measurement_time(Duration::from_secs(1));
    let mut group = criterion.benchmark_group("world");
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files =
        std::fs::read_dir(root.join("tests/fixtures/whole"))?.collect::<Result<Vec<_>, _>>()?;
    files.sort_by_key(std::fs::DirEntry::file_name);
    for file in files {
        let path = file.path();
        let name = path
            .file_stem()
            .and_then(std::ffi::OsStr::to_str)
            .ok_or("file")?;
        let (map, _) = name.split_once('-').ok_or("scene")?;
        let source =
            std::fs::read_to_string(root.join("../../maps/test").join(format!("{map}.xml")))?;
        let bytes = std::fs::read(path.as_path())?;
        let mut records = bytes.strip_prefix(MAGIC).ok_or("magic")?;
        let mut runs = Vec::new();
        let mut total = 0;
        for rate in 1..=3 {
            for lite in [false, true] {
                let trace = unpack(block(&mut records)?, name, &source, rate, lite)?;
                let mut initial = None;
                let mut inputs = Vec::new();
                crate::level::fall::observe(&trace, &source, |world, dispatch| {
                    initial.get_or_insert_with(|| world.clone());
                    inputs.push(dispatch.clone());
                })?;
                total += inputs.len();
                runs.push((initial.ok_or("empty")?, inputs));
            }
        }
        group.throughput(Throughput::Elements(u64::try_from(total)?));
        group.bench_function(name, |bencher| {
            bencher.iter(|| {
                for (initial, inputs) in &runs {
                    let mut world = initial.clone();
                    for input in inputs {
                        assert!(black_box(input).apply(&mut world).is_ok());
                    }
                    black_box(world);
                }
            });
        });
    }
    group.finish();
    Ok(())
}
scene!(aliases, "aliases", "aliases-aliases");
scene!(limp, "limp", "limp-limp");
scene!(slow, "slow", "slow-slow");
scene!(kinetic, "kinetic", "kinetic-kinetic");
scene!(tap, "tap", "tap-tap");
scene!(clock, "clock", "clock-clock");
scene!(blade, "blade", "blade-blade");

#[test]
fn rejects_missing_world_evidence_at_the_first_dispatch() -> ResultOf<()> {
    const MAP: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../maps/test/floor.xml"
    ));
    const ARCHIVE: &[u8] = include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/whole/floor-entry.pb2"
    ));
    let mut records = ARCHIVE.strip_prefix(MAGIC).ok_or("header")?;
    let mut trace = unpack(block(&mut records)?, "floor-entry", MAP, 1, false)?;
    for (field, message) in [
        ("atomCells", "cells"),
        ("atoms/acollided", "contacts"),
        ("ledges", "ledges"),
        ("player/slot0", "player.slot0"),
    ] {
        let path = format!("/ticks/0/expected/world/{field}");
        let original = trace.pointer_mut(&path).ok_or("fixture field")?.take();
        let error = compare(&trace, MAP).err().ok_or("missing field accepted")?;
        assert!(format!("{error}").contains(message), "{field} {error}");
        *trace.pointer_mut(&path).ok_or("fixture field")? = original;
    }
    crate::level::fall::reject_changed_bit(&mut trace, MAP)?;
    assert!(compare(&trace, MAP).is_err());
    Ok(())
}

/// Keep the earlier unrestricted startup schedule as a separate regression.
#[test]
fn pinch_previous_clock() -> ResultOf<()> {
    settings(
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/previous-clock/pinch-entry.pb2"
        )),
        "pinch-entry",
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../maps/test/pinch.xml"
        )),
    )
}
