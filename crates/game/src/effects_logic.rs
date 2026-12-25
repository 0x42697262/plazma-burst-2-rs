//! `effects_logic` (frame2.js:33002–33267): the effect slots `ef` that
//! [`crate::effect::effect`] fills. Each shown clip ages by `GSPEED`, steps
//! to the frame its age gives and is released past its last; then it moves
//! by its motion kind `typ`: blood drops and metal sparks fly until a box
//! stops them and slow in water (a metal spark there is released), bubbles
//! rise while in water outside boxes, fire sparks fly and stop on a box,
//! sprite drops slow and fade on a box, and a text follows its character's
//! head and fades. The loop variable is the global `i`; the box and water
//! loops use the globals `i2` and `ok`. Frame changes, the end callback
//! and the interpolation sample are events; the numbers are state.
use crate::atom::{ElementKey, World, index_value, slot};
use crate::contact::{Event, Events, State, js_min};
use crate::effect::{EffectClip, release_effect};
use crate::script_value::read;
use core::f64::consts::PI;
use pb2_js_number::{js_atan2, js_ceil, js_pow, to_int32};

/// `typ` of a clip that only plays.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33032–33032
const PLAYING: f64 = 0.0;

/// `typ` of a blood drop.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33050–33050
const BLOOD_DROP: f64 = 1.0;

/// `typ` of a rising bubble.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33122–33122
const RISING: f64 = 2.0;

/// `typ` of a flying fire spark.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33157–33157
const FLYING: f64 = 3.0;

/// `typ` of a flying metal spark.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33050–33050
const METAL_SPARK: f64 = 4.0;

/// `typ` of a blood sprite drop.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33193–33193
const SPRITE_DROP: f64 = 5.0;

/// `typ` of a text that follows a character.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33242–33242
const FOLLOWING_TEXT: f64 = 6.0;

/// Every effect clip has `_onEndReached` set: `AssembleEffectMovieClip`
/// sets it on each class (game/scripts/spritesheets.js:459–462) and the
/// spawn text sets its own (frame2.js:6508–6511), so the `else 8;`
/// branch (33022–33023), a bare number, is never reached.
///
/// Original: block in `AssembleEffectMovieClip`, game/scripts/spritesheets.js:459–462
const HAS_ON_END_REACHED: bool = true;

/// Share of its speed a drop keeps per tick in water, and the share of
/// `gravity` that lifts it there.
///
/// Original: literals in `$роIсАА`, game/scripts/frame2.js:33090–33094
const WATER_DRAG: (f64, f64) = (0.9, 1.1);

/// Spread and half spread of a bubble's sideways step, and the share of
/// `gravity` it rises by.
///
/// Original: literals in `$роIсАА`, game/scripts/frame2.js:33124–33125
const BUBBLE_STEP: (f64, f64, f64) = (2.0, 1.0, 5.0);

/// Share of its speed a sprite drop keeps per tick on a box, and the
/// alpha it loses per tick there.
///
/// Original: literals in `$роIсАА`, game/scripts/frame2.js:33210–33213
const SPRITE_STOP: (f64, f64) = (0.5, 50.0);

/// Distance from its character's head within which a text follows it,
/// and the height above the head it follows at.
///
/// Original: literals in `$роIсАА`, game/scripts/frame2.js:33244–33248
const FOLLOW: (f64, f64) = (200.0, 30.0);

/// Weight of a text's own position as it follows.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33247–33248
const FOLLOW_WEIGHT: f64 = 5.0;

/// Frames below which a text fades, the frames it shows before, the
/// frames per character, and its fade per tick.
///
/// Original: literals in `$роIсАА`, game/scripts/frame2.js:33251–33254
const TEXT_FADE: (f64, f64, f64, f64) = (90.0, 20.0, 2.0, 0.1);

