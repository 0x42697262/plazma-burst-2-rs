//! The globals of the whole frame by recorded name: the plain numbers,
//! booleans, texts and arrays of [`State`], [`World`] and [`Level`]
//! ([`scalar_slots`]), and the lists of objects and clips
//! ([`crate::whole_frame::objects`]).

use crate::whole_frame::Game;
use crate::whole_frame::bullet;
use crate::whole_frame::mix;
use crate::whole_frame::objects;
use crate::whole_frame::values::{
    ReplayResult, Slot, dump_slot_over, field, hex, list, load_slot, number, script_json,
    script_value,
};
use pb2_game::atom::World;
use pb2_game::campaign::InventoryItem;
use pb2_game::contact::{Events, State};
use pb2_game::main_timeline::level_start::BindKey;
use pb2_game::map_load::level::Level;
use pb2_game::script_value::ScriptValue;
use pb2_game::trigger::ActionTimes;
use serde_json::{Map, Value};

/// The places of a plain global, by the name `replay-values.ts` gives it:
/// the field of the same name, or the one an earlier replay names for an
/// obfuscated global. A global some modules keep twice loads into both.
#[expect(clippy::too_many_lines, reason = "One arm per recorded global")]
fn scalar_slots<'game>(
    state: &'game mut State,
    world: &'game mut World,
    level: &'game mut Level,
    key: &str,
) -> Vec<Slot<'game>> {
    match key {
        "@fire_press_pending" => vec![Slot::Flag(&mut state.fire_press_pending)],
        "@is_fire_held" => vec![Slot::Flag(&mut state.is_fire_held)],
        "trigger_projectile_power" => vec![Slot::Number(&mut state.trigger_projectile_power)],
        "@images_ready_to_render" => vec![Slot::Number(
            &mut state.main_timeline.level_start.images_ready_to_render,
        )],
        "@custom_images_requested" => vec![Slot::Number(&mut level.custom_images_requested)],
        "@key_up_pending" => vec![Slot::Flag(&mut state.key_up_pending)],
        "key_up" => vec![Slot::Flag(&mut state.key_up)],
        "allow_unlag_fps" => vec![Slot::Flag(&mut state.allow_unlag_fps)],
        "mp_get_done_hap" => vec![Slot::Flag(&mut state.mp_get_done_hap)],
        "@MP_chat_input" => vec![Slot::Flag(
            &mut state.main_timeline.level_start.mp_chat_input,
        )],
        "@chat_mode" => vec![Slot::Number(&mut state.chat_input.chat_mode)],
        "gamechat_input_text" => vec![Slot::Text(
            &mut state.main_timeline.level_start.gamechat_input_text,
        )],
        "T_KEY_ACTION" => vec![Slot::Number(&mut state.chat_input.t_key_action)],
        "ENTER_KEY_ACTION" => vec![Slot::Number(&mut state.chat_input.enter_key_action)],
        "mp_mode" => vec![Slot::Flag(&mut state.mp_mode)],
        "mp_level_started" => vec![Slot::Flag(&mut state.main_timeline.mp_level_started)],
        "mp_force_disconnect" => vec![Slot::Flag(&mut state.mp_force_disconnect)],
        "@reconnect_on_lost_connection" => {
            vec![Slot::Flag(&mut state.reconnect_on_lost_connection)]
        }
        "mp_ping1" => vec![Slot::Number(&mut state.mp_ping1)],
        "mp_ping_last" => vec![Slot::Number(&mut state.mp_ping_last)],
        "@frame_guard" => vec![Slot::Flag(&mut level.frame_guard)],
        "@load_count" => vec![Slot::Number(&mut level.load_count)],
        "mp_ping_rl" => vec![Slot::Number(&mut state.mp_ping_rl)],
        "mouse_x" => vec![Slot::Number(&mut state.mouse_x)],
        "mouse_y" => vec![Slot::Number(&mut state.mouse_y)],
        "c_sim_rt" => vec![Slot::Number(&mut state.c_sim_rt)],
        "c_sim_rt2" => vec![Slot::Number(&mut state.c_sim_rt2)],
        "@firstframe" => vec![Slot::Flag(&mut state.firstframe)],
        "system_non_stop" => vec![Slot::Flag(&mut state.system_non_stop)],
        "mp_app" => vec![Slot::Flag(&mut state.mp_app)],
        "inlag" => vec![Slot::Flag(&mut state.frame_rate.inlag)],
        "game_scale" => vec![Slot::Number(&mut state.game_scale)],
        "@screen_min_x" => vec![Slot::Number(&mut state.screen_min_x)],
        "@screen_min_y" => vec![Slot::Number(&mut state.screen_min_y)],
        "screen_x" => vec![Slot::Number(&mut state.screen_x)],
        "@screen_max_x" => vec![Slot::Number(&mut state.screen_max_x)],
        "screen_y" => vec![Slot::Number(&mut state.screen_y)],
        "@screen_max_y" => vec![Slot::Number(&mut state.screen_max_y)],
        "@freeze_offscreen_entities" => vec![Slot::Flag(&mut state.freeze_offscreen_entities)],
        "render_min_x" => vec![Slot::Number(&mut state.render_min_x)],
        "render_min_y" => vec![Slot::Number(&mut state.render_min_y)],
        "render_max_x" => vec![Slot::Number(&mut state.render_max_x)],
        "render_max_y" => vec![Slot::Number(&mut state.render_max_y)],
        "wspeed" => vec![Slot::Number(&mut state.wspeed)],
        "fun_time_spend" => vec![Slot::Number(&mut state.fun_time_spend)],
        "plazma_game" => vec![Slot::Flag(&mut state.plazma_game)],
        "allow_timeshift" => vec![Slot::Flag(&mut state.allow_timeshift)],
        "energy" => vec![Slot::Number(&mut state.energy)],
        "mp_myid" => vec![Slot::Number(&mut state.mp_myid)],
        "timeshift" => vec![Slot::Number(&mut state.timeshift)],
        "hq" => vec![Slot::Flag(&mut state.hq)],
        "screen_effects" => vec![Slot::Flag(&mut state.screen_effects)],
        "energy_max" => vec![Slot::Number(&mut state.energy_max)],
        "gspeed2" => vec![Slot::Number(&mut state.gspeed2)],
        "lite_phys_tim" => vec![Slot::Flag(&mut state.lite_phys_tim)],
        "lock_camera_intensity" => vec![Slot::Number(&mut state.lock_camera_intensity)],
        "a_int" => vec![Slot::Number(&mut state.a_int)],
        "xx2" => vec![Slot::Number(&mut state.xx2)],
        "yy2" => vec![Slot::Number(&mut state.yy2)],
        "xx" => vec![Slot::Number(&mut state.xx)],
        "trans" => vec![Slot::MaybeNumber(&mut state.trans)],
        "minus_trans" => vec![Slot::MaybeNumber(&mut state.minus_trans)],
        "shakeammout" => vec![Slot::Number(&mut state.shakeammout)],
        "yy" => vec![Slot::Number(&mut state.yy)],
        "mp_spectator" => vec![Slot::Flag(&mut state.mp_spectator)],
        "@death_cam" => vec![Slot::Number(&mut state.death_cam)],
        "playerstotal" => vec![Slot::Number(&mut state.playerstotal)],
        "@SOFT_SCREEN" => vec![Slot::Flag(&mut state.soft_screen)],
        "ax" => vec![Slot::Numbers(&mut world.atoms.ax)],
        "hscreen_x" => vec![Slot::Number(&mut state.hscreen_x)],
        "ay" => vec![Slot::Numbers(&mut world.atoms.ay)],
        "hscreen_y" => vec![Slot::Number(&mut state.hscreen_y)],
        "@key_shift" => vec![Slot::Flag(&mut state.key_shift)],
        "key_right" => vec![Slot::Flag(&mut state.key_right)],
        "key_left" => vec![Slot::Flag(&mut state.key_left)],
        "key_down" => vec![Slot::Flag(&mut state.key_down)],
        "key_fall" => vec![Slot::Flag(&mut state.key_fall)],
        "ok" => vec![Slot::Flag(&mut state.ok)],
        "placement_tries" => vec![Slot::Number(&mut state.placement_tries)],
        "matrix" => vec![Slot::Numbers(&mut state.matrix)],
        "slots_total" => vec![Slot::Number(&mut state.slots_total)],
        "i3" => vec![Slot::Number(&mut state.i3)],
        "gunstotal" => vec![Slot::Number(&mut state.gunstotal)],
        "lgame_scale" => vec![Slot::Number(&mut state.lgame_scale)],
        "UNLIMITED_SCREEN_REFRESH_RATE" => {
            vec![Slot::Flag(&mut state.unlimited_screen_refresh_rate)]
        }
        "surf_lnk_to" => vec![Slot::Numbers(&mut state.surf_lnk_to)],
        "vehiclestotal" => vec![Slot::Number(&mut state.vehiclestotal)],
        "aactive" => vec![Slot::Scripts(&mut world.atoms.aactive)],
        "owner_base_vehicles" => vec![Slot::Number(&mut state.owner_base_vehicles)],
        "atox" => vec![Slot::Numbers(&mut world.atoms.atox)],
        "atoy" => vec![Slot::Numbers(&mut world.atoms.atoy)],
        "arad" => vec![Slot::Numbers(&mut world.atoms.arad)],
        "amat" => vec![Slot::Numbers(&mut world.atoms.amat)],
        "around" => vec![Slot::Flags(&mut world.atoms.around)],
        "chdef" => vec![Slot::Numbers(&mut world.chains.chdef)],
        "gspeed" => vec![Slot::Number(&mut state.gspeed)],
        "aio" => vec![Slot::Scripts(&mut world.atoms.aio)],
        "key_pick" => vec![Slot::Flag(&mut state.key_pick)],
        "x3" => vec![Slot::Number(&mut state.vehicle_kinds.x3)],
        "y3" => vec![Slot::Number(&mut state.vehicle_kinds.y3)],
        "x4" => vec![Slot::Number(&mut state.x4)],
        "atim" => vec![Slot::Scripts(&mut world.atoms.atim)],
        "chio" => vec![Slot::Scripts(&mut world.chains.chio)],
        "n2" => vec![Slot::Number(&mut state.n2)],
        "horizontal_contact" => vec![Slot::Number(&mut state.horizontal_contact)],
        "vertical_contact" => vec![Slot::Number(&mut state.vertical_contact)],
        "lite_phys" => vec![Slot::Flag(&mut state.lite_phys)],
        "mp_last_linked" => vec![Slot::Number(&mut state.mp_last_linked)],
        "lax" => vec![Slot::Numbers(&mut world.atoms.lax)],
        "lay" => vec![Slot::Numbers(&mut world.atoms.lay)],
        "sitmax" => vec![Slot::Number(&mut state.sitmax)],
        "game_mode" => vec![Slot::Number(&mut state.game_mode)],
        "trigger_player_initiator" => vec![Slot::Number(&mut state.trigger_player_initiator)],
        "owner_base_guns" => vec![Slot::Number(&mut state.owner_base_guns)],
        "easy_mode" => vec![Slot::Flag(&mut state.easy_mode)],
        "dying_weapon_drop" => vec![Slot::Flag(&mut state.dying_weapon_drop)],
        "unstable_weapon_drop" => vec![Slot::Flag(&mut state.unstable_weapon_drop)],
        "casual_mode" => vec![Slot::Flag(&mut state.casual_mode)],
        "strict_mode" => vec![Slot::Flag(&mut state.strict_mode)],
        "grenades_total" => vec![Slot::Number(&mut state.grenades_total)],
        "grenades_port_total" => vec![Slot::Number(&mut state.grenades_port_total)],
        "grenades_sh_total" => vec![Slot::Number(&mut state.grenades_sh_total)],
        "upd_weps_i" => vec![Slot::Number(&mut state.upd_weps_i)],
        "fun_damage_taken" => vec![Slot::Number(&mut state.fun_damage_taken)],
        "fun_damage_made" => vec![Slot::Number(&mut state.fun_damage_made)],
        "@fun_headshots_made" => vec![Slot::Number(&mut state.fun_headshots_made)],
        "@fun_nice_bullets" => vec![Slot::Number(&mut state.fun_nice_bullets)],
        "i7" => vec![Slot::Number(&mut state.i7)],
        "upd_weps_i2" => vec![Slot::Number(&mut state.upd_weps_i2)],
        "@maxef" => vec![Slot::Number(&mut state.maxef)],
        "super_computer" => vec![Slot::Flag(&mut state.super_computer)],
        "c_sim_stress" => vec![Slot::Flag(&mut state.c_sim_stress)],
        "meat_mode" => vec![Slot::Flag(&mut state.meat_mode)],
        "ok2" => vec![Slot::Flag(&mut state.ok2)],
        "APRIL_2025" => vec![Slot::Flag(&mut state.april_2025)],
        "player_width" => vec![Slot::Number(&mut state.player_width)],
        "retux" => vec![Slot::Number(&mut state.retux)],
        "retuy" => vec![Slot::Number(&mut state.retuy)],
        "boxestotal" => vec![Slot::Number(&mut state.boxestotal)],
        "boxx" => vec![Slot::Numbers(&mut state.spatial.boxx)],
        "boxy" => vec![Slot::Numbers(&mut state.spatial.boxy)],
        "boxw" => vec![Slot::Numbers(&mut state.spatial.boxw)],
        "boxh" => vec![Slot::Numbers(&mut state.spatial.boxh)],
        "fps_now" => vec![Slot::Number(&mut state.fps_now)],
        "debug_mode" => vec![Slot::Flag(&mut state.debug_mode)],
        "timerstotal" => vec![Slot::Number(&mut state.timerstotal)],
        "barrelstotal" => vec![Slot::Number(&mut state.barrelstotal)],
        "owner_base_barrels" => vec![Slot::Number(&mut state.owner_base_barrels)],
        "flarestotal" => vec![Slot::Number(&mut world.flares.flarestotal)],
        "flare_power" => vec![Slot::Numbers(&mut world.flares.flare_power)],
        "decorstotal" | "@decorstotal" => vec![Slot::Number(&mut level.decorstotal)],
        "mini_scenario_cur" => vec![Slot::Number(&mut state.held_grenade.mini_scenario_cur)],
        "mp_assigning_special" => vec![Slot::Number(&mut state.mp_assigning_special)],
        "pressed_grenade_kind" => vec![Slot::Number(&mut state.held_grenade.pressed_grenade_kind)],
        "mini_scenario_phase" => vec![Slot::Number(&mut state.held_grenade.mini_scenario_phase)],
        "psychoblood_mode" => vec![Slot::Number(&mut state.hurt_feedback.psychoblood_mode)],
        "i4" => vec![Slot::Number(&mut state.i4)],
        "global_regen_speed" => vec![Slot::Number(&mut state.global_regen_speed)],
        "global_regen_delay" => vec![Slot::Number(&mut state.global_regen_delay)],
        "spawn" => vec![Slot::Flag(&mut state.spawn)],
        "TOOLTIPS" => vec![Slot::Flag(&mut state.tooltips)],
        "anonymous_mode" => vec![Slot::Flag(&mut state.anonymous_mode)],
        "lastcurx" => vec![Slot::Number(&mut state.tooltip.lastcurx)],
        "lastcury" => vec![Slot::Number(&mut state.tooltip.lastcury)],
        "tooltip_updated" => vec![Slot::Flag(&mut state.tooltip.tooltip_updated)],
        "watertotal" => vec![Slot::Number(&mut state.watertotal)],
        "wa_friction" => vec![Slot::Scripts(&mut world.water.wa_friction)],
        "wax" => vec![Slot::NumberArray(&mut world.water.wax)],
        "waw" => vec![Slot::Numbers(&mut world.water.waw)],
        "way" => vec![Slot::NumberArray(&mut world.water.way)],
        "wah" => vec![Slot::Numbers(&mut world.water.wah)],
        "wadamage" => vec![Slot::NumberArray(&mut world.water.wadamage)],
        "@rest_time" => vec![Slot::Number(&mut state.tooltip.rest_time)],
        "@water_name" => vec![Slot::MaybeText(&mut state.tooltip.water_name)],
        "@acid_name" => vec![Slot::MaybeText(&mut state.tooltip.acid_name)],
        "chat_i" => vec![Slot::Number(&mut state.chat.chat_i)],
        "chat_i2" => vec![Slot::Number(&mut state.chat.chat_i2)],
        "chat_i3" => vec![Slot::Number(&mut state.chat.chat_i3)],
        "chat_xx" => vec![Slot::Number(&mut state.chat.chat_xx)],
        "@is_traced" => vec![Slot::Flag(&mut state.chat.is_traced)],
        "@censoreship" => vec![Slot::Flag(&mut state.censoreship)],
        "badges_enabled" => vec![Slot::Flag(
            &mut state.main_timeline.level_start.badges_enabled,
        )],
        "badge_reached" => vec![Slot::Flags(&mut state.badges.badge_reached)],
        "badge_stat" => vec![Slot::Numbers(&mut state.badges.badge_stat)],
        "badge_stat_max" => vec![Slot::Numbers(&mut state.badges.badge_stat_max)],
        "levels_passed" => vec![Slot::Number(&mut state.campaign.levels_passed)],
        "@cmpg_this_level" => vec![Slot::Number(&mut state.campaign.cmpg_this_level)],
        "@award" => vec![Slot::Flag(&mut state.campaign.award)],
        "@GAMEPLAY_MODIFICATIONS" => vec![Slot::Text(
            &mut state.main_timeline.load_input.match_settings,
        )],
        "skin_color_head" => vec![Slot::Scripts(&mut state.main_timeline.skin_color_head)],
        "skin_color_body" => vec![Slot::Scripts(&mut state.main_timeline.skin_color_body)],
        "skin_color_arms" => vec![Slot::Scripts(&mut state.main_timeline.skin_color_arms)],
        "skin_color_legs" => vec![Slot::Scripts(&mut state.main_timeline.skin_color_legs)],
        "LEVEL_POINTER" => vec![Slot::Number(&mut state.campaign.level_pointer)],
        "@cmpg_money" | "cmpg_money" => vec![Slot::Number(&mut state.campaign.cmpg_money)],
        "@game_beaten" => vec![Slot::Flag(&mut state.campaign.game_beaten)],
        "c_i" => vec![Slot::MaybeNumber(&mut state.c_i)],
        "c_str" => vec![Slot::MaybeText(&mut state.c_str)],
        "c_i2" => vec![Slot::MaybeNumber(&mut state.c_i2)],
        "display_chat" => vec![Slot::Number(&mut state.chat.display_chat)],
        "current_hint" => vec![Slot::Text(&mut state.hint.current_hint)],
        "@map_id" => vec![Slot::Text(&mut state.map_id)],
        "pitimer" => vec![Slot::Number(&mut state.hint.pitimer)],
        "respawn_logic_last_addr" => vec![Slot::Number(&mut state.respawn.respawn_logic_last_addr)],
        "current_frame" => vec![Slot::Number(&mut state.main_timeline_frame)],
        "vc_fresh" => vec![Slot::Flag(&mut state.vc_fresh)],
        "force_custom_map" => vec![Slot::Flag(&mut state.force_custom_map)],
        "mp_start_grenades_count" => vec![Slot::Number(&mut state.respawn.mp_start_grenades_count)],
        "@start_atotal" => vec![Slot::Number(&mut level.lighting.start_atotal)],
        "@start_chtotal" => vec![Slot::Number(&mut level.lighting.start_chtotal)],
        "@mp_start_guns_total" => vec![Slot::Number(&mut level.lighting.mp_start_guns_total)],
        "@MP_enc_restarts" => vec![Slot::Number(
            &mut state.main_timeline.level_start.mp_enc_restarts,
        )],
        "mp_start_grenades_port_count" => vec![Slot::Number(
            &mut state.respawn.mp_start_grenades_port_count,
        )],
        "mp_start_grenades_sh_count" => {
            vec![Slot::Number(&mut state.respawn.mp_start_grenades_sh_count)]
        }
        "pspeed" => vec![Slot::Number(&mut state.pspeed)],
        "maxbulletlife" => vec![Slot::Number(&mut state.maxbulletlife)],
        "global_fall_damage_mult" => vec![Slot::Number(&mut state.global_fall_damage_mult)],
        "global_fall_sensitivity_mult" => {
            vec![Slot::Number(&mut state.global_fall_sensitivity_mult)]
        }
        "boost_mult" => vec![Slot::Number(&mut state.boost_mult)],
        "boost_high_physics" => vec![Slot::Number(&mut state.boost_high_physics)],
        "boost_low_physics" => vec![Slot::Number(&mut state.boost_low_physics)],
        "gravity" => vec![Slot::Number(&mut state.gravity)],
        "regionstotal" => vec![Slot::Number(&mut state.regionstotal)],
        "doorstotal" => vec![Slot::Number(&mut state.doorstotal)],
        "pushstotal" => vec![Slot::Number(&mut state.pushstotal)],
        "rocket_speed_mult" => vec![Slot::Number(&mut state.rocket_speed_mult)],
        "grenade_speed_mult" => vec![Slot::Number(&mut state.grenade_speed_mult)],
        "plasma_speed_mult" => vec![Slot::Number(&mut state.plasma_speed_mult)],
        "mp_favor_the_shooter" => vec![Slot::Flag(&mut state.mp_favor_the_shooter)],
        "multiplayer_repsawn_timer_speed" => {
            vec![Slot::Number(&mut level.multiplayer_repsawn_timer_speed)]
        }
        "mp_fps" => vec![Slot::Number(&mut state.frame_rate.mp_fps)],
        "pro_bots" => vec![Slot::Flag(&mut state.pro_bots)],
        "i" => vec![Slot::Number(&mut state.loop_index)],
        "mp_ping2" => vec![Slot::Number(&mut state.mp_ping2)],
        "i2" => vec![Slot::Number(&mut state.i2)],
        "u2" => vec![Slot::Number(&mut state.u2)],
        "dying_after" => vec![Slot::Number(&mut state.dying_after)],
        "spawn_text_for" => vec![Slot::Number(&mut state.spawn_text_for)],
        "on_user_connected_trigger" => vec![Slot::Plain(&mut level.on_user_connected_trigger)],
        "mp_myspecials_total" => vec![Slot::Number(&mut state.mp_myspecials_total)],
        "effcolor" => vec![Slot::MaybeNumber(&mut state.effcolor)],
        "aof" => vec![Slot::Numbers(&mut world.atoms.aof)],
        "atotal" => vec![Slot::Number(&mut state.atotal)],
        "ablood" => vec![Slot::Numbers(&mut world.atoms.ablood)],
        "show_frag_messages" => vec![Slot::Flag(&mut level.show_frag_messages)],
        "pulsmax" => vec![Slot::Number(&mut state.pulsmax)],
        "trigger_player_killer" => vec![Slot::Number(&mut state.trigger_player_killer)],
        "mp_real_deaths" => vec![Slot::Number(&mut state.mp_real_deaths)],
        "wall_hit" => vec![Slot::Number(&mut state.wall_hit)],
        "head_hit" => vec![Slot::Number(&mut state.head_hit)],
        "mp_kills_in_a_row" => vec![Slot::Number(&mut state.mp_kills_in_a_row)],
        "mp_kills_in_a_row_top" => vec![Slot::Number(&mut state.mp_kills_in_a_row_top)],
        "@projectile_sync_counter#2" => vec![Slot::Number(&mut state.projectile_sync_counter)],
        "pulscur" => vec![Slot::Number(&mut state.pulscur)],
        "ainwater" => vec![Slot::Flags(&mut world.atoms.ainwater)],
        "ainwater_shape" => vec![Slot::Numbers(&mut world.atoms.ainwater_shape)],
        "owner_base_projectiles" => vec![Slot::Number(&mut state.owner_base_projectiles)],
        "tnds" => vec![Slot::Number(&mut level.tnds)],
        "blood_effect_timer" => vec![Slot::Number(&mut state.blood_effect_timer)],
        "lite_phys_from" => vec![Slot::Number(&mut state.lite_phys_from)],
        "extra_low_mult" => vec![Slot::Number(&mut state.extra_low_mult)],
        "fps_last" => vec![Slot::Number(&mut state.fps_last)],
        "atom_hash_keys" => vec![Slot::Numbers(&mut world.atom_hash.atom_hash_keys)],
        "thispulspeed" => vec![Slot::Number(&mut state.thispulspeed)],
        "ragdoll_collide" => vec![Slot::Flag(&mut state.ragdoll_collide)],
        "atom_hash_cell_size" => vec![Slot::Number(&mut world.atom_hash.atom_hash_cell_size)],
        "owner_base_players" => vec![Slot::Number(&mut state.owner_base_players)],
        "owner_range" => vec![Slot::Number(&mut state.owner_range)],
        "cx" => vec![Slot::Number(&mut state.cx)],
        "cy" => vec![Slot::Number(&mut state.cy)],
        "offset_balance" => vec![Slot::MaybeNumber(&mut state.offset_balance)],
        "temp_coef" => vec![Slot::MaybeNumber(&mut state.temp_coef)],
        "pushx" => vec![Slot::Numbers(&mut world.pushers.pushx)],
        "pushw" => vec![Slot::Numbers(&mut world.pushers.pushw)],
        "pushy" => vec![Slot::Numbers(&mut world.pushers.pushy)],
        "pushh" => vec![Slot::Numbers(&mut world.pushers.pushh)],
        "pushtox" => vec![Slot::Numbers(&mut world.pushers.pushtox)],
        "pushtoy" => vec![Slot::Numbers(&mut world.pushers.pushtoy)],
        "g_maxy" => vec![Slot::Number(&mut state.g_maxy)],
        "violence" => vec![Slot::Flag(&mut state.violence)],
        "pres_ok" => vec![Slot::Flag(&mut state.pres_ok)],
        "pres_bottom" => vec![Slot::Flag(&mut state.pres_bottom)],
        "pres_top" => vec![Slot::Flag(&mut state.pres_top)],
        "pres_right" => vec![Slot::Flag(&mut state.pres_right)],
        "pres_left" => vec![Slot::Flag(&mut state.pres_left)],
        "f_ok" => vec![Slot::Flag(&mut state.f_ok)],
        "f_min" => vec![Slot::Number(&mut state.f_min)],
        "y4" => vec![Slot::Number(&mut state.y4)],
        "reflect_distance" => vec![Slot::Number(&mut level.reflect_distance)],
        "shnades_total" => vec![Slot::Number(&mut state.shnades_total)],
        "allow_light_break" => vec![Slot::Flag(&mut state.allow_light_break)],
        "lampstotal" => vec![Slot::Number(&mut state.lampstotal)],
        "lamps_power2" => vec![Slot::NumberArray(&mut state.lamps_power2)],
        "lamps_x" => vec![Slot::Numbers(&mut state.lamps_x)],
        "lamps_y" => vec![Slot::Numbers(&mut state.lamps_y)],
        "body_hit" => vec![Slot::Number(&mut state.body_hit)],
        "legs_hit" => vec![Slot::Number(&mut state.legs_hit)],
        "arms_hit" => vec![Slot::Number(&mut state.arms_hit)],
        "mp_allow_client_side_kills" => vec![Slot::Flag(&mut state.mp_allow_client_side_kills)],
        "expl_hurt_full" => vec![Slot::Flag(&mut state.expl_hurt_full)],
        "arcade_game_mode" => vec![Slot::Flag(&mut state.arcade_game_mode)],
        "v2" => vec![Slot::Number(&mut state.v2)],
        "mp_half_bot" => vec![Slot::Flag(&mut state.mp_half_bot)],
        "bugs" => vec![Slot::Flag(&mut state.bugs)],
        "injured" => vec![Slot::Flag(&mut state.injured)],
        "auto_revive" => vec![Slot::Flag(&mut state.auto_revive)],
        "rx" => vec![Slot::Number(&mut state.rx)],
        "ry" => vec![Slot::Number(&mut state.ry)],
        "low_hps" => vec![Slot::Flag(&mut state.low_hps)],
        "hunt_lost" => vec![Slot::Number(&mut state.hunt_lost)],
        "hints" => vec![Slot::Flag(&mut state.hints)],
        "mp_enc_deaths" => vec![Slot::Number(&mut state.mp_enc_deaths)],
        "mp_gbd" => vec![Slot::Number(&mut state.mp_gbd)],
        "fun_eliminated" => vec![Slot::Number(&mut state.fun_eliminated)],
        "key_grab" => vec![Slot::Flag(&mut state.key_grab)],
        "last_psi" => vec![Slot::Number(&mut state.last_psi)],
        "open_top" => vec![Slot::Flag(&mut state.open_top)],
        "g_miny" => vec![Slot::Number(&mut state.g_miny)],
        "g_minx" => vec![Slot::Number(&mut state.g_minx)],
        "g_maxx" => vec![Slot::Number(&mut state.g_maxx)],
        "pushstab" => vec![Slot::Numbers(&mut world.pushers.pushstab)],
        "pushdamage" => vec![Slot::Numbers(&mut world.pushers.pushdamage)],
        "hup" => vec![Slot::Flag(&mut state.hup)],
        "ok3" => vec![Slot::Flag(&mut state.ok3)],
        "global_collision" => vec![Slot::Flag(&mut state.global_collision)],
        "normal_spine_length" => vec![Slot::Number(&mut state.normal_spine_length)],
        "normal_shoulder_length" => vec![Slot::Number(&mut state.normal_shoulder_length)],
        "key_kinetic" => vec![Slot::Flag(&mut state.key_kinetic)],
        "kinetic_range" => vec![Slot::Number(&mut state.kinetic_range)],
        "cinetic_target" => vec![Slot::Number(&mut state.cinetic_target)],
        "kinetic_through_walls" => vec![Slot::Flag(&mut state.kinetic_through_walls)],
        "no_psi" => vec![Slot::Flag(&mut state.no_psi)],
        "flakes_total" => vec![Slot::Number(&mut state.flakes_total)],
        "flakes_spreadout" => vec![Slot::Number(&mut state.flakes.flakes_spreadout)],
        "nonmute" => vec![Slot::Flag(&mut state.sound_mix.nonmute)],
        "dist_to_face" => vec![Slot::Number(&mut state.dist_to_face)],
        "smod" => vec![Slot::MaybeNumber(&mut state.sound_mix.smod)],
        "smod2" => vec![Slot::MaybeNumber(&mut state.sound_mix.smod2)],
        "i6" => vec![Slot::Number(&mut state.i6)],
        "cr_i4" => vec![Slot::Number(&mut state.cr_i4)],
        "i5" => vec![Slot::Number(&mut state.i5)],
        "chtotal" => vec![Slot::Number(&mut world.chains.chtotal)],
        "ch_p" => vec![Slot::Numbers(&mut world.chains.ch_p)],
        "ch_c" => vec![Slot::Numbers(&mut world.chains.ch_c)],
        "crjoint_cycle" => vec![Slot::Number(&mut state.crjoint_cycle)],
        "disposing_atom" => vec![Slot::Flag(&mut state.disposing_atom)],
        "tracer_i4" => vec![Slot::Number(&mut state.tracer_i4)],
        "a_rectangle_min_x" => vec![Slot::Number(&mut state.a_rectangle_min_x)],
        "a_rectangle_min_y" => vec![Slot::Number(&mut state.a_rectangle_min_y)],
        "a_rectangle_max_x" => vec![Slot::Number(&mut state.a_rectangle_max_x)],
        "a_rectangle_max_y" => vec![Slot::Number(&mut state.a_rectangle_max_y)],
        "min_x" => vec![Slot::Number(&mut state.min_x)],
        "max_x" => vec![Slot::Number(&mut state.max_x)],
        "min_y" => vec![Slot::Number(&mut state.min_y)],
        "max_y" => vec![Slot::Number(&mut state.max_y)],
        "dx" => vec![Slot::Number(&mut state.dx)],
        "a" => vec![Slot::Number(&mut state.slope)],
        "b" => vec![Slot::Number(&mut state.intercept)],
        "tmp2" => vec![Slot::Number(&mut state.tmp2)],
        "mxnds1" => vec![Slot::Number(&mut level.mxnds1)],
        "mxnds2" => vec![Slot::Number(&mut level.mxnds2)],
        "mxnds3" => vec![Slot::Number(&mut level.mxnds3)],
        "auto_pick_new_weps" => vec![Slot::Flag(&mut state.auto_pick_new_weps)],
        "curA" => vec![Slot::Text(&mut state.cur_a)],
        "action_loop_index" => vec![Slot::Number(&mut state.action_loop_index)],
        "action_atom_index" => vec![Slot::Script(&mut state.action_atom_index)],
        "synonym_id" => vec![Slot::Numbers(&mut level.synonym_id)],
        "action_player_loop" => vec![Slot::Number(&mut state.action_player_loop)],
        "curB" => vec![Slot::Text(&mut state.cur_b)],
        "fps_delta" => vec![Slot::Number(&mut state.frame_rate.fps_delta)],
        "CAMPAIGN_ABILITY" => vec![Slot::Number(&mut state.frame_rate.campaign_ability)],
        "sp_unlimit_framerate" => vec![Slot::Flag(&mut state.frame_rate.sp_unlimit_framerate)],
        "grav_working" => vec![Slot::Flag(&mut state.sound_mix.grav_working)],
        "@no_wind" => vec![Slot::Flag(&mut state.sound_mix.no_wind)],
        "@main_song_started" => vec![Slot::MaybeNumber(&mut state.sound_mix.main_song_started)],
        "mus_working" => vec![Slot::Flag(&mut state.sound_mix.mus_working)],
        "am_wind_working" => vec![Slot::Flag(&mut state.sound_mix.am_wind_working)],
        "am_base_working" => vec![Slot::Flag(&mut state.sound_mix.am_base_working)],
        "main_song_working" => vec![Slot::Flag(&mut state.sound_mix.main_song_working)],
        "music_colddown" => vec![Slot::Number(&mut level.music_colddown)],
        "cur_music_volume" => vec![Slot::Number(&mut level.cur_music_volume)],
        "music_volume" => vec![Slot::Number(&mut state.sound_mix.music_volume)],
        "wind_base" => vec![Slot::Number(&mut state.sound_mix.wind_base)],
        crate::whole_frame::backgrounds::BACKGROUNDS_TOTAL => {
            vec![Slot::Number(&mut level.backgrounds_total)]
        }
        "fx_volume" => vec![Slot::Number(&mut state.sound_mix.fx_volume)],
        "hit_frags_timer" => vec![Slot::Number(&mut state.hit_sound.hit_frags_timer)],
        "hit_frags" => vec![Slot::Numbers(&mut state.hit_sound.hit_frags)],
        "hit_frame_damage" => vec![Slot::Number(&mut state.hit_sound.hit_frame_damage)],
        "gtlt" => vec![Slot::Number(&mut state.frame_close.gtlt)],
        "enable_level_logic_errors" => vec![Slot::Flag(&mut level.enable_level_logic_errors)],
        "@trigger_flag" => vec![Slot::Flag(&mut level.trigger_flag)],
        "@allow_screenshoting" | "allow_screenshoting" => vec![Slot::Flag(
            &mut state.main_timeline.level_start.allow_screenshoting,
        )],
        "@images_loaded" | "images_loaded" => {
            vec![Slot::Number(
                &mut state.main_timeline.level_start.images_loaded,
            )]
        }
        "last_badge" => vec![Slot::Number(&mut state.respawn.last_badge)],
        "limb_breaking_allowed" => vec![Slot::Flag(&mut state.limb_breaking_allowed)],
        "hurt_x4" => vec![Slot::Number(&mut state.hurt_x4)],
        "hurt_y4" => vec![Slot::Number(&mut state.hurt_y4)],
        "hurt_xx2" => vec![Slot::Number(&mut state.hurt_xx2)],
        "hurt_yy2" => vec![Slot::Number(&mut state.hurt_yy2)],
        "nextef" => vec![Slot::Number(&mut state.nextef)],
        "eftemp" => vec![Slot::Number(&mut state.eftemp)],
        "ef_xx" => vec![Slot::Number(&mut state.ef_xx)],
        "ef_yy" => vec![Slot::Number(&mut state.ef_yy)],
        "dm_slots_on_spawn" => vec![Slot::Plains(&mut level.dm_slots_on_spawn)],
        "dm_max_guns_on_spawn" => vec![Slot::Number(&mut level.dm_max_guns_on_spawn)],
        "alert_i5" => vec![Slot::Number(&mut state.alert_i5)],
        "alert_tes" => vec![Slot::Number(&mut state.alert_tes)],
        "chdamp" => vec![Slot::Numbers(&mut world.chains.chdamp)],
        "chtypa" => vec![Slot::Numbers(&mut world.chains.chtypa)],
        "near_box_bsp_left" => vec![Slot::Number(&mut state.spatial.near_box_bsp_left)],
        "near_box_bsp_stepsize" => vec![Slot::Number(&mut state.spatial.near_box_bsp_stepsize)],
        "near_box_bsp_top" => vec![Slot::Number(&mut state.spatial.near_box_bsp_top)],
        "near_box_bsp_width" => vec![Slot::Number(&mut state.spatial.near_box_bsp_width)],
        "near_box_bsp_height" => vec![Slot::Number(&mut state.spatial.near_box_bsp_height)],
        "nextpulf" => vec![Slot::Flag(&mut state.nextpulf)],
        "nextpuli" => vec![Slot::Number(&mut state.nextpuli)],
        "allow" => vec![Slot::Flag(&mut state.allow)],
        "is2" => vec![Slot::Number(&mut state.is2)],
        "apply_remote_impulses" => vec![Slot::Flag(&mut state.apply_remote_impulses)],
        "optimalupd" => vec![Slot::Flag(&mut state.optimalupd)],
        "hurt_i4" => vec![Slot::Script(&mut state.hurt_feedback.hurt_i4)],
        "hpwarning" => vec![Slot::Flag(&mut state.hurt_feedback.hpwarning)],
        "hp_warn_max" => vec![Slot::Number(&mut state.hurt_feedback.hp_warn_max)],
        "cwp" => vec![Slot::Number(&mut state.cwp)],
        "cwp_d" => vec![Slot::Number(&mut state.cwp_d)],
        "vtr_i2" => vec![Slot::Number(&mut state.flakes.vtr_i2)],
        "tracer_ok" => vec![Slot::Flag(&mut state.tracer_ok)],
        "tracer_i5" => vec![Slot::Number(&mut state.tracer_i5)],
        "fun_spent_bullets" => vec![Slot::Number(&mut state.fun_spent_bullets)],
        "mp_last_clear_shot_time" => vec![Slot::Number(&mut state.mp_last_clear_shot_time)],
        "fall_impact_stability" => vec![Slot::Flag(&mut state.fall_impact_stability)],
        "fall_impact_height" => vec![Slot::Number(&mut state.fall_impact_height)],
        "global_fall_damage_mult_limbs" => {
            vec![Slot::Number(&mut state.global_fall_damage_mult_limbs)]
        }
        "phys_stress" => vec![Slot::Number(&mut world.chains.phys_stress)],
        "phys_got_stress" => vec![Slot::Flag(&mut world.chains.phys_got_stress)],
        "triggerstotal" => vec![Slot::Number(&mut level.triggerstotal)],
        "user_says_trigger" => vec![Slot::Number(&mut level.user_says_trigger)],
        "allow_var_sync" => vec![Slot::Flag(&mut level.allow_var_sync)],
        "weapon_penetration_factor" => vec![Slot::Number(&mut state.weapon_penetration_factor)],
        "kinetic_module_enabled" => vec![Slot::Flag(&mut state.kinetic_module_enabled)],
        "mp_let_alive_players_hear_dead" => {
            vec![Slot::Flag(&mut state.mp_let_alive_players_hear_dead)]
        }
        "mp_allow_leaderboard_details" => vec![Slot::Flag(&mut state.mp_allow_leaderboard_details)],
        "guest_access" => vec![Slot::Flag(&mut state.guest_access)],
        "def_login" => vec![Slot::Text(&mut state.def_login)],
        "@nickname" => vec![Slot::Text(&mut state.main_timeline.load_input.nickname)],
        "mp_room_name" => vec![Slot::Text(&mut state.mp_room_name)],
        "can_get_exp_for_level" => vec![Slot::Flag(
            &mut state.main_timeline.level_start.can_get_exp_for_level,
        )],
        "user_says_id" => vec![Slot::Plain(&mut state.user_says_id)],
        "user_says_text" => vec![Slot::Plain(&mut state.user_says_text)],
        "mp_map_name" => vec![Slot::Text(&mut state.mp_map_name)],
        "chat_lastid" | "@chat_lastid" => vec![Slot::Number(&mut state.chat_lastid)],
        "next_map_temp" | "@next_map_temp" => vec![Slot::MaybeText(&mut state.next_map_temp)],
        "cur_loading" | "@cur_loading" => {
            vec![Slot::Text(&mut state.main_timeline.load_input.cur_loading)]
        }
        "packed_text" | "@packed_text" => {
            vec![Slot::Text(&mut state.main_timeline.load_input.map_text)]
        }
        "main_debug_mode" => vec![Slot::Flag(&mut state.main_debug_mode)],
        "vs_salt" => vec![Slot::Number(&mut state.vs_salt)],
        _ => Vec::new(),
    }
}

