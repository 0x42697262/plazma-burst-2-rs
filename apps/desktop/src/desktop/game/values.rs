//! The page's declarations and the level start's writes of the globals
//! [`State`] holds: generated from `game/scripts` by matching each
//! global's name in `names/map.jsonl` with a [`State`] field, for the
//! statements whose value is a literal.
use pb2_game::contact::State;

/// The top-level declarations of `frame2.js` that give a
/// [`State`] global a literal value, in source order: the values a fresh
/// page holds before the level starts. [`State::default`] holds zero and
/// `false` instead.
///
/// Original: declarations, game/scripts/frame2.js:16, 17, 363, 364, 366, 367, 368, 372, 374,
/// 375, 379, 380, 384, 385, 386, 389, 390, 391, 1042, 1101, 1105, 1106, 1108, 1113, 1116, 1117,
/// 1345, 2060, 2135, 2156, 2158, 2159, 2161, 2162, 2165, 2167, 2174, 2177, 2179, 2222, 2224,
/// 2357, 2359, 2360, 2361, 2362, 2363, 2365, 2367, 2384, 2385, 2386, 2388, 2400, 2403, 2407,
/// 2408, 2410, 2412, 2422, 2425, 2426, 2439, 2440, 2441, 2459, 3650, 4029, 4042, 4045, 4067,
/// 4072, 4078, 4115, 4116, 4117, 4122, 4123, 4125, 4130, 4132, 4493, 4497, 4554, 4562, 4563,
/// 4564, 4565, 4566, 4568, 4662, 4663, 4664, 4665, 4666, 4676, 4685, 4707, 4709, 4710, 4712,
/// 4714, 4715, 4716, 4717, 4718, 4719, 4720, 4733, 4735, 4736, 4737, 4738, 4740, 4743, 4744,
/// 4745, 4747, 4753, 4754, 4755, 4756, 4803, 4804, 4832, 4840, 4890, 4891, 4892, 4893, 8561,
/// 10149, 10500, 10502, 10503, 10505, 10506, 19679, 20593, 24988, 25004, 38261, 38262, 43629,
/// 43632, 43634, 43635, 43636 and 43781
pub(crate) fn declare(state: &mut State) {
    state.dying_weapon_drop = true;
    state.unstable_weapon_drop = true;
    state.normal_spine_length = 23.0;
    state.normal_shoulder_length = 4.0;
    state.trigger_player_initiator = -1.0;
    state.trigger_player_killer = -1.0;
    state.trigger_projectile_power = -1.0;
    state.anonymous_mode = false;
    state.allow_light_break = true;
    state.naive_hit_confirmation = false;
    state.global_regen_speed = 1.0;
    state.global_regen_delay = 1.0;
    state.global_fall_damage_mult = 1.0;
    state.global_fall_sensitivity_mult = 1.0;
    state.global_fall_damage_mult_limbs = 0.5;
    state.boost_mult = 1.0;
    state.boost_high_physics = 0.0;
    state.boost_low_physics = 0.0;
    state.allow_unlag_fps = true;
    state.guest_access = false;
    state.mp_enc_deaths = 0.0;
    state.mp_real_deaths = 0.0;
    state.mp_gbd = -1.0;
    state.mp_last_linked = -1.0;
    state.mp_myspecials_total = 0.0;
    state.mp_assigning_special = -1.0;
    state.shakeammout = 0.0;
    state.spawn = true;
    state.game_scale = 1.0;
    state.lgame_scale = 1.0;
    state.hscreen_x = 400.0;
    state.hscreen_y = 200.0;
    state.screen_x = 800.0;
    state.screen_y = 400.0;
    state.lock_camera_intensity = 0.0;
    state.mp_spectator = false;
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
    state.mp_half_bot = false;
    state.mp_let_alive_players_hear_dead = true;
    state.mp_allow_leaderboard_details = true;
    state.mp_kills_in_a_row = 0.0;
    state.super_computer = false;
    state.ragdoll_collide = false;
    state.lite_phys = false;
    state.auto_pick_new_weps = true;
    state.screen_effects = true;
    state.violence = true;
    state.hq = true;
    state.easy_mode = false;
    state.low_hps = false;
    state.gspeed = 0.5;
    state.gspeed2 = 0.5;
    state.wspeed = 0.5;
    state.mp_app = false;
    state.dist_to_face = 600.0;
    state.debug_mode = false;
    state.last_psi = 1.0;
    state.hunt_lost = 220.0;
    state.hints = true;
    state.player_width = 10.0;
    state.mp_force_disconnect = false;
    state.grenades_total = 0.0;
    state.grenades_port_total = 0.0;
    state.grenades_sh_total = 0.0;
    state.c_sim_rt = 0.0;
    state.c_sim_rt2 = 0.0;
    state.c_sim_stress = false;
    state.open_top = true;
    state.system_non_stop = true;
    state.expl_hurt_full = false;
    state.maxbulletlife = 0.0;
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
    state.gravity = 0.5;
    state.regionstotal = 0.0;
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
    state.sitmax = 14.0;
    state.key_left = false;
    state.key_right = false;
    state.key_up = false;
    state.key_down = false;
    state.key_pick = false;
    state.key_grab = false;
    state.key_kinetic = false;
    state.key_fall = false;
    state.cinetic_target = -1.0;
    state.timeshift = 0.0;
    state.energy_max = 100.0;
    state.energy = 100.0;
    state.allow_timeshift = true;
    state.pulscur = 0.0;
    state.pulsmax = 64.0;
    state.nextef = 0.0;
    state.shnades_total = 0.0;
    state.render_min_x = 0.0;
    state.render_min_y = 0.0;
    state.render_max_x = 0.0;
    state.render_max_y = 0.0;
    state.vc_fresh = true;
    state.optimalupd = true;
    state.fall_impact_height = 1.0;
    state.kinetic_through_walls = false;
    state.kinetic_range = 0.0;
    state.global_collision = true;
    state.limb_breaking_allowed = true;
    state.no_psi = false;
    state.mp_get_done_hap = false;
    state.lite_phys_tim = true;
    state.blood_effect_timer = 0.0;
    state.mouse_x = 0.0;
    state.mouse_y = 0.0;
    state.fun_spent_bullets = 0.0;
    state.fun_damage_made = 0.0;
    state.fun_damage_taken = 0.0;
    state.fun_time_spend = 0.0;
    state.fun_eliminated = 0.0;
    state.force_custom_map = false;
}

