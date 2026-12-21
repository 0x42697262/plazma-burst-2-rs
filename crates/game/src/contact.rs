//! Player contacts with moving and static world boxes.
use crate::physics::{math_abs, math_pow2};
use crate::spatial::{Door, SpatialIndex};
use alloc::{collections::VecDeque, string::String, vec::Vec};

/// Original: `$ММ.$IсОeо`, game/scripts/libs/flash.js:37–37
const FIRST_REDUCED_MODE: f64 = 1.0;
/// Original: `$ММ.$eHTНT`, game/scripts/libs/flash.js:39–39
const SECOND_REDUCED_MODE: f64 = 3.0;

/// Hit regions start as strings and can become numeric region identifiers.
#[derive(Debug, Clone, PartialEq)]
pub enum Hit {
    /// Initial name.
    Name(String),
    /// Assigned region identifier.
    Number(f64),
}

/// Sound argument passed to the audio subsystem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Sound {
    /// Impact against a wall or floor.
    BodyFall,
}

/// Calls crossing the simulation boundary, in source order.
#[derive(Debug, PartialEq)]
pub enum Event {
    /// Sound, horizontal position and vertical position.
    PlaySound(Sound, f64, f64),
    /// Origin, effect parameters and local-player flag.
    FlowAt(f64, f64, f64, f64, f64, f64, bool),
    /// Horizontal and vertical direction and damage.
    HurtMyPlayer(f64, f64, f64),
    /// Player index.
    Hurt(f64),
    /// Achievement identifier.
    IncBadge(f64),
    /// Bone, target point, owning player index and strength.
    TurnBone(f64, f64, f64, f64, f64),
}

/// Output log retained by the caller across contacts.
#[derive(Default, Debug)]
pub struct Events(pub Vec<Event>);

impl Events {
    fn play_sound(&mut self, sound: Sound, horizontal: f64, vertical: f64) {
        self.0.push(Event::PlaySound(sound, horizontal, vertical));
    }
    fn flow_at(
        &mut self,
        horizontal: f64,
        vertical: f64,
        kind: f64,
        velocity_horizontal: f64,
        velocity_vertical: f64,
        count: f64,
        local: bool,
    ) {
        self.0.push(Event::FlowAt(
            horizontal,
            vertical,
            kind,
            velocity_horizontal,
            velocity_vertical,
            count,
            local,
        ));
    }
    fn hurt_my_player(&mut self, horizontal: f64, vertical: f64, damage: f64) {
        self.0
            .push(Event::HurtMyPlayer(horizontal, vertical, damage));
    }
    fn hurt(&mut self, player_index: f64) {
        self.0.push(Event::Hurt(player_index));
    }
    fn inc_badge(&mut self, badge: f64) {
        self.0.push(Event::IncBadge(badge));
    }
    fn turn_bone(
        &mut self,
        bone: f64,
        horizontal: f64,
        vertical: f64,
        player_index: f64,
        strength: f64,
    ) {
        self.0.push(Event::TurnBone(
            bone,
            horizontal,
            vertical,
            player_index,
            strength,
        ));
    }
}

/// Player fields accessed during world contact.
#[derive(Debug, Clone, PartialEq)]
pub struct Player {
    /// Whether the player is submerged.
    pub inwater: bool,
    /// Horizontal world coordinate.
    pub position_horizontal: f64,
    /// Vertical world coordinate.
    pub position_vertical: f64,
    /// Character size multiplier.
    pub scale: f64,
    /// Crouch amount.
    pub sit: f64,
    /// Horizontal speed.
    pub tox: f64,
    /// Vertical speed.
    pub toy: f64,
    /// Mobility multiplier.
    pub mobility: f64,
    /// Balance remaining after impacts.
    pub stability: f64,
    /// Player-controlled character flag.
    pub isplayer: bool,
    /// Current health.
    pub hea: f64,
    /// Torso health.
    pub hp_body: f64,
    /// Leg health.
    pub hp_legs: f64,
    /// Most recent hit region.
    pub lastshot: Hit,
    /// Most recent damage source.
    pub lastshotbygun: f64,
    /// Vertical movement input.
    pub act_movey: f64,
    /// Horizontal movement input.
    pub act_movex: f64,
    /// Jump multiplier.
    pub jump_scale: f64,
    /// First leg bone.
    pub b_leg1: f64,
    /// Second leg bone.
    pub b_leg2: f64,
    /// Head health.
    pub hp_head: f64,
    /// Ground contact.
    pub stand: bool,
}