/// Load the global `key`; `false` when this crate does not model it.
/// The object of key binds a global names: `trigger_to_key_binds_down`
/// or `trigger_to_key_binds_up`.
fn key_binds<'state>(
    state: &'state mut State,
    key: &str,
) -> Option<&'state mut Vec<(BindKey, ScriptValue)>> {
    let start = &mut state.main_timeline.level_start;
    match key {
        "trigger_to_key_binds_down" => Some(&mut start.trigger_to_key_binds_down),
        "trigger_to_key_binds_up" => Some(&mut start.trigger_to_key_binds_up),
        _ => None,
    }
}

/// A recorded object of key binds: each key a key code's text or
/// `"undefined"`, each value a number or `undefined`.
fn load_key_binds(value: &Value) -> ReplayResult<Vec<(BindKey, ScriptValue)>> {
    let mut binds = Vec::new();
    for (key, bound) in crate::whole_frame::values::object(value)? {
        let bind_key = if key == "undefined" {
            BindKey::Undefined
        } else {
            let code = pb2_game::script_value::string_to_number(key);
            if pb2_game::number_text::number_to_string(code) != *key {
                return Err(format!("a key bind under the key {key}").into());
            }
            BindKey::Code(code)
        };
        binds.push((bind_key, crate::whole_frame::values::script_value(bound)?));
    }
    Ok(binds)
}