/// The statements of `StartGame` before its call of `LoadMap` that set a
/// [`State`] global to a literal, in source order.
///
/// Original: statements of `StartGame`, game/scripts/frame18.js:32, 42, 44, 47, 48, 49, 50, 51,
/// 52, 53, 58, 65, 68, 69, 73, 74, 76, 82, 84, 115, 133, 155, 239, 240, 241, 242, 243, 248,
/// 249, 250, 251, 253, 258, 275, 280, 281, 282, 284, 285, 287, 291, 293, 295, 296, 298, 299,
/// 303, 304, 305, 306, 307, 308, 309, 310, 311, 312, 313, 314, 316, 319, 320, 321, 323, 325,
/// 326, 327, 330, 331, 334, 339, 340, 373, 386, 387, 1050, 1067, 1069, 1071, 1072, 1073, 1087
/// and 1088
pub(crate) fn start_literals(state: &mut State) {
    state.vc_fresh = true;
    state.mp_let_alive_players_hear_dead = true;
    state.mp_allow_leaderboard_details = true;
    state.allow_timeshift = true;
    state.pspeed = 60.0;
    state.weapon_penetration_factor = 1.0;
    state.maxbulletlife = 30.0;
    state.rocket_speed_mult = 1.0;
    state.grenade_speed_mult = 1.0;
    state.plasma_speed_mult = 1.0;
    state.lock_camera_intensity = 0.0;
    state.anonymous_mode = false;
    state.allow_light_break = true;
    state.naive_hit_confirmation = false;
    state.dying_weapon_drop = true;
    state.unstable_weapon_drop = true;
    state.global_regen_speed = 1.0;
    state.boost_mult = 1.0;
    state.boost_low_physics = 1.0;
    state.mp_last_linked = -1.0;
    state.plazma_game = true;
    state.shnades_total = 0.0;
    state.casual_mode = false;
    state.strict_mode = false;
    state.auto_revive = true;
    state.meat_mode = false;
    state.no_psi = false;
    state.render_min_x = 0.0;
    state.render_min_y = 0.0;
    state.render_max_x = 0.0;
    state.render_max_y = 0.0;
    state.last_psi = 1.0;
    state.mp_gamestate = 0.0;
    state.mp_force_disconnect = false;
    state.grenades_total = 0.0;
    state.grenades_port_total = 0.0;
    state.grenades_sh_total = 0.0;
    state.mp_enc_deaths = 0.0;
    state.mp_real_deaths = 0.0;
    state.mp_gbd = -1.0;
    state.system_non_stop = true;
    state.open_top = true;
    state.gravity = 0.5;
    state.regionstotal = 0.0;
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
    state.key_left = false;
    state.key_right = false;
    state.key_up = false;
    state.key_down = false;
    state.key_pick = false;
    state.key_grab = false;
    state.key_kinetic = false;
    state.key_fall = false;
    state.cinetic_target = -1.0;
    state.timeshift = 0.0;
    state.energy_max = 100.0;
    state.energy = 100.0;
    state.pulscur = 0.0;
    state.nextef = 0.0;
    state.atotal = 0.0;
    state.tracer_i4 = 0.0;
    state.tracer_i5 = 0.0;
    state.expl_hurt_full = false;
    state.game_scale = 1.0;
    state.lgame_scale = 1.0;
    state.shakeammout = 0.0;
    state.fun_spent_bullets = 0.0;
    state.fun_damage_made = 0.0;
    state.fun_damage_taken = 0.0;
    state.fun_time_spend = 0.0;
    state.fun_eliminated = 0.0;
    state.mp_myspecials_total = 0.0;
    state.mp_assigning_special = -1.0;
}
