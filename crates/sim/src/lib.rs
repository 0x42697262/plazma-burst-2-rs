//! Deterministic simulation rules using core and portable numeric operations.
//! The host supplies measured inputs. No clock or platform state is read here.
#![no_std]
#![forbid(unsafe_code)]

#[cfg(feature = "offline-time")]
mod time;

#[cfg(feature = "offline-time")]
pub use crate::time::{Milliseconds, OfflineTime};

#[cfg(feature = "floor-fall")]
mod character;

#[cfg(feature = "floor-fall")]
pub use crate::character::FloorFall;

#[cfg(feature = "wall-grid")]
mod grid;

#[cfg(feature = "wall-grid")]
pub use crate::grid::{Rectangle, WallCoverage, WallGrid};

#[cfg(feature = "player-motion")]
pub use crate::character::{
    Armor, BladeSounds, DrawError, Equipment, Footstep, Horizontal, MovementInput, MovementKey,
    SWINGS, Vertical, World,
};

#[cfg(feature = "bones")]
mod bone;
#[cfg(feature = "bones")]
pub use crate::bone::{
    Atom, Bend, LimbPose, Offset, PhysicsQuality, Transform, arm_pose, leg_pose,
};

#[cfg(feature = "spawn-pose")]
mod spawn;
#[cfg(feature = "spawn-pose")]
pub use crate::spawn::{Clip, SpawnPose};

#[cfg(feature = "player-motion")]
mod view;
#[cfg(feature = "player-motion")]
pub use crate::view::{Rate, Schedule, ViewSamples, follow_camera};

#[cfg(feature = "authored-world")]
extern crate alloc;

#[cfg(feature = "authored-world")]
mod level;

#[cfg(feature = "authored-world")]
pub use crate::level::{Atoms, Constraints, Ledge, Level, Spawn};

#[cfg(any(feature = "player-motion", feature = "authored-world"))]
mod skeleton;

#[cfg(all(feature = "authored-world", feature = "player-motion"))]
pub use crate::character::{DrawSite, OrderError, RecordedDraw};
