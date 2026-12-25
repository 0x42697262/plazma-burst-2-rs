//! The page's declarations: the values the scripts give the globals this
//! crate holds when the page loads (game/scripts/frame2.js and
//! game/scripts/main.js, in the order the page runs them), before the
//! first level starts.
//!
//! A declaration without a value, or with an empty array, gives the
//! value a new [`State`], [`World`] and [`Level`] already hold, `undefined`
//! or an empty list; those are not repeated. The declarations listed are
//! those of the globals `names/map.jsonl` names and a field holds.
use crate::atom::World;
use crate::contact::{LevelEnd, State};
use crate::map_load::level::Level;
use alloc::string::String;
use pb2_js_number::js_floor;

/// `$ММ.$IсОeо`, the connection's game mode a declaration copies
/// (frame2.js:2383).
///
/// Original: literal, game/scripts/libs/flash.js:37–37
const CONNECTION_GAME_MODE: f64 = 1.0;

/// `vs_salt` takes this many values.
///
/// Original: literal, game/scripts/frame2.js:8565–8565
const SALT_RANGE: f64 = 10.0;

/// The saved models of the heroes, `$рHоеН[0]` to `$рHоеН[2]`, without a
/// save: the marine's head 40, Proxy's head 60 and the character 2 of
/// the multiplayer hero. The oracle's fresh profile shows them
/// (`skin_model` of every load-map capture).
///
/// Original: settings `$рHоеН[0]`, `$рHоеН[1]` and `$рHоеН[2]` and their defaults, game/scripts/frame2.js:2865–2867
const SKIN_MODEL_DEFAULTS: [f64; 3] = [40.0, 60.0, 2.0];

/// Run the page's declarations on a new game. `clock` is `getTimer()`,
/// read by `gtlt`, `fps_last` and `fps_now`; `vs_salt` takes a random
/// draw. `None` where no draw is left.
///
/// Without a save, the settings take the defaults they are registered
/// with; of those this sets the ones no declaration gives: `Q_KEY_ACTION`
/// and the heroes' models `skin_model`, which the declaration makes an
/// empty array (frame2.js:2475).
///
/// Original: declaration, game/scripts/actions.js:9
/// Original: declaration, game/scripts/main.js:6
/// Original: setting `Q_KEY_ACTION` and its default, game/scripts/frame2.js:3012
pub fn declare_page(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    level.trigger_pair = alloc::vec![-1.0, -1.0];
    declare_settings(state, level, clock);
    declare_world(state, world, level, clock)?;
    declare_level(state, world, level);
    state.main_debug_mode = false;
    state.q_key_action = 1.0;
    state.main_timeline.load_input.skin_model = SKIN_MODEL_DEFAULTS
        .iter()
        .map(|model| crate::map_load::character::CharacterValue::number(*model))
        .collect();
    Some(())
}

