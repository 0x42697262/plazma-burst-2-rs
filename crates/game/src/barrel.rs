//! A hurt barrel: `hurt_barrel` (`$AАoIр`, frame2.js:17546–17681) alerts
//! the bots, tells the server, and either breaks the barrel in two halves
//! with flying debris and an explosion, or shows its damage.
use crate::alert::p_alert;
use crate::atom::{ElementKey, World, slot};
use crate::constraint::{Link, NOT_GIVEN, connect};
use crate::contact::{Event, Events, Sound, State, js_max};
use crate::effect::effect;
use crate::explosion::{ExplosionShake, physics_explosion_no_sprite};
use crate::projectile::{PointShape, create_point};
use crate::reconnect::re_connect;
use crate::script_value::{ScriptValue, read};
use pb2_js_number::{js_ceil, js_round, js_sqrt};

/// Frame the barrel's clip plays from once it breaks.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17573–17573
const BROKEN_FRAME: f64 = 5.0;

/// Radius of the atoms of a broken barrel's halves.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17587–17587
const HALF_RADIUS: f64 = 5.0;

/// Material of a barrel's atoms.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17587–17587
const BARREL_MATERIAL: f64 = 3.0;

/// Length of the side constraints of a broken barrel's halves.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17607–17607
const SIDE_LENGTH: f64 = 13.0;

/// `100+169`, the squared length of the cross constraints.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17610–17610
const CROSS_LENGTH_SQUARED: (f64, f64) = (100.0, 169.0);

/// Length of the middle constraints of a broken barrel's halves.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17619–17619
const MIDDLE_LENGTH: f64 = 10.0;

/// Number of debris pieces `g0` to `g9`.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17623–17623
pub(crate) const DEBRIS_COUNT: f64 = 10.0;

/// Speed of a debris piece per unit of the barrel's `dist` and of the
/// random draw less a half.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17629–17629
const DEBRIS_SPEED: f64 = 10.0;

/// Half of a random draw, the offset of the debris speed.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17629–17629
const HALF: f64 = 0.5;

/// Explosion size, power and damage per unit of the barrel's `dist`.
///
/// Original: literals in `$AАoIр`, game/scripts/frame2.js:17641–17641
const EXPLOSION_PER_DIST: (f64, f64, f64) = (50.0, 3.0, 30.0);

/// Effect size divisor of the explosion effect.
///
/// Original: literal in `$AАoIр`, game/scripts/frame2.js:17660–17660
const EFFECT_SIZE_DIVISOR: f64 = 100.0;

/// Effect kinds of a barrel's explosion: fire for orange and red, the
/// blue barrel's, and under water.
///
/// Original: literals in `$AАoIр`, game/scripts/frame2.js:17660–17667
const EXPLOSION_EFFECTS: (f64, f64, f64) = (4.0, 18.0, 15.0);

/// The barrel models with a fire explosion and the blue one.
///
/// Original: `$АНpo`, `$clрc` and `$lТА1`, game/_strings.js
const MODELS: (&str, &str, &str) = ("bar_orange", "bar_red", "bar_blue");

/// Source of the explosion, `$TAHо`.
///
/// Original: `$TAHо`, game/_strings.js
const EXPLOSION_SOURCE: &str = "barrel";

/// Frames of damage shown per 25 health, from the intact frame 4.
///
/// Original: literals in `$AАoIр`, game/scripts/frame2.js:17675–17675
const DAMAGE_FRAMES: (f64, f64, f64) = (4.0, 25.0, 2.0);

/// Whether `hurt_barrel` tells the server, its second parameter `sync`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrelSync {
    /// `false`, the default.
    Quiet,
    /// `true`.
    Send,
}

/// What hurt the barrel, the third parameter `$АMIос`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarrelBlow {
    /// `false`, the default.
    Other,
    /// `true`: an explosion.
    Explosion,
}

/// `list[key]` as a number: NaN where the original reads `undefined`.
pub(crate) fn number_at(list: &[f64], key: impl ElementKey) -> f64 {
    slot(key)
        .and_then(|index| list.get(index).copied())
        .unwrap_or(crate::script_value::UNDEFINED_NUMBER)
}

/// The barrel's position, read anew at each use as the original does.
fn position(world: &World, index: usize) -> Option<(f64, f64)> {
    let barrel = world.barrels.get(index)?;
    Some((barrel.position_horizontal, barrel.position_vertical))
}

