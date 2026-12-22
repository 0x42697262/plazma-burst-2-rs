//! The effects of a rail in a pass of `bullet_logic`
//! (frame2.js:30933–30997): a flying rail alerts the bots near it and
//! draws the beam of its kind; a stopped one draws its target and metal
//! sparks; a stopped rail of frame 15 throws three sparks, and a stopped
//! rail of frame 48 a flow.
use crate::alert::p_alert;
use crate::atom::World;
use crate::bullet_logic::kinds::RAIL;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Events, State};
use crate::effect::{METAL_EFFECT, effect};
use crate::flow::{FlowSync, flow_at};
use crate::projectile::projectile;
use pb2_js_number::js_sqrt;

/// Frame of a rail that draws no beam.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30935–30935
const BEAMLESS_FRAME: f64 = 15.0;

/// Frames of the rails with their own beam: the third, sixth, fourth,
/// and the two of the fifth beam.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30941–30950
const BEAM_FRAMES: (f64, f64, f64, f64, f64) = (29.0, 51.0, 40.0, 48.0, 22.0);

/// Effect kind of the first rail beam (`rail`).
///
/// Original: `$oН1оI`, game/scripts/frame2.js:6059–6059
const RAIL_EFFECT: f64 = 5.0;

/// Effect kind of a rail's target (`rail_target`).
///
/// Original: `$АI1рТ`, game/scripts/frame2.js:6060–6060
const RAIL_TARGET_EFFECT: f64 = 6.0;

/// Effect kind of the second rail beam (`rail2`).
///
/// Original: `$оoоTО`, game/scripts/frame2.js:6071–6071
const RAIL2_EFFECT: f64 = 17.0;

/// Effect kind of the third rail beam (`rail3`).
///
/// Original: `$ОМA0I`, game/scripts/frame2.js:6075–6075
const RAIL3_EFFECT: f64 = 21.0;

/// Effect kind of the fourth rail beam (`rail4`).
///
/// Original: `$оpOOT`, game/scripts/frame2.js:6076–6076
const RAIL4_EFFECT: f64 = 22.0;

/// Effect kind of the fifth rail beam (`rail5`).
///
/// Original: `$о0IcM`, game/scripts/frame2.js:6077–6077
const RAIL5_EFFECT: f64 = 23.0;

/// Effect kind of the sixth rail beam (`rail6`).
///
/// Original: `$0Мосс`, game/scripts/frame2.js:6078–6078
const RAIL6_EFFECT: f64 = 24.0;

/// `maxpower` from which a rail draws the second beam.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30954–30954
const STRONG_RAIL_POWER: f64 = 5.0;

/// Divisor of the speed that places a rail's target half a step back.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30962–30962
const HALF_STEP_DIVISOR: f64 = 2.0;

/// Divisor of `maxpower` plus `power` that gives the spark strength.
///
/// Original: literal in `$еНcОсI`, game/scripts/frame2.js:30964–30964
const STRENGTH_DIVISOR: f64 = 2.0;

/// Most sparks, sparks per unit of the strength's root, and least sparks.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30965–30965
const SPARK_COUNTS: (f64, f64, f64) = (50.0, 2.0, 3.0);

/// Speed of a spark per unit of speed and of strength.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30966–30974
const SPARK_SPEED: f64 = 0.03;

/// Share of the speed of a frame 48 rail's flow, and its count.
///
/// Original: literals in `$еНcОсI`, game/scripts/frame2.js:30983–30983
const FLOW: (f64, f64) = (0.5, 2.0);

/// The rail effects of the pass; the spark count is in the global `cx`,
/// the loop variable is `bullet_logic`'s local `i2`. `None` where the
/// projectile is missing, a draw is missing, or a callee returns `None`.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30933–30997
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn trail(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
) -> Option<()> {
    if projectile(world, pass.index)?.cclass == RAIL {
        if projectile(world, pass.index)?.current_frame != BEAMLESS_FRAME {
            let rail = projectile(world, pass.index)?;
            let (horizontal, vertical) = (rail.position_horizontal, rail.position_vertical);
            p_alert(state, world, horizontal, vertical)?;
            if projectile(world, pass.index)?.visible {
                draw_beam(state, world, events, pass)?;
            } else {
                draw_target(state, world, events, pass)?;
            }
        } else if !projectile(world, pass.index)?.visible {
            throw_spark(state, world, events, pass)?;
            throw_spark(state, world, events, pass)?;
            throw_spark(state, world, events, pass)?;
        }
        let (_, _, _, fifth_beam, _) = BEAM_FRAMES;
        if projectile(world, pass.index)?.current_frame == fifth_beam {
            if !projectile(world, pass.index)?.visible {
                state.effcolor = Some(-1.0);
                let (share, count) = FLOW;
                let rail = projectile(world, pass.index)?;
                let origin = (rail.position_horizontal, rail.position_vertical);
                let speed = (-rail.spx * share, -rail.spy * share);
                flow_at(
                    state,
                    world,
                    events,
                    origin,
                    0.0,
                    speed,
                    count,
                    FlowSync::Quiet,
                )?;
            }
        }
    }
    Some(())
}