/// An object of key binds as the samples record it.
fn dump_key_binds(binds: &[(BindKey, ScriptValue)]) -> Value {
    let mut fields = Map::new();
    for (key, bound) in binds {
        let name = match key {
            BindKey::Code(code) => pb2_game::number_text::number_to_string(*code),
            BindKey::Undefined => String::from("undefined"),
        };
        fields.insert(name, crate::whole_frame::values::script_json(*bound));
    }
    Value::Object(fields)
}

/// The uids `decode_uid` looks up, which the trigger runner's cases
/// read and none writes.
const SYNONYM_UID: &str = "synonym_uid";

/// The sky clip, whose frame the map's `sky` setting and case 192 choose
/// `lightmap_cache`, the cached light map
/// ([`pb2_game::contact::State::lightmap_cache`]): a bitmap, whose drawing is not
/// modeled and keeps its recorded value, or `null`.
const LIGHTMAP_CACHE: &str = "@lightmap_cache";

/// ([`pb2_game::map_load::level::Level::sky_frame`]).
const SKY: &str = "sky";

/// A clip's `currentFrame` as the samples name it.
const CURRENT_FRAME: &str = "current_frame";

/// `character_text`, the pending text of the spawn text effect and its
/// character: `[text or -1, character or -1]`.
const CHARACTER_TEXT: &str = "@character_text";

