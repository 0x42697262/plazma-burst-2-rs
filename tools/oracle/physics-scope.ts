import { parse } from "acorn";
import { ancestor, base } from "acorn-walk";
import { readFileSync } from "node:fs";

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
const fireCallees = [31688, 31646, 31628, 17934, 5222, 16656, 2228, 4641, 6725, 6744, 31432,
  31576, 31611, 6990, 18935, 18745, 19739, 19680, 16730, 7065, 7089, 4649];

/**
 * Functions hurt calls, directly or through them, that keep simulation
 * state: make_dying, hurt_nopain, say, spawn_player_immediately with the
 * gun change and create_point, connect, the atom hash, inc_badge, and
 * effect with what it calls. Their network, save, hint and color helpers
 * are left out.
 */
const hurtCallees = [16730, 16656, 16273, 6811, 24126, 19739, 19680, 6990, 7128, 6912, 6924,
  1262, 6674];
/**
 * effect, the effect slot release (32986, 32994), p_alert, dist2_d,
 * trace_line, play_sound and dist3_dm.
 */
const effectCallees = [6101, 32986, 32994, 17934, 6896, 5450, 18745, 5443, 3652, 3642];

/**
 * Callees of the vehicle loop of the game loop (frame2.js:38754–40520):
 * turn_bone3, turn_bone4, putout_car, put_in_car, physics_explosion,
 * explosion_sound, create_point, dispose_atom, wake_up_atom, the gun
 * change, the traces, dist2_d, get_lite_phys, math_abs and set_mc_frame.
 */
const vehicleCallees = [17918, 17850, 14786, 14742, 17490, 17439, 6990, 7089, 7065, 19739,
  19680, 18745, 19603, 19636, 6896, 336, 5443, 347];
/**
 * Callees of the gun loop (frame2.js:40525–41071): the bone snap, the gun
 * change, wake_up_atom, the gun removal (8269) and pickup (15018), the
 * line traces and crossings, dist2_d, set_mc_frame, and the atom
 * interpolation (25011) that the clip placement `$орООр` of each gun calls.
 */
const gunCallees = [17868, 19739, 19680, 7065, 8269, 15018, 19570, 18745, 6896, 347, 25011];
/**
 * Callees of hurt_barrel (frame2.js:17546) when a barrel breaks: p_alert,
 * create_point, re_connect, connect, physics_explosion_no_sprite (17097)
 * with the explosion's push of a character (31080), its atom lookups
 * (31028, 31053), is_bullet_here_possible (32184), wake_up_atom, alerted,
 * shot_light, the traces, dist2_d, dist3_dm, explosion_sound_barrel
 * (17464), play_sound, math_abs, the reports, hurt_my_player,
 * apply_lowered_hp, hurt with its callees and effect with its callees.
 */
