mod blades;
mod body;
#[cfg(feature = "authored-world")]
mod draws;
mod hands;
mod legs;
mod rig;
mod stability;
mod status;
mod surface;
#[cfg(feature = "authored-world")]
pub use crate::character::motion::draws::{DrawSite, OrderError, RecordedDraw};
mod walls;
use crate::{
    Atoms, Constraints, Milliseconds, OfflineTime, Offset, PhysicsQuality, Rectangle, WallGrid,
    character::{movement, tuning},
};
use core::f64::consts::PI;

/// Local player loadout for the movement multipliers only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Equipment {
    /// A weapon is selected.
    Armed,
    /// The local player has selected slot minus one.
    EmptyHands,
}

/// Horizontal component of the sampled player command.
#[derive(Debug, Clone, Copy)]
pub enum Horizontal {
    /// Negative world direction.
    Left,
    /// Both movement keys released.
    Neutral,
    /// Positive world direction.
    Right,
}

/// Vertical component of the sampled player command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Vertical {
    /// Upward command, including held input.
    Jump,
    /// No vertical command.
    Neutral,
    /// Downward command.
    Crouch,
}

#[derive(Debug, Clone, Copy)]
struct Player {
    status: status::Status,
    equipment: Equipment,
    horizontal: f64,
    vertical: f64,
    across: f64,
    down: f64,
    stand: bool,
    sit: f64,
    moving_speed: f64,
    phase: f64,
    gait: f64,
    waiting: f64,
    target: Option<Offset>,
    side: f64,
    aim: f64,
    attacking: bool,
    charge: f64,
    swing: f64,
    stability: f64,
}

/// Offline world for one player and static authored geometry.
/// Shares immutable authored geometry between transactional ticks.
/// The caller supplies commands after input mapping. The selected solver determines joint and surface responses.
#[derive(Debug, Clone)]
pub struct World {
    player: Player,
    clock: OfflineTime,
    controls: crate::MovementInput,
    energy: f64,
    shifted: bool,
    level: alloc::sync::Arc<crate::Level>,
    atoms: Atoms,
    links: Constraints,
    draw_count: usize,
    swings: crate::BladeSounds,
    ledges: alloc::sync::Arc<[crate::Ledge]>,
    activation_camera: Offset,
    pointer: Offset,
    awake: bool,
    camera: Offset,
    predict: bool,
    #[cfg(feature = "authored-world")]
    impacts: draws::Impacts,
    solver: rig::Solver,
    quality: PhysicsQuality,
}

impl World {
    /// Offline time energy in game/scripts/frame2.js:38418–38442.
    const CAPACITY: f64 = 100.;
    /// Single living player in game/scripts/frame2.js:27405–27486,27809–27811.
    /// See `flash/pb2_re34_fla/MainTimeline.as:25076–25160,25419–25422`.
    pub fn controls(&mut self, input: crate::MovementInput) {
        const COST: f64 = 10.;
        if self.controls.command.is_none() {
            match input.command {
                Some(crate::MovementKey::Disable) => self.shifted = false,
                Some(crate::MovementKey::Toggle) if self.shifted => self.shifted = false,
                Some(crate::MovementKey::Toggle | crate::MovementKey::Enable)
                    if !self.shifted && self.energy > COST =>
                {
                    self.energy -= COST;
                    self.shifted = true;
                }
                _ => {}
            }
        }
        self.controls = input;
    }
    /// State copied in game/scripts/frame2.js:37374–37377.
    #[must_use]
    pub fn limp(&self) -> bool {
        self.controls.limp
    }
    /// Recorded slow motion state at the tick boundary.
    #[must_use]
    pub fn shift_state(&self) -> (bool, bool, f64) {
        (self.shifted, self.controls.command.is_some(), self.energy)
    }
    /// Port of game/scripts/frame2.js:38418–38442.
    /// See `flash/pb2_re34_fla/MainTimeline.as:34276–34303`.
    fn update_energy(&mut self, speed: f64) {
        const DRAIN: f64 = 0.4;
        const REGEN: f64 = 0.2;
        if self.energy <= 0. {
            self.shifted = false;
        }
        if self.shifted {
            self.energy -= DRAIN * speed;
        } else {
            self.energy = (self.energy + REGEN * speed).min(Self::CAPACITY);
        }
    }

