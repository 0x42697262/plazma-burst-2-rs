use crate::{Horizontal, Milliseconds, Vertical, World};

/// Draw sites for a single unarmed offline player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrawSite {
    /// game/scripts/frame2.js:24477 and `flash/pb2_re34_fla/MainTimeline.as:22592`.
    Impact,
    /// game/scripts/frame2.js:33902 and `flash/pb2_re34_fla/MainTimeline.as:30077`.
    Target,
    /// game/scripts/frame2.js:36815 and `flash/pb2_re34_fla/MainTimeline.as:32904–32948`.
    Footstep,
    /// Landing effects, identified by source line and column.
    Effect(u16, u16),
}

/// One observed half-open random value paired with its origin.
#[derive(Debug, Clone, Copy)]
pub struct RecordedDraw {
    /// Call site recorded by the browser.
    pub site: DrawSite,
    /// Returned browser value.
    pub value: f64,
}

/// First unconsumed or mismatched draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderError {
    /// Zero-based draw index.
    pub index: usize,
    /// Site requested by physics, or none after the last draw.
    pub required: Option<DrawSite>,
    /// Site in the trace, or none if exhausted.
    pub supplied: Option<DrawSite>,
}

/// Contact history in original point order.
/// game/scripts/frame2.js:7789–7790 and `flash/pb2_re34_fla/MainTimeline.as:9910–9911`.
#[derive(Default, Debug, Clone, Copy)]
pub(super) struct Impacts {
    pub(super) contacts: [u8; 8],
    pub(super) requests: usize,
    pub(super) pain_after: Option<usize>,
}

impl Impacts {
    /// game/scripts/frame2.js:25454–25457 and `flash/pb2_re34_fla/MainTimeline.as:23263–23270`.
    pub(super) fn begin(&mut self, slot: usize) {
        if let Some(state) = self.contacts.get_mut(slot) {
            *state = match *state {
                1 => 2,
                _ => 0,
            };
        }
    }

    /// game/scripts/frame2.js:24444–24477,24511–24517,7785–7802 and `flash/pb2_re34_fla/MainTimeline.as:22563–22592,22631–22636,9909–9918`.
    pub(super) fn contact(&mut self, slot: usize, speed: f64) {
        let foot = matches!(slot, 1 | 2);
        if (foot || matches!(slot, 0 | 5 | 7))
            && let Some(state) = self.contacts.get_mut(slot)
            && *state == 0
        {
            *state = 1;
            if foot && speed > 7.0 {
                self.requests += 1;
            }
        }
    }
}

impl World {
    /// Last usable pointer, retained over raw origin events.
    /// `game/scripts/frame2.js:38330–38334` and `flash/pb2_re34_fla/MainTimeline.as:34218–34222`.
    #[must_use]
    pub fn pointer(&self) -> crate::Offset {
        self.pointer
    }

    /// Filter, aim and follow in game/scripts/frame2.js:38330–38334,38641–38645.
    /// `flash/pb2_re34_fla/MainTimeline.as:34218–34222,34544–34545`.
    pub(crate) fn advance_pointer(
        &mut self,
        elapsed: Milliseconds,
        horizontal: Horizontal,
        vertical: Vertical,
        pointer: crate::Offset,
    ) -> bool {
        let speed = self.time().speed();
        if pointer.horizontal != 0. || pointer.vertical != 0. {
            self.pointer = pointer;
        }
        let pointer = self.pointer;
        self.aim_at(crate::Offset {
            horizontal: pointer.horizontal - self.camera.horizontal,
            vertical: pointer.vertical - self.camera.vertical,
        });
        let step = self.advance(elapsed, horizontal, vertical);
        let [toe, _, _, _] = self.body();
        self.camera = crate::follow_camera(self.camera, toe.position, pointer, speed);
        step
    }

    #[cfg(test)]
    pub(crate) fn strike_state(&self) -> (bool, f64, f64) {
        let (ready, phase) = self.swings.counters();
        (self.player.attacking, ready, phase)
    }

