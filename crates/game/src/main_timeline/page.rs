//! The page's declarations: the values the scripts give the globals this
//! crate holds when the page loads (the order the page runs them),
//! before the first level starts.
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

/// `multiplayer.first_reduced_mode`, the connection's game mode
/// a declaration copies.
const CONNECTION_GAME_MODE: f64 = 1.0;

/// `vs_salt` takes this many values.
const SALT_RANGE: f64 = 10.0;

/// The saved models of the heroes, `skin_model[0]` to `skin_model[2]`,
/// without a save: the marine's head 40, Proxy's head 60 and the
/// character 2 of the multiplayer hero. The oracle's fresh profile shows
/// them (`skin_model` of every load-map capture).
const SKIN_MODEL_DEFAULTS: [f64; 3] = [40.0, 60.0, 2.0];

/// Run the page's declarations on a new game. `clock` is `getTimer()`,
/// read by `gtlt`, `fps_last` and `fps_now`; `vs_salt` takes a random
/// draw. `None` where no draw is left.
///
/// Without a save, the settings take the defaults they are registered
/// with; of those this sets the ones no declaration gives: `Q_KEY_ACTION`
/// and the heroes' models `skin_model`, which the declaration makes an
/// empty array.
pub fn declare_page(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    clock: &mut dyn FnMut() -> f64,
) -> Option<()> {
    level.trigger_pair = alloc::vec![-1.0, -1.0];
    declare_settings(state, level, clock);
    declare_inventories(state);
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

/// The guns of the two full lists, each at upgrade 3.
const FULL_LIST_UPGRADE: f64 = 3.0;

/// The guns of `inventory_c`, in the order the page adds them.
const FIRST_FULL_LIST: [&str; 15] = [
    "gun_pistol",
    "gun_pistol2",
    "gun_apistol",
    "gun_rifle",
    "gun_real_rifle",
    "gun_arifle",
    "gun_shotgun",
    "gun_arifle2",
    "gun_rl",
    "gun_raygun",
    "gun_plasmagun",
    "gun_railgun",
    "gun_bfg",
    "gun_defibrillator",
    "item_grenade",
];

/// The guns of `inventory_d`, in the order the page adds them.
const SECOND_FULL_LIST: [&str; 12] = [
    "gun_pistol2",
    "gun_apistol",
    "gun_real_rifle",
    "gun_arifle",
    "gun_real_shotgun",
    "gun_arifle2",
    "gun_rl",
    "gun_plasmagun",
    "gun_railgun",
    "gun_railgun2",
    "gun_defibrillator",
    "item_grenade",
];

/// The heroes' gun lists, empty, and the two full lists the page gives.
fn declare_inventories(state: &mut State) {
    let campaign = &mut state.campaign;
    campaign.inventory_a.clear();
    campaign.inventory_b.clear();
    campaign.inventory_c.clear();
    campaign.inventory_d.clear();
    for model in FIRST_FULL_LIST {
        crate::campaign::add_item_to_hero3(
            campaign,
            model,
            crate::script_value::ScriptValue::Number(FULL_LIST_UPGRADE),
        );
    }
    for model in SECOND_FULL_LIST {
        crate::campaign::add_item_to_hero4(
            campaign,
            model,
            crate::script_value::ScriptValue::Number(FULL_LIST_UPGRADE),
        );
    }
}

/// The declarations up to the settings and the network state.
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
    state.quick_save_enabled = 2.0;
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
    state.mp_kills_in_a_row_top = 1.0;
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
    state.show_exp_bar = 2.0;
    state.gspeed = 0.5;
    state.gspeed2 = 0.5;
    state.wspeed = 0.5;
    state.frame_rate.mp_fps = 30.0;
    state.mp_app = false;
    state.chat_lastid = crate::next_map::NO_CHAT_LINE;
}

/// The declarations of the world, the physics and the effects.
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
    state.dying_after = 30.0;
    state.hunt_lost = 220.0;
    state.tooltip.tooltip_updated = false;
    state.hints = true;
    state.player_width = 10.0;
    state.keys_while_loading = false;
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
    state.wall_hit = -15.0;
    state.head_hit = 0.0;
    state.arms_hit = 1.0;
    state.legs_hit = 2.0;
    state.body_hit = 3.0;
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
fn declare_level(state: &mut State, world: &mut World, level: &mut Level) {
    state.optimalupd = true;
    state.spatial.near_box_bsp_stepsize = 100.0;
    level.show_frag_messages = true;
    level.mxnds1 = 0.0;
    level.mxnds2 = 0.0;
    level.mxnds3 = 0.0;
    level.tnds = 10.0;
    level.trigger_flag = true;
    level.quick_save = true;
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
    state.last_key_code = -1.0;
    state.key_pressed_anew = false;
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
    state.cached_maps = alloc::vec::Vec::new();
    state.next_map_temp = None;
}