/// The declarations up to the settings and the network state.
///
/// Original: declarations, game/scripts/frame2.js:16, 17, 34, 35, 363, 364, 366, 367, 368, 372,
/// 373, 374, 375, 379, 380, 382, 384, 385, 386, 389, 390, 391, 997, 1042, 1101, 1105, 1106, 1108,
/// 1113, 1116, 1117, 1121, 1122, 1123, 1133, 1137, 1287, 1342, 1343, 1344, 1345, 2060, 2135, 2156,
/// 2158, 2159, 2161, 2162, 2164, 2165, 2167, 2169, 2170, 2174, 2177, 2179, 2222, 2224, 2357, 2359,
/// 2360, 2361, 2362, 2363, 2365, 2367, 2381, 2383, 2384, 2385, 2386, 2388, 2391, 2393, 2400, 2403, 2406,
/// 2407, 2408, 2409, 2410, 2412, 2416, 2417, 2418, 2420, 2421, 2422, 2425, 2426, 2427, 2439, 2440,
/// 2441, 2452 and 2459
fn declare_settings(state: &mut State, level: &mut Level, clock: &mut dyn FnMut() -> f64) {
    state.dying_weapon_drop = true;
    state.unstable_weapon_drop = true;
    state.fire_press_pending = false;
    state.key_up_pending = false;
    state.normal_spine_length = 23.0;
    state.normal_shoulder_length = 4.0;
    state.trigger_player_initiator = -1.0;
    state.trigger_player_killer = -1.0;
    state.trigger_projectile_power = -1.0;
    state.anonymous_mode = false;
    level.allow_var_sync = false;
    state.allow_light_break = true;
    state.naive_hit_confirmation = false;
    state.global_regen_speed = 1.0;
    state.global_regen_delay = 1.0;
    state.freeze_offscreen_entities = true;
    state.global_fall_damage_mult = 1.0;
    state.global_fall_sensitivity_mult = 1.0;
    state.global_fall_damage_mult_limbs = 0.5;
    state.boost_mult = 1.0;
    state.boost_high_physics = 0.0;
    state.boost_low_physics = 0.0;
    state.frame_close.gtlt = clock();
    state.allow_unlag_fps = true;
    state.guest_access = false;
    state.mp_enc_deaths = 0.0;
    state.mp_real_deaths = 0.0;
    state.mp_gbd = -1.0;
    state.mp_last_linked = -1.0;
    state.mp_myspecials_total = 0.0;
    state.mp_assigning_special = -1.0;
    state.respawn.mp_start_grenades_count = 0.0;
    state.respawn.mp_start_grenades_port_count = 0.0;
    state.respawn.mp_start_grenades_sh_count = 0.0;
    state.frame_rate.sp_unlimit_framerate = false;
    state.hurt_feedback.psychoblood_mode = 1.0;
    state.respawn.last_badge = 0.0;
    state.hint.current_hint = String::new();
    state.hint.shown_hint = String::new();
    state.hint.pitimer = 0.0;
    state.shakeammout = 0.0;
    state.spawn = true;
    state.game_scale = 1.0;
    state.lgame_scale = 1.0;
    state.hscreen_x = 400.0;
    state.hscreen_y = 200.0;
    state.screen_x = 800.0;
    state.screen_y = 400.0;
    state.lock_camera_region = crate::contact::CameraLock::Null;
    state.lock_camera_intensity = 0.0;
    state.mp_spectator = false;
    state.mp_room_name = String::new();
    state.mp_map_name = String::new();
    state.mp_myid = 0.0;
    state.mp_mode = false;
    state.mp_last_clear_shot_time = 0.0;
    state.mp_favor_the_shooter = true;
    state.mp_allow_client_side_kills = true;
    state.casual_mode = false;
    state.plazma_game = true;
    state.auto_revive = true;
    state.strict_mode = false;
    state.meat_mode = false;
    state.pro_bots = false;
    state.arcade_game_mode = true;
    state.kinetic_module_enabled = false;
    state.frame_rate.inlag = false;
    state.game_mode = CONNECTION_GAME_MODE;
    state.mp_half_bot = false;
    state.mp_let_alive_players_hear_dead = true;
    state.mp_allow_leaderboard_details = true;
    state.mp_kills_in_a_row = 0.0;
    state.level_end_force = LevelEnd::Exit;
    state.main_timeline.load_input.nickname = String::new();
    state.super_computer = false;
    state.ragdoll_collide = false;
    state.main_timeline.load_input.im_a_cheater = false;
    state.lite_phys = false;
    state.auto_pick_new_weps = true;
    state.soft_screen = true;
    state.screen_effects = true;
    state.violence = true;
    state.chat.display_chat = 2.0;
    state.sound_mix.fx_volume = 0.5;
    state.sound_mix.music_volume = 0.5;
    level.cur_music_volume = 0.0;
    level.music_colddown = 100.0;
    state.hq = true;
    state.easy_mode = false;
    state.low_hps = false;
    state.reconnect_on_lost_connection = true;
    state.gspeed = 0.5;
    state.gspeed2 = 0.5;
    state.wspeed = 0.5;
    state.frame_rate.mp_fps = 30.0;
    state.mp_app = false;
}