/// Simulation globals accessed by player contact.
#[derive(Default, Debug)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Independent global flags from the physics state"
)]
pub struct State {
    /// Maximum crouch height.
    pub sitmax: f64,
    /// Overhead obstacle flag.
    pub hup: bool,
    /// Contact flag.
    pub ok: bool,
    /// Multiplayer flag.
    pub mp_mode: bool,
    /// Secondary simulation speed.
    pub gspeed2: f64,
    /// Local player index.
    pub mp_myid: f64,
    /// Simulation speed.
    pub gspeed: f64,
    /// Inside the current box.
    pub ok2: bool,
    /// Horizontal contact component.
    pub horizontal_contact: f64,
    /// Vertical contact component.
    pub vertical_contact: f64,
    /// Unscaled player width.
    pub player_width: f64,
    /// Apply stability loss from impact.
    pub fall_impact_stability: bool,
    /// Stability threshold multiplier.
    pub fall_impact_height: f64,
    /// Impact sensitivity.
    pub global_fall_sensitivity_mult: f64,
    /// Local spectator flag.
    pub mp_spectator: bool,
    /// Character supplying the effect color.
    pub effcolor: Option<f64>,
    /// Multiplayer rule identifier.
    pub game_mode: f64,
    /// Health damage factor.
    pub global_fall_damage_mult: f64,
    /// Limb damage factor.
    pub global_fall_damage_mult_limbs: f64,
    /// Torso hit identifier.
    pub body_hit: f64,
    /// Wall impact identifier.
    pub wall_hit: f64,
    /// Right-side response flag.
    pub rx: f64,
    /// Horizontal trace result.
    pub retux: f64,
    /// Current impulse speed.
    pub thispulspeed: f64,
    /// Gravitational acceleration.
    pub gravity: f64,
    /// Vertical trace result.
    pub retuy: f64,
    /// Vertical response flag.
    pub ry: f64,
    /// Current box index in the point trace.
    pub tracep: usize,
    /// World geometry.
    pub spatial: SpatialIndex,
    /// Draws supplied by the caller in original consumption order.
    pub draws: VecDeque<f64>,
    /// Shared loop and random sound variable.
    pub i3: f64,
    /// Doors in slot order.
    pub doors: Vec<Door>,
    /// Door count used by traces.
    pub doorstotal: f64,
}

impl State {
    fn random(&mut self) -> Option<f64> {
        self.draws.pop_front()
    }
}

fn js_min(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return f64::NAN;
    }
    if first == 0.0 && second == 0.0 {
        return f64::from_bits(first.to_bits() | second.to_bits());
    }
    first.min(second)
}
fn js_max(first: f64, second: f64) -> f64 {
    if first.is_nan() || second.is_nan() {
        return f64::NAN;
    }
    if first == 0.0 && second == 0.0 {
        return f64::from_bits(first.to_bits() & second.to_bits());
    }
    first.max(second)
}

/// Contact parameters including the source's writable argument slots.
#[derive(Debug)]
pub struct Contact {
    /// Index of the character.
    pub player_index: f64,
    /// Left boundary.
    pub left: f64,
    /// Right boundary.
    pub right: f64,
    /// Top boundary.
    pub top: f64,
    /// Bottom boundary.
    pub bottom: f64,
    /// Computed horizontal extent.
    pub width: f64,
    /// Computed vertical extent.
    pub height: f64,
    /// Enable positional correction.
    pub resolve_contact: bool,
    /// Horizontal surface velocity.
    pub surface_horizontal: f64,
    /// Vertical surface velocity.
    pub surface_vertical: f64,
}

