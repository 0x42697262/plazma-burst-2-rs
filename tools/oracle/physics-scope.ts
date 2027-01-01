import { parse } from "acorn";
import { ancestor, base } from "acorn-walk";
import { readFileSync } from "node:fs";
import { place, placeOf } from "#mapping/places";

/**
 * Physics follows direct calls into physics and collision declarations.
 * Player samples PlayerLogic (frame2.js:33269), its nested rotate and the
 * listed callees only, so the existing physics captures keep their scope.
 * It also samples the projectile helpers the gun fire and the death block
 * call, and five blocks of PlayerLogic from a first statement to the first
 * of the statements that can follow them: bot control (33949, ends before
 * 34994), the death block (35007, before 35415) and the gun drop (35427,
 * before 35510, or 35915 when its sword recovery is skipped), and the
 * fire block (35510, before 35915) with shoot_bullet (31688),
 * is_fast_firing (31628), p_alert (17934), heal_gun_applied (5222) with
 * make_dying (16656) and apply_lowered_hp (2228), and
 * set_atom_original_position (4641), and the map's bounds and pushers
 * (35915, before 36010) with verift_mp, hurt and flow_at. Inside
 * `if(mc.hea>0)` (36010) it samples the step and contacts (36015, before
 * 36300), water and aim (36300, before 36386), standing and the mp verify
 * (36386, before 36901), the effects (36901, before 37071), the pose
 * (37071, before 37374) and the local player's aim (37374, before 37485),
 * and after it the rest of the loop body (37485), which ends at the loop's
 * update `i++` (33273). A block reads what is referenced from its first
 * statement up to its first exit, or to the end of the block that lists its
 * first statement when it ends at a loop's update.
 */
/**
 * Functions the fire block calls, directly or through them, whose globals
 * and properties its samples also record, so that a replay of the block
 * can run them: shoot_bullet, apply_recoil, is_fast_firing, p_alert,
 * heal_gun_applied, make_dying, apply_lowered_hp,
 * set_atom_original_position, the projectile slot helpers, new_bullet,
 * the projectile sync, create_point, the line traces, the gun change,
 * hurt, wake_up_atom and dispose_atom.
 */
const fireCallees = [place("shoot_bullet"), place("apply_recoil"), place("is_fast_firing"), place("p_alert"),
  place("heal_gun_applied"), place("make_dying"), place("apply_lowered_hp"),
  place("set_atom_original_position"), place("dispose_projectile"), place("nextpul"), place("new_bullet"),
  place("sync_projectile_create"), place("send_projectile_remove"), place("create_point"),
  place("trace_line_f_nopushers"), place("trace_line"), place("changed_gun"), place("redraw_psi"),
  place("hurt"), place("wake_up_atom"), place("dispose_atom"), place("get_atom_original_position")];

/**
 * Functions hurt calls, directly or through them, that keep simulation
 * state: make_dying, hurt_nopain, say, spawn_player_immediately with the
 * gun change and create_point, connect, the atom hash, inc_badge, and
 * effect with what it calls. Their network, save, hint and color helpers
 * are left out.
 */
const hurtCallees = [place("hurt"), place("make_dying"), place("hurt_nopain"), place("say"),
  place("spawn_player_immediately"), place("changed_gun"), place("redraw_psi"), place("create_point"),
  place("connect"), place("atom_hash_key"), place("atom_hash_cell"),
  place("inc_badge"), place("flow_at")];
/**
 * effect, the effect slot release (32986, 32994), p_alert, dist2_d,
 * trace_line, play_sound and dist3_dm.
 */
const effectCallees = [place("effect"), place("release_effect"), place("visible"), place("p_alert"),
  place("dist2_d"), place("math_pow2"), place("trace_line"), place("math_abs"), place("play_sound"),
  place("dist3_dm")];

/**
 * Callees of the vehicle loop of the game loop (frame2.js:38754–40520):
 * turn_bone3, turn_bone4, putout_car, put_in_car, physics_explosion,
 * explosion_sound, create_point, dispose_atom, wake_up_atom, the gun
 * change, the traces, dist2_d, get_lite_phys, math_abs and set_mc_frame.
 */
const vehicleCallees = [place("turn_bone3"), place("turn_bone4"), place("putout_car"), place("put_in_car"),
  place("physics_explosion"), place("explosion_sound"), place("create_point"), place("dispose_atom"),
  place("wake_up_atom"), place("changed_gun"),
  place("redraw_psi"), place("trace_line"), place("trace_point"), place("trace_point_only_boxes"),
  place("dist2_d"), place("get_lite_phys"), place("math_abs"), place("set_mc_frame")];
/**
 * Callees of the gun loop (frame2.js:40525–41071): the bone snap, the gun
 * change, wake_up_atom, the gun removal (8269) and pickup (15018), the
 * line traces and crossings, dist2_d, set_mc_frame, and the atom
 * interpolation (25011) that the clip placement `$орООр` of each gun calls.
 */