/// The declarations of the world, the physics and the effects.
///
/// Original: declarations, game/scripts/frame2.js:3600, 3650, 4029, 4036, 4042, 4045, 4065, 4067,
/// 4072, 4078, 4093, 4095, 4100, 4115, 4116, 4117, 4122, 4123, 4125, 4130, 4132, 4135, 4136, 4149, 4150, 4153,
/// 4156, 4157, 4174, 4449, 4451, 4493, 4497, 4526, 4554, 4562, 4563, 4564, 4565, 4566, 4568, 4662,
/// 4663, 4664, 4665, 4666, 4676, 4677, 4685, 4707, 4708, 4709, 4710, 4712, 4714, 4715, 4716, 4717,
/// 4718, 4719, 4720, 4721, 4733, 4735, 4736, 4737, 4738, 4740, 4742, 4743, 4744, 4745, 4746, 4747,
/// 4753, 4754, 4755, 4756, 4803, 4804, 4832, 4833, 4840, 4841, 4855, 4890, 4891, 4892, 4893, 4895,
/// 4896, 4897, 4898, 5720, 5724, 5726, 6909, 8561 and 8565
fn declare_world(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    state.sound_mix.nonmute = true;
    state.dist_to_face = 600.0;
    state.debug_mode = false;
    state.tooltip.lastcurx = 0.0;
    state.tooltip.lastcury = 0.0;
    state.tooltip.rest_time = 0.0;
    state.last_psi = 1.0;
    state.hunt_lost = 220.0;
    state.tooltip.tooltip_updated = false;
    state.hints = true;
    state.player_width = 10.0;
    state.mp_force_disconnect = false;
    state.hurt_feedback.hpwarning = false;
    state.hurt_feedback.hp_warn_max = 0.5;
    state.sound_mix.wind_base = 0.0;
    state.grenades_total = 0.0;
    state.grenades_port_total = 0.0;
    state.grenades_sh_total = 0.0;
    state.c_sim_rt = 0.0;
    state.c_sim_rt2 = 0.0;
    state.c_sim_stress = false;
    state.open_top = true;
    state.system_non_stop = true;
    state.last_gun_b4_psi = -1.0;
    state.weapon_slot_order = alloc::vec![0.0];
    state.held_grenade.mini_scenario_cur = -1.0;
    state.held_grenade.mini_scenario_phase = 0.0;
    state.fps_last = clock();
    state.fps_now = clock();
    state.frame_rate.fps_delta = 0.0;
    state.firstframe = true;
    state.hit_sound.hit_frame_damage = 0.0;
    state.hit_sound.hit_frags_timer = 0.0;
    state.expl_hurt_full = false;
    state.maxbulletlife = 0.0;
    world.flares.flarestotal = 0.0;
    state.disposing_atom = false;
    state.owner_base_players = 0.0;
    state.owner_base_guns = 2000.0;
    state.owner_base_barrels = 3000.0;
    state.owner_base_vehicles = 4000.0;
    state.owner_base_projectiles = 5000.0;
    state.owner_range = 1000.0;
    state.pspeed = 0.0;
    state.weapon_penetration_factor = 0.0;
    state.rocket_speed_mult = 1.0;
    state.grenade_speed_mult = 1.0;
    state.plasma_speed_mult = 1.0;
    state.atotal = 0.0;
    world.chains.chtotal = 0.0;
    state.gravity = 0.5;
    state.regionstotal = 0.0;
    level.triggerstotal = 0.0;
    state.timerstotal = 0.0;
    state.doorstotal = 0.0;
    state.playerstotal = 0.0;
    state.boxestotal = 0.0;
    state.lampstotal = 0.0;
    state.watertotal = 0.0;
    state.gunstotal = 0.0;
    state.pushstotal = 0.0;
    state.vehiclestotal = 0.0;
    state.barrelstotal = 0.0;
    level.decorstotal = 0.0;
    state.sitmax = 14.0;
    state.key_left = false;
    state.key_right = false;
    state.key_up = false;
    state.key_down = false;
    state.key_pick = false;
    state.key_shift = false;
    state.key_grab = false;
    state.key_kinetic = false;
    state.key_fall = false;
    state.frame_close.key_ctrl = false;
    state.cinetic_target = -1.0;
    state.timeshift = 0.0;
    state.energy_max = 100.0;
    state.energy = 100.0;
    state.allow_timeshift = true;
    state.pulscur = 0.0;
    state.pulsmax = 64.0;
    state.nextef = 0.0;
    state.maxef = 64.0;
    state.shnades_total = 0.0;
    state.bullet_logic.shnades_next = 0.0;
    state.chat.chat_i = 0.0;
    state.render_min_x = 0.0;
    state.render_min_y = 0.0;
    state.render_max_x = 0.0;
    state.render_max_y = 0.0;
    state.screen_min_x = 0.0;
    state.screen_min_y = 0.0;
    state.screen_max_x = 0.0;
    state.screen_max_y = 0.0;
    level.force_snow = false;
    state.flakes.flakes_spreadout = 150.0;
    level.lighting.flakes_letitsnow = true;
    world.atom_hash.atom_hash_cell_size = 200.0;
    state.vc_fresh = true;
    let draw = state.random()?;
    state.vs_salt = js_floor(draw * SALT_RANGE);
    Some(())
}