/// React to damage of barrel `barrel`: alert the bots, send it in
/// multiplayer, and break it when its health is out, else show the
/// damage. `clock` is `getTimer()`, which the callees read.
/// `None` where the original throws, a draw is missing, or a callee
/// reaches code not translated.
///
/// Original: `$AАoIр`, game/scripts/frame2.js:17546–17681
/// Flash: `HurtBarrel`, `flash/pb2_re34_fla/MainTimeline.as:16858`
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub fn hurt_barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    barrel: f64,
    sync: BarrelSync,
    blow: BarrelBlow,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let index = slot(barrel)?;
    let (horizontal, vertical) = position(world, index)?;
    p_alert(state, world, horizontal, vertical)?;
    if state.mp_mode {
        if sync == BarrelSync::Send {
            send_barrel(state, world, events, barrel, blow)?;
        }
    }
    if world.barrels.get(index)?.hea <= 0.0 {
        break_barrel(state, world, events, barrel, clock)
    } else {
        let hea = world.barrels.get(index)?.hea;
        let (intact, per, frames) = DAMAGE_FRAMES;
        events.push(Event::BarrelFrame(
            barrel,
            intact - js_round(hea / per * frames),
            false,
        ));
        let (horizontal, vertical) = position(world, index)?;
        if state.random()? > HALF {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Glass1,
                horizontal,
                vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Glass2,
                horizontal,
                vertical,
            )?;
        }
        Some(())
    }
}

/// `RELIABLE_BARREL` unless an explosion of another player hurt it.
///
/// Original: block in `$AАoIр`, game/scripts/frame2.js:17552–17568
#[expect(clippy::float_cmp, reason = "The original compares exactly")]
fn send_barrel(
    state: &State,
    world: &World,
    events: &mut Events,
    barrel: f64,
    blow: BarrelBlow,
) -> Option<()> {
    let found = world.barrels.get(slot(barrel)?)?;
    let is_sent = blow == BarrelBlow::Other
        || found.master == state.mp_myid
        || found.master == -1.0
        || !world.mens.get(slot(found.master)?)?.isplayer;
    if is_sent {
        events.push(Event::SendBarrel(
            barrel,
            js_max(0.0, js_ceil(found.hea)),
            blow == BarrelBlow::Explosion,
            found.position_horizontal,
            found.position_vertical,
        ));
    }
    Some(())
}

/// The middle of two atoms' positions and speeds.
#[expect(
    clippy::manual_midpoint,
    reason = "The original adds, then halves, which overflows as it does"
)]
fn midpoint(world: &World, first: f64, second: f64) -> [f64; 4] {
    let atoms = &world.atoms;
    [
        (number_at(&atoms.ax, first) + number_at(&atoms.ax, second)) / 2.0,
        (number_at(&atoms.ay, first) + number_at(&atoms.ay, second)) / 2.0,
        (number_at(&atoms.atox, first) + number_at(&atoms.atox, second)) / 2.0,
        (number_at(&atoms.atoy, first) + number_at(&atoms.atoy, second)) / 2.0,
    ]
}

/// A new atom of a broken barrel's half between two of its atoms.
fn half_point(
    state: &mut State,
    world: &mut World,
    first: f64,
    second: f64,
    owner: f64,
) -> Option<f64> {
    let [horizontal, vertical, speed_horizontal, speed_vertical] = midpoint(world, first, second);
    create_point(
        state,
        world,
        horizontal,
        vertical,
        PointShape {
            speed_horizontal,
            speed_vertical,
            radius: HALF_RADIUS,
            round: false,
            material: BARREL_MATERIAL,
            owner,
        },
    )
}

/// The barrel breaks: two halves joined anew, debris, the explosion, its
/// effect and its sound.
///
/// Original: block in `$AАoIр`, game/scripts/frame2.js:17572–17672
fn break_barrel(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    barrel: f64,
    clock: &dyn Fn() -> f64,
) -> Option<()> {
    let index = slot(barrel)?;
    events.push(Event::BarrelFrame(barrel, BROKEN_FRAME, true));
    show_broken_parts(world, index)?;
    world.barrels.get_mut(index)?.rotation = 0.0;
    let owner = state.owner_base_barrels + barrel;
    split_barrel(state, world, index, owner)?;
    throw_debris(state, world, index, owner)?;
    state.expl_hurt_full = true;
    let found = world.barrels.get(index)?;
    let (size, power, damage) = EXPLOSION_PER_DIST;
    physics_explosion_no_sprite(
        state,
        world,
        events,
        (found.position_horizontal, found.position_vertical),
        (size * found.dist, found.dist * power, found.dist * damage),
        found.master,
        ExplosionShake::Shake,
        EXPLOSION_SOURCE,
        clock,
    )?;
    state.expl_hurt_full = false;
    show_explosion(state, world, events, index)?;
    let (horizontal, vertical) = position(world, index)?;
    explosion_sound_barrel(state, events, &world.water, horizontal, vertical)
}