const gunCallees = [place("snap_bone"), place("changed_gun"), place("redraw_psi"), place("wake_up_atom"),
  place("destroy_gun"), place("pick_up_gun"), place("check_cross_simple_opti"), place("trace_line"),
  place("dist2_d"), place("set_mc_frame"), place("interpolated_atom_position")];
/**
 * Callees of hurt_barrel (frame2.js:17546) when a barrel breaks: p_alert,
 * create_point, re_connect, connect, physics_explosion_no_sprite (17097)
 * with the explosion's push of a character (31080), its atom lookups
 * (31028, 31053), is_bullet_here_possible (32184), wake_up_atom, alerted,
 * shot_light, the traces, dist2_d, dist3_dm, explosion_sound_barrel
 * (17464), play_sound, math_abs, the reports, hurt_my_player,
 * apply_lowered_hp, hurt with its callees and effect with its callees.
 */
const barrelCallees = [place("hurt_barrel"), place("p_alert"), place("create_point"), place("re_connect"),
  place("connect"), place("physics_explosion_no_sprite"), place("apply_wave_damage_to_player_atom"),
  place("global_atom_id_toplayer_local_atom_id"), place("player_local_atom_id_toglobal_atom_id"),
  place("is_bullet_here_possible"), place("wake_up_atom"),
  place("alerted"), place("shot_light"), place("trace_line"), place("dist2_d"), place("dist3_dm"),
  place("explosion_sound_barrel"), place("play_sound"), place("math_abs"), place("damage_report"),
  place("frag_report"), place("hurt_my_player"), place("apply_lowered_hp"), ...hurtCallees,
  ...effectCallees];

/**
 * Properties of a barrel that its code names by a computed key, "g" or
 * "b_g" plus the debris number (frame2.js:17627, 41162–41179), and the
 * clips' visible, recorded for the barrel roots and the barrel loop.
 */
const debrisProperties = ["visible", ...[...Array(10).keys()].flatMap(piece => ["g" + piece, "b_g" + piece])];

/**
 * The weapon slots of a character, "_slot" plus the slot number 0 to 9
 * (frame2.js:7471–7476), named only by a computed key: the gun's
 * `picken_by` setter keeps its owner there (8884–8926), which the
 * trigger runner's gun actions reach (actions.js:583, 2035, 2042).
 */
const weaponSlotProperties = [...Array(10).keys()].map(slot => "_slot" + slot);

/**
 * The constraint ids of a character that only set_player_scale reads
 * among the trigger runner's callees (frame2.js:7225–7242: ch_leg1_min to
 * ch_body_ang5), which a character's scale action rescales (actions.js:3079).
 */
const characterConstraintProperties = ["$рeOоо", "$AТеОо", "$сН0АА", "$Ooс01", "$1HоAA", "$leOе0",
  "$НА1eО", "$Н10op", "$сMepо", "$MсoTO", "$1I0el", "$ToрlI"];

/**
 * The text a TextField holds behind its `text` accessor (flash.js:1967–1979),
 * which a decoration's text action sets (actions.js:3217).
 */
const textFieldProperties = ["_text"];

/**
 * The cursor object `myCursor` (game/scripts/ui.js:424–553) answers
 * `currentFrame`, `x` and `y` through getters: record the data behind
 * them, its frame `$1opOMН` and its clip `_sprite`.
 */
const cursorProperties = ["$1opOMН", "_sprite"];

/**
 * The chat lines `item0` to `item10` of the chat clip, which the chat
 * names by a computed key (frame2.js:41893).
 */
const chatProperties = [...Array(11).keys()].map(line => "item" + line);

/**
 * A clip's `visible` and a text's `htmlText` are getters over the data
 * fields `_visible` and `_htmlText` (game/scripts/flash.js:622–625,
 * 2153–2156).
 */
const displayFields = ["_visible", "_htmlText"];

/**
 * A SoundTransform answers `volume` and the four pans through getters
 * over these data fields (game/scripts/flash.js:3633–3680).
 */
const soundTransformFields = ["_volume", "_leftToLeft", "_leftToRight", "_rightToLeft", "_rightToRight"];

/**
 * The update callbacks a SoundTransform calls when a field changes
 * (flash.js:3645–3653): a sound's play adds one and its disposal removes
 * it (libs/audio.js:232, 278). A play whose ear volume is not finite
 * throws in it and leaves it there (audio.js:225–234), and every later
 * change of the transform throws again (frame2.js:3667, 3735).
 */
const soundCallbackFields = ["_proxied_update_callback"];

// The properties case 383's sprite cases can give Object.prototype through
// trigger_sprites.__proto__ (prototype-reads.ts), which every object of the
// page then inherits: each a global of the sample (since
// target/custom-trigger106), undefined until a map writes it.
const objectPrototypeGlobals = ["x", "y", "rotation", "scaleX", "scaleY", "alpha"]
  .map((name) => "Object.prototype." + name);