/// The value `character_text` holds for "none".
const NO_CHARACTER_TEXT: f64 = -1.0;

/// Load `character_text` into [`State::spawn_text`] and
/// [`State::spawn_text_target`].
fn load_character_text(state: &mut State, value: &Value) -> ReplayResult<()> {
    let entries = value.as_array().ok_or("character_text is not a list")?;
    let text = entries.first().ok_or("character_text[0]")?;
    state.spawn_text = match text {
        found if crate::whole_frame::values::is_number(found) => {
            if number(found)?.to_bits() != NO_CHARACTER_TEXT.to_bits() {
                return Err("character_text[0] is a number other than -1".into());
            }
            None
        }
        Value::String(found) => Some(found.clone()),
        _ => return Err(format!("character_text[0] is {text}").into()),
    };
    state.spawn_text_target = number(entries.get(1).ok_or("character_text[1]")?)?;
    Ok(())
}

/// `character_text` as the sampler records it.
fn dump_character_text(state: &State) -> Value {
    let text = state.spawn_text.as_ref().map_or_else(
        || hex(NO_CHARACTER_TEXT),
        |found| Value::String(found.clone()),
    );
    Value::Array(vec![text, hex(state.spawn_text_target)])
}

/// The global `mp_gamestate`, a getter over the match's details
/// ([`pb2_game::contact::State::mp_gamestate`]): nothing to load, and read
/// back after the frame.
const MP_GAMESTATE: &str = "mp_gamestate";

