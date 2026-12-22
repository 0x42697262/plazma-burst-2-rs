//! The ends of a pass of `bullet_logic`: after the hit tests the wall hit
//! closure runs and a projectile the server placed moves there
//! (frame2.js:30584–30599); at the end of the body a hidden projectile is
//! disposed and a shown one samples its clip (31008–31017).
use crate::atom::World;
use crate::bullet_logic::PassEnd;
use crate::bullet_logic::events::BulletEvent;
use crate::bullet_logic::kinds::RAIL;
use crate::bullet_logic::pass::Pass;
use crate::contact::{Event, Events, State};
use crate::projectile::{dispose_projectile, projectile, projectile_mut, tracked};

/// The wall hit closure `$AeеolО` runs once if the pass made it, and is
/// dropped. Then a projectile other than a rail with a server position
/// `$НОеppТ` moves there and hides. `None` where the original throws: a
/// missing projectile, or a position the tracked `x` and `y` refuse.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:30584–30599
#[expect(clippy::collapsible_if, reason = "Keep the original nested tests")]
pub(crate) fn finish_hits(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
) -> Option<()> {
    if pass.has_wall_hit {
        crate::bullet_logic::wall_hit::run_wall_hit(state, world, events, pass)?;
        pass.has_wall_hit = false;
    }
    let bullet = projectile(world, pass.index)?;
    if bullet.cclass != RAIL {
        if let Some((horizontal, vertical)) = bullet.server_position {
            let moved = projectile_mut(world, pass.index)?;
            moved.position_horizontal = tracked(horizontal)?;
            moved.position_vertical = tracked(vertical)?;
            moved.visible = false;
        }
    }
    Some(())
}

/// A hidden projectile is disposed and the outer loop goes on with the
/// next one (`continue $ТНOAMО`); a shown one samples its clip at `time`
/// and the inner loop tests its condition again. `None` where the
/// projectile is missing.
///
/// Original: block in `$еНcОсI`, game/scripts/frame2.js:31008–31017
pub(crate) fn end_pass(
    state: &mut State,
    world: &mut World,
    events: &mut Events,
    pass: &mut Pass,
    time: f64,
) -> Option<PassEnd> {
    if !projectile(world, pass.index)?.visible {
        dispose_projectile(state, world, events, pass.index)?;
        return Some(PassEnd::Removed);
    }
    events.push(Event::Bullet(BulletEvent::SampleClip(pass.index, time)));
    Some(PassEnd::Next)
}