    /// Initialize the local player before contact. Camera translation follows
    /// game/scripts/frame2.js:12438–12439 and `flash/pb2_re34_fla/MainTimeline.as:13737–13738`.
    #[must_use]
    pub fn new(
        grid: WallGrid,
        floor: Rectangle,
        feet: (f64, f64),
        equipment: Equipment,
    ) -> Option<Self> {
        if !feet.0.is_finite() || !feet.1.is_finite() {
            return None;
        }
        grid.coverage(floor)?;
        Some(Self {
            player: Player {
                status: status::Status::default(),
                equipment,
                horizontal: feet.0,
                vertical: feet.1,
                across: 0.,
                down: 0.,
                stand: false,
                sit: 0.,
                moving_speed: 0.,
                phase: 0.,
                gait: 0.,
                waiting: 0.,
                target: None,
                side: 1.,
                aim: 0.,
                attacking: false,
                charge: 0.,
                swing: 0.,
                stability: 1.,
            },
            clock: OfflineTime::default(),
            controls: crate::MovementInput::default(),
            energy: Self::CAPACITY,
            shifted: false,
            level: alloc::sync::Arc::new(crate::Level::indexed(
                crate::Spawn {
                    horizontal: feet.0,
                    vertical: feet.1,
                    speed_horizontal: 0.,
                    speed_vertical: 0.,
                },
                alloc::vec![floor],
                grid,
            )?),
            atoms: crate::Spawn {
                horizontal: feet.0,
                vertical: feet.1,
                speed_horizontal: 0.,
                speed_vertical: 0.,
            }
            .atoms(),
            links: Constraints::default(),
            draw_count: 0,
            swings: crate::BladeSounds::default(),
            ledges: alloc::sync::Arc::from([]),
            pointer: Offset {
                horizontal: 0.,
                vertical: 0.,
            },
            activation_camera: crate::Offset {
                horizontal: 0.,
                vertical: 0.,
            },
            awake: false,
            camera: Offset {
                horizontal: crate::view::CENTER.horizontal - feet.0,
                vertical: crate::view::CENTER.vertical - feet.1,
            },
            predict: true,
            #[cfg(feature = "authored-world")]
            impacts: draws::Impacts::default(),
            solver: rig::Solver::Targets,
            quality: PhysicsQuality::Full,
        })
    }

    /// Apply prior speed and return whether a footstep needs a random sound choice.
    /// Port of game/scripts/frame2.js:36015–36021,36060–36072,36743,36874–36875,38489,41605. See `flash/pb2_re34_fla/MainTimeline.as:32212–32247,32885–32903,32977–32979,34304–34316`.
    pub fn advance(
        &mut self,
        elapsed: Milliseconds,
        horizontal: Horizontal,
        vertical: Vertical,
    ) -> bool {
        #[cfg(feature = "authored-world")]
        {
            self.impacts.requests = 0;
            self.impacts.pain_after = None;
        }
        self.player.status.elapsed += f64::from(elapsed.0);
        self.player.status.landed = false;
        self.atoms.update_cells();
        let speed = self.clock.speed();
        self.update_energy(speed);
        if matches!(self.solver, rig::Solver::Intact | rig::Solver::Surface) {
            self.solve_rig(speed);
        }
        #[cfg(feature = "authored-world")]
        if self.solver == rig::Solver::Spawn {
            self.spawn_physics(speed);
            self.solver = rig::Solver::Surface;
        }
        self.player.status.regenerate(speed);
        self.awake = true;
        self.blade_motion(speed);
        self.player.horizontal += self.player.across * speed;
        self.player.vertical += self.player.down * speed;
        self.player.down += tuning::GRAVITY * speed;
        self.player.stand = false;
        let overhead = self.player.stability >= 0. && self.contacts(horizontal, vertical, speed);
        self.update_aim();
        let mut needs_draw = false;
        if self.player.stability > 0. {
            if self.player.stability < 0.2 {
                self.tuck_unsteady();
            }
            self.posture(vertical, speed, overhead);
            self.update_body(speed);
            self.player.moving_speed = self.direction(horizontal);

            if self.player.stand {
                self.ground_legs(speed);
                if vertical == Vertical::Jump && !overhead {
                    self.jump();
                    self.jump_legs(speed);
                }
                if self.player.moving_speed != 0. {
                    needs_draw = self.walk(speed);
                }
            } else {
                self.air_legs(speed);
                if self.player.across * self.player.moving_speed < movement::STEERING_LIMIT {
                    self.player.across += self.player.moving_speed * movement::STEERING * speed;
                }
            }
        } else {
            self.follow_ragdoll();
        }
        self.player.status.recover();

        if self.player.attacking {
            self.strike_pose(speed);
        } else if self.player.equipment == Equipment::EmptyHands && self.player.stability > -1. {
            self.update_hands(speed);
        }
        self.recover_stability(speed, horizontal);
        if self.solver == rig::Solver::Free && self.quality == PhysicsQuality::Full {
            self.move_atoms(speed);
        }
        self.player.status.reveal();
        self.activate_ledges();
        self.clock.advance_scaled(elapsed, self.shifted);
        needs_draw
    }