pub(crate) fn load_global(
    game: &mut Game,
    key: &str,
    value: &Value,
    input: &Map<String, Value>,
) -> ReplayResult<bool> {
    let slots = scalar_slots(&mut game.state, &mut game.world, &mut game.level, key);
    if !slots.is_empty() {
        for slot in slots {
            load_slot(slot, value)?;
        }
        return Ok(true);
    }
    if key == GLOBAL_THIS || key == ROOT {
        load_global_this(game, value, input)?;
    }
    if key == MP_GAMESTATE {
        return Ok(true);
    }
    if key == crate::whole_frame::timers::TIMER_CALLS {
        crate::whole_frame::timers::load_timers(game, input)?;
        return Ok(true);
    }
    if key == objects::CURSOR_LINES {
        return Ok(true);
    }
    if key == CHARACTER_TEXT {
        load_character_text(&mut game.state, value)?;
        return Ok(true);
    }
    if key == crate::whole_frame::chat_box::CHAT_INPUT_BOX {
        crate::whole_frame::chat_box::load_box(&mut game.state, value)?;
        return Ok(true);
    }
    if key == crate::whole_frame::chat_box::RENDER_FRAME_STARTS {
        crate::whole_frame::chat_box::load_starts(&mut game.state, value)?;
        return Ok(true);
    }
    if key == LIGHTMAP_CACHE {
        game.state.lightmap_cache = !value.is_null();
        return Ok(true);
    }
    if crate::whole_frame::light_map::load(game, key, value)? {
        return Ok(true);
    }
    if key == SKY {
        if let Some(frame) = value.get(CURRENT_FRAME) {
            game.level.sky_frame = number(frame)?;
        }
        return Ok(true);
    }
    if let Some(binds) = key_binds(&mut game.state, key) {
        *binds = load_key_binds(value)?;
        return Ok(true);
    }
    if key == SYNONYM_UID {
        game.level.synonym_uid = value
            .as_array()
            .ok_or("synonym_uid is no array")?
            .iter()
            .map(|uid| {
                uid.as_str()
                    .map(String::from)
                    .ok_or("a uid that is no text")
            })
            .collect::<Result<_, _>>()?;
        return Ok(true);
    }
    if key == PB2_BULLET {
        bullet::load_pb2_bullet(&mut game.state.bullet_logic, value)?;
        return Ok(true);
    }
    if let Some(vector) = bullet::vector_slot(&mut game.state.bullet_logic, key) {
        bullet::load_vector(vector, value)?;
        return Ok(true);
    }
    if key == crate::whole_frame::decors::INTERPOLATED_DECORS {
        game.state.interpolated_decors =
            crate::whole_frame::decors::interpolated_decors(input, value)?;
        return Ok(true);
    }
    if key == GRAVITATOR_DECORS {
        game.level.gravitator_decors = gravitator_decors(input, value)?;
        return Ok(true);
    }
    if key == ACTION_TIMES {
        game.state.action_times = action_times(value)?;
        return Ok(true);
    }
    if key == crate::whole_frame::subjects::LOCK_CAMERA_REGION {
        crate::whole_frame::subjects::load_camera_lock(&mut game.state, input, value)?;
        return Ok(true);
    }
    if let Some(inventory) = inventory_of(&mut game.state, key) {
        *inventory = load_inventory(value)?;
        return Ok(true);
    }
    if mix::load_mix_global(game, key, value)? {
        return Ok(true);
    }
    if crate::whole_frame::screens::load_screen_global(game, key, value)? {
        return Ok(true);
    }
    if crate::whole_frame::multiplayer::load_multiplayer_global(game, key, value)? {
        return Ok(true);
    }
    if crate::whole_frame::sound::load_sound_library(&mut game.state, key, value)? {
        return Ok(true);
    }
    objects::load_object_global(game, key, value, input)
}

