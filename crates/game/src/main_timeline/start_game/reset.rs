//! The first part of `StartGame` (game/scripts/frame18.js:32–341): the
//! level's rules take their defaults and every list and count of the last
//! level is emptied.
use crate::atom::World;
use crate::contact::{Event, Events, State};
use crate::main_timeline::events::ScreenEvent;
use crate::main_timeline::start_game::StartError;
use crate::map_load::level::Level;

/// The rules of a level, before its map sets its own.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:32–58
pub(crate) fn reset_rules(
    state: &mut State,
    level: &mut Level,
    events: &mut Events,
) -> Result<(), StartError> {
    state.vc_fresh = true;
    crate::main_timeline::game_scene::create_game_hud(state, events)?;
    level.sky_frame = 1.0;
    events.push(Event::Screen(ScreenEvent::SkyColorReset));
    state.kinetic_module_enabled = !state.mp_mode;
    state.mp_let_alive_players_hear_dead = true;
    state.mp_allow_leaderboard_details = true;
    state.april_2025 = false;
    state.allow_timeshift = true;
    state.pspeed = 60.0;
    state.weapon_penetration_factor = 1.0;
    state.maxbulletlife = 30.0;
    state.rocket_speed_mult = 1.0;
    state.grenade_speed_mult = 1.0;
    state.plasma_speed_mult = 1.0;
    state.freeze_offscreen_entities = true;
    state.lock_camera_region = crate::contact::CameraLock::Null;
    state.lock_camera_intensity = 0.0;
    Ok(())
}

/// The value of `cond ? app : other` with `cond` the multiplayer app.
fn app_rule(is_app: bool, app: f64, other: f64) -> f64 {
    if is_app {
        app
    } else {
        other
    }
}

/// The key binds of triggers, the switches a map may set, the damage and
/// regeneration rules, and the lists of the last map's images, songs and
/// timeouts.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:60–102
pub(crate) fn reset_switches(state: &mut State, level: &mut Level) {
    let start = &mut state.main_timeline.level_start;
    start.trigger_to_key_binds_down.clear();
    start.trigger_to_key_binds_up.clear();
    level.gravitator_decors.clear();
    state.anonymous_mode = false;
    level.allow_var_sync = false;
    state.allow_light_break = true;
    state.naive_hit_confirmation = false;
    level.quick_save = true;
    state.dying_weapon_drop = true;
    state.unstable_weapon_drop = true;
    state.global_regen_speed = 1.0;
    let is_app = state.mp_mode && state.mp_app;
    state.global_regen_delay = app_rule(is_app, 2.0, 1.0);
    state.global_fall_damage_mult = app_rule(is_app, 1.0, 1.0);
    state.global_fall_sensitivity_mult = app_rule(is_app, 0.9, 1.0);
    state.boost_mult = 1.0;
    state.boost_high_physics = app_rule(is_app, 2.8, 1.0);
    state.boost_low_physics = 1.0;
    level.custom_songs.clear();
    level.custom_images.clear();
    state.temp_keep_dmg_belows.clear();
    state.temp_ignore_gun_pick.clear();
    state.possible_bullet_data.clear();
    state.respawn.timeouts.clear();
    level.custom_images_requested = 0.0;
    let start = &mut state.main_timeline.level_start;
    start.images_loaded = 0.0;
    start.images_data_loaded = 0.0;
    start.images_ready_to_render = 0.0;
    start.images_finished_loading = 0.0;
}

/// The water and acid names, the hint bar, the bad words count, the
/// links between objects, the level title, the team switch banner and the
/// multiplayer counts.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:104–156
pub(crate) fn reset_names(state: &mut State, level: &mut Level, events: &mut Events) {
    state.main_timeline.level_start.allow_screenshoting = true;
    state.tooltip.water_name = Some("Water".into());
    state.tooltip.acid_name = Some("Acid".into());
    state.hint.visible = false;
    state.hint.alpha = crate::script_value::ScriptValue::Boolean(true);
    state.hint.current_hint.clear();
    state.hint.shown_hint.clear();
    let start = &mut state.main_timeline.level_start;
    start.mp_bad_words_said = crate::contact::js_max(0.0, start.mp_bad_words_said - 1.0);
    state.mp_last_linked = -1.0;
    level.synonym_uid.clear();
    level.synonym_id.clear();
    state.main_timeline.level_start.enemy_sender_i = 0.0;
    state.main_timeline.level_start.mp_last_message_patience = 0.0;
    events.push(Event::Screen(ScreenEvent::HideLevelTitle));
    events.push(Event::Screen(ScreenEvent::RewindLevelTitle));
    events.push(Event::Screen(ScreenEvent::HideNewActive));
    events.push(Event::Screen(ScreenEvent::RewindNewActive));
    state.plazma_game = true;
    state.sound_mix.no_wind = false;
    level.mp_startbarrels.clear();
    let start = &mut state.main_timeline.level_start;
    start.mp_pbug = 0.0;
    start.mp_pwarn = false;
    state.death_cam = -1.0;
    for list in &mut start.unused_lists {
        list.clear();
    }
    start.unused_count = 0.0;
    state.shnades.clear();
    state.shnades_total = 0.0;
    state.bullet_logic.shnades_next = 0.0;
}