/// A half turn in degrees, for a metal spark's heading.
///
/// Original: literal in `$роIсАА`, game/scripts/frame2.js:33072–33072
const HALF_TURN: f64 = 180.0;

/// What the loop does after a slot's body: go on to the next statement of
/// the slot, or `continue $ееАIрO` after a release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flow {
    /// The slot's body went on.
    Next,
    /// The slot was released: `continue` the labeled loop.
    Released,
}

/// A clip property `undefined` reads as NaN in arithmetic.
fn number(value: Option<f64>) -> f64 {
    value.unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// `list[key]` as a number: NaN where the original reads `undefined`.
fn number_at(list: &[f64], key: impl ElementKey) -> f64 {
    slot(key)
        .and_then(|index| list.get(index).copied())
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// `ef[i]!=null`: the slot holds a clip; a slot past the list reads
/// `undefined`.
fn is_taken(state: &State) -> bool {
    slot(state.loop_index)
        .and_then(|index| state.ef.get(index))
        .is_some_and(Option::is_some)
}

/// The clip in slot `i`; `None` where the slot is empty, on which the
/// original throws.
fn clip(state: &mut State) -> Option<&mut EffectClip> {
    let index = slot(state.loop_index)?;
    state.ef.get_mut(index)?.as_mut()
}

/// Release slot `i`: `$рНе01(i)`.
fn release(state: &mut State, events: &mut Events) -> Option<Flow> {
    let index = state.loop_index;
    release_effect(state, events, index)?;
    Some(Flow::Released)
}

/// Animate, move and release the effect slots; the loop variable is the
/// global `i`. `time` is the frame's `Date.now()` the interpolation
/// samples take. `None` where the original throws (an attached character
/// is missing, a text clip has no text).
///
/// Original: `$роIсАА`, game/scripts/frame2.js:33002–33267
/// Flash: `EffectsLogic`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn effects_logic(
    state: &mut State,
    world: &World,
    events: &mut Events,
    time: f64,
) -> Option<()> {
    state.loop_index = 0.0;
    while state.loop_index < state.maxef {
        if is_taken(state) {
            if clip(state)?.visible {
                if update_slot(state, world, events)? == Flow::Next {
                    let index = state.loop_index;
                    events.push(Event::InterpolateEffect(index, time));
                }
            }
        }
        state.loop_index += 1.0;
    }
    Some(())
}

/// The body for a shown clip in slot `i` up to the interpolation sample,
/// frame2.js:33010–33261; `Released` where it `continue`s.
fn update_slot(state: &mut State, world: &World, events: &mut Events) -> Option<Flow> {
    if step_frame(state, events)? == Flow::Released {
        return Some(Flow::Released);
    }
    if clip(state)?.typ == PLAYING {
        let gspeed = state.gspeed;
        let index = state.loop_index;
        let shown = clip(state)?;
        if shown.has_expl {
            let steps = js_ceil(number(shown.framespeed) * gspeed);
            events.push(Event::AdvanceEffectExpl(index, steps));
        }
    }
    let typ = clip(state)?.typ;
    if (typ == BLOOD_DROP || typ == METAL_SPARK)
        && fly_drop(state, world, events)? == Flow::Released
    {
        return Some(Flow::Released);
    }
    if clip(state)?.typ == RISING && rise_bubble(state, world, events)? == Flow::Released {
        return Some(Flow::Released);
    }
    if clip(state)?.typ == FLYING && fly_spark(state, world, events)? == Flow::Released {
        return Some(Flow::Released);
    }
    if clip(state)?.typ == SPRITE_DROP && drop_sprite(state, events)? == Flow::Released {
        return Some(Flow::Released);
    }
    if clip(state)?.typ == FOLLOWING_TEXT && follow_text(state, world, events)? == Flow::Released {
        return Some(Flow::Released);
    }
    Some(Flow::Next)
}

/// The clip's age and frame: past its last frame it calls its end
/// callback and is released, frame2.js:33010–33030. A half-made clip's
/// `undefined` life and rate make the frame `1+~~NaN`, 1, and its life
/// NaN.
#[expect(clippy::float_cmp, reason = "The original compares with `!==`")]
fn step_frame(state: &mut State, events: &mut Events) -> Option<Flow> {
    let gspeed = state.gspeed;
    let index = state.loop_index;
    let shown = clip(state)?;
    let life = shown.life.unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let frame_rate = shown
        .frame_rate
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER);
    let frame = 1.0 + f64::from(to_int32(life * frame_rate));
    shown.life = Some(life + gspeed);
    if shown.current_frame != frame {
        let total_frames = shown.total_frames;
        if frame > total_frames {
            if HAS_ON_END_REACHED {
                events.push(Event::EffectEndReached(index));
            }
            return release(state, events);
        }
        shown.current_frame = js_max_one(js_min(total_frames, frame));
        events.push(Event::EffectFrame(index, frame));
    }
    Some(Flow::Next)
}