/// The trigger runner's profile `action_times`
/// ([`pb2_game::trigger::ActionTimes`]).
pub(crate) const ACTION_TIMES: &str = "@action_times";

/// The guns a hero keeps, `inventory_a` and `inventory_b`.
fn inventory_of<'state>(
    state: &'state mut State,
    key: &str,
) -> Option<&'state mut Vec<InventoryItem>> {
    match key {
        "inventory_a" => Some(&mut state.campaign.inventory_a),
        "inventory_b" => Some(&mut state.campaign.inventory_b),
        _ => None,
    }
}

/// A recorded inventory: an array of `{mdl, upg}`.
fn load_inventory(value: &Value) -> ReplayResult<Vec<InventoryItem>> {
    list(value, |item| {
        Ok(InventoryItem {
            model: field(item, "mdl")?
                .as_str()
                .ok_or("an item's mdl is not text")?
                .to_owned(),
            upg: crate::whole_frame::values::script_value(field(item, "upg")?)?,
        })
    })
}

/// An inventory after the frame, as the sample records it.
fn dump_inventory(inventory: &[InventoryItem]) -> Value {
    Value::Array(
        inventory
            .iter()
            .map(|item| serde_json::json!({"mdl": item.model, "upg": crate::whole_frame::values::script_json(item.upg)}))
            .collect(),
    )
}

