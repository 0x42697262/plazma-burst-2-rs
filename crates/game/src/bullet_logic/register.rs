//! `register_possible_bullet`: in a match that favors the shooter, each
//! pass of another player's projectile is remembered for three seconds,
//! so that a hit the shooter reports can be checked against where the
//! projectile was (`is_bullet_here_possible`, frame2.js:32273–32290).
use crate::atom::World;
use crate::contact::{Events, PossibleBullet, State};
use crate::projectile::projectile;

/// Milliseconds an entry of `possible_bullet_data` is kept.
///
/// Original: literal in `$АрAсT0`, game/scripts/frame2.js:31551–31551
const KEPT_TIME: f64 = 3000.0;

/// Most entries `possible_bullet_data` keeps before it drops the oldest.
///
/// Original: literals in `$АрAсT0`, game/scripts/frame2.js:31551–31554
const MOST_ENTRIES: usize = 1000;

/// Debug text when the list holds too many entries.
///
/// Original: `$MlopМ`, game/_strings.js
const TOO_MANY_POSSIBLE_BULLETS: &str = "too many possible bullets!";

/// Remember where projectile `bullet` of another player is now, after
/// dropping the entries older than 3 seconds and those beyond 1000.
/// `clock` is `getTimer()`. `None` where the original throws on a
/// missing projectile.
///
/// Original: `$АрAсT0`, game/scripts/frame2.js:31543–31574
/// Flash: `RegisterPossibleBullet`, `flash/pb2_re34_fla/MainTimeline.as:28587`
#[expect(
    clippy::float_cmp,
    clippy::collapsible_if,
    reason = "Keep the original exact comparisons and nested tests"
)]
pub(crate) fn register_possible_bullet(
    state: &mut State,
    world: &World,
    events: &mut Events,
    bullet: f64,
    clock: &mut impl FnMut() -> f64,
) -> Option<()> {
    if state.mp_mode {
        if state.mp_favor_the_shooter {
            if projectile(world, bullet)?.master != state.mp_myid {
                let now = clock();
                while let Some(oldest) = state.possible_bullet_data.first() {
                    let is_dropped = oldest.timer < now - KEPT_TIME
                        || state.possible_bullet_data.len() > MOST_ENTRIES;
                    if !is_dropped {
                        break;
                    }
                    if state.possible_bullet_data.len() > MOST_ENTRIES {
                        events.debug_trace(TOO_MANY_POSSIBLE_BULLETS);
                    }
                    state.possible_bullet_data.remove(0);
                }
                let registered = projectile(world, bullet)?;
                state.possible_bullet_data.push(PossibleBullet {
                    position_horizontal: registered.position_horizontal,
                    position_vertical: registered.position_vertical,
                    current_frame: registered.current_frame,
                    master: registered.master,
                    timer: now,
                });
            }
        }
    }
    Some(())
}
