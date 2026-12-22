//! What the map loader does on screen, in the user interface and on the
//! network. None of it is read by the simulation; the properties the
//! loader writes on the objects it shows are kept in
//! [`crate::map_load::level::Level`].
use crate::map_load::level::ClipRef;
use alloc::vec::Vec;

/// One loader event, in the order the original performs it.
#[derive(Debug, Clone, PartialEq)]
pub enum MapEvent {
    /// `Mouse.hide()` or `Mouse.show()` (frame2.js:10592–10595).
    MouseVisible(bool),
    /// `setTimeout(…, 2000)` (10597–10607): after two seconds, award
    /// badge 23 in multiplayer, or 24 when a custom map is forced.
    BadgeTimer,
    /// The blood overlays `pb0` to `pb4` are set to the blood mode's frame
    /// and hidden (20532–20566), then faded out (10664–10665).
    BloodOverlaysReset,
    /// The shape that holds background drawings, `m_shape`, and the front
    /// one are made (10680–10689).
    BackgroundShapesMade,
    /// The loader's deadline passed in multiplayer: the connection is
    /// closed (`$ММ.$рОеAо()`, 10709–10710).
    Disconnect,
    /// A background is drawn into the shape a [`ClipRef`] or the front
    /// or back background shape names (10787–11054).
    Background {
        /// The background's index in `bgx`.
        index: f64,
        /// It is drawn in front of the characters.
        foreground: bool,
        /// The sprite it is drawn into, when not a background shape.
        sprite: Option<ClipRef>,
        /// The tile's offset, `u` and `v` (10841–10860).
        offset: (f64, f64),
    },
    /// The debugging NaN watch on a region's `x` and `y` (11195–11199).
    NanTracking(f64),
    /// A clip is made and added to the display list.
    ClipMade(ClipRef),
    /// The `origin` marker of a vehicle clip is hidden.
    VehicleOriginHidden(ClipRef),
    /// The name label `gui` of a vehicle clip is hidden.
    VehicleGuiHidden(ClipRef),
    /// The assembly of a barrel clip placed its ten glass pieces
    /// (spritesheets.js:1820–1829).
    BarrelGlass {
        /// The barrel's index.
        barrel: f64,
        /// The pieces' offsets.
        offsets: Vec<(f64, f64)>,
    },
    /// `ChatNewMsg` reports a box with an attribute that is not a number
    /// (10777).
    WallError {
        /// The box index.
        index: f64,
        /// Its `x`, `y`, `w` and `h`.
        values: [f64; 4],
    },
}
