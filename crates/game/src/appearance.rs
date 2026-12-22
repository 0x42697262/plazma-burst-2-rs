//! The end of the visible branch of `PlayerLogic` (frame2.js:37485–37835),
//! after `if(mc.hea>0)`: a character the view test hid wakes, it is
//! redrawn ([`crate::character_redraw`]), and while in use its health bar
//! and skin are shown, it is made visible, a ghost fades, model 5 hides,
//! its antigravity field pushes ([`crate::antigravity`]) and a dead bot's
//! corpse fades and leaves ([`crate::corpse`]).
use crate::antigravity::{Separation, push_by_antigravity};
use crate::atom::{World, slot};
use crate::atom_life::{SleepTimer, wake_up_atom};
use crate::character_redraw::redraw_character;
use crate::contact::{Event, Events, Player, State};
use crate::corpse::fade_corpse;

/// Opacity a ghost loses per tick.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37636–37636
const GHOST_FADE: f64 = 0.02;

/// Least opacity of a dying ghost, and the range of the draw added to it.
///
/// Original: literals in `$0Мpеol`, game/scripts/frame2.js:37639–37639
const DYING_GHOST_ALPHA: (f64, f64) = (0.05, 0.1);

/// Character model that is never shown.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37642–37642
const HIDDEN_MODEL: f64 = 5.0;

/// Milliseconds of skin animation per unit of tick speed.
///
/// Original: literal in `$0Мpеol`, game/scripts/frame2.js:37622–37622
const SKIN_MILLISECONDS: f64 = 33.333_333_3;

fn character<'world>(state: &State, world: &'world World) -> Option<&'world Player> {
    world.mens.get(state.mc.character()?)
}

fn player_mut(world: &mut World, player_index: f64) -> Option<&mut Player> {
    world.mens.get_mut(slot(player_index)?)
}

fn character_mut<'world>(state: &State, world: &'world mut World) -> Option<&'world mut Player> {
    world.mens.get_mut(state.mc.character()?)
}

/// From the wake-up to the corpse, for `mc`, player `player_index`.
/// `tick_time` is the argument of `PlayerLogic` (`$оIeHeТ`), the
/// `Date.now()` the frame took at frame2.js:38302, which the redraw
/// receives; `separation` holds the antigravity's `var` locals. `None`
/// where the original throws or a draw is missing.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37485–37835
pub fn update_appearance(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
    tick_time: f64,
    separation: &mut Separation,
) -> Option<()> {
    let mover = character_mut(state, world)?;
    if mover.notseen {
        mover.notseen = false;
        let (toe, body) = (mover.b_toe, mover.b_body);
        wake_up_atom(world, toe, SleepTimer::Reset)?;
        wake_up_atom(world, body, SleepTimer::Reset)?;
    }
    let index = state.mc.character()?;
    redraw_character(state, world, events, index, tick_time)?;
    if character(state, world)?.io {
        show(state, world, events, player_index)?;
        push_by_antigravity(state, world, events, separation)?;
        fade_corpse(state, world, events, player_index)
    } else {
        Some(())
    }
}

/// The health bar and the skin animation, which only the display reads
/// and writes, the visibility, a ghost's fading and model 5's hiding.
///
/// Original: block in `$0Мpеol`, game/scripts/frame2.js:37500–37648
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
fn show(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    player_index: f64,
) -> Option<()> {
    let mover = character(state, world)?;
    events.push(Event::UpdateHealthBar(
        player_index,
        mover.real_hea,
        mover.hea,
        mover.hmax,
        state.gspeed,
    ));
    let mover = character_mut(state, world)?;
    if !mover.visible {
        mover.visible = true;
    }
    events.push(Event::AnimateSkin(
        player_index,
        state.thispulspeed * SKIN_MILLISECONDS,
    ));
    let mover = character(state, world)?;
    if mover.is_ghost {
        if !mover.dead {
            if !state.mp_mode || !state.mp_app {
                let speed = state.gspeed;
                let mover = character_mut(state, world)?;
                if mover.alpha > 0.0 {
                    mover.alpha -= GHOST_FADE * speed;
                }
                if mover.dying {
                    let (least, range) = DYING_GHOST_ALPHA;
                    let draw = state.random()?;
                    character_mut(state, world)?.alpha = least + draw * range;
                }
            }
        }
    }
    if character(state, world)?.char == HIDDEN_MODEL {
        if !state.mp_mode || !state.mp_app {
            player_mut(world, player_index)?.visible = false;
        }
    }
    Some(())
}