/// The recorded profile: `null`, or an array whose holes read `undefined`.
fn action_times(value: &Value) -> ReplayResult<ActionTimes> {
    if value.is_null() {
        return Ok(ActionTimes(None));
    }
    Ok(ActionTimes(Some(list(value, script_value)?)))
}

/// The profile after the frame, as the sample records it.
fn dump_action_times(times: &ActionTimes) -> Value {
    times.0.as_ref().map_or(Value::Null, |list| {
        Value::Array(list.iter().copied().map(script_json).collect())
    })
}

/// The gravitator decorations `gravitator_decors`, a Set of clips whose
/// places [`pb2_game::gravitator_sound::update_gravitator_vol`] mixes the
/// hum from, writing `smod` and `smod2` for each.
pub(crate) const GRAVITATOR_DECORS: &str = "@gravitator_decors";

/// The recorded gravitator decorations, in the Set's order, by their
/// place in the recorded `decors`; a clip that is no decoration is not
/// modeled.
pub(crate) fn gravitator_decors(
    input: &Map<String, Value>,
    value: &Value,
) -> ReplayResult<Vec<usize>> {
    list(field(value, "values")?, |clip| {
        crate::whole_frame::subjects::position_in(input, "decors", clip)
            .ok_or_else(|| "a gravitator clip that is no decoration".into())
    })
}