    /// Check draw order for unarmed offline motion without enemies.
    /// Target bypass and swing ordering in game/scripts/frame2.js:33902,35510,35803–35837.
    /// See `flash/pb2_re34_fla/MainTimeline.as:32010–32044`.
    /// Idle target search consumes one value even when there is no second player.
    /// Camera at game/scripts/frame2.js:38332–38333,38641–38645 and
    /// `flash/pb2_re34_fla/MainTimeline.as:34544–34545`.
    /// Sound selection has no feedback into motion in this scope.
    /// game/scripts/frame2.js:24477,33902–33913,36815 and
    /// `flash/pb2_re34_fla/MainTimeline.as:22592,30077–30084,32904–32948`.
    ///
    /// # Errors
    /// Incorrect, missing, extra or invalid draws leave the motion unchanged.
    pub fn tick(
        &mut self,
        elapsed: Milliseconds,
        horizontal: Horizontal,
        vertical: Vertical,
        pointer: crate::Offset,
        draws: &[RecordedDraw],
    ) -> Result<(), OrderError> {
        let mut next = self.clone();
        let step = next.advance_pointer(elapsed, horizontal, vertical, pointer);
        let mut requests = Requests { draws, index: 0 };
        for index in 0..=next.impacts.requests {
            if next.impacts.pain_after == Some(index) {
                requests.take(DrawSite::Effect(16875, 58))?;
            }
            if index < next.impacts.requests {
                requests.take(DrawSite::Impact)?;
            }
        }
        if !self.player.attacking {
            requests.take(DrawSite::Target)?;
        }
        if next.player.status.landed {
            requests.landing()?;
        }
        let speed = self.time().speed();
        let swinging = self.swinging();
        if next.swings.replay(speed, swinging, None).is_err() {
            let site = next.swings.origin();
            let value = requests.take(site)?;
            next.swings
                .replay(speed, swinging, Some(value))
                .map_err(|_| OrderError {
                    index: requests.index,
                    required: Some(site),
                    supplied: Some(site),
                })?;
        }
        if step {
            requests.take(DrawSite::Footstep)?;
        }
        if let Some(extra) = draws.get(requests.index) {
            return Err(OrderError {
                index: requests.index,
                required: None,
                supplied: Some(extra.site),
            });
        }
        next.draw_count = next.draw_count.wrapping_add(draws.len());
        *self = next;
        Ok(())
    }
}

#[cfg(test)]
impl World {
    /// Original slot order for player contacts in game/scripts/frame2.js:24468–24477,24511–24517,25454–25457
    /// and `flash/pb2_re34_fla/MainTimeline.as:22563–22592,22631–22636,23263–23270`.
    pub(crate) fn contact_states(&self) -> [u8; 8] {
        self.impacts.contacts
    }
}

struct Requests<'draws> {
    draws: &'draws [RecordedDraw],
    index: usize,
}

impl Requests<'_> {
    fn take(&mut self, site: DrawSite) -> Result<f64, OrderError> {
        let draw = self.draws.get(self.index);
        if let Some(draw) = draw
            && draw.site == site
            && (0.0..1.0).contains(&draw.value)
        {
            self.index = self.index.saturating_add(1);
            return Ok(draw.value);
        }
        Err(OrderError {
            index: self.index,
            required: Some(site),
            supplied: draw.map(|value| value.site),
        })
    }

    /// Offline fall effects from `game/scripts/frame2.js:23958,6705–6718,6154–6155,6325,6620–6661,16875`
    /// and `flash/pb2_re34_fla/MainTimeline.as:22179–22214,8932–8963,9326–9359,16421–16578`.
    fn landing(&mut self) -> Result<(), OrderError> {
        const GROUPS: usize = 5;
        const DROPS: usize = 3;
        const EXTRA: f64 = 0.9;
        for column in [26, 61, 80] {
            self.take(DrawSite::Effect(23958, column))?;
        }
        for _ in 0..GROUPS {
            for _ in 0..DROPS {
                for (line, column) in [(6154, 33), (6155, 26), (6620, 13), (6622, 13), (6623, 13)] {
                    self.take(DrawSite::Effect(line, column))?;
                }
                if self.take(DrawSite::Effect(6628, 9))? > EXTRA {
                    for line in [6630, 6631] {
                        self.take(DrawSite::Effect(line, 13))?;
                    }
                }
                self.take(DrawSite::Effect(6636, 24))?;
            }
            for (line, column) in [(6325, 26), (6649, 13), (6650, 13), (6652, 13)] {
                self.take(DrawSite::Effect(line, column))?;
            }
            if self.take(DrawSite::Effect(6656, 9))? > EXTRA {
                for line in [6658, 6659] {
                    self.take(DrawSite::Effect(line, 13))?;
                }
            }
        }
        self.take(DrawSite::Effect(16875, 58))?;
        Ok(())
    }
}

#[test]
fn landing_draw_equality_skips_both_optional_effect_pairs() {
    use alloc::vec::Vec;
    const THRESHOLD: f64 = 0.9;
    let mut draws = Vec::new();
    let mut supply = |line, column| {
        draws.push(RecordedDraw {
            site: DrawSite::Effect(line, column),
            value: THRESHOLD,
        });
    };
    for column in [26, 61, 80] {
        supply(23958, column);
    }
    for _ in 0..3 {
        for (line, column) in [
            (6154, 33),
            (6155, 26),
            (6620, 13),
            (6622, 13),
            (6623, 13),
            (6628, 9),
            (6636, 24),
        ] {
            supply(line, column);
        }
    }
    for (line, column) in [(6325, 26), (6649, 13), (6650, 13), (6652, 13), (6656, 9)] {
        supply(line, column);
    }
    let mut requests = Requests {
        draws: &draws,
        index: 0,
    };
    assert_eq!(
        requests.landing(),
        Err(OrderError {
            index: draws.len(),
            required: Some(DrawSite::Effect(6154, 33)),
            supplied: None,
        })
    );
}