const scopes = {
  /**
   * The game loop onEnterFrame (frame2.js:38276) with its small callees
   * and its blocks from a first statement to the first of the statements
   * that can follow it: the held buttons (38282, before the try body at
   * 38300), the frame start (38300, before 38393), the
   * render bounds, time shift and overlay (38395, before 38460), the camera
   * (38504, before 38655), the view (38655, before 38754), the vehicle loop
   * (38754, before 40525), the gun loop (40525, before 41073), the timers
   * (41073, before 41110), the barrels (41110, before 41202), the flares
   * (41202, before 41266), the thrown grenade (41362, before 41527), the end of the world
   * step with get_fps (41527, before 41607), the multiplayer player (41607, before 41628),
   * the simulation timer (41628, before 41654), the cursor and tooltips (41654, before 41890),
   * and the chat (41890, before 41983); get_fps (5535) is a root too, and since
   * target/scenes-frame-tail damage_sound_logic (4453) and handle_respawn_and_level_end
   * (42163); update_gravitator_vol (43213) reads values the sampler cannot. The hint and the
   * sounds after it name sound objects of sounds.js that the page never defines, which
   * the sampler cannot read. hurt_barrel (17546) and
   * physics_explosion_no_sprite (17097) also record the globals of
   * their callees (rootCallees).
   */
  frame: {
    roots: [place("on_enter_frame"), place("turn_bone3"), place("turn_bone4"), place("snap_bone"),
      place("min_max"), place("check_cross_simple_opti"), place("update_atom_path_cache"), place("putout_car"),
      place("put_in_car"), place("physics_explosion"), place("explosion_sound"), place("hurt_barrel"),
      place("physics_explosion_no_sprite"), place("get_fps"), place("damage_sound_logic"),
      place("handle_respawn_and_level_end")],
    rootCallees: { [place("hurt_barrel")]: barrelCallees, [place("physics_explosion_no_sprite")]: barrelCallees },
    extraProperties: { [place("hurt_barrel")]: debrisProperties, [place("physics_explosion_no_sprite")]: debrisProperties, [place("update_barrels")]: debrisProperties,
      [place("on_enter_frame")]: [...cursorProperties, ...chatProperties],
      [place("update_crosshair")]: [...cursorProperties, ...displayFields],
      [place("update_chat")]: [...chatProperties, ...displayFields] },
    follows: [],
    blocks: [[place("take_pressed_buttons"), [place("start_frame")]], [place("start_frame"),
      [place("run_frame")]], [place("prepare_world_step"), [place("prepare_world_step.after")]],
      [place("update_camera"), [place("update_view")], [place("min_max"),
      place("morph_with_time_scale")]], [place("update_view"),
      [place("update_vehicles")], [place("dist2_d")]],
      [place("update_vehicles"), [place("update_guns")], vehicleCallees], [place("update_guns"),
      [place("update_timers")], gunCallees], [place("update_timers"), [place("update_barrels")]],
      [place("update_barrels"), [place("update_flares")], [place("dist2_d"), place("dispose_atom"),
      ...barrelCallees]], [place("update_flares"), [place("record_interpolation")]],
      [place("update_held_grenade"), [place("end_world_step")], [place("spawn_held_grenade"),
      place("turn_bone"), place("trace_line_f_nopushers"), place("wake_up_atom")]], [place("end_world_step"),
      [place("show_my_player")], [place("get_fps"), place("get_lite_phys")]],
      [place("show_my_player"), [place("measure_simulation")]], [place("measure_simulation"),
      [place("update_crosshair")]], [place("update_crosshair"), [place("update_chat")], [place("math_abs"),
      place("dist2_d"), place("gun_model_to_gun_name")]],
      [place("update_chat"), [place("update_hint")]]],
  },
  /**
   * The whole game loop for `replay_on_enter_frame`: onEnterFrame (38276)
   * records the globals and properties of every function it calls,
   * directly or through them (closureRoots), so one sample holds all a
   * frame reads; the respawn scope samples handle_respawn_and_level_end
   * (42163), damage_sound_logic (4453) and update_gravitator_vol (43213).
   *
   * The closure names about 700 properties, among them the display tree's
   * `parent` and `children`: read on every clip, they lead from one clip to
   * every clip, drawing and bitmap of the stage, and a sample of the floor
   * scene closed Chrome after 40 minutes. On a display object (MovieClip,
   * flash.js:552) the sampler skips `displaySkipped`: the tree, the
   * drawing (`graphics` with its `draw_operations` and `bounds`, the
   * bitmaps), the transforms and filters, the blending and the end
   * callback. The simulation reads none of them: frame2.js reads `parent`
   * and `children` only to add or remove clips (6738, 17014–17026,
   * 32996–32999) and in the multiplayer checks (38081–38084, 38212–38215),
   * `graphics` and `bounds` to draw and to place text and effect clips
   * (6518, 6525, 19792, 37543), and `blending` to draw (6393, 7581–7589).
   * A plain object keeps every key, such as an attachment's `parent` and
   * `child` (12978–12991). A sample reaching more than `limit` objects
   * fails the capture instead.
   */
  whole: {
    displaySkipped: ["parent", "children", "graphics", "draw_operations", "bounds", "bitmap",
      "bitmapData", "bitmap_data", "contentLoaderInfo", "transform", "colorTransform", "matrix",
      "filters", "soundTransform", "blending", "_onEndReached", "onEndReached"],
    limit: 200000,
    // The anti-tamper stores read the scale and position of the game
    // clip's parent (frame2.js:38212–38215), which displaySkipped leaves
    // out: the frame records that clip as a global of its own.
    // The weapon slot order (frame2.js:4136), which no frame reads, is
    // what the Q key walks: the page replay (crates/game/tests/page_replay.rs)
    // takes it from its first sample.
    // The statics of the multiplayer class the lag display reads
    // (function-samples.ts accessorGlobals) and the HUD layer it shows,
    // `globalThis.$I1ТеH0` (frame2.js:38354–38389); the network's state
    // (function-samples.ts `multiplayer.network`) and `mp_level_started`
    // (frame2.js:10514), which the sent state reads (libs/flash.js:441);
    // and the match's details whole (`multiplayer.match_details.whole`),
    // whose paths the server's partial updates write.
    extraGlobals: { [place("on_enter_frame")]: ["game.parent", "$OНАo1", "multiplayer.match_details",
      "multiplayer.match_details.whole", "hud.coop_timer", "hud.team_buttons", "characters.voice_stop_time", "sounds.library",
      "timeouts.calls", "cursor.lines", "$ТоМ1c", "$МlTOI", "$ТНpОО", "T_KEY_ACTION", "ENTER_KEY_ACTION",
      "multiplayer.pending_connection", "multiplayer.lobby_connection.ping", "multiplayer.network", "$I1ТеH0",
      "$1IHOН", ...objectPrototypeGlobals] },
    roots: [place("on_enter_frame"), placeOf("exec_trigger")],
    closureRoots: [place("on_enter_frame"), placeOf("exec_trigger")],
    scripts: ["actions.js"],
    // The runner's samples load into the whole frame's state, whose loader
    // reads the properties the frame's callees name: record them too.
    propertiesOf: { [placeOf("exec_trigger")]: [place("on_enter_frame")] },
    extraProperties: {
      // The SoundTransform fields: the master volume `vol` scales the
      // gravitator's hum (frame2.js:43260–43263), which a played save
      // can set to 0 (since the input-script captures).
      // The kind and target index of a projectile's ignored targets
      // (frame2.js:31528), which the closures $AМ1clр and $сOо01Т name.
      // A voice's `_name`, which the sent skin (frame2.js:7394) reads, and
      // the weapon slots `_slot0`–`_slot9` the sent state's properties read
      // through the getters `slot0`–`slot9` (frame2.js:7477–7480).
      // A sound source's `resource_name` (flash.js:87–124), the library's
      // id its `play` starts: a gun's `sou` is one.
      [place("on_enter_frame")]: [...cursorProperties, ...chatProperties, ...displayFields, ...debrisProperties, ...soundTransformFields,
        ...soundCallbackFields, "$T1c1lT", "$0AАеeA", "_name", ...weaponSlotProperties, "resource_name"],
      [placeOf("exec_trigger")]: [...cursorProperties, ...chatProperties, ...displayFields,
        ...debrisProperties, ...weaponSlotProperties, ...textFieldProperties, ...characterConstraintProperties, "atoms",
        ...soundTransformFields, ...soundCallbackFields],
    },
    // The level's variables and the key binds, as the trigger scope reads
    // them (the variables since target/frame-whole-gravitator2).
    // Since target/frame-whole-prototype-values also the sprites triggers
    // make by name, `$НсAОМ`.
    ownKeysOf: ["$ррAН", "$ОТAHе", "$сIМрO", "$НсAОМ"],
    follows: [],
    blocks: [],
  },
  /**
   * handle_respawn_and_level_end (42163) with the clips' `_visible` field
   * behind the `visible` getter (flash.js:622–625), which the frame scope
   * does not record, and damage_sound_logic (4453) and
   * update_gravitator_vol (43213).
   */
  respawn: {
    roots: [place("handle_respawn_and_level_end"), place("damage_sound_logic"),
      place("update_gravitator_vol")],
    extraProperties: { [place("handle_respawn_and_level_end")]: displayFields, [place("update_gravitator_vol")]: [...displayFields, ...soundTransformFields] },
    follows: [],
    blocks: [],
  },
  /**
   * The trigger runner exec_trigger (actions.js:47) alone, with the
   * globals of every function it calls (closureRoots), for
   * `replay_trigger_runner`. The whole scope samples it too.
   */
  trigger: {
    displaySkipped: ["parent", "children", "graphics", "draw_operations", "bounds", "bitmap",
      "bitmapData", "bitmap_data", "contentLoaderInfo", "transform", "colorTransform", "matrix",
      "filters", "soundTransform", "blending", "_onEndReached", "onEndReached"],
    limit: 200000,
    roots: [placeOf("exec_trigger")],
    closureRoots: [placeOf("exec_trigger")],
    scripts: ["actions.js"],
    propertiesOf: { [placeOf("exec_trigger")]: [place("on_enter_frame")] },
    // What the whole frame's loader reads besides (whole_frame in the
    // game crate's tests): the cursor, the chat lines, the clips' fields
    // behind their getters and the barrels' debris, and the atoms of the
    // shared empty atom hash cell; since target/custom-trigger54 the kind
    // and target index of a projectile's ignored targets, as the whole
    // scope records them (a thrown grenade's, in the plain map).
    extraProperties: {
      [placeOf("exec_trigger")]: [...cursorProperties, ...chatProperties, ...displayFields,
        ...debrisProperties, ...weaponSlotProperties, ...textFieldProperties, ...characterConstraintProperties, "atoms",
        ...soundTransformFields, ...soundCallbackFields, "$T1c1lT", "$0AАеeA"],
    },
    // The level's variables `$ррAН` (frame2.js:10572, 14880) are named by
    // the map: every own key is read (function-samples.ts `ownKeys`); so
    // are the key binds `$ОТAHе` and `$сIМрO` (frame2.js:10488–10489),
    // whose keys are the key codes the map names (actions.js:3812, 3820);
    // since target/custom-trigger71 the carried values `$MТOсc` and their
    // map ids `$OоТTo` (frame2.js:14883–14884), named by the map too
    // (actions.js:2644–2648); since target/custom-trigger74 the sprites
    // triggers make by name `$НсAОМ` (frame2.js:10531, actions.js:4613).
    ownKeysOf: ["$ррAН", "$ОТAHе", "$сIМрO", "$MТOсc", "$OоТTo", "$НсAОМ"],
    // Since target/custom-trigger89: the globals a block of the runner
    // also declares with `let` (case 28's block, actions.js:750–777, and
    // others), which the declaration scan takes for locals: mc3, the
    // placement tries, ok, u, v, mcc, i7 and i. At the runner's entry and
    // exit no such block is open, so each name reads the global. Since
    // target/custom-trigger91's screens map: what upload_screenshot tests
    // first (frame18.js:1496–1500), allow_screenshoting, images_loaded and
    // custom_images_requested, and what it reads besides, decorstotal and
    // flare_power.
    extraGlobals: {
      [placeOf("exec_trigger")]: ["$opOpТ", "$MрHpА", "ok", "u", "v", "$Т0TpA", "$cеНlН", "i",
        "$HlОеН", "$TOcHе", "$HTрМp", "$OОоНo", "$рHoеH", ...objectPrototypeGlobals],
    },
    follows: [],
    blocks: [],
  },
  physics: {
    roots: [place("atom_hash_key"), place("atom_hash_cell"), place("limit"), place("collision"),
      place("phys_hit"), place("clear_atom_interpolation"), place("interpolated_atom_position"),
      place("physics"), place("record_atom_interpolation"), place("push_atom_interpolation_sample"),
      place("physics2")],
    follows: ["physics", "collision"],
    blocks: [],
  },
  player: {
    roots: [
      place("player_logic"), place("rotate"), place("include_regen_in_hp_limit"), place("verift_mp"),
      place("turn_mp_bone2"), place("turn_bone"), place("morph_with_time_scale"), place("check_cross"),
      place("trace_point"), place("trace_line"), place("trace_line_f"),
      place("trace_ally_line"), place("ignore_gun_pick_temp"), place("random_element"), place("apply_recoil"),
      place("create_point"), place("dispose_projectile"), place("nextpul"), place("new_bullet"),
      place("sync_projectile_create"), place("send_projectile_remove"), place("spawn_held_grenade"),
      place("calc_wep_priority"),
      place("changed_gun"), place("redraw_psi"), place("wake_up_atom"), place("force_atom_sleep"),
      place("dispose_atom"), place("alerted"), place("make_happy"), place("shoot_bullet"),
      place("is_fast_firing"), place("p_alert"), place("heal_gun_applied"),
      place("set_atom_original_position"),
      place("make_dying"), place("apply_lowered_hp"),
    ],
    follows: [],
    blocks: [[place("control_bot"), [place("control_bot.after")]], [place("update_death"),
      [place("update_death.after")]], [place("prepare_shot"), [place("update_fire"),
      place("update_surroundings")]], [place("update_fire"), [place("update_surroundings")], fireCallees],
      [place("update_surroundings"), [place("update_surroundings.after")], [place("verift_mp"), place("hurt"),
      place("flow_at")]],
      [place("update_motion"), [place("update_water_and_aim")], [place("verift_mp"),
      place("get_near_box_bsp_at"), place("collision"), place("trace_point_only_boxes"),
      place("hurt_my_player"), place("turn_bone"), place("get_lite_phys"), ...hurtCallees, ...effectCallees]],
      [place("update_water_and_aim"), [place("update_standing")], [place("trace_point_no_ragdolls"),
      place("get_near_box_bsp_at"), place("hurt_my_player"), place("verift_mp"),
      place("trace_line_f_nopushers"), ...hurtCallees, ...effectCallees]],
      [place("update_standing"), [place("update_health_effects")], [place("verift_mp"), place("math_abs"),
      place("turn_bone"), place("get_lite_phys"), place("play_sound"), place("dist3_dm"),
      place("vector_dist2_d")]],
      [place("update_health_effects"), [place("update_limb_poses")], [place("wake_up_atom"),
      place("verift_mp"), ...hurtCallees, ...effectCallees]],
      [place("update_limb_poses"), [place("update_stability")], [place("turn_bone"), place("get_lite_phys"),
      place("vector_dist2_d"), place("alerted"), place("say"), ...effectCallees]],
      [place("update_stability"), [place("update_appearance")], [place("trace_line"), place("math_abs"),
      place("trace_point_no_ragdolls"), place("get_near_box_bsp_at")]],
      [place("update_appearance"), [{ update: place("player_logic.1") }], [place("wake_up_atom"),
      place("dispose_atom"), place("get_atom_original_position"), place("atom_hash_cell"),
      ...effectCallees]]],
  },
};