/// Every list of the last map's objects is emptied, the projectile slots
/// are made anew and the lamps are forgotten. A list this crate keeps as
/// two lists, the simulation's in [`World`] and the loader's in
/// [`Level`], empties both. `bg_cast` is a new array (frame18.js:172), no
/// longer the `null` the last map's light map left
/// ([`crate::map_load::lighting::Lighting::bg_cast_released`]).
///
/// Original: block in `StartGame`, game/scripts/frame18.js:158–235
///
/// # Errors
/// As [`reset_projectile_slots`].
pub(crate) fn empty_lists(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
) -> Result<(), StartError> {
    world.atom_hash.atom_hash_cells.clear();
    world.atom_hash.emptied_atom_hash_cells.clear();
    world.atom_interpolation_samples.clear();
    let spatial = &mut state.spatial;
    spatial.boxx.clear();
    spatial.boxy.clear();
    spatial.boxw.clear();
    spatial.boxh.clear();
    level.boxmat.clear();
    level.backgrounds.clear();
    level.backgrounds.clear();
    level.backgrounds.clear();
    level.backgrounds.clear();
    level.backgrounds.clear();
    level.lighting.bg_cast_released = false;
    let pushers = &mut world.pushers;
    pushers.pushx.clear();
    pushers.pushy.clear();
    pushers.pushtox.clear();
    pushers.pushtoy.clear();
    pushers.pushstab.clear();
    pushers.pushdamage.clear();
    pushers.pushw.clear();
    pushers.pushh.clear();
    world.flares.flare.clear();
    world.flares.flare_power.clear();
    empty_water_and_atoms(world);
    let chains = &mut world.chains;
    chains.chtypa.clear();
    chains.ch_p.clear();
    chains.ch_c.clear();
    chains.chdef.clear();
    chains.chdamp.clear();
    chains.chio.clear();
    state.main_timeline.level_start.chtsilp.clear();
    world.barrels.clear();
    level.barrels.clear();
    world.guns.clear();
    level.guns.clear();
    world.mens.clear();
    level.characters.clear();
    state.main_timeline.level_start.placeholder_players = alloc::vec::Vec::new();
    world.vehicles.clear();
    level.vehicles.clear();
    state.doors.clear();
    level.doors.clear();
    level.decors.clear();
    world.triggers.clear();
    level.triggers.clear();
    world.timers.clear();
    level.timers.clear();
    world.regions.clear();
    level.regions.clear();
    reset_projectile_slots(state, world)?;
    for list in &mut state.main_timeline.level_start.danger_lists {
        *list = alloc::vec::Vec::new();
    }
    level.surf_lnk = alloc::vec::Vec::new();
    state.surf_lnk_to = alloc::vec::Vec::new();
    state.ef.clear();
    state.lamps_x.clear();
    state.lamps_y.clear();
    level.lamps_power.clear();
    state.lamps_power2.clear();
    Ok(())
}

/// The water's and the atoms' lists.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:183–203
fn empty_water_and_atoms(world: &mut World) {
    let water = &mut world.water;
    water.wax.clear();
    water.way.clear();
    water.waw.clear();
    water.wah.clear();
    water.wadamage.clear();
    water.wa_friction.clear();
    let atoms = &mut world.atoms;
    atoms.ax.clear();
    atoms.ay.clear();
    atoms.atox.clear();
    atoms.atoy.clear();
    atoms.aio.clear();
    atoms.aof.clear();
    atoms.arad.clear();
    atoms.around.clear();
    atoms.amat.clear();
    atoms.atim.clear();
    atoms.acollided.clear();
    atoms.ainwater.clear();
    atoms.ainwater_shape.clear();
    atoms.ablood.clear();
    atoms.aactive.clear();
}

/// `$TсТMp()`: `puls` takes `pulsmax` slots, then slots 0 to `pulsmax`
/// are set to `null`, the last of them one past the length set.
///
/// Original: `$TсТMp`, game/scripts/frame2.js:4805–4810
///
/// # Errors
/// [`StartError::Unrepresentable`] where `pulsmax` is not an array
/// length.
pub fn reset_projectile_slots(state: &State, world: &mut World) -> Result<(), StartError> {
    let count =
        crate::atom::slot(state.pulsmax).ok_or(StartError::Unrepresentable("frame2.js", 4807))?;
    world.puls.resize(count, None);
    for slot in 0..=count {
        match world.puls.get_mut(slot) {
            Some(entry) => *entry = None,
            None => world.puls.push(None),
        }
    }
    Ok(())
}

