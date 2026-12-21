//! Single-test process so unrelated tests cannot allocate during measurement.
#![cfg(not(target_family = "wasm"))]

use pb2_sim::{
    DrawSite, Horizontal, Level, Milliseconds, Offset, PhysicsQuality, RecordedDraw, Vertical,
    World,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const FLOOR: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../maps/test/floor.xml"
));
const POINTER: Offset = Offset {
    horizontal: 400.,
    vertical: 220.,
};
const FRAME: Milliseconds = Milliseconds(17);
const TARGET: RecordedDraw = RecordedDraw {
    site: DrawSite::Target,
    value: 0.5,
};
const IMPACT: RecordedDraw = RecordedDraw {
    site: DrawSite::Impact,
    value: 0.5,
};
const DISPATCHES: usize = 120;

#[test]
fn world_tick_never_allocates() -> Result<(), &'static str> {
    let level = Level::load(FLOOR).ok_or("floor")?;
    for quality in [PhysicsQuality::Full, PhysicsQuality::Lite] {
        let mut world = World::from_level(&level)
            .ok_or("spawn")?
            .with_physics(quality);
        let region = Region::new(ALLOCATOR);
        for _dispatch in 0..DISPATCHES {
            let mut accepted = false;
            for draws in [&[TARGET][..], &[IMPACT, TARGET], &[IMPACT, IMPACT, TARGET]] {
                if world
                    .tick(
                        FRAME,
                        Horizontal::Neutral,
                        Vertical::Neutral,
                        POINTER,
                        draws,
                    )
                    .is_ok()
                {
                    accepted = true;
                    break;
                }
            }
            if !accepted {
                return Err("unexpected draws");
            }
        }
        let change = region.change();
        assert_eq!(
            (
                change.allocations,
                change.reallocations,
                change.deallocations
            ),
            (0, 0, 0)
        );
        assert!(world.is_standing());
    }
    Ok(())
}