/**
 * bullet_logic (frame2.js:28390) is a root of the frame scope since
 * target/scenes-frame-bullet. Its samples also record the globals and
 * properties of its callees: effect, the crossings and traces, the
 * explosions with hurt_barrel and the push of a character, the limb damage
 * (32350) with its callees, the shield and lamp helpers, say, the reports,
 * the projectile helpers (new_bullet 31432, register 31543, removal 6725)
 * and the small math helpers. The closures new_bullet stores on a
 * projectile (`$AМ1clр`, `$сOо01Т`, 31458–31535) and the wall-hit closure
 * of bullet_logic are nested functions the scan skips: their properties
 * are listed.
 */
const bulletCallees = [...effectCallees, place("math_abs"), place("dist2_d"), place("vector_dist2_d"),
  place("check_cross"), place("wake_up_atom"), place("dispose_atom"), place("get_near_box_bsp_at"),
  place("trace_line"), place("physics_explosion"),
  place("explosion_sound"), ...barrelCallees, place("bullet_hits_atom"), place("sweep_against_atom"),
  place("bullet_hits_segment"), place("distance2_to_segment"), place("earliest_touch"),
  place("crosses_polygon"), place("apply_limb_damage_to_player"), place("rail_hit_kind"),
  place("damage_shield_grenade"), place("explode_shield"), place("find_next_shield_slot"),
  place("say"), place("inc_badge"), place("shot_light"), place("turn_off_lamp"),
  place("spawn_player_immediately"), place("flow_at"), place("dispose_projectile"),
  place("clear_atom_interpolation"), place("get_lite_phys"), place("morph_with_time_scale"),
  place("trace_point_no_ragdolls"), place("trace_point_only_boxes"), place("r2"),
  place("allow_extra_bullet_class_sync"),
  place("register_possible_bullet"), place("new_bullet"), place("trace_line_f_nopushers"), place("math_pow2"),
  place("is_bullet_here_possible"), place("set_timeout"), place("sim_hit_sound")];
