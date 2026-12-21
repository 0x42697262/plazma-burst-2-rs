use crate::{Horizontal, Vertical};

/// Movement key group after resolving the original keyboard aliases.
#[derive(Clone, Copy, Debug)]
pub enum MovementKey {
    /// A or left arrow.
    Left,
    /// D or right arrow.
    Right,
    /// W, space or up arrow.
    Jump,
    /// S or down arrow.
    Crouch,
    /// `KeyX` input.
    Limp,
    /// `KeyC` input.
    Kinetic,
    /// `KeyZ` input.
    Toggle,
    /// `PageUp` input.
    Enable,
    /// `PageDown` input.
    Disable,
}

/// Aliases share a single flag in game/scripts/frame2.js:4735–4738.
#[derive(Default, Clone, Copy, Debug)]
struct Pair {
    first: bool,
    second: bool,
}

/// Offline movement keys, including the jump press retained across a quick release.
#[derive(Default, Clone, Copy, Debug)]
pub struct MovementInput {
    horizontal: Pair,
    vertical: Pair,
    jump_pending: bool,
    pub(crate) limp: bool,
    pub(crate) kinetic: bool,
    pub(crate) command: Option<MovementKey>,
}

impl MovementInput {
    /// Port of game/scripts/frame2.js:27189–27192,27213–27217,27396–27397,27793–27800.
    /// Offline controls in game/scripts/frame2.js:27402–27406,27442–27446,27461–27465,27494–27496,27806–27811,27825–27826.
    /// See `flash/pb2_re34_fla/MainTimeline.as:25072–25170,25415–25432`.
    pub fn set(&mut self, key: MovementKey, pressed: bool) {
        match key {
            MovementKey::Limp => self.limp = pressed,
            MovementKey::Kinetic => self.kinetic = pressed,
            MovementKey::Toggle | MovementKey::Enable | MovementKey::Disable => {
                if !pressed {
                    self.command = None;
                } else if self.command.is_none() {
                    self.command = Some(key);
                }
            }
            MovementKey::Left => self.horizontal.first = pressed,
            MovementKey::Right => self.horizontal.second = pressed,
            MovementKey::Jump => {
                self.vertical.first = pressed;
                self.jump_pending |= pressed;
            }
            MovementKey::Crouch => self.vertical.second = pressed,
        }
    }

    /// Port of game/scripts/frame2.js:38290–38296,33851–33867,42097–42101.
    /// Sample once per player update. Left and jump have priority.
    pub fn sample(&mut self) -> (Horizontal, Vertical) {
        let horizontal = match (self.horizontal.first, self.horizontal.second) {
            (true, _) => Horizontal::Left,
            (false, true) => Horizontal::Right,
            (false, false) => Horizontal::Neutral,
        };
        let vertical = match (
            self.vertical.first || self.jump_pending,
            self.vertical.second,
        ) {
            (true, _) => Vertical::Jump,
            (false, true) => Vertical::Crouch,
            (false, false) => Vertical::Neutral,
        };
        self.jump_pending = false;
        (horizontal, vertical)
    }
}