    /// Horizontal braking at the first vertical contact in game/scripts/frame2.js:24008–24046.
    /// See `flash/pb2_re34_fla/MainTimeline.as:22217–22267`.
    fn brake(&mut self, speed: f64) {
        self.player.across += (0. - self.player.across / movement::DRAG) * speed;
        let brake = movement::BRAKING * speed;
        if self.player.across > brake {
            self.player.across -= brake;
        } else if self.player.across < -brake {
            self.player.across += brake;
        } else {
            self.player.across = 0.;
        }
    }

    /// Port of game/scripts/frame2.js:36580–36602.
    /// Offline mode tucks the airborne player even without a downward command.
    fn posture(&mut self, command: Vertical, speed: f64, overhead: bool) {
        if command == Vertical::Crouch || !self.player.stand || overhead {
            if self.player.sit < 1. {
                self.player.sit +=
                    tuning::GRAVITY / movement::SIT_MAX * speed * movement::TUCK_RATE;
                if self.player.stand {
                    self.player.vertical += tuning::GRAVITY * speed * movement::TUCK_RATE;
                }
            }
            self.player.sit = self.player.sit.min(1.);
        } else if self.player.sit > 0. {
            self.player.sit = (self.player.sit - movement::EXTEND_RATE * speed).max(0.);
        }
    }

    /// Port of game/scripts/frame2.js:36712–36734 and `flash/pb2_re34_fla/MainTimeline.as:32835–32853`.
    fn direction(&self, command: Horizontal) -> f64 {
        let mut direction = match command {
            Horizontal::Left => -1.,
            Horizontal::Neutral => 0.,
            Horizontal::Right => 1.,
        };
        if self.player.equipment == Equipment::EmptyHands {
            direction *= movement::UNARMED_SPEED;
        }
        if self.player.stability < 0.5 {
            direction *= 0.4;
        }
        direction
    }

    /// Port of game/scripts/frame2.js:36776–36794. See `flash/pb2_re34_fla/MainTimeline.as:21923–21934,32885–32895`.
    /// # Quirk
    /// The jump leaves stand set until the next motion integration.
    fn jump(&mut self) {
        self.player.down = movement::JUMP * self.player.stability;
        self.player.vertical -= 1.;
        if self.player.equipment == Equipment::EmptyHands {
            self.player.down -= movement::UNARMED_LIFT;
        }
        if (self.player.moving_speed > 0. && self.player.across > movement::RUNNING_THRESHOLD)
            || (self.player.moving_speed < 0. && self.player.across < -movement::RUNNING_THRESHOLD)
        {
            self.player.across += self.player.moving_speed;
        }
    }

    /// Port of game/scripts/frame2.js:36798–36815 up to the random draw.
    fn walk(&mut self, speed: f64) -> bool {
        let stride = movement::STRIDE - self.player.sit * movement::SIT_REDUCTION;
        self.player.across +=
            self.player.moving_speed * stride / movement::STRIDE * movement::ACCELERATION * speed;
        let delta = movement::PHASE_RATE * stride * self.player.moving_speed * speed;
        self.player.gait -= delta;
        self.player.phase -= delta;
        if self.player.phase.abs() > PI {
            self.player.phase -= PI.copysign(self.player.phase);
            return self.player.sit == 0.;
        }
        false
    }

    /// End-of-tick factors, used on the next step.
    #[must_use]
    pub fn time(&self) -> OfflineTime {
        self.clock
    }
    /// Feet in world coordinates, positive downward.
    #[must_use]
    pub fn position(&self) -> (f64, f64) {
        (self.player.horizontal, self.player.vertical)
    }
    /// Horizontal and vertical motion before the next integration.
    #[must_use]
    pub fn velocity(&self) -> (f64, f64) {
        (self.player.across, self.player.down)
    }
    /// Contact flag retained by `PlayerLogic`.
    #[must_use]
    pub fn is_standing(&self) -> bool {
        self.player.stand
    }
    /// Fraction of full leg tuck.
    #[must_use]
    pub fn sit(&self) -> f64 {
        self.player.sit
    }
    /// Movement input after the equipment multiplier.
    #[must_use]
    pub fn moving_speed(&self) -> f64 {
        self.player.moving_speed
    }
    /// Signed phase before the next footstep.
    #[must_use]
    pub fn step_phase(&self) -> f64 {
        self.player.phase
    }
}

impl World {
    /// Include free atom motion for full physics without external fields or joint corrections.
    #[must_use]
    pub fn with_free_atoms(mut self) -> Self {
        self.solver = rig::Solver::Free;
        self
    }