scopes.frame.roots.push(place("bullet_logic"));
scopes.frame.rootCallees[place("bullet_logic")] = bulletCallees;
// The wall-hit closure (29365–29585) also reads the penetration factor
// and a ricochet sound.
scopes.frame.extraGlobals = { [place("bullet_logic")]: ["$НАоoO", "$МA1Alр"] };
scopes.frame.extraProperties[place("bullet_logic")] = ["$Аp0ре0", "$0ТТHеl", "$сelMеH", "$T1c1lT", "$0AАеeA",
  "$HсIclM", "time", "scale", ...displayFields];

/**
 * The key a root and its samples go by: the line for frame2.js, whose
 * captures and replays name lines alone, else `<script>:<line>`.
 */
export function sampleKey(file: string, line: number): number | string {
  if (file === "frame2.js") return line;
  return file + ":" + line;
}

/** The outermost statement of a function body that starts at a line. */
function statementAt(body, line: number) {
  let found;
  ancestor(body, {
    Statement(node) {
      if (node.loc.start.line !== line || node.type === "BlockStatement") return;
      if (!found || node.start < found.start || node.end > found.end) found = node;
    },
  }, { ...base, Function() {} });
  if (!found) throw Error("No statement at " + line);
  return found;
}

/**
 * The statement a block ends at, or the update of the for statement at a
 * line, which follows the last statement of the loop's body. V8 breaks at
 * an update `i++` at its operator: a breakpoint at `i` moves into the body.
 */
