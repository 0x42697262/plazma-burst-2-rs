use crate::{Milliseconds, Offset};
use pb2_js_number::js_round;

/// Original settings from game/scripts/main.js:139–143 and frame2.js:2882.
#[derive(Default, Clone, Copy, Debug)]
pub enum Rate {
    /// First setting.
    Twenty,
    /// Second setting.
    Thirty,
    /// Third setting and fresh profile default.
    #[default]
    Sixty,
}

/// Port of game/scripts/main.js:139–149.
const SECOND: f64 = 1000.;
/// Port of game/scripts/main.js:140.
const LOW: f64 = 20.;
/// Port of game/scripts/main.js:141.
const NORMAL: f64 = 30.;
/// Port of game/scripts/main.js:142.
const HIGH: f64 = 60.;

/// Render callbacks can arrive faster than player logic.
#[derive(Default, Clone, Copy, Debug)]
pub struct Schedule {
    deadline: f64,
    last: u32,
}

impl Schedule {
    /// Port of game/scripts/main.js:62,90–100,139–149.
    /// Return elapsed time once, skipping deadlines crossed during a stall.
    pub fn poll(&mut self, now: Milliseconds, rate: Rate) -> Option<Milliseconds> {
        let time = f64::from(now.0);
        if time < self.deadline {
            return None;
        }
        let frequency = match rate {
            Rate::Twenty => LOW,
            Rate::Thirty => NORMAL,
            Rate::Sixty => HIGH,
        };
        self.deadline = self.deadline.max(time - SECOND);
        while self.deadline <= time {
            self.deadline += SECOND / frequency;
        }
        let elapsed = now.0.saturating_sub(self.last);
        self.last = now.0;
        Some(Milliseconds(elapsed))
    }
}

/// Port of game/scripts/frame2.js:2158–2159.
pub(crate) const CENTER: Offset = Offset {
    horizontal: 400.,
    vertical: 200.,
};
/// Port of game/scripts/frame2.js:38643–38644.
const INERTIA: f64 = 10.;
/// Port of game/scripts/flash.js:61.
const LIMIT: f64 = 2.;

/// Smooth local camera at unit zoom without shake, in screen translation units.
/// Port of game/scripts/frame2.js:5415–5422,38641–38645.
#[must_use]
pub fn follow_camera(previous: Offset, toe: Offset, pointer: Offset, speed: f64) -> Offset {
    let axis = |old: f64, point: f64, cursor: f64, center: f64| {
        let desired = -point + center - cursor.clamp(0., center + center) + center;
        js_round((desired + old * INERTIA / speed) / (1. + INERTIA / speed))
    };
    Offset {
        horizontal: axis(
            previous.horizontal,
            toe.horizontal,
            pointer.horizontal,
            CENTER.horizontal,
        ),
        vertical: axis(
            previous.vertical,
            toe.vertical,
            pointer.vertical,
            CENTER.vertical,
        ),
    }
}

/// Two physics samples for drawing the camera and all body points together.
#[derive(Clone, Copy, Debug, Default)]
pub struct ViewSamples {
    previous: Option<Milliseconds>,
    last: Option<Milliseconds>,
}

impl ViewSamples {
    /// Whether both interpolation samples are available (game/scripts/frame2.js:25019).
    #[must_use]
    pub fn ready(self) -> bool {
        self.previous.is_some()
    }
    /// Port of game/scripts/frame2.js:25779–25809 for strictly increasing timestamps.
    pub fn record(&mut self, time: Milliseconds) {
        if self.last.is_none_or(|last| time.0 > last.0) {
            self.previous = self.last;
            self.last = Some(time);
        }
    }

    /// Port of game/scripts/frame2.js:25011–25052 and flash.js:748–756.
    /// At the latest tick boundary the previous pose is displayed. A late
    /// render can extrapolate up to one interval beyond the latest pose.
    #[must_use]
    pub fn sample(self, now: Milliseconds, previous: Offset, current: Offset) -> Offset {
        let (Some(first), Some(last)) = (self.previous, self.last) else {
            return current;
        };
        let phase = ((f64::from(now.0) - f64::from(last.0))
            / (f64::from(last.0) - f64::from(first.0)))
        .min(LIMIT);
        let blend = |old: f64, new: f64| new * phase + old * (1. - phase);
        Offset {
            horizontal: blend(previous.horizontal, current.horizontal),
            vertical: blend(previous.vertical, current.vertical),
        }
    }
}

/// The first update at zero must advance past zero (game/scripts/main.js:139–149).
/// Run it in a worker so a broken deadline cannot stall the integration suite.
#[cfg(all(test, not(target_family = "wasm")))]
#[test]
fn twenty_hertz_deadline_advances_from_zero() -> Result<(), &'static str> {
    extern crate std;
    use std::{sync::mpsc, thread, time::Duration};
    const WATCHDOG: Duration = Duration::from_secs(5);
    const PERIOD: u32 = 50;
    let (send, receive) = mpsc::channel();
    let worker = thread::Builder::new()
        .spawn(move || {
            let mut clock = Schedule::default();
            let updates = [0, PERIOD - 1, PERIOD].map(|now| {
                clock
                    .poll(Milliseconds(now), Rate::Twenty)
                    .map(|elapsed| elapsed.0)
            });
            send.send(updates)
        })
        .map_err(|_| "scheduler worker")?;
    let updates = receive
        .recv_timeout(WATCHDOG)
        .map_err(|_| "deadline failed to advance")?;
    worker
        .join()
        .map_err(|_| "worker failed")?
        .map_err(|_| "result lost")?;
    assert_eq!(updates, [Some(0), None, Some(PERIOD)]);
    Ok(())
}