/// A flying rail's beam: the kind of its frame, or the first or second
/// beam by its `maxpower` (frame2.js:30941–30958).
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn draw_beam(state: &mut State, world: &mut World, events: &mut Events, pass: &Pass) -> Option<()> {
    let (third, sixth, fourth, fifth, other_fifth) = BEAM_FRAMES;
    let frame = projectile(world, pass.index)?.current_frame;
    if frame == third {
        beam(state, world, events, pass, RAIL3_EFFECT)?;
    } else if frame == sixth {
        beam(state, world, events, pass, RAIL6_EFFECT)?;
    } else if frame == fourth {
        beam(state, world, events, pass, RAIL4_EFFECT)?;
    } else if frame == fifth || frame == other_fifth {
        beam(state, world, events, pass, RAIL5_EFFECT)?;
    } else if projectile(world, pass.index)?.maxpower < STRONG_RAIL_POWER {
        beam(state, world, events, pass, RAIL_EFFECT)?;
    } else {
        beam(state, world, events, pass, RAIL2_EFFECT)?;
    }
    Some(())
}

/// One beam effect of `kind` at the rail, turned by its rotation.
fn beam(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
    kind: f64,
) -> Option<()> {
    let rail = projectile(world, pass.index)?;
    let (horizontal, vertical, rotation) = (
        rail.position_horizontal,
        rail.position_vertical,
        rail.rotation,
    );
    effect(
        state, world, events, horizontal, vertical, kind, rotation, 0.0,
    )
}

/// One of the three metal sparks of a stopped frame 15 rail, a step back,
/// with a speed by its `maxpower` (frame2.js:30972–30974).
fn throw_spark(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let rail = projectile(world, pass.index)?;
    let horizontal = rail.position_horizontal - rail.spx;
    let vertical = rail.position_vertical - rail.spy;
    let first = -rail.spx * rail.maxpower * SPARK_SPEED;
    let second = -rail.spy * rail.maxpower * SPARK_SPEED;
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        METAL_EFFECT,
        first,
        second,
    )
}

/// A stopped rail's target half a step back, then up to 50 metal sparks
/// a step back, at least 3 and twice the root of the strength `cx`,
/// with two draws each (frame2.js:30962–30966).
fn draw_target(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &Pass,
) -> Option<()> {
    let rail = projectile(world, pass.index)?;
    let horizontal = rail.position_horizontal - rail.spx / HALF_STEP_DIVISOR;
    let vertical = rail.position_vertical - rail.spy / HALF_STEP_DIVISOR;
    effect(
        state,
        world,
        events,
        horizontal,
        vertical,
        RAIL_TARGET_EFFECT,
        0.0,
        0.0,
    )?;
    let rail = projectile(world, pass.index)?;
    state.cx = (rail.maxpower + rail.power) / STRENGTH_DIVISOR;
    let (most, per_root, least) = SPARK_COUNTS;
    let mut spark = 0.0;
    while spark < most && (spark < js_sqrt(state.cx) * per_root || spark < least) {
        let rail = projectile(world, pass.index)?;
        let horizontal = rail.position_horizontal - rail.spx;
        let vertical = rail.position_vertical - rail.spy;
        let (speed_horizontal, speed_vertical) = (rail.spx, rail.spy);
        let first = -speed_horizontal * state.cx * SPARK_SPEED * state.random()?;
        let second = -speed_vertical * state.cx * SPARK_SPEED * state.random()?;
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            METAL_EFFECT,
            first,
            second,
        )?;
        spark += 1.0;
    }
    Some(())
}