function exitAt(body, exit: number | { update: number }) {
  if (typeof exit === "number") return statementAt(body, exit);
  const loop = statementAt(body, exit.update);
  const update = loop.type === "ForStatement" ? loop.update : null;
  if (update?.type !== "UpdateExpression" || update.prefix || update.loc.end.line !== update.loc.start.line)
    throw Error("No postfix loop update at " + exit.update);
  const { line, column } = update.loc.start;
  return { start: update.start, loc: { start: { line, column: column + update.argument.end - update.start } } };
}

/** The end of the innermost block statement that lists a statement. */
function enclosingEnd(body, statement) {
  let end;
  ancestor(body, {
    BlockStatement(node) {
      if (node.body.includes(statement)) end = node.end;
    },
  }, { ...base, Function() {} });
  if (end === undefined) throw Error("No block around " + statement.loc.start.line);
  return end;
}

/**
 * Identifiers, computed and named properties read or written between two
 * source offsets of a function body, without nested functions. A name is
 * local only where every use lies in a block that declares it with let or
 * const; a var of the enclosing function lives in its frame and is kept.
 */
function references(node, from: number, to: number) {
  const scopes = new Map<string, [number, number][]>();
  const uses: [string, number][] = [];
  const computed = new Set<string>();
  const properties = new Set<string>();
  const inside = (start: number) => start >= from && start < to;
  const use = (name: string, start: number) => {
    if (inside(start)) uses.push([name, start]);
  };
  ancestor(node, {
    VariableDeclaration(inner, ancestors) {
      if (inner.kind === "var" || !inside(inner.start)) return;
      const scope = ancestors.slice(0, -1).findLast(item =>
        /^(BlockStatement|For(In|Of)?Statement|SwitchStatement)$/.test(item.type));
      for (const declarator of inner.declarations) {
        if (declarator.id.type !== "Identifier") continue;
        if (!scopes.has(declarator.id.name)) scopes.set(declarator.id.name, []);
        scopes.get(declarator.id.name).push([scope.start, scope.end]);
      }
    },
    Identifier(inner) { use(inner.name, inner.start); },
    AssignmentExpression(inner) {
      if (inner.left.type === "Identifier") use(inner.left.name, inner.left.start);
    },
    UpdateExpression(inner) {
      if (inner.argument.type === "Identifier") use(inner.argument.name, inner.argument.start);
    },
    VariablePattern(inner) { use(inner.name, inner.start); },
    MemberExpression(inner) {
      if (!inside(inner.start)) return;
      if (!inner.computed) properties.add(inner.property.name);
      else if (inner.property.type === "Identifier") computed.add(inner.property.name);
      else if (inner.property.type === "Literal") properties.add(String(inner.property.value));
    },
  }, { ...base, Function() {} });
  const names = new Set<string>();
  for (const [name, start] of uses) {
    const declared = scopes.get(name) ?? [];
    if (!declared.some(([first, last]) => start >= first && start < last)) names.add(name);
  }
  return { names, computed, properties };
}