    /// Port of game/scripts/frame2.js:25160–25175,25381–25382.
    fn move_atoms(&mut self, speed: f64) {
        for point in crate::skeleton::Point::ALL {
            let mut atom = self.atoms.get(point);
            atom.position.horizontal += atom.velocity.horizontal * speed;
            atom.position.vertical += atom.velocity.vertical * speed;
            self.atoms.set(point, atom);
        }
    }
}

impl World {
    /// Sample a world-space pointer for subsequent offline steps.
    pub fn aim_at(&mut self, target: Offset) {
        if target.horizontal.is_finite() && target.vertical.is_finite() {
            self.player.target = Some(target);
        }
    }
    #[cfg(all(test, feature = "authored-world"))]
    pub(crate) fn target(&self) -> Option<Offset> {
        self.player.target
    }

    /// Horizontal clip scale from game/scripts/frame2.js:36364–36367,7920.
    #[must_use]
    pub fn side(&self) -> f64 {
        self.player.side
    }

    /// Aim in radians relative to downward from game/scripts/frame2.js:36383.
    #[must_use]
    pub fn aim(&self) -> f64 {
        self.player.aim
    }

    /// Port of game/scripts/frame2.js:36361–36368,36383 and `flash/pb2_re34_fla/MainTimeline.as:32546–32568`.
    fn update_aim(&mut self) {
        if let Some(target) = self.player.target {
            if self.player.stability > -0.1 {
                self.player.side = -1.;
                if target.horizontal > self.player.horizontal {
                    self.player.side = 1.;
                }
            }
            let [_, torso, _, _] = self.body();
            self.player.aim = pb2_js_number::js_atan2(
                target.horizontal - torso.position.horizontal,
                target.vertical - torso.position.vertical,
            );
        }
    }
}

impl World {
    /// Original simulation slots for observation between ticks.
    #[must_use]
    pub fn atoms(&self) -> &Atoms {
        &self.atoms
    }

    /// Links in connection order.
    #[must_use]
    pub fn links(&self) -> &Constraints {
        &self.links
    }

    /// Screen translation after the last complete dispatch.
    #[must_use]
    pub fn camera(&self) -> Offset {
        self.camera
    }

    /// Number of ordered draws accepted since map load.
    #[must_use]
    pub fn draw_count(&self) -> usize {
        self.draw_count
    }
}

#[cfg(test)]
mod tests;

impl World {
    pub(crate) fn with_ledges(mut self, level: &crate::Level) -> Self {
        self.ledges = level.ledges().collect();
        self.level = alloc::sync::Arc::new(level.clone());
        self
    }

    /// Player and generated handholds in game/scripts/frame2.js:4565,7045,33355,38755–38766
    /// and `flash/pb2_re34_fla/MainTimeline.as:9563,29753,34674–34685`.
    pub fn active_owners(&self) -> impl Iterator<Item = (usize, bool)> + '_ {
        const FIRST_LEDGE: usize = 4000;
        core::iter::once((0, self.awake)).chain(self.ledges.iter().enumerate().filter_map(
            move |(index, ledge)| {
                self.awake
                    .then_some((FIRST_LEDGE + index, self.ledge_active(*ledge)))
            },
        ))
    }
}

impl World {
    /// Unit zoom, static handholds, offline viewport before camera movement.
    /// game/scripts/frame2.js:2161–2162,38402–38405,38759–38766,40510 and
    /// `flash/pb2_re34_fla/MainTimeline.as:34260–34263,34678–34685,36060`.
    fn activate_ledges(&mut self) {
        self.activation_camera = self.camera;
    }

    /// Visibility check from `game/scripts/frame2.js:38402–38405,38759–38766`
    /// and `flash/pb2_re34_fla/MainTimeline.as:34260–34263,34678–34685`.
    fn ledge_active(&self, ledge: crate::Ledge) -> bool {
        const HORIZONTAL_MARGIN: f64 = 300.;
        const VERTICAL_MARGIN: f64 = 200.;
        const ACTIVATION_MARGIN: f64 = 400.;
        const WIDTH: f64 = 800.;
        const HEIGHT: f64 = 400.;
        let left = -self.activation_camera.horizontal - HORIZONTAL_MARGIN;
        let right = -self.activation_camera.horizontal + WIDTH + HORIZONTAL_MARGIN;
        let top = -self.activation_camera.vertical - VERTICAL_MARGIN;
        let bottom = -self.activation_camera.vertical + HEIGHT + VERTICAL_MARGIN;

        ledge.horizontal > left - ACTIVATION_MARGIN
            && ledge.horizontal < right + ACTIVATION_MARGIN
            && ledge.vertical > top - ACTIVATION_MARGIN
            && ledge.vertical < bottom + ACTIVATION_MARGIN
    }
}