/// The Set after the frame: the decorations of
/// [`pb2_game::map_load::level::Level::gravitator_decors`] as `decors`
/// records them after the frame.
pub(crate) fn dump_gravitator_decors(game: &Game, actual: &mut Map<String, Value>) {
    if !actual.contains_key(GRAVITATOR_DECORS) {
        return;
    }
    let Some(decors) = actual.get("decors").and_then(Value::as_array).cloned() else {
        return;
    };
    let members: Vec<Value> = game
        .level
        .gravitator_decors
        .iter()
        .filter_map(|at| decors.get(*at).cloned())
        .collect();
    actual.insert(
        GRAVITATOR_DECORS.to_owned(),
        serde_json::json!({ "values": members }),
    );
}

/// The global object `pb2_bullet`.
const PB2_BULLET: &str = "pb2_bullet";

/// The main timeline `root`, on which the game sets globals too, as on
/// the global object: the trigger runner's callees name `root.<name>`,
/// such as the bullet's scratch vectors `A` and `B`.
const ROOT: &str = "root";

/// The global object, whose properties are the globals a script creates
/// by assigning them (`a`, `b`, `dx`): the sampler records them on it
/// once they exist.
const GLOBAL_THIS: &str = "globalThis";

/// Load the plain globals of the global object that the frame's own
/// scope does not record: those a `var` local of `onEnterFrame` hides
/// (`dx`) and those recorded only there.
fn load_global_this(
    game: &mut Game,
    value: &Value,
    input: &Map<String, Value>,
) -> ReplayResult<()> {
    for (name, recorded) in crate::whole_frame::values::object(value)? {
        let is_hidden =
            crate::whole_frame::FRAME_LOCALS.contains(&name.as_str()) || !input.contains_key(name);
        if !is_hidden {
            continue;
        }
        for slot in scalar_slots(&mut game.state, &mut game.world, &mut game.level, name) {
            load_slot(slot, recorded).map_err(|error| format!("globalThis.{name}: {error}"))?;
        }
        if let Some(vector) = bullet::vector_slot(&mut game.state.bullet_logic, name) {
            bullet::load_vector(vector, recorded)
                .map_err(|error| format!("globalThis.{name}: {error}"))?;
        }
    }
    Ok(())
}

/// The global object after the frame: each plain global on it read back
/// from the game, and one the frame created (absent before, as
/// `undefined` is) added once the game holds a value for it.
fn dump_global_this(game: &mut Game, before: &Value, after: &Value) -> ReplayResult<Value> {
    let mut fields = crate::whole_frame::values::object(before)?.clone();
    let names = fields
        .keys()
        .chain(after.as_object().into_iter().flat_map(Map::keys))
        .cloned()
        .collect::<std::collections::BTreeSet<_>>();
    for name in names {
        let recorded = fields.get(&name).cloned();
        if let Some(vector) = bullet::vector_slot(&mut game.state.bullet_logic, &name) {
            let vector = *vector;
            if let Some(found) = &recorded {
                fields.insert(name, bullet::dump_vector(vector, found)?);
            }
            continue;
        }
        let slots = scalar_slots(&mut game.state, &mut game.world, &mut game.level, &name);
        let Some(slot) = slots.into_iter().next() else {
            continue;
        };
        let undefined = serde_json::json!(["undefined"]);
        let dumped = dump_slot_over(
            slot,
            Some(recorded.as_ref().unwrap_or(&undefined)),
            after.get(&name),
        );
        if recorded.is_none() && dumped == undefined {
            continue;
        }
        fields.insert(name, dumped);
    }
    Ok(Value::Object(fields))
}

/// The global `key` after the frame, or `None` when this crate does not
/// model it. A global kept twice reads back the copy the frame changed.
pub(crate) fn dump_global(
    game: &mut Game,
    key: &str,
    before: &Value,
    after: &Value,
    events: &Events,
) -> ReplayResult<Option<Value>> {
    let slots = scalar_slots(&mut game.state, &mut game.world, &mut game.level, key);
    if !slots.is_empty() {
        let copies: Vec<Value> = slots
            .into_iter()
            .map(|slot| dump_slot_over(slot, Some(before), Some(after)))
            .collect();
        let changed = copies.iter().find(|copy| *copy != before);
        return Ok(changed.or(copies.first()).cloned());
    }
    if key == MP_GAMESTATE {
        return Ok(Some(hex(game.state.mp_gamestate())));
    }
    if key == crate::whole_frame::timers::TIMER_CALLS {
        return Ok(Some(crate::whole_frame::timers::dump_calls(game, after)?));
    }
    if key == objects::CURSOR_LINES {
        return Ok(Some(objects::dump_cursor_lines(&game.state, before)?));
    }
    if key == ACTION_TIMES {
        return Ok(Some(dump_action_times(&game.state.action_times)));
    }
    if key == CHARACTER_TEXT {
        return Ok(Some(dump_character_text(&game.state)));
    }
    if key == crate::whole_frame::chat_box::CHAT_INPUT_BOX {
        return Ok(Some(crate::whole_frame::chat_box::dump_box(
            &game.state,
            before,
        )));
    }
    if key == crate::whole_frame::chat_box::RENDER_FRAME_STARTS {
        return Ok(Some(crate::whole_frame::chat_box::dump_starts(&game.state)));
    }
    if let Some(binds) = key_binds(&mut game.state, key) {
        return Ok(Some(dump_key_binds(binds)));
    }
    if let Some(dumped) = crate::whole_frame::light_map::dump(game, key, before) {
        return Ok(Some(dumped));
    }
    if key == LIGHTMAP_CACHE {
        let kept = if game.state.lightmap_cache {
            before.clone()
        } else {
            Value::Null
        };
        return Ok(Some(kept));
    }
    if key == SKY {
        let mut sky = before.clone();
        if let Some(fields) = sky.as_object_mut()
            && fields.contains_key(CURRENT_FRAME)
        {
            fields.insert(
                CURRENT_FRAME.to_owned(),
                crate::whole_frame::values::hex(game.level.sky_frame),
            );
        }
        return Ok(Some(sky));
    }
    if let Some(inventory) = inventory_of(&mut game.state, key) {
        return Ok(Some(dump_inventory(inventory)));
    }
    if key == PB2_BULLET {
        return Ok(Some(bullet::dump_pb2_bullet(
            &mut game.state.bullet_logic,
            before,
            after,
        )?));
    }
    if let Some(vector) = bullet::vector_slot(&mut game.state.bullet_logic, key) {
        return Ok(Some(bullet::dump_vector(*vector, before)?));
    }
    if let Some(mixed) = mix::dump_mix_global(game, key, before)? {
        return Ok(Some(mixed));
    }
    if let Some(screen) = crate::whole_frame::screens::dump_screen_global(game, key, before)? {
        return Ok(Some(screen));
    }
    if let Some(found) =
        crate::whole_frame::multiplayer::dump_multiplayer_global(game, key, before, events)?
    {
        return Ok(Some(found));
    }
    if key == crate::whole_frame::sound::SOUND_LIBRARY {
        return Ok(Some(crate::whole_frame::sound::sound_library_text(
            &game.state,
            before,
        )));
    }
    let dumped = objects::dump_object_global(game, key, before, after, events)?;
    if key == GLOBAL_THIS || key == ROOT {
        let base = dumped.unwrap_or_else(|| before.clone());
        return Ok(Some(dump_global_this(game, &base, after)?));
    }
    Ok(dumped)
}