/// The script of the barrel clip's frame 5, which `gotoAndPlay(5)` runs
/// through the clip's frame change before `hurt_barrel` goes on: the
/// clip's drawing is cleared, a display write sent with
/// [`Event::BarrelFrame`], and the ten debris clips and both halves are
/// shown. The barrel loop moves only the debris that shows
/// (frame2.js:41162).
///
/// Original: frame script 5 in `AssembleBarrelMovieClip`, game/scripts/spritesheets.js:1842–1852
fn show_broken_parts(world: &mut World, index: usize) -> Option<()> {
    let found = world.barrels.get_mut(index)?;
    for piece in &mut found.debris {
        piece.visible = true;
    }
    found.b1.visible = true;
    found.b2.visible = true;
    Some(())
}

/// The four atoms of the halves and their constraints.
///
/// Original: block in `$AАoIр`, game/scripts/frame2.js:17581–17620
fn split_barrel(state: &mut State, world: &mut World, index: usize, owner: f64) -> Option<()> {
    let found = world.barrels.get(index)?;
    let (left_top, left_bottom) = (found.b_left_top, found.b_left_bottom);
    let left1 = half_point(state, world, left_top, left_bottom, owner)?;
    world.barrels.get_mut(index)?.b_left1 = left1;
    let left2 = half_point(state, world, left_top, left_bottom, owner)?;
    world.barrels.get_mut(index)?.b_left2 = left2;
    let found = world.barrels.get(index)?;
    let (right_top, right_bottom) = (found.b_right_top, found.b_right_bottom);
    let right1 = half_point(state, world, right_top, right_bottom, owner)?;
    world.barrels.get_mut(index)?.b_right1 = right1;
    let right2 = half_point(state, world, right_top, right_bottom, owner)?;
    world.barrels.get_mut(index)?.b_right2 = right2;
    let (squared_first, squared_second) = CROSS_LENGTH_SQUARED;
    let cross = js_sqrt(squared_first + squared_second);
    let found = world.barrels.get(index)?.clone();
    re_connect(
        world,
        found.ch_left,
        (found.b_left_top, found.b_left1),
        0.0,
        SIDE_LENGTH,
        NOT_GIVEN,
    )?;
    re_connect(
        world,
        found.ch_right,
        (found.b_right_top, found.b_right1),
        0.0,
        SIDE_LENGTH,
        NOT_GIVEN,
    )?;
    re_connect(
        world,
        found.ch_cross1,
        (found.b_left_top, found.b_right1),
        0.0,
        cross,
        NOT_GIVEN,
    )?;
    re_connect(
        world,
        found.ch_cross2,
        (found.b_right_top, found.b_left1),
        0.0,
        cross,
        NOT_GIVEN,
    )?;
    let pairs = [
        (found.b_left_bottom, found.b_left2, SIDE_LENGTH),
        (found.b_right_bottom, found.b_right2, SIDE_LENGTH),
        (found.b_left_bottom, found.b_right2, cross),
        (found.b_right_bottom, found.b_left2, cross),
        (found.b_left1, found.b_right1, MIDDLE_LENGTH),
        (found.b_left2, found.b_right2, MIDDLE_LENGTH),
    ];
    for (position, (first, second, length)) in pairs.into_iter().enumerate() {
        let made = connect(
            state,
            world,
            first,
            second,
            Link {
                kind: 0.0,
                length,
                stiffness: NOT_GIVEN,
            },
        )?;
        *world
            .barrels
            .get_mut(index)?
            .broken_chains
            .get_mut(position)? = made;
    }
    Some(())
}

/// Each debris piece gets an atom with a random speed in high quality,
/// else it is hidden; the loop variable is the global `n2`.
///
/// Original: block in `$AАoIр`, game/scripts/frame2.js:17623–17637
fn throw_debris(state: &mut State, world: &mut World, index: usize, owner: f64) -> Option<()> {
    state.n2 = 0.0;
    while state.n2 < DEBRIS_COUNT {
        let piece = slot(state.n2)?;
        if state.hq || state.super_computer {
            let found = world.barrels.get(index)?;
            let clip = found.debris.get(piece)?;
            let horizontal = found.position_horizontal + clip.position_horizontal;
            let vertical = found.position_vertical + clip.position_vertical;
            let dist = found.dist;
            let speed_horizontal = (state.random()? - HALF) * dist * DEBRIS_SPEED;
            let speed_vertical = (state.random()? - HALF) * dist * DEBRIS_SPEED;
            let made = create_point(
                state,
                world,
                horizontal,
                vertical,
                PointShape {
                    speed_horizontal,
                    speed_vertical,
                    radius: 0.0,
                    round: false,
                    material: BARREL_MATERIAL,
                    owner,
                },
            )?;
            *world.barrels.get_mut(index)?.debris_atoms.get_mut(piece)? = Some(made);
        } else {
            world.barrels.get_mut(index)?.debris.get_mut(piece)?.visible = false;
        }
        state.n2 += 1.0;
    }
    Some(())
}