/// `Math.max(1,value)` of `gotoAndStop` (game/scripts/flash.js:1011).
fn js_max_one(value: f64) -> f64 {
    crate::contact::js_max(1.0, value)
}

/// `for(i2 of get_near_box_bsp_at(ef[i].x,ef[i].y))`, which throws on an
/// `undefined` cell (a NaN row).
///
/// Original: loop in `$роIсАА`, game/scripts/frame2.js:33054–33054
const CELL_LOOP_LINE: u32 = 33054;

/// A point strictly inside a nearby box: the global `i2` takes each box
/// id of `get_near_box_bsp_at` in turn and stays at the box the loop
/// breaks at, or at the last one. At a NaN place the lookup throws
/// (`None` with the exception recorded): in `get_near_box_bsp_at` for a
/// NaN column, at the `for…of` for a NaN row.
fn in_box(state: &mut State, horizontal: f64, vertical: f64) -> Option<bool> {
    let (mut column, mut row) = (horizontal, vertical);
    let cell = match state
        .spatial
        .cell_boxes(&mut column, &mut row, CELL_LOOP_LINE)
    {
        Ok(cell) => cell,
        Err(line) => return crate::thrown::throw(state, crate::thrown::FRAME_SCRIPT, line),
    };
    for &index in cell {
        state.i2 = index_value(index)?;
        let box_index = state.i2;
        if horizontal > number_at(&state.spatial.boxx, box_index)
            && horizontal
                < number_at(&state.spatial.boxx, box_index)
                    + number_at(&state.spatial.boxw, box_index)
            && vertical > number_at(&state.spatial.boxy, box_index)
            && vertical
                < number_at(&state.spatial.boxy, box_index)
                    + number_at(&state.spatial.boxh, box_index)
        {
            return Some(true);
        }
    }
    Some(false)
}

/// Water `i2` with friction holds the point, all four tests strict.
fn in_water(world: &World, index: f64, horizontal: f64, vertical: f64) -> bool {
    let water = &world.water;
    horizontal > number_at(&water.wax, index)
        && horizontal < number_at(&water.wax, index) + number_at(&water.waw, index)
        && vertical > number_at(&water.way, index)
        && vertical < number_at(&water.way, index) + number_at(&water.wah, index)
        && read(&water.wa_friction, index).is_truthy()
}

/// The clip's position.
fn position(state: &mut State) -> Option<(f64, f64)> {
    let shown = clip(state)?;
    Some((shown.position_horizontal, shown.position_vertical))
}