/** The callees a block of the player scope that starts at a line records. */
export function blockCallees(line: number): number[] {
  const found = scopes.player.blocks.find(([first]) => first === line);
  if (!found) throw Error("No player block at " + line);
  return found[2] ?? [];
}

export function scopeName() {
  const name = process.env.PB2_SCOPE ?? "physics";
  if (!Object.hasOwn(scopes, name)) throw Error("Unknown scope " + name);
  return name;
}

/** Resolve direct calls to top-level declarations, excluding same-named methods. */
export function physicsScope() {
  const { roots: lines, follows, blocks, rootCallees = {}, extraProperties = {}, closureRoots = [],
    displaySkipped = [], limit = Infinity, extraGlobals = {}, scripts = [],
    propertiesOf = {}, ownKeysOf = [] } = scopes[scopeName()];
  const roots = new Set(lines);
  const files = ["frame2.js", ...scripts];
  const inventory = new Map();
  for (const line of readFileSync("inventory/functions.jsonl", "utf8").trim().split("\n")) {
    const row = JSON.parse(line);
    if (files.includes(row.file)) inventory.set(row.owner, row);
  }
  const declarations = new Map();
  const selected = new Set<string>();
  for (const file of files) {
    const program = parse(readFileSync("game/scripts/" + file, "utf8"), {
      ecmaVersion: "latest", locations: true, allowReturnOutsideFunction: true,
    });
    const functions = [...program.body];
    ancestor(program, {
      FunctionDeclaration(node, ancestors) {
        if (ancestors.length > 2 && roots.has(sampleKey(file, node.loc.start.line))) functions.push(node);
        // A script that wraps its declarations in a block, as actions.js
        // does (actions.js:11), declares them outside any function.
        const outside = ancestors.slice(1, -1).every(item => item.type === "BlockStatement");
        if (file !== "frame2.js" && ancestors.length > 2 && outside) functions.push(node);
      },
    });
    for (const statement of functions) {
      if (statement.type !== "FunctionDeclaration") continue;
      const { line, column } = statement.loc!.start;
      const row = inventory.get(`${file}:${line}:${column}`);
      if (!row) throw Error("Missing inventory entry at " + file + ":" + line);
      if (declarations.has(statement.id.name) && declarations.get(statement.id.name).statement === statement) continue;
      if (file !== "frame2.js" && declarations.has(statement.id.name))
        throw Error("Declared twice: " + statement.id.name);
      declarations.set(statement.id.name, { statement, row, file });
      if (roots.has(sampleKey(file, line))) selected.add(statement.id.name);
    }
  }
  if (selected.size !== roots.size) throw Error("Missing physics declarations");
  const plans = [];
  // Globals, properties and computed keys a function reads or writes.
  function functionReferences(statement) {
    const locals = new Set<string>(statement.params.map(parameter => parameter.left?.name ?? parameter.name));
    const references = new Set<string>();
    const computed = new Set<string>();
    const properties = new Set<string>();
    const returns = [];
    ancestor(statement.body, {
      FunctionDeclaration(node) { locals.add(node.id.name); },
      VariableDeclarator(node) {
        if (node.id.type === "Identifier") locals.add(node.id.name);
      },
      Identifier(node) { references.add(node.name); },
      AssignmentExpression(node) {
        if (node.left.type === "Identifier") references.add(node.left.name);
      },
      UpdateExpression(node) {
        if (node.argument.type === "Identifier") references.add(node.argument.name);
      },
      MemberExpression(node) {
        if (!node.computed) properties.add(node.property.name);
        else if (node.property.type === "Identifier") computed.add(node.property.name);
        else if (node.property.type === "Literal") properties.add(String(node.property.value));
      },
      ReturnStatement(node) { returns.push(node.loc.start); },
      CallExpression(node) {
        if (node.callee.type !== "Identifier") return;
        const called = declarations.get(node.callee.name);
        if (called && follows.includes(called.row.area))
          selected.add(node.callee.name);
      },
    }, {
      ...base, Function() {},
    });
    return {
      returns, properties: [...properties],
      computed: [...computed].filter(key => !locals.has(key) && references.has(key)),
      globals: [...references].filter(reference => !locals.has(reference) && !declarations.has(reference)),
    };
  }
  // The functions a declaration calls by name, directly or through them.
  function closure(statement) {
    const reached = new Set([statement]);
    const queue = [statement];
    while (queue.length) {
      ancestor(queue.pop().body, {
        CallExpression(node) {
          if (node.callee.type !== "Identifier") return;
          const called = declarations.get(node.callee.name)?.statement;
          if (called && !reached.has(called)) {
            reached.add(called);
            queue.push(called);
          }
        },
      }, { ...base });
    }
    reached.delete(statement);
    return [...reached];
  }
  for (const name of selected) {
    const { statement, row } = declarations.get(name);
    const found = functionReferences(statement);
    const key = sampleKey(row.file, row.line);
    const callees = closureRoots.includes(key) ? closure(statement)
      : (rootCallees[row.line] ?? []).map(line => {
        const callee = [...declarations.values()].find(item => item.file === "frame2.js" &&
          item.statement.loc.start.line === line);
        if (!callee) throw Error("No declaration at " + line);
        return callee.statement;
      });
    for (const calleeStatement of callees) {
      const more = functionReferences(calleeStatement);
      found.globals = [...new Set([...found.globals, ...more.globals])];
      found.properties = [...new Set([...found.properties, ...more.properties])];
      found.computed = [...new Set([...found.computed, ...more.computed])];
    }
    found.properties = [...new Set([...found.properties, ...(extraProperties[key] ?? [])])];
    found.globals = [...new Set([...found.globals, ...(extraGlobals[key] ?? [])])];
    for (const line of propertiesOf[key] ?? []) {
      const other = [...declarations.values()].find(item => item.file === "frame2.js" &&
        item.statement.loc.start.line === line);
      if (!other) throw Error("No declaration at " + line);
      for (const reached of [other.statement, ...closure(other.statement)])
        found.properties = [...new Set([...found.properties, ...functionReferences(reached).properties])];
    }
    const statements = statement.body.body;
    plans.push({
      name, offset: statement.start, owner: row.owner, line: row.line, end: row.end,
      file: row.file, key,
      entry: statements[0]?.loc.start, last: statements.at(-1)?.loc.start,
      computed: found.computed, returns: found.returns, properties: found.properties,
      globals: found.globals, displaySkipped, limit, ownKeysOf,
    });
  }
  const byLine = new Map([...declarations.values()].filter(found => found.file === "frame2.js")
    .map(found => [found.statement.loc.start.line, found]));
  for (const [first, after, callees = []] of blocks) {
    const enclosing = plans.find(plan => plan.file === "frame2.js" && plan.line <= first && first <= plan.end);
    if (!enclosing) throw Error("No sampled function around " + first);
    const { statement } = declarations.get(enclosing.name);
    const entry = statementAt(statement.body, first);
    const exits = after.map(exit => exitAt(statement.body, exit));
    const last = typeof after[0] === "number" ? exits[0].start : enclosingEnd(statement.body, entry);
    const found = references(statement.body, entry.start, last);
    const globals = new Set([...found.names].filter(name => !declarations.has(name)));
    const properties = new Set([...found.properties, ...(extraProperties[first] ?? [])]);
    const computed = new Set([...found.computed].filter(key => found.names.has(key)));
    for (const line of callees) {
      const callee = byLine.get(line);
      if (!callee) throw Error("No declaration at " + line);
      const more = functionReferences(callee.statement);
      for (const name of more.globals) globals.add(name);
      for (const name of more.properties) properties.add(name);
      for (const name of more.computed) computed.add(name);
    }
    plans.push({
      name: enclosing.name, offset: enclosing.offset, owner: enclosing.owner,
      line: first, end: exits.at(-1).loc.start.line, block: true, file: "frame2.js", key: first,
      entry: entry.loc.start, exits: exits.map(exit => exit.loc.start), returns: [],
      computed: [...computed], properties: [...properties], globals: [...globals],
      displaySkipped, limit,
    });
  }
  return plans;
}
