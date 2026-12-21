mod tuning;

use crate::{
    OfflineTime,
    character::tuning::{FLOOR_OVERLAP, GRAVITY},
};

/// A short vertical drop from rest above the interior of a stationary floor.
/// Coordinates increase downward. Only the top face is modeled, with no side
/// contacts, impact damage, input or other characters.
#[derive(Clone, Copy, Debug)]
pub struct FloorFall {
    horizontal: f64,
    vertical: f64,
    downward_speed: f64,
    floor_top: f64,
    is_grounded: bool,
    #[cfg(feature = "wall-grid")]
    coverage: Option<crate::WallCoverage>,
}

impl FloorFall {
    /// Place the feet above the floor before the first tick.
    /// Invalid or non-finite scene coordinates have no initial state.
    #[must_use]
    pub fn new(horizontal: f64, vertical: f64, floor_top: f64) -> Option<Self> {
        if !horizontal.is_finite()
            || !vertical.is_finite()
            || !floor_top.is_finite()
            || vertical >= floor_top
        {
            return None;
        }
        Some(Self {
            horizontal,
            vertical,
            floor_top,
            downward_speed: 0.0,
            is_grounded: false,
            #[cfg(feature = "wall-grid")]
            coverage: None,
        })
    }

    /// Start over a positive-size floor and query its grid cell before collision.
    /// Only the interior top face is supported in this scene.
    #[cfg(feature = "wall-grid")]
    #[must_use]
    pub fn in_grid(
        horizontal: f64,
        vertical: f64,
        grid: crate::WallGrid,
        floor: crate::Rectangle,
    ) -> Option<Self> {
        if horizontal <= floor.left || horizontal >= floor.left + floor.width {
            return None;
        }
        let mut body = Self::new(horizontal, vertical, floor.top)?;
        body.coverage = Some(grid.coverage(floor)?);
        Some(body)
    }

    /// Whether the floor is eligible for an exact contact check at this position.
    /// A directly supplied plane is always eligible.
    /// Port of game/scripts/frame2.js:36060–36072.
    #[must_use]
    pub fn has_floor_candidate(&self) -> bool {
        #[cfg(feature = "wall-grid")]
        if let Some(coverage) = self.coverage {
            return coverage.contains_candidate(
                self.horizontal,
                self.vertical - crate::character::tuning::QUERY_HEIGHT,
            );
        }
        true
    }

    /// Integrate with the old velocity, then apply gravity and resolve contact.
    /// Port of game/scripts/frame2.js:33276–33279,36015–36020,23682–23685,23708–23711,24064–24076.
    ///
    /// # Quirk
    /// The feet rest one unit inside the floor. The browser trace in
    /// `floor_contact_matches_every_browser_sample` pins this offset.
    pub fn advance(&mut self, time: OfflineTime) {
        self.vertical += self.downward_speed * time.speed();
        self.downward_speed += GRAVITY * time.speed();
        self.is_grounded = self.has_floor_candidate() && self.vertical >= self.floor_top;
        if self.is_grounded {
            self.downward_speed = 0.0;
            self.vertical = self.floor_top + FLOOR_OVERLAP;
        }
    }

    /// Horizontal and vertical coordinates of the feet in world units.
    #[must_use]
    pub fn position(self) -> (f64, f64) {
        (self.horizontal, self.vertical)
    }

    /// Horizontal and vertical speed per unit of simulation time.
    #[must_use]
    pub fn velocity(self) -> (f64, f64) {
        (0.0, self.downward_speed)
    }

    /// Whether the most recent tick resolved a floor contact.
    #[must_use]
    pub fn is_grounded(self) -> bool {
        self.is_grounded
    }
}

#[cfg(feature = "player-motion")]
mod motion;
#[cfg(feature = "player-motion")]
pub(crate) mod movement;
#[cfg(feature = "player-motion")]
pub use crate::character::motion::{Equipment, Horizontal, Vertical, World};

#[cfg(feature = "player-motion")]
mod footstep;
#[cfg(feature = "player-motion")]
pub use crate::character::footstep::{Armor, DrawError, Footstep};

#[cfg(feature = "player-motion")]
mod input;
#[cfg(feature = "player-motion")]
pub use crate::character::input::{MovementInput, MovementKey};

#[cfg(feature = "player-motion")]
mod swing;
#[cfg(feature = "player-motion")]
pub use crate::character::swing::{BladeSounds, SWINGS};

#[cfg(all(feature = "authored-world", feature = "player-motion"))]
pub use crate::character::motion::{DrawSite, OrderError, RecordedDraw};