/// A blood drop or metal spark: it moves while outside every nearby box,
/// turning or heading along its speed; in water a drop slows and rises and
/// a spark is released, frame2.js:33052–33120.
#[expect(clippy::needless_ifs, reason = "Keep the original empty test")]
fn fly_drop(state: &mut State, world: &World, events: &mut Events) -> Option<Flow> {
    state.ok = true;
    let (horizontal, vertical) = position(state)?;
    if in_box(state, horizontal, vertical)? {
        state.ok = false;
    }
    if state.ok {
        let (gspeed, gravity) = (state.gspeed, state.gravity);
        let shown = clip(state)?;
        shown.position_horizontal += number(shown.tox) * gspeed;
        shown.position_vertical += number(shown.toy) * gspeed;
        shown.toy = Some(number(shown.toy) + gravity * gspeed);
        if shown.typ == BLOOD_DROP {
            shown.rotation += number(shown.toang) * gspeed;
        } else {
            shown.rotation = -js_atan2(number(shown.tox), number(shown.toy)) / PI * HALF_TURN;
        }
    }
    state.ok = false;
    state.i2 = 0.0;
    while state.i2 < state.watertotal && !state.ok {
        let (horizontal, vertical) = position(state)?;
        if in_water(world, state.i2, horizontal, vertical) {
            state.ok = true;
        }
        state.i2 += 1.0;
    }
    if state.ok {
        if clip(state)?.typ == BLOOD_DROP {
            let (gspeed, gravity) = (state.gspeed, state.gravity);
            let (keep, lift) = WATER_DRAG;
            let shown = clip(state)?;
            shown.tox = Some(number(shown.tox) * js_pow(keep, gspeed));
            shown.toy = Some(number(shown.toy) * js_pow(keep, gspeed));
            shown.toy = Some(number(shown.toy) - gravity * lift * gspeed);
            shown.toang = Some(js_pow(keep, gspeed));
        } else {
            return release(state, events);
        }
    }
    if clip(state)?.typ == BLOOD_DROP {}
    Some(Flow::Next)
}

/// A bubble: it wobbles and rises, and is released unless it is in a
/// water with friction outside every nearby box, frame2.js:33124–33155.
fn rise_bubble(state: &mut State, world: &World, events: &mut Events) -> Option<Flow> {
    let (spread, half, rise) = BUBBLE_STEP;
    let step = -half + state.random()? * spread;
    let gravity = state.gravity;
    let shown = clip(state)?;
    shown.position_horizontal += step;
    shown.position_vertical -= gravity * rise;
    state.ok = false;
    state.i2 = 0.0;
    while state.i2 < state.watertotal && !state.ok {
        let (horizontal, vertical) = position(state)?;
        if in_water(world, state.i2, horizontal, vertical) {
            state.ok = true;
            break;
        }
        state.i2 += 1.0;
    }
    if state.ok {
        let (horizontal, vertical) = position(state)?;
        if in_box(state, horizontal, vertical)? {
            state.ok = false;
        }
    }
    if !state.ok {
        return release(state, events);
    }
    Some(Flow::Next)
}

/// A fire spark: it flies and falls, is released in a water with
/// friction, and stops on a nearby box, frame2.js:33159–33190.
///
/// # Quirk
/// `ok=false` after the `continue` (frame2.js:33174) is never reached: a
/// dead candidate, kept after the return.
#[expect(
    unreachable_code,
    reason = "Keep the original statement after `continue`"
)]
fn fly_spark(state: &mut State, world: &World, events: &mut Events) -> Option<Flow> {
    let (gspeed, gravity) = (state.gspeed, state.gravity);
    let shown = clip(state)?;
    shown.position_horizontal += number(shown.tox) * gspeed;
    shown.position_vertical += number(shown.toy) * gspeed;
    shown.toy = Some(number(shown.toy) + gravity * gspeed);
    state.ok = true;
    state.i2 = 0.0;
    while state.i2 < state.watertotal && state.ok {
        let (horizontal, vertical) = position(state)?;
        if in_water(world, state.i2, horizontal, vertical) {
            return release(state, events);
            state.ok = false;
        }
        state.i2 += 1.0;
    }
    state.ok = true;
    let (horizontal, vertical) = position(state)?;
    if in_box(state, horizontal, vertical)? {
        let shown = clip(state)?;
        shown.tox = Some(0.0);
        shown.toy = Some(0.0);
        state.ok = false;
    }
    Some(Flow::Next)
}