/// Whether the point lies in water with friction; the loop variable is a
/// `let` of the block. Sets the global `xx` to 1 when it does, after
/// setting it to 0.
///
/// Original: block in `$AАoIр`, game/scripts/frame2.js:17646–17656
fn mark_in_water(state: &mut State, world: &World, horizontal: f64, vertical: f64) {
    state.xx = 0.0;
    let water = &world.water;
    let mut shape = 0.0;
    while shape < state.watertotal {
        if horizontal > number_at(&water.wax, shape)
            && horizontal < number_at(&water.wax, shape) + number_at(&water.waw, shape)
            && vertical > number_at(&water.way, shape)
            && vertical < number_at(&water.way, shape) + number_at(&water.wah, shape)
            && read(&water.wa_friction, shape).is_truthy()
        {
            state.xx = 1.0;
        }
        shape += 1.0;
    }
}

/// The explosion effect by model, or under water.
///
/// Original: block in `$AАoIр`, game/scripts/frame2.js:17646–17668
fn show_explosion(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    index: usize,
) -> Option<()> {
    let (horizontal, vertical) = position(world, index)?;
    mark_in_water(state, world, horizontal, vertical);
    let found = world.barrels.get(index)?;
    let (fire, blue, underwater) = EXPLOSION_EFFECTS;
    let (orange, red, blue_model) = MODELS;
    let (horizontal, vertical) = (found.position_horizontal, found.position_vertical);
    let (size, _, _) = EXPLOSION_PER_DIST;
    let effect_size = size * found.dist / EFFECT_SIZE_DIVISOR;
    if state.xx == 0.0 {
        if found.mdl == orange || found.mdl == red {
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                fire,
                effect_size,
                0.0,
            )?;
        } else if found.mdl == blue_model {
            effect(
                state,
                world,
                events,
                horizontal,
                vertical,
                blue,
                effect_size,
                0.0,
            )?;
        }
    } else {
        effect(
            state,
            world,
            events,
            horizontal,
            vertical,
            underwater,
            effect_size,
            0.0,
        )?;
    }
    Some(())
}

/// A barrel's explosion sound, or the one under water; the loop variable
/// is the global `i6`, and the global `xx` is 1 in water with friction.
/// `None` where a draw is missing.
///
/// Original: `$0АeT0М`, game/scripts/frame2.js:17464–17488
/// Flash: `ExplosionSoundBarrel`, `flash/pb2_re34_fla/MainTimeline.as:16757`
#[expect(
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub fn explosion_sound_barrel(
    state: &mut State,
    events: &mut Events,
    water: &crate::integration::Water,
    horizontal: f64,
    vertical: f64,
) -> Option<()> {
    state.xx = 0.0;
    state.i6 = 0.0;
    while state.i6 < state.watertotal {
        if horizontal > number_at(&water.wax, state.i6) {
            if horizontal < number_at(&water.wax, state.i6) + number_at(&water.waw, state.i6) {
                if vertical > number_at(&water.way, state.i6) {
                    if vertical < number_at(&water.way, state.i6) + number_at(&water.wah, state.i6)
                    {
                        if read(&water.wa_friction, state.i6).is_truthy() {
                            state.xx = 1.0;
                        }
                    }
                }
            }
        }
        state.i6 += 1.0;
    }
    if state.xx == 0.0 {
        if state.random()? > HALF {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Barrel,
                horizontal,
                vertical,
            )?;
        } else {
            crate::positioned_sound::play_sound(
                state,
                events,
                Sound::Barrel2,
                horizontal,
                vertical,
            )?;
        }
    } else {
        crate::positioned_sound::play_sound(
            state,
            events,
            Sound::ExplodeUnderwater,
            horizontal,
            vertical,
        )?;
    }
    Some(())
}

/// `ScriptValue` of a barrel's atom state `aio[atom]`, for the loop's
/// loose comparisons.
pub(crate) fn atom_state(world: &World, atom: f64) -> ScriptValue {
    read(&world.atoms.aio, atom)
}