/// Resolve one player contact. Missing geometry or random draws return `None`.
///
/// Original: Collision, game/scripts/frame2.js:23609–24107
/// Flash: Collision, `flash/pb2_re34_fla/MainTimeline.as:21919`
#[expect(
    clippy::collapsible_if,
    clippy::collapsible_else_if,
    clippy::float_cmp,
    clippy::manual_midpoint,
    clippy::unnecessary_semicolon,
    clippy::assign_op_pattern,
    reason = "Preserve original nested tests, exact comparisons and assignment order"
)]
pub fn collision(
    state: &mut State,
    player: &mut Player,
    contact: &mut Contact,
    events: &mut Events,
) -> Option<()> {
    contact.width = contact.right - contact.left;
    contact.height = contact.bottom - contact.top;
    if !player.inwater {
        if player.position_horizontal >= contact.left + 1.0 {
            if player.position_horizontal <= contact.right - 1.0 {
                if player.position_vertical >= contact.bottom - state.sitmax * player.scale {
                    if player.position_vertical
                        <= contact.bottom + player.sit * state.sitmax * player.scale
                    {
                        state.hup = true;
                    }
                }
            }
        }
        if player.sit != 0.0 {
            if player.position_horizontal >= contact.left {
                if player.position_horizontal <= contact.right {
                    if player.position_vertical >= contact.bottom - 5.0 {
                        if player.position_vertical <= contact.bottom + 5.0 {
                            state.ok = true;
                        }
                    }
                }
            }
        }
    }
    if state.mp_mode {
        if player.tox > 0.0 {
            contact.right += player.tox * state.gspeed2 * 2.0;
        }
        if player.tox < 0.0 {
            contact.left += player.tox * state.gspeed2 * 2.0;
        }
        if player.toy > 0.0 {
            contact.bottom += player.toy * state.gspeed2 * 2.0;
        }
        if player.toy < 0.0 {
            contact.top += player.toy * state.gspeed2 * 2.0;
        }
    } else {
        if contact.player_index == state.mp_myid {
            contact.surface_horizontal *= state.gspeed / state.gspeed2;
            contact.surface_vertical *= state.gspeed / state.gspeed2;
        }
    }
    if player.position_horizontal >= contact.left {
        if player.position_horizontal <= contact.right {
            if player.position_vertical >= contact.top {
                if player.position_vertical <= contact.bottom {
                    state.ok2 = true;
                    if player.position_vertical < contact.top + 42.0 {
                        state.horizontal_contact = 0.0;
                        state.vertical_contact = 1.0;
                        if player.position_horizontal
                            < contact.left + state.player_width * player.scale
                            || player.position_horizontal
                                > contact.right - state.player_width * player.scale
                        {
                            if player.position_horizontal > (contact.left + contact.right) / 2.0 {
                                if !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        - state.player_width * player.scale
                                        - 5.0,
                                    contact.top - 75.0 * player.scale,
                                    &mut state.tracep,
                                )? || !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        - state.player_width * player.scale
                                        - 5.0,
                                    contact.top - 35.0 * player.scale,
                                    &mut state.tracep,
                                )? {
                                    state.horizontal_contact = -1.0;
                                    state.vertical_contact = 0.0;
                                }
                            } else {
                                if !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        + state.player_width * player.scale
                                        + 5.0,
                                    contact.top - 75.0 * player.scale,
                                    &mut state.tracep,
                                )? || !state.spatial.trace_point_only_boxes(
                                    player.position_horizontal
                                        + state.player_width * player.scale
                                        + 5.0,
                                    contact.top - 35.0 * player.scale,
                                    &mut state.tracep,
                                )? {
                                    state.horizontal_contact = 1.0;
                                    state.vertical_contact = 0.0;
                                }
                            }
                        }
                        if state.vertical_contact != 0.0 {
                            if player.position_vertical > contact.top + 15.0 * player.scale {
                                player.tox *= 0.8;
                            }
                        }
                    } else {
                        if player.position_vertical > contact.bottom - 100.0 * player.scale {
                            state.horizontal_contact = 0.0;
                            state.vertical_contact = -1.0;
                            if player.position_horizontal > contact.right - 20.0 * player.scale {
                                state.horizontal_contact = -1.0;
                                state.vertical_contact = 0.0;
                            }
                            if player.position_horizontal < contact.left + 20.0 * player.scale {
                                state.horizontal_contact = 1.0;
                                state.vertical_contact = 0.0;
                            }
                        } else {
                            if contact.width > contact.height {
                                state.vertical_contact = contact.top + contact.height * 0.5;
                                contact.height = contact.height * 0.5;
                                state.horizontal_contact = js_max(
                                    contact.left + contact.height,
                                    js_min(
                                        contact.right - contact.height,
                                        player.position_horizontal - player.tox * state.gspeed,
                                    ),
                                );
                            } else {
                                state.horizontal_contact = contact.left + contact.width * 0.5;
                                contact.width = contact.width * 0.5;
                                state.vertical_contact = js_max(
                                    contact.top + contact.width,
                                    js_min(
                                        contact.bottom - contact.width,
                                        player.position_vertical
                                            - 41.0 * player.scale
                                            - player.toy * state.gspeed,
                                    ),
                                );
                            }
                            state.horizontal_contact = state.horizontal_contact
                                - (player.position_horizontal - player.tox * state.gspeed);
                            state.vertical_contact = state.vertical_contact
                                - (player.position_vertical
                                    - 41.0 * player.scale
                                    - player.toy * state.gspeed);
                        }
                    }
                    if math_abs(state.horizontal_contact) > math_abs(state.vertical_contact) {
                        if state.fall_impact_stability {
                            if math_abs(player.tox - contact.surface_horizontal)
                                > 14.0 * player.mobility * state.fall_impact_height
                            {
                                player.stability -=
                                    math_abs(player.tox - contact.surface_horizontal) * 0.2;
                            }
                        }
                        if math_abs(player.tox - contact.surface_horizontal)
                            * state.global_fall_sensitivity_mult
                            > 17.0
                        {
                            events.play_sound(
                                Sound::BodyFall,
                                player.position_horizontal,
                                player.position_vertical,
                            );
                            if !state.mp_mode
                                || state.mp_myid == contact.player_index && !state.mp_spectator
                                || !player.isplayer
                            {
                                state.effcolor = Some(contact.player_index);
                                if state.horizontal_contact > 0.0 {
                                    events.flow_at(
                                        player.position_horizontal + 20.0,
                                        player.position_vertical - state.random()? * 80.0,
                                        0.0,
                                        -3.0 + state.random()? * 6.0,
                                        -3.0 + state.random()? * 6.0,
                                        5.0,
                                        state.mp_myid == contact.player_index,
                                    );
                                } else {
                                    events.flow_at(
                                        player.position_horizontal - 20.0,
                                        player.position_vertical - state.random()? * 80.0,
                                        0.0,
                                        -3.0 + state.random()? * 6.0,
                                        -3.0 + state.random()? * 6.0,
                                        5.0,
                                        state.mp_myid == contact.player_index,
                                    );
                                }
                                if state.mp_mode
                                    && (state.game_mode == FIRST_REDUCED_MODE
                                        || state.game_mode == SECOND_REDUCED_MODE)
                                {
                                    player.hea -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.1
                                            * state.global_fall_damage_mult;
                                    player.hp_body -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.05
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                    player.hp_legs -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.05
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                } else {
                                    player.hea -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.2
                                            * state.global_fall_damage_mult;
                                    player.hp_body -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.1
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                    player.hp_legs -=
                                        math_pow2(player.tox - contact.surface_horizontal)
                                            * 0.1
                                            * state.global_fall_damage_mult
                                            * state.global_fall_damage_mult_limbs;
                                }
                                player.lastshot = Hit::Number(state.body_hit);
                                player.lastshotbygun = state.wall_hit;
                                if contact.player_index == state.mp_myid {
                                    events.hurt_my_player(
                                        state.horizontal_contact,
                                        0.0,
                                        math_pow2(player.tox - contact.surface_horizontal) * 0.1,
                                    );
                                }
                                events.hurt(contact.player_index);
                            }
                        }
                        if player.hea > 0.0 {
                            if player.act_movey == -1.0
                                && contact.bottom > player.position_vertical + 30.0
                                && (contact.player_index != state.mp_myid && player.isplayer
                                    || contact.player_index == state.mp_myid
                                        && (state.horizontal_contact > 0.0
                                            && player.act_movex != 1.0
                                            || state.horizontal_contact < 0.0
                                                && player.act_movex != -1.0))
                                && math_abs(player.tox - contact.surface_horizontal) > 6.0
                                && math_abs(player.tox - contact.surface_horizontal) < 16.0
                                && player.toy - contact.surface_vertical > -8.0
                                && player.toy - contact.surface_vertical < 4.0
                            {
                                if state.horizontal_contact < 0.0
                                    && player.position_horizontal
                                        > (contact.left + contact.right) / 2.0
                                {
                                    player.tox =
                                        7.0 * player.jump_scale + contact.surface_horizontal;
                                } else {
                                    player.tox =
                                        -7.0 * player.jump_scale + contact.surface_horizontal;
                                }
                                player.toy = js_min(
                                    (contact.surface_vertical - 14.0 * player.jump_scale) * 0.5,
                                    player.toy,
                                );
                                if contact.player_index == state.mp_myid {
                                    events.inc_badge(20.0);
                                }
                                events.turn_bone(
                                    player.b_leg1,
                                    player.position_horizontal
                                        - player.tox * 2.0
                                        - 5.0 * player.scale,
                                    player.position_vertical,
                                    contact.player_index,
                                    1.0,
                                );
                                events.turn_bone(
                                    player.b_leg2,
                                    player.position_horizontal - player.tox * 2.0
                                        + 5.0 * player.scale,
                                    player.position_vertical,
                                    contact.player_index,
                                    1.0,
                                );
                            } else {
                                if math_abs(player.tox - contact.surface_horizontal) < 4.0 {
                                    player.tox = contact.surface_horizontal;
                                } else {
                                    player.toy =
                                        (contact.surface_vertical + player.toy * 9.0) * 0.1;
                                }
                                if state.horizontal_contact < 0.0 {
                                    if contact.resolve_contact {
                                        player.position_horizontal = contact.right + 1.0;
                                    }
                                    if contact.resolve_contact {
                                        if player.tox < 0.0 {
                                            player.tox = 0.0;
                                        }
                                    }
                                    player.tox +=
                                        math_abs(player.tox - contact.surface_horizontal) * 0.25;
                                } else {
                                    if contact.resolve_contact {
                                        player.position_horizontal = contact.left - 1.0;
                                    }
                                    if contact.resolve_contact {
                                        if player.tox > 0.0 {
                                            player.tox = 0.0;
                                        }
                                    }
                                    player.tox -=
                                        math_abs(player.tox - contact.surface_horizontal) * 0.25;
                                }
                            }
                            if contact.resolve_contact {
                                if state.horizontal_contact < 0.0 {
                                    state.rx = 1.0;
                                } else {
                                    state.retux = 1.0;
                                }
                            }
                        }
                    } else {
                        if state.fall_impact_stability {
                            if state.vertical_contact < 0.0 {
                                if math_abs(player.toy - contact.surface_vertical)
                                    > 12.0 * state.fall_impact_height
                                {
                                    player.stability -=
                                        math_abs(player.toy - contact.surface_vertical) * 0.2;
                                }
                            } else {
                                if math_abs(player.toy - contact.surface_vertical)
                                    > 17.0 * state.fall_impact_height
                                {
                                    player.stability -=
                                        math_abs(player.toy - contact.surface_vertical) * 0.05;
                                }
                            }
                        }
                        if math_abs(player.toy - contact.surface_vertical)
                            * state.global_fall_sensitivity_mult
                            > 17.0
                        {
                            events.play_sound(
                                Sound::BodyFall,
                                player.position_horizontal,
                                player.position_vertical,
                            );
                            if !state.mp_mode
                                || state.mp_myid == contact.player_index && !state.mp_spectator
                                || !player.isplayer
                            {
                                state.effcolor = Some(contact.player_index);
                                if state.vertical_contact < 0.0 {
                                    events.flow_at(
                                        player.position_horizontal - 20.0 + state.random()? * 40.0,
                                        player.position_vertical - 80.0,
                                        0.0,
                                        -3.0 + state.random()? * 6.0,
                                        -3.0 + state.random()? * 6.0,
                                        5.0,
                                        state.mp_myid == contact.player_index,
                                    );
                                } else {
                                    events.flow_at(
                                        player.position_horizontal - 20.0 + state.random()? * 40.0,
                                        player.position_vertical - 10.0,
                                        0.0,
                                        -3.0 + state.random()? * 6.0,
                                        -3.0 + state.random()? * 6.0,
                                        5.0,
                                        state.mp_myid == contact.player_index,
                                    );
                                }
                                if state.vertical_contact > 0.0 {
                                    if state.mp_mode
                                        && (state.game_mode == FIRST_REDUCED_MODE
                                            || state.game_mode == SECOND_REDUCED_MODE)
                                    {
                                        player.hp_legs -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.05
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult;
                                    } else {
                                        player.hp_legs -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.2
                                                * state.global_fall_damage_mult;
                                    }
                                } else {
                                    if state.mp_mode
                                        && (state.game_mode == FIRST_REDUCED_MODE
                                            || state.game_mode == SECOND_REDUCED_MODE)
                                    {
                                        player.hp_head -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.05
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult;
                                    } else {
                                        player.hp_head -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.1
                                                * state.global_fall_damage_mult
                                                * state.global_fall_damage_mult_limbs;
                                        player.hea -=
                                            math_pow2(player.toy - contact.surface_vertical)
                                                * 0.2
                                                * state.global_fall_damage_mult;
                                    }
                                }
                                player.lastshot = Hit::Number(state.body_hit);
                                player.lastshotbygun = state.wall_hit;
                                if contact.player_index == state.mp_myid {
                                    events.hurt_my_player(
                                        0.0,
                                        state.vertical_contact,
                                        math_pow2(player.toy - contact.surface_vertical) * 0.1,
                                    );
                                }
                            }
                            events.hurt(contact.player_index);
                        }
                        if player.hea > 0.0 {
                            if !player.stand {
                                player.tox += (contact.surface_horizontal / 6.0
                                    - player.tox / 6.0 / player.scale)
                                    * state.thispulspeed
                                    * player.scale;
                                if player.tox
                                    > contact.surface_horizontal
                                        + 1.5 * state.thispulspeed * player.scale
                                {
                                    player.tox -= 1.5 * state.thispulspeed * player.scale;
                                } else {
                                    if player.tox
                                        < contact.surface_horizontal
                                            - 1.5 * state.thispulspeed * player.scale
                                    {
                                        player.tox += 1.5 * state.thispulspeed * player.scale;
                                    } else {
                                        player.tox = contact.surface_horizontal;
                                    }
                                }
                            }
                            if state.vertical_contact < 0.0 {
                                if contact.resolve_contact {
                                    if player.toy < 0.0 {
                                        player.toy = 0.0;
                                    }
                                }
                                player.toy += (math_abs(player.toy - contact.surface_vertical)
                                    + contact.surface_vertical)
                                    * 0.25;
                                state.ok = true;
                                if contact.resolve_contact {
                                    player.position_vertical = contact.bottom + 2.0;
                                }
                            } else {
                                if contact.resolve_contact {
                                    if contact.surface_vertical < 0.0 {
                                        player.toy = (contact.surface_vertical + player.toy) * 0.5
                                            + state.gravity;
                                    } else {
                                        player.toy = contact.surface_vertical;
                                    }
                                }
                                player.stand = true;
                                if state.retuy != 1.0 {
                                    if contact.resolve_contact {
                                        player.position_vertical = contact.top + 1.0;
                                    }
                                }
                            }
                            if contact.resolve_contact {
                                if state.vertical_contact < 0.0 {
                                    state.retuy = 1.0;
                                } else {
                                    state.ry = 1.0;
                                }
                            }
                        }
                    };
                }
            }
        }
    }
    Some(())
}