/// A sprite drop: on a nearby box it slows and fades, released below no
/// opacity; then it flies and falls, frame2.js:33195–33240.
fn drop_sprite(state: &mut State, events: &mut Events) -> Option<Flow> {
    state.ok = false;
    let (horizontal, vertical) = position(state)?;
    if in_box(state, horizontal, vertical)? {
        state.ok = true;
    }
    let (gspeed, gravity) = (state.gspeed, state.gravity);
    if state.ok {
        let (keep, fade) = SPRITE_STOP;
        let shown = clip(state)?;
        shown.tox = Some(number(shown.tox) * js_pow(keep, gspeed));
        shown.toy = Some(number(shown.toy) * js_pow(keep, gspeed));
        shown.alpha -= fade * gspeed;
        if shown.alpha < 0.0 {
            return release(state, events);
        }
    }
    let shown = clip(state)?;
    shown.position_horizontal += number(shown.tox) * gspeed;
    shown.position_vertical += number(shown.toy) * gspeed;
    shown.toy = Some(number(shown.toy) + gravity * gspeed);
    Some(Flow::Next)
}

/// A text: near its character's head it eases toward a point above it;
/// a short clip past its reading time fades and is released below no
/// opacity, frame2.js:33244–33260. `None` where the character or the text
/// is missing, on which the original throws.
///
/// # Quirk
/// The spawn text, the only clip of `typ` 6, has 90 frames
/// (frame2.js:6507), so the fade under 90 frames never runs: a dead
/// candidate.
fn follow_text(state: &mut State, world: &World, events: &mut Events) -> Option<Flow> {
    let gspeed = state.gspeed;
    let (reach, above) = FOLLOW;
    let head = head_atom(state, world)?;
    let (horizontal, _) = position(state)?;
    if (horizontal - number_at(&world.atoms.ax, head)).abs() < reach {
        let head = head_atom(state, world)?;
        let (_, vertical) = position(state)?;
        if (vertical - (number_at(&world.atoms.ay, head) - above)).abs() < reach {
            let head = head_atom(state, world)?;
            let head_horizontal = number_at(&world.atoms.ax, head);
            let shown = clip(state)?;
            shown.position_horizontal = (head_horizontal * gspeed
                + shown.position_horizontal * FOLLOW_WEIGHT)
                / (FOLLOW_WEIGHT + gspeed);
            let head = head_atom(state, world)?;
            let head_vertical = number_at(&world.atoms.ay, head);
            let shown = clip(state)?;
            shown.position_vertical = ((head_vertical - above) * gspeed
                + shown.position_vertical * FOLLOW_WEIGHT)
                / (FOLLOW_WEIGHT + gspeed);
        }
    }
    let (short, shown_frames, per_character, fade) = TEXT_FADE;
    if clip(state)?.total_frames < short {
        let shown = clip(state)?;
        let text_length =
            f64::from(u32::try_from(shown.text.as_ref()?.encode_utf16().count()).ok()?);
        if shown.current_frame > shown_frames + text_length * per_character {
            shown.alpha -= gspeed * fade;
            if shown.alpha < 0.0 {
                return release(state, events);
            }
        }
    }
    Some(Flow::Next)
}

/// `mens[ef[i].attached].b_head_start`, read anew at each use as the
/// original does: `undefined` (the inner `None`) once the character's
/// corpse is removed (frame2.js:37811); `None` where the character is
/// missing.
#[expect(
    clippy::option_option,
    reason = "The outer `None` is a missing object, the inner the original's `undefined`"
)]
fn head_atom(state: &mut State, world: &World) -> Option<Option<f64>> {
    let attached = number(clip(state)?.attached);
    Some(world.mens.get(slot(attached)?)?.b_head_start)
}
