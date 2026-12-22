//! `flow_at` (`$АATHc`, frame2.js:6674–6724): a flow of blood or sparks,
//! sent to the other players when asked, made of effects.
use crate::atom::{World, slot};
use crate::contact::{Event, Events, State, js_max};
use crate::effect::effect;

/// Most drops of one flow.
///
/// Original: literal in `$АATHc`, game/scripts/frame2.js:6676–6677
const MOST_DROPS: f64 = 100.0;

/// Effect kind of an armored character's spark, and its speed factor.
///
/// Original: literals in `$АATHc`, game/scripts/frame2.js:6708–6708
const ARMOR_SPARK: (f64, f64) = (8.0, 0.05);

/// Effect kind added after the three drops of a flow.
///
/// Original: literal in `$АATHc`, game/scripts/frame2.js:6715–6715
const FLOW_TAIL: f64 = 10.0;

/// Effect kind of a flow without violence.
///
/// Original: literal in `$АATHc`, game/scripts/frame2.js:6723–6723
const GENTLE_FLOW: f64 = 19.0;

/// `armored` of a fully armored character, and of a half armored one.
///
/// Original: literals in `$АATHc`, game/scripts/frame2.js:6707–6707
const ARMORED: (f64, f64) = (2.0, 1.0);

/// Half of a random draw.
///
/// Original: literal in `$АATHc`, game/scripts/frame2.js:6707–6707
const HALF: f64 = 0.5;

/// Whether `flow_at` tells the server, its parameter `sync`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowSync {
    /// `false`, the default.
    Quiet,
    /// `true`.
    Send,
}

impl FlowSync {
    /// The script boolean passed as `sync`.
    pub(crate) fn from_flag(sync: bool) -> Self {
        if sync {
            Self::Send
        } else {
            Self::Quiet
        }
    }
}

/// `count` drops of effect `kind` at `origin` with `speed`: an armored
/// bleeding character (`effcolor`) gives sparks. `None` where `effcolor`
/// names no character, a draw is missing, or `effect` returns `None`.
///
/// Original: `$АATHc`, game/scripts/frame2.js:6674–6724
/// Flash: `FlowAt`
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn flow_at(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    origin: (f64, f64),
    kind: f64,
    speed: (f64, f64),
    count: f64,
    sync: FlowSync,
) -> Option<()> {
    let (horizontal, vertical) = origin;
    let (speed_horizontal, speed_vertical) = speed;
    let mut count = count;
    if count > MOST_DROPS {
        count = MOST_DROPS;
    }
    if state.mp_mode {
        if sync == FlowSync::Send {
            events.push(Event::SendFlow(
                horizontal,
                vertical,
                kind,
                speed_horizontal,
                speed_vertical,
                count,
            ));
        }
    }
    if state.violence {
        if state.game_scale < 1.0 {
            count = js_max(count * state.game_scale, 1.0);
        }
        while count > 0.0 {
            if is_spark(state, world, count)? {
                let (spark, factor) = ARMOR_SPARK;
                effect(
                    state,
                    world,
                    events,
                    horizontal,
                    vertical,
                    spark,
                    -speed_horizontal * factor,
                    -speed_vertical * factor,
                )?;
            } else {
                effect(
                    state,
                    world,
                    events,
                    horizontal,
                    vertical,
                    kind,
                    speed_horizontal,
                    speed_vertical,
                )?;
                effect(
                    state,
                    world,
                    events,
                    horizontal,
                    vertical,
                    kind,
                    speed_horizontal,
                    speed_vertical,
                )?;
                effect(
                    state,
                    world,
                    events,
                    horizontal,
                    vertical,
                    kind,
                    speed_horizontal,
                    speed_vertical,
                )?;
                effect(
                    state,
                    world,
                    events,
                    horizontal,
                    vertical,
                    FLOW_TAIL,
                    speed_horizontal,
                    speed_vertical,
                )?;
            }
            count -= 1.0;
        }
    } else {
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            GENTLE_FLOW,
            speed_horizontal,
            speed_vertical,
        )?;
    }
    Some(())
}

/// `effcolor>=0&&((count>1&&armored!=0&&(armored==2||(armored==1&&
/// Math.random()>0.5)))||armored==2)`, with the draw only where the
/// original evaluates it.
///
/// Original: condition in `$АATHc`, game/scripts/frame2.js:6707–6707
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn is_spark(state: &mut State, world: &World, count: f64) -> Option<bool> {
    let Some(character) = state.effcolor.filter(|character| *character >= 0.0) else {
        return Some(false);
    };
    let armored = world.mens.get(slot(character)?)?.armored;
    let (full, half) = ARMORED;
    if count > 1.0 && armored != 0.0 {
        if armored == full {
            return Some(true);
        }
        if armored == half && state.random()? > HALF {
            return Some(true);
        }
    }
    Some(armored == full)
}