/// The declarations of the map loader, the tick and the sounds.
///
/// Original: declarations, game/scripts/frame2.js:10149, 10286, 10486, 10493, 10494, 10495, 10496,
/// 10499, 10500, 10502, 10503, 10504, 10505, 10506, 10514, 14836, 14882, 19635, 19679, 20593, 24988,
/// 25001, 25004, 26077, 38261, 38262, 42162, 43104, 43105, 43106, 43107, 43108, 43623, 43629,
/// 43632, 43634, 43635, 43636 and 43781
fn declare_level(state: &mut State, world: &mut World, level: &mut Level) {
    state.optimalupd = true;
    state.spatial.near_box_bsp_stepsize = 100.0;
    level.show_frag_messages = true;
    level.mxnds1 = 0.0;
    level.mxnds2 = 0.0;
    level.mxnds3 = 0.0;
    level.tnds = 10.0;
    level.trigger_flag = true;
    state.fall_impact_height = 1.0;
    state.kinetic_through_walls = false;
    state.kinetic_range = 0.0;
    level.reflect_distance = 30.0;
    state.global_collision = true;
    state.limb_breaking_allowed = true;
    state.main_timeline.mp_level_started = false;
    level.enable_level_logic_errors = false;
    level.dm_max_guns_on_spawn = 0.0;
    state.tracep = 0;
    state.no_psi = false;
    state.mp_get_done_hap = false;
    state.lite_phys_tim = true;
    world.chains.phys_stress = 0.0;
    state.blood_effect_timer = 0.0;
    state.held_grenade.pressed_grenade_kind = -1.0;
    state.mouse_x = 0.0;
    state.mouse_y = 0.0;
    state.respawn.respawn_logic_last_addr = 0.0;
    state.sound_mix.grav_working = true;
    state.sound_mix.mus_working = true;
    state.sound_mix.am_base_working = true;
    state.sound_mix.am_wind_working = true;
    state.sound_mix.main_song_working = true;
    level.multiplayer_repsawn_timer_speed = 1.0;
    state.fun_spent_bullets = 0.0;
    state.fun_damage_made = 0.0;
    state.fun_damage_taken = 0.0;
    state.fun_time_spend = 0.0;
    state.fun_eliminated = 0.0;
    state.force_custom_map = false;
}