/// The debug screen comes to the top, the level's modes and counts start
/// over, every key is up and the energy is full.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:238–341
///
/// # Errors
/// [`StartError::Untranslated`] where the chat input was open when the
/// last level ended: the chat's reopening `$НоHA1` (frame2.js:3935) is not
/// translated.
pub(crate) fn reset_counts(
    state: &mut State,
    world: &mut World,
    level: &mut Level,
    events: &mut Events,
) -> Result<(), StartError> {
    events.push(Event::Screen(ScreenEvent::AddDebugScreen));
    state.casual_mode = false;
    state.strict_mode = false;
    state.auto_revive = true;
    state.meat_mode = false;
    state.no_psi = false;
    level.step_size = 20.0;
    world.flares.flarestotal = 0.0;
    state.main_timeline.level_start.disable_next_click = false;
    state.main_timeline.level_start.rnd = 1.0;
    state.render_min_x = 0.0;
    state.render_min_y = 0.0;
    state.render_max_x = 0.0;
    state.render_max_y = 0.0;
    state.tooltip.rest_time = 0.0;
    state.tooltip.lastcury = 0.0;
    state.tooltip.lastcurx = 0.0;
    state.last_psi = 1.0;
    state.main_timeline.level_start.mp_teamkills = 0.0;
    level.force_snow = false;
    state.mp_gamestate = 0.0;
    state.tooltip.tooltip_updated = false;
    let start = &mut state.main_timeline.level_start;
    if start.chat_was_open && start.mp_chat_input {
        return Err(StartError::Untranslated("frame18.js", 263));
    }
    start.gamechat_input_text.clear();
    start.mp_chat_input = false;
    events.push(Event::Screen(ScreenEvent::HideChatInput));
    start.chat_was_open = false;
    reset_match(state, level);
    reset_keys(state, world, events);
    Ok(())
}

/// The match's counts and the level's object counts.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:275–310
fn reset_match(state: &mut State, level: &mut Level) {
    state.mp_force_disconnect = false;
    let start = &mut state.main_timeline.level_start;
    start.mp_custom_events.clear();
    start.mp_deaths = 0.0;
    start.mp_kills = 0.0;
    state.hurt_feedback.hpwarning = false;
    state.grenades_total = 0.0;
    state.grenades_port_total = 0.0;
    state.grenades_sh_total = 0.0;
    state.mp_enc_deaths = 0.0;
    state.mp_real_deaths = 0.0;
    state.main_timeline.level_start.mp_enc_restarts = 0.0;
    state.mp_gbd = -1.0;
    state.held_grenade.mini_scenario_cur = -1.0;
    state.held_grenade.mini_scenario_phase = 0.0;
    state.system_non_stop = true;
    state.main_timeline.level_start.stoped_by_focus = false;
    state.open_top = true;
    state.firstframe = true;
    state.gravity = 0.5;
    state.regionstotal = 0.0;
    level.triggerstotal = 0.0;
    state.timerstotal = 0.0;
    state.doorstotal = 0.0;
    level.attachments.clear();
    level.decorstotal = 0.0;
    level.backgrounds_total = 0.0;
    state.playerstotal = 0.0;
    state.boxestotal = 0.0;
    state.lampstotal = 0.0;
    state.watertotal = 0.0;
    state.gunstotal = 0.0;
    state.pushstotal = 0.0;
    state.vehiclestotal = 0.0;
    state.barrelstotal = 0.0;
}

/// Every key is up, nothing is held by the kinetic module, the energy is
/// full and the effect and tracer counters start over.
///
/// Original: block in `StartGame`, game/scripts/frame18.js:311–341
fn reset_keys(state: &mut State, world: &mut World, events: &mut Events) {
    state.key_left = false;
    state.key_right = false;
    state.key_up = false;
    state.key_down = false;
    state.key_grenade = false;
    state.key_pick = false;
    state.key_alt = false;
    state.key_shift = false;
    state.key_grab = false;
    state.key_kinetic = false;
    state.key_fall = false;
    state.frame_close.key_ctrl = false;
    state.cinetic_target = -1.0;
    state.is_fire_held = false;
    state.timeshift = 0.0;
    state.energy_max = 100.0;
    state.energy = 100.0;
    let start = &mut state.main_timeline.level_start;
    start.joint_align = -1.0;
    start.dangerstotal = 0.0;
    state.pulscur = 0.0;
    state.nextef = 0.0;
    state.main_timeline.level_start.lamps_skips = 1.0;
    state.atotal = 0.0;
    world.chains.chtotal = 0.0;
    events.push(Event::Screen(ScreenEvent::ClearDamageReport));
    state.main_timeline.level_start.network_report_allowed = true;
    state.tracer_i4 = 0.0;
    state.tracer_i5 = 0.0;
    state.main_timeline.level_start.tracer_i3 = 0.0;
}