const barrelCallees = [17546, 17934, 6990, 7191, 7128, 17097, 31080, 31028, 31053, 32184, 7065,
  15710, 10265, 18745, 6896, 3642, 17464, 3652, 5443, 4387, 4394, 15581, 2228, ...hurtCallees,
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
    roots: [38276, 17918, 17850, 17868, 5415, 19570, 18019, 14786, 14742, 17490, 17439, 17546,
      17097, 5535, 4453, 42163],
    rootCallees: { 17546: barrelCallees, 17097: barrelCallees },
    extraProperties: { 17546: debrisProperties, 17097: debrisProperties, 41110: debrisProperties,
      38276: [...cursorProperties, ...chatProperties],
      41654: [...cursorProperties, ...displayFields],
      41890: [...chatProperties, ...displayFields] },
    follows: [],
    blocks: [[38282, [38300]], [38300, [38393]], [38395, [38460]],
      [38504, [38655], [5415, 23593]], [38655, [38754], [6896]],
      [38754, [40525], vehicleCallees], [40525, [41073], gunCallees], [41073, [41110]],
      [41110, [41202], [6896, 7089, ...barrelCallees]], [41202, [41266]],
      [41362, [41527], [32052, 17783, 18935, 7065]], [41527, [41607], [5535, 336]],
      [41607, [41628]], [41628, [41654]], [41654, [41890], [5443, 6896, 8363]],
      [41890, [41983]]],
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
    extraGlobals: { 38276: ["game.parent"] },
    roots: [38276, "actions.js:47"],
    closureRoots: [38276, "actions.js:47"],
    scripts: ["actions.js"],
    // The runner's samples load into the whole frame's state, whose loader
    // reads the properties the frame's callees name: record them too.
    propertiesOf: { "actions.js:47": [38276] },
    extraProperties: {
      // The SoundTransform fields: the master volume `vol` scales the
      // gravitator's hum (frame2.js:43260–43263), which a played save
      // can set to 0 (since the input-script captures).
      // The kind and target index of a projectile's ignored targets
      // (frame2.js:31528), which the closures $AМ1clр and $сOо01Т name.
      38276: [...cursorProperties, ...chatProperties, ...displayFields, ...debrisProperties, ...soundTransformFields,
        ...soundCallbackFields, "$T1c1lT", "$0AАеeA"],
      "actions.js:47": [...cursorProperties, ...chatProperties, ...displayFields,
        ...debrisProperties, ...weaponSlotProperties, ...textFieldProperties, ...characterConstraintProperties, "atoms",
        ...soundTransformFields, ...soundCallbackFields],
    },
    // The level's variables and the key binds, as the trigger scope reads
    // them (the variables since target/frame-whole-gravitator2).
    ownKeysOf: ["$ррAН", "$ОТAHе", "$сIМрO"],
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
    roots: [42163, 4453, 43213],
    extraProperties: { 42163: displayFields, 43213: [...displayFields, ...soundTransformFields] },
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
    roots: ["actions.js:47"],
    closureRoots: ["actions.js:47"],
    scripts: ["actions.js"],
    propertiesOf: { "actions.js:47": [38276] },
    // What the whole frame's loader reads besides (whole_frame in the
    // game crate's tests): the cursor, the chat lines, the clips' fields
    // behind their getters and the barrels' debris, and the atoms of the
    // shared empty atom hash cell; since target/custom-trigger54 the kind
    // and target index of a projectile's ignored targets, as the whole
    // scope records them (a thrown grenade's, in the plain map).
    extraProperties: {
      "actions.js:47": [...cursorProperties, ...chatProperties, ...displayFields,
        ...debrisProperties, ...weaponSlotProperties, ...textFieldProperties, ...characterConstraintProperties, "atoms",
        ...soundTransformFields, ...soundCallbackFields, "$T1c1lT", "$0AАеeA"],
    },
    // The level's variables `$ррAН` (frame2.js:10572, 14880) are named by
    // the map: every own key is read (function-samples.ts `ownKeys`); so
    // are the key binds `$ОТAHе` and `$сIМрO` (frame2.js:10488–10489),
    // whose keys are the key codes the map names (actions.js:3812, 3820).
    ownKeysOf: ["$ррAН", "$ОТAHе", "$сIМрO"],
    follows: [],
    blocks: [],
  },
  physics: {
    roots: [6912, 6924, 23599, 23609, 24281, 25006, 25011, 25063, 25773, 25779, 25835],
    follows: ["physics", "collision"],
    blocks: [],
  },
  player: {
    roots: [
      33269, 33423, 2325, 17682, 17742, 17783, 23593, 19505, 19603, 18745, 19042,
      19245, 2193, 7259, 31646, 6990, 6725, 6744, 31432, 31576, 31611, 32052, 5153,
      19739, 19680, 7065, 7081, 7089, 15710, 16695, 31688, 31628, 17934, 5222, 4641,
      16656, 2228,
    ],
    follows: [],
    blocks: [[33949, [34994]], [35007, [35415]], [35427, [35510, 35915]], [35510, [35915], fireCallees],
      [35915, [36010], [17682, 16730, 6674]],
      [36015, [36300], [17682, 10348, 23609, 19636, 15581, 17783, 336, ...hurtCallees, ...effectCallees]],
      [36300, [36386], [19660, 10348, 15581, 17682, 18935, ...hurtCallees, ...effectCallees]],
      [36386, [36901], [17682, 5443, 17783, 336, 3652, 3642, 6900]],
      [36901, [37071], [7065, 17682, ...hurtCallees, ...effectCallees]],
      [37071, [37374], [17783, 336, 6900, 15710, 6811, ...effectCallees]],
      [37374, [37485], [18745, 5443, 19660, 10348]],
      [37485, [{ update: 33273 }], [7065, 7089, 4649, 6924, ...effectCallees]]],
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
const bulletCallees = [...effectCallees, 5443, 6896, 6900, 19505, 7065, 7089, 10348, 18745, 17490,
  17439, ...barrelCallees, 18058, 18104, 18153, 18242, 18270, 19468, 32350, 32163, 5127, 5144, 6793,
  6811, 1262, 10265, 10232, 24126, 6674, 6725, 25006, 336, 23593, 19660, 19636, 28191, 2335,
  31543, 31432, 18935, 5450, 32184, 42152, 6880];
scopes.frame.roots.push(28390);
scopes.frame.rootCallees[28390] = bulletCallees;
// The wall-hit closure (29365–29585) also reads the penetration factor
// and a ricochet sound.
scopes.frame.extraGlobals = { 28390: ["$НАоoO", "$МA1Alр"] };
scopes.frame.extraProperties[28390] = ["$Аp0ре0", "$0ТТHеl", "$сelMеH", "$T1c1lT", "$0AАеeA",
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
