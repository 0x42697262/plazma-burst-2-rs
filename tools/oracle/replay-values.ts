import { globSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { gunzipSync } from "node:zlib";
import { parse } from "acorn";
import { ancestor, full } from "acorn-walk";
import { deserialize } from "node:v8";
import assert from "node:assert/strict";
import { valueCaptures } from "#oracle/captures";
import { writeLine as emit } from "#oracle/output-line";
import { blockCallees } from "#oracle/physics-scope";
import { playerLogicDraws } from "#oracle/player-draws";
import { randomSites } from "#oracle/random-sites";
import { resolveRoot } from "#mapping/mapping";
import { place, placeOf } from "#mapping/places";

function load(path: string) {
  return deserialize(gunzipSync(readFileSync(path)));
}

function bits(value) {
  const [tag, low, high] = value;
  assert.equal(tag, "bits");
  return (BigInt(high) << 32n | BigInt(low)).toString(16).padStart(16, "0");
}

const names = new Map(readFileSync("names/map.jsonl", "utf8").trim().split("\n")
  .map(row => JSON.parse(row)).map(row => [row.obfuscated, row.rust]));

// Assignment targets and collision switches in frame2.js:23609–24107.
const contactNames = {
  u: "horizontal_contact", v: "vertical_contact", $00MMр: "fall_impact_stability",
  $IcеНе: "game_mode", $АAНHe: "body_hit", $IAАОН: "wall_hit",
  $НHоАH: "lastshot", x: "position_horizontal", y: "position_vertical",
};
for (const [key, name] of Object.entries(contactNames)) names.set(key, name);
// Hurt's hit regions and switches in frame2.js:16730–16952: the regions are
// declared at 4797–4800 in Flash's order head, arms, legs, body; dying_after is
// Flash's name at the same statement (MainTimeline.as Hurt); the quiet time
// is set by make_dying at 16689; the switch is declared false at 2225.
const hurtNames = {
  $AН1ОН: "head_hit", $сМАМc: "arms_hit", $TМАoМ: "legs_hit", $еHApT: "dying_after",
  $ТcОeН: "voice_quiet_until", $ocеMо: "apply_remote_impulses",
};
for (const [key, name] of Object.entries(hurtNames)) names.set(key, name);
// The pending shot of PlayerLogic, frame2.js:35427–35432; crates/game names
// it fire_pending (gun_drop.rs), and names/map.jsonl does not list it.
names.set("$pо1НО", "fire_pending");
// The fire button a bot held before its control block, a let of PlayerLogic's
// loop body (frame2.js:33958); bot_control.rs calls it was_firing.
names.set("$АеpOМТ", "was_firing");
// The water's friction, a var of PlayerLogic (frame2.js:36301) that later
// blocks read; Flash names it water_friction (MainTimeline.as:32474) and
// player_logic.rs keeps it in Frame under that name.
names.set("$0с0Мlс", "water_friction");
// The health effects' locals (frame2.js:36903, 36928), Flash dot_effects and
// target_frame (MainTimeline.as:33004, 33026); health_effects.rs shows the
// frame through the GuiFrame event, from which the block replay reads both.
names.set("$lHIOНА", "dot_effects");
names.set("$сTс0eс", "target_frame");

function decode(graph, value) {
  if (!Array.isArray(value)) return value;
  if (value[0] === "bits") return bits(value);
  if (value[0] !== "ref") return value;
  const record = graph.objects[value[1]];
  if (record.length !== undefined) {
    const array = new Array(record.length);
    for (const [key, child] of record.fields) array[key] = decode(graph, child);
    return array;
  }
  return Object.fromEntries(record.fields.map(([key, child]) =>
    [names.get(key) ?? key, decode(graph, child)]));
}

// Holes of sparse arrays read as undefined, as aactive's do. An object
// met again inside itself is ["cycle"], which no replay reads.
function decodeHoles(graph, value, open = new Set()) {
  if (!Array.isArray(value)) return value;
  if (value[0] === "bits") return bits(value);
  if (value[0] !== "ref") return value;
  if (open.has(value[1])) return ["cycle"];
  open.add(value[1]);
  const record = graph.objects[value[1]];
  let decoded;
  if (record.entries !== undefined) {
    decoded = {entries: record.entries.map(([key, child]) =>
      [decodeHoles(graph, key, open), decodeHoles(graph, child, open)])};
  } else if (record.values !== undefined) {
    decoded = {values: record.values.map(child => decodeHoles(graph, child, open))};
  } else if (record.length !== undefined) {
    decoded = new Array(record.length).fill(["undefined"]);
    for (const [key, child] of record.fields) decoded[key] = decodeHoles(graph, child, open);
  } else {
    decoded = Object.fromEntries(record.fields.map(([key, child]) =>
      [names.get(key) ?? key, decodeHoles(graph, child, open)]));
  }
  open.delete(value[1]);
  return decoded;
}

// Builtins, functions and property-name strings carry no simulation state.
const builtins = new Set(["Infinity", "undefined", "Math", "Error"]);
function isState(key, value) {
  if (builtins.has(key)) return false;
  if (typeof value === "string" && !/^[0-9a-f]{16}$/.test(value)) return stringLines.has(line);
  return !(Array.isArray(value) && value[0] === "function");
}

// The vol3d slot whose SoundTransform each door's attached channel plays
// with: play_sound gives src.play the transform vol3d[i] (frame2.js:3672)
// and keeps the channel on the door (3701), so a later sound in that slot
// changes the door's channel too. Decoding copies every object, which
// drops that identity; this reads it from the graph, null where a door has
// no channel or its transform is in no slot.
function doorSoundSlots(group, graph) {
  const globalOf = name => {
    const slot = group.globals.findIndex(key => (names.get(key) ?? key) === name);
    return slot < 0 ? undefined : graph.globals[slot];
  };
  const recordOf = value => Array.isArray(value) && value[0] === "ref" ? graph.objects[value[1]] : undefined;
  const fieldOf = (record, name) => record?.fields?.find(([key]) => (names.get(key) ?? key) === name)?.[1];
  const channels = recordOf(globalOf("vol3d"));
  const doors = recordOf(globalOf("doors"));
  if (!channels || !doors || doors.length === undefined) return undefined;
  const slots = new Array(doors.length).fill(null);
  for (const [door, value] of doors.fields) {
    const transform = fieldOf(recordOf(fieldOf(recordOf(value), "attached_sound")), "sound_transform");
    if (!Array.isArray(transform) || transform[0] !== "ref") continue;
    const found = channels.fields.find(([, channel]) => Array.isArray(channel) && channel[0] === "ref" && channel[1] === transform[1]);
    if (found) slots[door] = Number(found[0]);
  }
  return slots;
}

// The level variables that hold one object: a variable holds an array by
// reference, and a copy of it (case 125, actions.js:2428) holds the same
// one. Decoding copies every object, which drops that identity; this
// names, for each variable of level_variables holding an object, the
// first name in text order of the variables holding the same object.
function variableAliases(group, graph) {
  const slot = group.globals.findIndex(key => (names.get(key) ?? key) === "level_variables");
  const value = slot < 0 ? undefined : graph.globals[slot];
  if (!Array.isArray(value) || value[0] !== "ref") return undefined;
  const holders = graph.objects[value[1]].fields
    .filter(([, child]) => Array.isArray(child) && child[0] === "ref");
  const aliases = {};
  for (const [key, child] of holders) {
    const same = holders.filter(([, other]) => other[1] === child[1]).map(([name]) => name).sort();
    aliases[key] = same[0];
  }
  return aliases;
}

// The song of custom_songs the global current_song ($oМoe1, frame2.js:873)
// is: custom_song_play sets it to custom_songs[id] (878). Decoding copies
// every object, which drops that identity; this reads it from the graph:
// the song's index, null where it holds no song of the list.
function currentSongSlot(group, graph) {
  const globalOf = name => {
    const slot = group.globals.findIndex(key => (names.get(key) ?? key) === name);
    return slot < 0 ? undefined : graph.globals[slot];
  };
  const current = globalOf("$oМoe1");
  if (current === undefined) return undefined;
  const songs = globalOf("custom_songs");
  const list = Array.isArray(songs) && songs[0] === "ref" ? graph.objects[songs[1]] : undefined;
  if (!Array.isArray(current) || current[0] !== "ref" || !list || list.length === undefined) return null;
  const found = list.fields.find(([, song]) => Array.isArray(song) && song[0] === "ref" && song[1] === current[1]);
  return found ? Number(found[0]) : null;
}

// The carried values that hold an object (case 162, actions.js:2643–2646,
// carries a variable's array by reference): for each, "level:<name>" with
// the first level variable in text order holding the same object, else
// "carried:<name>" with the first carried key holding it.
function carriedAliases(group, graph) {
  const globalOf = name => {
    const slot = group.globals.findIndex(key => (names.get(key) ?? key) === name);
    return slot < 0 ? undefined : graph.globals[slot];
  };
  const isRef = value => Array.isArray(value) && value[0] === "ref";
  const carried = globalOf("carried_values");
  if (!isRef(carried)) return undefined;
  const variables = globalOf("level_variables");
  const levelHolders = isRef(variables)
    ? graph.objects[variables[1]].fields.filter(([, child]) => isRef(child)) : [];
  const holders = graph.objects[carried[1]].fields.filter(([, child]) => isRef(child));
  if (holders.length === 0) return undefined;
  const aliases = {};
  for (const [key, child] of holders) {
    const level = levelHolders.filter(([, other]) => other[1] === child[1]).map(([name]) => name).sort();
    const same = holders.filter(([, other]) => other[1] === child[1]).map(([name]) => name).sort();
    aliases[key] = level.length > 0 ? `level:${level[0]}` : `carried:${same[0]}`;
  }
  return aliases;
}

// A sample of the whole frame keeps the globals that hold text, such as
// the names the anti-tamper stores encode (frame2.js:38226–38247).
function wholeSample(group, graph) {
  const globals = Object.fromEntries(group.globals.map((key, slot) =>
    [names.get(key) ?? key, decodeHoles(graph, graph.globals[slot])])
    .filter(([key, value]) => !builtins.has(key) &&
      !(Array.isArray(value) && value[0] === "function")));
  const slots = doorSoundSlots(group, graph);
  if (slots) globals.door_sound_slots = slots;
  const aliases = variableAliases(group, graph);
  if (aliases) globals.level_variable_aliases = aliases;
  const songSlot = currentSongSlot(group, graph);
  if (songSlot !== undefined) globals.current_song_slot = songSlot;
  const carried = carriedAliases(group, graph);
  if (carried) globals.carried_value_aliases = carried;
  Object.assign(globals, undefinedProperties(group, graph));
  Object.assign(globals, keyedProperties(group, graph));
  const filterAlias = colorFilterAlias(group, graph);
  if (filterAlias !== undefined) globals.color_filter_alias = filterAlias;
  const spriteAlias = overlaySpriteAlias(group, graph);
  if (spriteAlias !== undefined) globals.overlay_sprite_alias = spriteAlias;
  const barrelObjects = sharedBarrels(group, graph);
  if (barrelObjects) globals.barrel_objects = barrelObjects;
  return {globals, args: graph.args.map(value => decodeHoles(graph, value))};
}

// The barrel each slot of barrels holds: a new round of a match reuses the
// clip of the barrel before for a start barrel of a model no class names
// (frame2.js:15866–15879), and case 461 its own last clip (actions.js:
// 5074–5093), so two slots can hold one object. Decoding copies every
// object, which drops that identity; this names, for each slot, the first
// slot holding the same object, null for a slot that holds none.
function sharedBarrels(group, graph) {
  const slot = group.globals.findIndex(key => (names.get(key) ?? key) === "barrels");
  const value = slot < 0 ? undefined : graph.globals[slot];
  if (!Array.isArray(value) || value[0] !== "ref") return undefined;
  const record = graph.objects[value[1]];
  if (record.length === undefined) return undefined;
  const firsts = new Map();
  const objects = new Array(record.length).fill(null);
  for (const [key, child] of record.fields) {
    if (!Array.isArray(child) || child[0] !== "ref") continue;
    const index = Number(key);
    if (!firsts.has(child[1])) firsts.set(child[1], index);
    objects[index] = firsts.get(child[1]);
  }
  return objects;
}

// The first level variable in text order that holds the array the color
// filter's matrix is (new ColorMatrixFilter(level_variables[B]),
// actions.js:4704): decoding copies both, which drops that identity.
function colorFilterAlias(group, graph) {
  const globalOf = name => {
    const slot = group.globals.findIndex(key => (names.get(key) ?? key) === name);
    return slot < 0 ? undefined : graph.globals[slot];
  };
  const isRef = value => Array.isArray(value) && value[0] === "ref";
  const filter = globalOf("color_filter");
  const variables = globalOf("level_variables");
  if (!isRef(filter) || !isRef(variables)) return undefined;
  const matrix = graph.objects[filter[1]].fields.find(([key]) => key === "matrix")?.[1];
  if (!isRef(matrix)) return undefined;
  return graph.objects[variables[1]].fields
    .filter(([, child]) => isRef(child) && child[1] === matrix[1])
    .map(([name]) => name).sort()[0];
}

// The first key, in text order, of the sprites triggers make by name
// (trigger_sprites, $НсAОМ) whose sprite the drawing cases draw into
// (overlay_sprite_made, $1c10О, actions.js:4624): decoding copies both,
// which drops that identity.
function overlaySpriteAlias(group, graph) {
  const globalOf = key => {
    const slot = group.globals.indexOf(key);
    return slot < 0 ? undefined : graph.globals[slot];
  };
  const isRef = value => Array.isArray(value) && value[0] === "ref";
  const overlay = globalOf("$1c10О");
  const sprites = globalOf("$НсAОМ");
  if (!isRef(overlay) || !isRef(sprites)) return undefined;
  return graph.objects[sprites[1]].fields
    .filter(([, child]) => isRef(child) && child[1] === overlay[1])
    .map(([name]) => name).sort()[0];
}

// An array global's own property "undefined", which JSON.stringify drops:
// re_connect writes the constraint arrays there and a trigger's rebuild of
// a thrown grenade's plain object the atom radii (frame2.js:7191-7209,
// 9095-9100). Each is given as a global "<array>.undefined"; an object
// there, the clip that rebuild leaves at guns.undefined (9103), is not.
function undefinedProperties(group, graph) {
  const found = {};
  for (const [slot, key] of group.globals.entries()) {
    const value = graph.globals[slot];
    if (!Array.isArray(value) || value[0] !== "ref") continue;
    const record = graph.objects[value[1]];
    if (record.length === undefined) continue;
    const property = record.fields.find(([name]) => name === "undefined");
    if (!property || (Array.isArray(property[1]) && property[1][0] === "ref")) continue;
    found[(names.get(key) ?? key) + ".undefined"] = decodeHoles(graph, property[1]);
  }
  return found;
}

// The arrays of numbers a trigger stores into at any number key (cases
// 392, 395, 54 and 55): a key that is no index, such as "NaN" or "-1",
// is a property JSON.stringify drops, given as a global "<array>.<key>"
// ("undefined" is undefinedProperties').
const keyedNumberArrays = new Set(["wax", "way", "wadamage", "lamps_power2"]);
function keyedProperties(group, graph) {
  const found = {};
  for (const [slot, key] of group.globals.entries()) {
    const name = names.get(key) ?? key;
    if (!keyedNumberArrays.has(name)) continue;
    const value = graph.globals[slot];
    if (!Array.isArray(value) || value[0] !== "ref") continue;
    const record = graph.objects[value[1]];
    if (record.length === undefined) continue;
    for (const [property, child] of record.fields) {
      const isIndex = String(Number(property) >>> 0) === String(property) && Number(property) !== 4294967295;
      if (isIndex || property === "undefined") continue;
      found[name + "." + property] = decodeHoles(graph, child);
    }
  }
  return found;
}

function holeSample(group, graph) {
  return {globals: Object.fromEntries(group.globals.map((key, slot) =>
    [names.get(key) ?? key, decodeHoles(graph, graph.globals[slot])])
    .filter(([key, value]) => isState(key, value))),
    args: graph.args.map(value => decodeHoles(graph, value))};
}

// Entry and exit of the earliest call of a function in a tick.
function firstInTick(inputs, outputs, line, tick) {
  const group = inputs.get(line);
  if (!group) return null;
  const index = group.pairs.findIndex(pair => pair.tick === tick);
  if (index < 0) return null;
  const pair = group.pairs[index];
  const result = outputs.get(line)[index];
  assert.equal(pair.ordinal, result.ordinal);
  return {complete: group.count === group.pairs.length && !group.incomplete,
    input: holeSample(group, pair.input), output: holeSample(group, result.output)};
}

// The first trace_line (frame2.js:18745) sample of a tick, of the latest
// earlier sampled tick, or the first sample when none is earlier.
function lastTrace(inputs, outputs, tick) {
  const group = inputs.get(place("trace_line"));
  if (!group) return null;
  const earlier = group.pairs.map(pair => pair.tick).filter(value => value <= tick);
  const chosen = earlier.length ? Math.max(...earlier) : group.pairs[0].tick;
  return {...firstInTick(inputs, outputs, place("trace_line"), chosen), tick: chosen};
}

// Samples pushed by record_atom_interpolation in a tick: the first entry
// and the last exit, whose globals that caller does not record.
function pushCalls(inputs, outputs, tick) {
  const group = inputs.get(place("push_atom_interpolation_sample"));
  if (!group) return null;
  const indices = group.pairs.flatMap((pair, index) => pair.tick === tick ? [index] : []);
  if (indices.length === 0) return {count: 0, complete: !group.incomplete};
  const first = indices[0];
  const last = indices[indices.length - 1];
  return {count: indices.length, complete: group.count === group.pairs.length && !group.incomplete,
    first: holeSample(group, group.pairs[first].input),
    last: holeSample(group, outputs.get(place("push_atom_interpolation_sample"))[last].output)};
}

// Physics, the constraint solver, the HTML5 atom helpers, hurt and the
// callees of hurt that the physics captures sample: hurt_nopain, connect,
// effect and flow_at.
const physicsLines = new Set([place("physics"), place("physics2"), place("vector_dist2_d"),
  place("atom_hash_key"), place("atom_hash_cell"), place("interpolated_atom_position"),
  place("record_atom_interpolation"), place("push_atom_interpolation_sample"),
  place("get_atom_original_position"), place("hurt"),
  place("hurt_nopain"), place("connect"), place("effect"), place("flow_at"), place("hurt_my_player")]);

// effect's draws for the kinds physics calls it with (frame2.js:25478, 25514,
// 25554): a splash (kind 3), metal sparks (kind 8), and the blood of flow_at
// (25550), which calls effect with kinds 0 and 10 and draws for an armored
// character's sparks at 6707: every site of effect and that of flow_at.
const physicsEffectSites = [...randomSites(place("effect"), place("effect.end")), place("is_spark")];

// Draws inside physics: phys_hit's sites, the pain line of hurt, frame2.js:16875,
// and effect's (physicsEffectSites). The game loop calls physics before
// player_logic (frame2.js:38462–38489), so a pain or effect line drawn after a draw of player_logic (33902) or of its callee Collision
// (23829, 23831, 23956, 23958) in the same tick is called from outside physics.
// A line drawn before physics would stay in the queue and fail the replay.
// The bullets (28390), which run between physics and player_logic, call
// effect and flow_at too: their draws stay in the queue after physics, and
// physicsDrawSites gives the replay the site of each draw to check that
// only such draws are left.
function physicsDraws(directory) {
  return physicsDrawsAndSites(directory)?.map(tick => tick.map(([draw]) => draw)) ?? null;
}

function physicsDrawSites(directory) {
  return physicsDrawsAndSites(directory)?.map(tick => tick.map(([, line]) => line)) ?? null;
}

function physicsDrawsAndSites(directory) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const site = origin => Number(origin.split(":")[1]);
  const later = new Set([place("HUNT_SCAN_CHANCE"), place("collision.1"), place("collision.2"),
    place("collision.3"), place("collision.4")]);
  return observation.ticks.map(tick => {
    const origins = tick.expected.origins;
    const end = origins.findIndex(origin => later.has(site(origin)));
    return tick.input.draws.map((draw, index) => [draw, site(origins[index])]).filter((_, index) =>
      [place("phys_hit.1"), place("phys_hit.2")].includes(site(origins[index])) ||
      ((site(origins[index]) === place("hurt.1") || physicsEffectSites.includes(site(origins[index]))) &&
        (end < 0 || index < end)));
  });
}

// Date.now() is a call, not a recorded global. Captures since the sampler
// records it (sample-values.ts) carry the value read at the call's entry;
// older ones fall back to the loop's time stamp, which physics receives as
// its argument: virtual time stands still while one tick runs.
function tickClock(inputs, tick) {
  const physics = inputs.get(place("physics"))?.pairs.find(pair => pair.tick === tick);
  return physics ? holeSample(inputs.get(place("physics")), physics.input).args[0] : null;
}

function hexOf(value: number) {
  const view = new DataView(new ArrayBuffer(8));
  view.setFloat64(0, value);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
}

function callClock(inputs, pair) {
  return typeof pair.input.clock === "number" ? hexOf(pair.input.clock) : tickClock(inputs, pair.tick);
}

function namedGlobals(group, graph) {
  return Object.fromEntries(group.globals.map((key, slot) =>
    [names.get(key) ?? key, decode(graph, graph.globals[slot])]));
}

// Draws taken at the given Math.random sites of frame2.js, per tick.
function siteDraws(directory, sites) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const origin = new RegExp("^scripts/frame2\\.js:(" + sites.join("|") + "):");
  return observation.ticks.map(tick => tick.input.draws.filter((_, index) =>
    origin.test(tick.expected.origins[index])));
}

// hurt_barrel's draws and those of its callees (effect, flow_at, hurt, the
// sounds and the explosion's nested hurt_barrel): the tick's draws from the
// first at hurt_barrel's own sites on, at any site. Only the first call of a
// tick starts there; it holds the calls nested in its explosion.
function drawsFromSite(directory, sites) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const origin = new RegExp("^scripts/frame2\\.js:(" + sites.join("|") + "):");
  return observation.ticks.map(tick => {
    const first = tick.expected.origins.findIndex(found => origin.test(found));
    return first === -1 ? [] : tick.input.draws.slice(first);
  });
}

// Every draw of frame2.js in each tick, with its line: the whole frame's
// replay takes them in order. Draws of other scripts (sounds, display) are
// left out; none of them is translated as a draw.
function wholeFrameDraws(directory) {
  return observed(directory, observation => observation.ticks.map(tick =>
    tick.input.draws.flatMap((draw, index) => {
      const origin = tick.expected.origins[index];
      return origin.startsWith("scripts/frame2.js:") ? [[draw, Number(origin.split(":")[1])]] : [];
    })));
}

// The clock reads of each tick's game loop, in order, where the trace
// holds them (replay-load.ts: a replay from page load serves the recorded
// reads, and the clock moves while a tick runs); null for a trace of
// virtual time, which stands still while one tick runs.
function wholeFrameClocks(directory) {
  return observed(directory, observation => observation.ticks.map(tick => tick.expected.clocks ?? null));
}

// The tick's performance.now reads, in order, where the trace holds them
// (replay-load.ts); only the trigger runner's profile reads them.
function wholeFramePerformance(directory) {
  return observed(directory, observation => observation.ticks.map(tick => tick.expected.performance ?? null));
}

// The fire block's draws: its own sites and those of shoot_bullet and
// heal_gun_applied, and the dying (16688) and pain (16875) lines of the
// make_dying and hurt a heal calls. Physics, which runs first, draws those
// two lines too: a heal follows the spread draw at 35557 of the same shot,
// so only the lines drawn after a spread draw belong to the block.
function fireDraws(directory) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const site = origin => Number(origin.split(":")[1]);
  const own = new Set([...randomSites(place("update_fire"), place("update_fire.end")),
    ...randomSites(place("shoot_bullet"), place("shoot_bullet.end")),
    ...randomSites(place("heal_gun_applied"), place("heal_gun_applied.end"))]);
  return observation.ticks.map(tick => {
    const origins = tick.expected.origins;
    const start = origins.findIndex(origin => site(origin) === place("shoot.1"));
    return tick.input.draws.filter((_, index) => own.has(site(origins[index])) ||
      ([place("make_dying.1"),
        place("hurt.1")].includes(site(origins[index])) && start >= 0 && index > start));
  });
}

// The pushers' draws (35981–36004) and the pain line (16875) of the hurt
// they call, which follow the pushers' first draw of the tick.
function surroundingsDraws(directory) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const site = origin => Number(origin.split(":")[1]);
  const own = new Set(randomSites(place("update_surroundings"), place("update_surroundings.end")));
  return observation.ticks.map(tick => {
    const origins = tick.expected.origins;
    const start = origins.findIndex(origin => own.has(site(origin)));
    return tick.input.draws.filter((_, index) => own.has(site(origins[index])) ||
      (site(origins[index]) === place("hurt.1") && start >= 0 && index > start));
  });
}

// The blocks of PlayerLogic after its bounds and pushers (physics-scope.ts),
// by first line, to the line before the statement that follows: inside
// if(mc.hea>0) (36010) the step and contacts, water and aim, standing and
// the mp verify, the effects, the pose and the local player's aim, then the
// rest of the loop body.
const laterBlocks = new Map([[place("update_motion"),
  place("update_motion.end")], [place("update_water_and_aim"),
  place("update_water_and_aim.end")], [place("update_standing"),
  place("update_standing.end")], [place("update_health_effects"), place("update_health_effects.end")],
  [place("update_limb_poses"), place("update_limb_poses.end")], [place("update_stability"),
  place("update_stability.end")], [place("update_appearance"), place("update_appearance.end")]]);
// Callees no code outside these blocks calls: Collision (frame2.js:23609),
// called from the block at 36015 only.
const exclusiveCallees = new Set([place("collision")]);

// Last lines of the declarations of frame2.js, by first line.
function declarationEnds() {
  return new Map(readFileSync("inventory/functions.jsonl", "utf8").trim().split("\n")
    .map(row => JSON.parse(row)).filter(row => row.file === "frame2.js")
    .map(row => [row.line, row.end]));
}

// A later block's draws: its own sites and those of the callees only it
// calls, and the sites of its other callees (hurt's pain line 16875,
// make_dying's 16688, effect, flow_at, alerted …), which code before the
// block also reaches, after the block's first own draw of the tick.
function blockDraws(directory, line) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const site = origin => Number(origin.split(":")[1]);
  const ends = declarationEnds();
  const own = new Set(randomSites(line, laterBlocks.get(line)));
  const shared = new Set();
  for (const callee of blockCallees(line)) {
    const sites = randomSites(callee, ends.get(callee));
    for (const found of sites) (exclusiveCallees.has(callee) ? own : shared).add(found);
  }
  return observation.ticks.map(tick => {
    const origins = tick.expected.origins;
    const start = origins.findIndex(origin => own.has(site(origin)));
    return tick.input.draws.filter((_, index) => own.has(site(origins[index])) ||
      (shared.has(site(origins[index])) && start >= 0 && index > start));
  });
}

// The first observation of a directory's trace, read by select.
function observed(directory, select) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  return select(JSON.parse(readFileSync(trace, "utf8").split("\n")[0]));
}

function mapHash(directory) {
  return observed(directory, observation => observation.mapHash);
}

// Lines whose samples in target/scenes-blocks record the globals that
// PlayerLogic's callees read and PlayerLogic does not name: the blocks
// from 33949 on and trace_line (18745).
const worldLines = [place("control_bot"), place("update_death"), place("prepare_shot"), place("update_fire"),
  place("update_surroundings"), ...laterBlocks.keys(), place("trace_line")];

// PlayerLogic's argument and var locals (frame2.js:33269–37846), which
// the block samples read from its frame: no global of the world.
let playerLocals;
function playerLogicLocals() {
  if (playerLocals) return playerLocals;
  const program = parse(readFileSync("game/scripts/frame2.js", "utf8"), {
    ecmaVersion: "latest", locations: true, allowReturnOutsideFunction: true,
  });
  let declaration;
  ancestor(program, { FunctionDeclaration(node) { if (node.loc.start.line === place("player_logic")) declaration = node; } });
  playerLocals = new Set(declaration.params.map(parameter => parameter.name));
  full(declaration.body, node => {
    if (node.type === "VariableDeclaration" && node.kind === "var")
      for (const declarator of node.declarations)
        if (declarator.id.type === "Identifier") playerLocals.add(declarator.id.name);
  });
  return playerLocals;
}

// The globals PlayerLogic's callees read that its own samples do not
// record (the box grid, trace scratch, settings, sound and effect state):
// those that every sample of the world lines, at entry and exit, records
// with one value in the finished target/scenes-blocks capture of the same
// map (same mapHash, the directory itself when it is one); a global that
// changes within that capture is left out. The grid is built only when a
// map loads (frame2.js:11470–11506), so it is the same in every capture
// of a map; for the other globals a capture of another directory holds
// the value of the same scene's script, which tickWorlds overrides with
// the directory's own samples where it has them.
const mapWorlds = new Map();
function mapWorld(directory, playerGlobals) {
  const hash = mapHash(directory);
  if (!hash) return null;
  if (!mapWorlds.has(hash)) {
    const sources = valueCaptures("target/scenes-blocks").complete.filter(found => mapHash(found) === hash).sort();
    const source = sources.includes(directory) ? directory : sources[0];
    mapWorlds.set(hash, source ? {source, values: worldValues(source)} : null);
  }
  const found = mapWorlds.get(hash);
  if (!found) return null;
  const skipped = new Set([...playerGlobals, ...playerLogicLocals()]);
  // The reduced physics setting is the sample's own (`lite`), not the source's.
  const globals = Object.fromEntries([...found.values].filter(([key]) =>
    !skipped.has(key)).map(([key, value]) => [names.get(key) ?? key, value])
    .filter(([key]) => key !== "lite_phys"));
  return {source: found.source, globals};
}

// The callees' globals at PlayerLogic's entry in each tick of a directory,
// by tick: for each global PlayerLogic does not name, the entry value of
// the first world block that records it for the first character the
// tick's samples reach (blocks of a character run in line order, and the
// characters in slot order; the first sample of a line in a tick is that
// of its lowest slot). Code of PlayerLogic before that block may change
// it, which a replay shows as a mismatch. trace_line (18745) is left out:
// code before PlayerLogic calls it too. In the same way, `objects` holds,
// per list PlayerLogic names (guns, mens, puls, barrels, vehicles) and per
// element, the properties only its callees name (a gun's recoil and
// projectile settings, a character's defibrillator time …).
const objectLists = ["guns", "mens", "puls", "barrels", "vehicles"];
function tickWorlds(inputs, playerGroup) {
  const skipped = new Set([...playerGroup.globals, ...playerLogicLocals()]);
  const firsts = new Map();
  for (const worldLine of worldLines.filter(found => found !== place("trace_line"))) {
    const group = inputs.get(worldLine);
    if (!group || group.count !== group.pairs.length || group.incomplete) continue;
    const slotOf = graph => {
      const index = group.globals.indexOf("i");
      const value = index >= 0 ? decodeHoles(graph, graph.globals[index])
        : decodeHoles(graph, graph.globals[group.globals.indexOf("mc")])?.idd;
      return typeof value === "string" ? Buffer.from(value, "hex").readDoubleBE() : Infinity;
    };
    for (const pair of group.pairs) {
      const order = [slotOf(pair.input), worldLine];
      if (!firsts.has(pair.tick)) firsts.set(pair.tick, []);
      firsts.get(pair.tick).push({order, group, graph: pair.input, ordinal: pair.ordinal});
    }
  }
  const worlds = new Map();
  for (const [tick, found] of firsts) {
    found.sort((left, right) => left.order[0] - right.order[0] || left.order[1] - right.order[1] ||
      left.ordinal - right.ordinal);
    const own = playerGroup.pairs.find(pair => pair.tick === tick);
    const recorded = own ? holeSample(playerGroup, own.input).globals : {};
    const globals = {};
    const objects = {};
    for (const {group, graph} of found) {
      for (const [slot, key] of group.globals.entries()) {
        const name = names.get(key) ?? key;
        const value = decodeHoles(graph, graph.globals[slot]);
        if (objectLists.includes(name) && Array.isArray(recorded[name]) && Array.isArray(value) &&
          value.length === recorded[name].length) {
          objects[name] ??= recorded[name].map(() => ({}));
          for (const [index, element] of value.entries()) {
            const mine = recorded[name][index];
            if (!element || typeof element !== "object" || !mine || typeof mine !== "object") continue;
            for (const [property, child] of Object.entries(element))
              if (!Object.hasOwn(mine, property) && !Object.hasOwn(objects[name][index], property))
                objects[name][index][property] = child;
          }
        }
        if (skipped.has(key) || Object.hasOwn(globals, name) || name === "lite_phys") continue;
        if (isState(key, value)) globals[name] = value;
      }
    }
    worlds.set(tick, {globals, objects});
  }
  return worlds;
}

// Obfuscated name to its one value over every sample of the world lines.
function worldValues(source) {
  const inputs = load(join(source, "inputs.bin.gz"));
  const outputs = load(join(source, "expected.bin.gz"));
  const values = new Map();
  const varying = new Set();
  for (const worldLine of worldLines) {
    const group = inputs.get(worldLine);
    if (!group) continue;
    const graphs = [...group.pairs.map(pair => pair.input), ...outputs.get(worldLine).map(result => result.output)];
    for (const graph of graphs) {
      for (const [slot, key] of group.globals.entries()) {
        const value = decodeHoles(graph, graph.globals[slot]);
        if (!isState(key, value)) continue;
        const text = JSON.stringify(value);
        if (values.has(key) && values.get(key) !== text) varying.add(key);
        values.set(key, text);
      }
    }
  }
  return new Map([...values].filter(([key]) => !varying.has(key)).map(([key, text]) => [key, JSON.parse(text)]));
}

// phys_hit's Math.random sites, frame2.js:24477 and 24632, and those of the
// hurt a hard landing calls (24797): its pain line (16875), hurt_nopain's
// breaks (16273-16655) and make_dying (16688). The breaks' flow_at and the
// hits' effects draw only on screen; their draws are left out, as the
// replay shows no screen. Hurt's lines drawn after the first draw of
// player_logic (33902) or Collision belong to a later caller, as in
// physicsDraws.
function physHitDraws(directory) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const site = origin => Number(origin.split(":")[1]);
  const later = new Set([place("HUNT_SCAN_CHANCE"), place("collision.1"), place("collision.2"),
    place("collision.3"), place("collision.4")]);
  const hurtSites = new Set([place("hurt.1"), ...randomSites(place("hurt_nopain"), place("hurt_nopain.end")),
    place("make_dying.1")]);
  return observation.ticks.map(tick => {
    const origins = tick.expected.origins;
    const end = origins.findIndex(origin => later.has(site(origin)));
    return tick.input.draws.filter((_, index) => [place("phys_hit.1"),
      place("phys_hit.2")].includes(site(origins[index])) ||
      (hurtSites.has(site(origins[index])) && (end < 0 || index < end)));
  });
}

// Collision's flow_at arguments, frame2.js:23829, 23831, 23956 and 23958,
// the draws of that flow_at and its effects (physicsEffectSites), and the
// pain lines of the hurt it calls (16875). Physics runs before
// player_logic, so a pain line or effect drawn before the first draw of
// player_logic (33902) or of Collision belongs to physics, as in
// physicsDraws.
function collisionDraws(directory) {
  const [trace] = globSync(join(directory, "*.pb2trace"));
  if (!trace) return null;
  const observation = JSON.parse(readFileSync(trace, "utf8").split("\n")[0]);
  const site = origin => Number(origin.split(":")[1]);
  const own = new Set([place("collision.1"), place("collision.2"), place("collision.3"),
    place("collision.4")]);
  const later = new Set([place("HUNT_SCAN_CHANCE"), ...own]);
  return observation.ticks.map(tick => {
    const origins = tick.expected.origins;
    const start = origins.findIndex(origin => later.has(site(origin)));
    return tick.input.draws.filter((_, index) => own.has(site(origins[index])) ||
      ((site(origins[index]) === place("hurt.1") || physicsEffectSites.includes(site(origins[index]))) &&
        start >= 0 && index > start));
  });
}

// World boxes, doors and grid; every sample of the readers in a directory must agree.
function staticGlobals(inputs, line, skip) {
  const group = inputs.get(line);
  if (!group) return null;
  const states = new Set(group.pairs.map(pair => {
    const globals = namedGlobals(group, pair.input);
    for (const key of skip) delete globals[key];
    return JSON.stringify(globals);
  }));
  assert.equal(states.size, 1, "changing globals at " + line);
  return JSON.parse([...states][0]);
}

// PlayerLogic, its callees and its blocks (bot control 33949, death 35007,
// gun drop 35427, fire 35510, bounds and pushers 35915 and the later blocks)
// are sampled with PB2_SCOPE=player into their own roots.
const playerLines = new Set([place("player_logic"), place("rotate"), place("include_regen_in_hp_limit"),
  place("verift_mp"), place("turn_mp_bone2"), place("turn_bone"), place("morph_with_time_scale"),
  place("check_cross"), place("trace_point"),
  place("trace_line"), place("trace_line_f"), place("trace_ally_line"), place("ignore_gun_pick_temp"),
  place("random_element"), place("apply_recoil"), place("create_point"), place("dispose_projectile"),
  place("nextpul"), place("new_bullet"), place("sync_projectile_create"), place("send_projectile_remove"),
  place("spawn_held_grenade"), place("calc_wep_priority"),
  place("changed_gun"), place("redraw_psi"), place("wake_up_atom"), place("force_atom_sleep"),
  place("dispose_atom"), place("alerted"), place("make_happy"), place("control_bot"), place("update_death"),
  place("prepare_shot"), place("update_fire"), place("shoot_bullet"), place("is_fast_firing"),
  place("p_alert"), place("heal_gun_applied"), place("set_atom_original_position"), place("make_dying"),
  place("apply_lowered_hp"), place("update_surroundings"), ...laterBlocks.keys()]);
// The game loop onEnterFrame, its callees and its blocks (physics-scope.ts),
// sampled with PB2_SCOPE=frame into target/scenes-frame, by first line, to
// the last line of the block or function.
const frameLines = new Map([[place("on_enter_frame"), place("on_enter_frame.end")], [place("turn_bone3"),
  place("turn_bone3.end")], [place("turn_bone4"), place("turn_bone4.end")], [place("snap_bone"),
  place("snap_bone.end")],
  [place("min_max"), place("min_max.end")], [place("check_cross_simple_opti"),
  place("check_cross_simple_opti.end")], [place("update_atom_path_cache"),
  place("update_atom_path_cache.end")], [place("putout_car"), place("putout_car.end")], [place("put_in_car"),
  place("put_in_car.end")], [place("physics_explosion"), place("physics_explosion.end")],
  [place("explosion_sound"), place("explosion_sound.end")], [place("take_pressed_buttons"),
  place("take_pressed_buttons.end")], [place("start_frame"),
  place("start_frame.end")], [place("prepare_world_step"),
  place("prepare_world_step.end")], [place("update_camera"), place("update_camera.end")],
  [place("update_view"), place("update_view.end")], [place("update_vehicles"),
  place("update_vehicles.end")], [place("update_guns"), place("update_guns.end")], [place("update_timers"),
  place("update_timers.end")], [place("update_barrels"), place("update_barrels.end")], [place("update_flares"),
  place("update_flares.end")],
  [place("update_held_grenade"), place("update_held_grenade.end")], [place("hurt_barrel"),
  place("hurt_barrel.end")], [place("physics_explosion_no_sprite"),
  place("physics_explosion_no_sprite.end")], [place("get_fps"),
  place("get_fps.end")], [place("end_world_step"), place("end_world_step.end")], [place("show_my_player"),
  place("show_my_player.end")],
  [place("measure_simulation"), place("measure_simulation.end")], [place("update_crosshair"),
  place("update_tooltip.end")], [place("update_chat"), place("update_chat.end")], [place("damage_sound_logic"),
  place("damage_sound_logic.end")], [place("handle_respawn_and_level_end"),
  place("handle_respawn_and_level_end.end")], [place("update_gravitator_vol"),
  place("update_gravitator_vol.end")]]);
frameLines.set(place("bullet_logic"), place("bullet_logic.end"));
// bullet_logic is sampled since target/scenes-frame-bullet, the authored
// bullet maps since target/scenes-frame-bullet-maps; its samples carry the
// draws taken during the call (function-samples.ts recordDraws).
const bulletLines = new Set([place("bullet_logic")]);
// get_fps and the blocks after the thrown grenade are sampled since
// target/scenes-frame-fps.
const fpsLines = new Set([place("get_fps"), place("end_world_step"), place("show_my_player"),
  place("measure_simulation")]);
// The whole frame, the tooltips and the chat, which read the cursor's frame and
// clip and the chat lines, and the frame's callees after them are sampled since
// target/scenes-frame-tail.
const tailLines = new Set([place("update_crosshair"), place("update_chat"), place("damage_sound_logic")]);
// The whole frame with every callee's globals (closureRoots) is sampled
// with PB2_SCOPE=whole into target/scenes-frame-whole; the death screen
// with the clips' visible field, damage_sound_logic (also in the tail
// captures) and update_gravitator_vol with PB2_SCOPE=respawn into
// target/scenes-frame-respawn; since target/scenes-frame-respawn2 also the
// SoundTransform fields update_gravitator_vol reads.
const wholeLines = new Set([place("on_enter_frame")]);
const respawnLines = new Set([place("handle_respawn_and_level_end"), place("damage_sound_logic"),
  place("update_gravitator_vol")]);
// Lines whose replays read text globals, such as level_end_force
// (frame2.js:42173), which the other replays leave out.
const stringLines = new Set([place("handle_respawn_and_level_end"), place("update_gravitator_vol")]);
// A line of frame2.js, or `<script>:<line>` for a root of another script:
// the trigger runner is `actions.js:47` (physics-scope.ts sampleKey).
// A stable name such as `effect` or `exec_trigger` is resolved through the
// build's mapping/<build>/roots.json (tools/mapping/mapping.ts resolveRoot).
const line: number | string = resolveRoot(process.argv[2]);
// "actions.js:47" reads the trigger runner exec_trigger from the campaign
// captures of PB2_SCOPE=trigger into target/campaign-trigger4 (60 ticks a
// level: sampling 180 ticks of c41a passed the capture's hour): each sample
// records every global the runner and its callees name, with the
// properties the whole frame's callees name too (physics-scope.ts
// propertiesOf), the clock and the draws taken during the call
// (function-samples.ts recordDraws). target/campaign-trigger and
// target/campaign-trigger2 were sampled before the scope read the clips'
// visible field and before it read those properties; the runner samples
// of target/campaign-whole too. target/campaign-trigger3 timed out.
const triggerRunner = line === placeOf("exec_trigger");
// The whole frame of campaign levels played with no input
// (PB2_CAMPAIGN_PLAY=1): c2a and c1a, 24 ticks each, in target/campaign-whole2.
// target/campaign-whole stopped when Chrome closed while sampling c41a.
const campaignWholeRoots = ["target/campaign-whole2"];
// The custom-map test maps (maps/test/README.md, "Trigger actions"),
// sampled with PB2_SCOPE=trigger into target/custom-trigger<n>: the
// variables map into custom-trigger3, the models map into custom-trigger4,
// the properties map into custom-trigger5, the positions map into
// custom-trigger6, the gun_moves map into custom-trigger8 (custom-trigger7
// was sampled before the scope read the characters' weapon slots), the
// revive map into custom-trigger9, the decors map into custom-trigger12
// (custom-trigger10 was sampled before the scope read a TextField's _text,
// custom-trigger11 before the map held a gun in a left hand), the values
// map into custom-trigger19 (custom-trigger13 stored 1-undefined in a new
// variable before level_variables.rs modeled V8's canonical NaN,
// custom-trigger14 was stopped, custom-trigger15 was sampled before trigger
// 8 and custom-trigger18 before its megamorphic store), the
// looks map into custom-trigger17 (custom-trigger16 was sampled before the
// scope read the constraint ids only set_player_scale names), the arrays
// map into custom-trigger22 (custom-trigger20 and 21 before its last
// actions), the hits map into custom-trigger23, the sight map into
// custom-trigger24, the nans map into custom-trigger26 (custom-trigger25
// was sampled from its first version, whose missing targets decode_uid
// made -1), custom-trigger27 from one that ran triggers 4 and 5 in one tick,
// where the second sound threw on the first one's NaN volumes and left its
// teleport clip half made (effect.rs), the traits
// map into custom-trigger29 (custom-trigger28 ran its four throws in one
// tick), the sounds map into custom-trigger30, the controls map into
// custom-trigger31, the held map into custom-trigger35 (custom-trigger32
// before it held cases 61 and 72, custom-trigger33 before its jump scale
// was a number), the kinds map into custom-trigger34, the spread map into
// custom-trigger36, the speeds map into custom-trigger38 (custom-trigger37
// gave a NaN speed on its second tick, after which physics threw on every
// tick and no later trigger ran), the nan_say map into custom-trigger42
// (custom-trigger41 before its enemy had a voice), the part_models map
// into custom-trigger43, the gun_values map into custom-trigger44, the
// inputs map into custom-trigger45, the rebuild map into custom-trigger46,
// the gun_lengths map into custom-trigger47, the parts map into
// custom-trigger48, the heals map into custom-trigger49, the teams map into
// custom-trigger50, the follow map into custom-trigger51, the plain map into
// custom-trigger54 (custom-trigger52 from a version whose player never
// picked up the grenade, custom-trigger53 before the trigger scope read
// the kind of a projectile's ignored targets), the team_variables map into
// custom-trigger55, the camera map into custom-trigger56, the assorted map
// into custom-trigger57, the fighters map into custom-trigger58, the levels
// map into custom-trigger59, the revivals map into custom-trigger60, the
// stretches map into custom-trigger61, the views map into custom-trigger62,
// the nudges map into custom-trigger63, the recast map into custom-trigger64,
// the chat map into custom-trigger65, the plain_rebuild map into
// custom-trigger66, the starters map into custom-trigger67, the lamps,
// filters, voices and waters maps into custom-trigger68, the skills, hands
// and speakers maps into custom-trigger69, the darkness, flags and gun_stats
// maps into custom-trigger70, the carried map into custom-trigger71, the
// maths map into custom-trigger72, the reads map into custom-trigger73, the
// sprites map into custom-trigger74, the blends map into custom-trigger75, the
// switches map into custom-trigger76, the bodies map into custom-trigger77, the
// statuses map into custom-trigger78, the motions map into custom-trigger79,
// the labels map into custom-trigger80, the barrels map into custom-trigger81,
// the teleports map into custom-trigger82, the loadout map into custom-trigger83,
// the areas map into custom-trigger84, the shots map into custom-trigger85,
// the speech map into custom-trigger86, the dates and dangers maps into custom-trigger87, the seats map into
// custom-trigger88, the places map into custom-trigger89, the objects map into
// custom-trigger90, the displays and screens maps into custom-trigger91, the keys map into
// custom-trigger92, the page_values map into logic-trigger1, the songs maps with the
// whole scope into logic-whole1, the next_map map into logic-trigger2,
// the binds map into
// custom-trigger40
// (custom- trigger39 before the sampler read every key of the key binds).
const triggerRoots = ["target/campaign-trigger4", "target/custom-trigger3", "target/custom-trigger4", "target/custom-trigger5", "target/custom-trigger6", "target/custom-trigger8", "target/custom-trigger9", "target/custom-trigger12", "target/custom-trigger17", "target/custom-trigger19", "target/custom-trigger22", "target/custom-trigger23", "target/custom-trigger24", "target/custom-trigger26", "target/custom-trigger27", "target/custom-trigger29", "target/custom-trigger30", "target/custom-trigger31", "target/custom-trigger34", "target/custom-trigger35", "target/custom-trigger36", "target/custom-trigger38", "target/custom-trigger40", "target/custom-trigger42", "target/custom-trigger43", "target/custom-trigger44", "target/custom-trigger45", "target/custom-trigger46", "target/custom-trigger47", "target/custom-trigger48", "target/custom-trigger49", "target/custom-trigger50", "target/custom-trigger51", "target/custom-trigger54", "target/custom-trigger55", "target/custom-trigger56", "target/custom-trigger57", "target/custom-trigger58", "target/custom-trigger59", "target/custom-trigger60", "target/custom-trigger61", "target/custom-trigger62", "target/custom-trigger63", "target/custom-trigger64", "target/custom-trigger65", "target/custom-trigger66", "target/custom-trigger67", "target/custom-trigger68", "target/custom-trigger69", "target/custom-trigger70", "target/custom-trigger71", "target/custom-trigger72", "target/custom-trigger73", "target/custom-trigger74", "target/custom-trigger75", "target/custom-trigger76", "target/custom-trigger77", "target/custom-trigger78", "target/custom-trigger79", "target/custom-trigger80", "target/custom-trigger81", "target/custom-trigger82", "target/custom-trigger83", "target/custom-trigger84", "target/custom-trigger85", "target/custom-trigger86", "target/custom-trigger87", "target/custom-trigger88", "target/custom-trigger89", "target/custom-trigger90", "target/custom-trigger91", "target/custom-trigger92", "target/custom-trigger93", "target/custom-trigger94", "target/custom-trigger95", "target/custom-trigger96", "target/custom-trigger97", "target/custom-trigger98", "target/custom-trigger99", "target/custom-trigger100", "target/custom-trigger101", "target/custom-trigger102", "target/custom-trigger103", "target/custom-trigger104", "target/custom-trigger105", "target/custom-trigger106", "target/logic-trigger1", "target/logic-whole1", "target/logic-trigger2"];
// "physics" reads a player line from the physics captures, which sample the
// callees of Collision too.
const fromPhysics = process.argv[3] === "physics";
// "whole" reads the whole frame (38276) from the captures of
// replay_on_enter_frame only, target/frame-whole-probe and target/frame-whole,
// whose samples hold the globals of every callee and whose draws are every
// draw of frame2.js in the tick (wholeFrameDraws).
// "input-script" reads the whole frame too, from the runs of players'
// recordings played as input scripts (input-script-capture.sh) only:
// every tick of each sampled segment under <root>/<recording>/samples,
// where the root is target/input-script or PB2_INPUT_SCRIPT_ROOT.
const inputScript = process.argv[3] === "input-script";
const inputScriptRoot = process.env.PB2_INPUT_SCRIPT_ROOT ?? "target/input-script";
const wholeFrame = process.argv[3] === "whole" || inputScript;
const fixtureRoot = "crates/game/tests/fixtures";
// The movement scenes and the scenes with characters, guns and physical
// elements (maps/test/README.md) are captured into separate roots; the
// later blocks only into target/scenes-blocks, which may not exist yet.
// PlayerLogic itself is sampled in every player root, target/scenes-blocks too.
const playerRoots = ["target/player-values", "target/scenes-player", "target/scenes-fire", "target/scenes-world"];
// The gun loop reads the guns' picken_by, an accessor the sampler reads
// since target/scenes-frame-guns (tools/oracle/sample-values.ts), which
// also records the atom interpolation its clips are placed with.
const getterLines = new Set([place("update_guns")]);
// target/frame-whole was sampled by a sample-values.ts older than a7155ac,
// which did not read the accessors TrackNaNProperty puts on a projectile
// (game/scripts/libs/tools.js:331–355, called at frame2.js:31434–31441):
// a projectile alive at a sample's entry lacks x, y, nx and ny there. A
// scene recaptured into target/frame-whole-tracked replaces its older
// capture (supersededWhole).
const trackedWholeRoot = "target/frame-whole-tracked";
// The door and snow scenes (maps/test/README.md), captured later into
// target/frame-whole-door-snow, run door_logic and think_of_flakes; the
// gravitator map (maps/test/README.md), in target/frame-whole-gravitator2,
// moves and turns gravitator decorations. The jump_nan scene
// (maps/test/README.md), in target/frame-whole-jump-nan, jumps with a NaN
// jump scale: physics throws at an atom's NaN place on every later tick,
// and the game loop's catch reports it. The nans map in
// target/frame-whole-nans, and the nan_moves and stranded maps in
// target/frame-whole-nan-sounds, teleport into a NaN place and strand the
// sound channel there. The nan_bullets map in target/frame-whole-nan-bullets
// fires bullets of NaN speed, whose x setter throws. The camera map in
// target/frame-whole-camera locks the camera on a region a trigger moves,
// then on undefined, at whose x the camera throws. The attach map in
// target/frame-whole-attach moves a door that a door, two regions (one with
// a switch), two decorations, a pusher, a water and a background follow.
// target/frame-whole-keys holds the scenes of the menu, quick save and
// casual Tab keys (tools/oracle/input.ts `menu`, `quicksave`, `tab`), every
// tick; PB2_WHOLE_ROOTS=<root>,… reads only the roots it names, and
// PB2_TRIGGER_ROOTS=<root>,… only the trigger runner roots it names.
// target/mp-whole3 holds 60 ticks of a match on a local private lobby
// server (tools/oracle/lobby.ts, PB2_LOBBY_TICKS=60), the local player
// joining dead and respawning through the server's queue; the server
// disconnected it at its tick 12 (its clock ran on the wall clock).
// target/mp-clock3 holds 200 ticks of the same match (the sampler keeps 200 samples a capture) with the server on
// the page's clock (lobby-clock.ts), connected throughout, the player
// walking (PB2_LOBBY_SCENE=lobby_walk), with the lobby connection's ping.
// target/mp-net1 holds the same 200 ticks with the network's state
// (function-samples.ts `multiplayer.network`) and `mp_level_started`; the
// reader reads a whole capture in stages (emitWholeFrame), so its network
// snapshots fit the reader's heap with the rest of the list.
// Recorded play: the whole frame sampled while replaying a .pb2ml
// recording (replay-recording.ts --samples) into target/recorded-play/<name>.
const recordedPlayRoot = "target/recorded-play";
const localRoots = triggerRunner
  ? process.env.PB2_TRIGGER_ROOTS?.split(",") ?? triggerRoots
  : inputScript ? [inputScriptRoot]
  : wholeFrame && process.env.PB2_WHOLE_ROOTS ? process.env.PB2_WHOLE_ROOTS.split(",")
  : wholeFrame
  ? ["target/frame-whole-probe", "target/frame-whole", trackedWholeRoot, "target/frame-whole-door-snow", "target/frame-whole-attach", "target/frame-whole-gravitator2", "target/frame-whole-jump-nan", "target/frame-whole-nans", "target/frame-whole-nan-sounds", "target/frame-whole-nan-bullets", "target/frame-whole-variable-shots", "target/frame-whole-variable-scales", "target/frame-whole-inherited-values", "target/frame-whole-prototype-values", "target/frame-whole-camera", "target/frame-whole-keys", "target/frame-whole-character-states",
    "target/mp-whole3", "target/mp-clock3", "target/mp-net1", ...campaignWholeRoots, recordedPlayRoot]
  : bulletLines.has(line) ? ["target/scenes-frame-bullet", "target/scenes-frame-bullet-maps"]
  : getterLines.has(line) ? ["target/scenes-frame-guns"]
  : wholeLines.has(line) ? ["target/scenes-frame-whole"]
  : respawnLines.has(line)
    ? [...(tailLines.has(line) ? ["target/scenes-frame-tail"] : []),
      ...(line === place("update_gravitator_vol") ? [] : ["target/scenes-frame-respawn"]), "target/scenes-frame-respawn2"]
  : tailLines.has(line) ? ["target/scenes-frame-tail"]
  : fpsLines.has(line) ? ["target/scenes-frame-fps"]
  : frameLines.has(line) ? ["target/scenes-frame", "target/scenes-frame-barrel2", "target/scenes-frame-flare"]
  : laterBlocks.has(line) && !fromPhysics ? ["target/scenes-blocks"]
  : line === place("player_logic") && !fromPhysics ? [...playerRoots, "target/scenes-blocks"]
  : playerLines.has(line) && !fromPhysics ? playerRoots
    : ["target/physics-values", "target/scenes-physics"];
// Committed fixtures are always read; player fixtures hold only player lines.
const fixtures = wholeFrame || triggerRunner ? [] : globSync(join(fixtureRoot, "*/inputs.bin.gz")).map(path => dirname(path))
  .filter(directory => (playerLines.has(line) && !fromPhysics) === directory.includes("/player-")).sort();
// Local captures may still be written by a running matrix: only finished ones are read.
const allGathered = localRoots.map(root => valueCaptures(root)).reduce((all, found) =>
  ({complete: [...all.complete, ...found.complete], incomplete: [...all.incomplete, ...found.incomplete]}));
// The unsampled runs of an input script hold no values: only its samples are read.
const isSampledSegment = directory => !inputScript || directory.includes("/samples/");
const gathered = {complete: allGathered.complete.filter(isSampledSegment),
  incomplete: allGathered.incomplete.filter(isSampledSegment)};
const tracked = gathered.complete.filter(directory => directory.startsWith(trackedWholeRoot + "/"))
  .map(directory => directory.slice(trackedWholeRoot.length));
function supersededWhole(directory) {
  return wholeFrame && directory.startsWith("target/frame-whole/") &&
    tracked.includes(directory.slice("target/frame-whole".length));
}
const superseded = gathered.complete.filter(supersededWhole);
const local = {complete: gathered.complete.filter(directory => !supersededWhole(directory)),
  incomplete: gathered.incomplete};
for (const directory of superseded) console.error("  superseded " + directory + " by " + trackedWholeRoot);
console.error("replay-values " + line + ": " + (fixtures.length + local.complete.length) +
  " captures read, " + local.incomplete.length + " incomplete skipped" +
  local.incomplete.map(directory => "\n  skipped " + directory).join(""));
// A fresh clone holds the committed fixtures only. When none of them holds
// the line and no local capture exists for it, the replay has no evidence
// to check: exit with NO_EVIDENCE, which the Rust replays report as
// skipped (crates/game/tests/evidence). A capture that exists but holds
// no sample of the line still prints nothing and fails the replay.
const NO_EVIDENCE = 77;
let found = false;
// A whole-frame capture is read in stages so that its two halves are never
// held at once: the samples' entries are decoded to text and the inputs
// dropped before the outputs load, and each output is dropped once
// written. A whole-frame sample holds the page's whole state, so holding
// both halves of a capture with the network's state (target/mp-net1) ran
// past the reader's heap.
function emitWholeFrame(directory: string) {
  let inputs = load(join(directory, "inputs.bin.gz"));
  let group = inputs.get(line);
  if (!group) return false;
  const lite = /\d+-lite(\/|$)/.test(directory);
  const draws = wholeFrameDraws(directory);
  const clocks = wholeFrameClocks(directory);
  const performances = wholeFramePerformance(directory);
  const light = {globals: group.globals};
  const complete = group.count === group.pairs.length && !group.incomplete;
  const entries = group.pairs.map(pair => ({ordinal: pair.ordinal, tick: pair.tick,
    clock: callClock(inputs, pair), input: JSON.stringify(wholeSample(light, pair.input))}));
  inputs = null;
  group = null;
  let allOutputs = load(join(directory, "expected.bin.gz"));
  const outputs = allOutputs.get(line);
  allOutputs = null;
  assert.equal(entries.length, outputs.length);
  for (const [index, entry] of entries.entries()) {
    const result = outputs[index];
    outputs[index] = null;
    assert.equal(entry.ordinal, result.ordinal);
    // Since target/mp-whole3 the frame records its own draws (sample.ts
    // drawRecorded): the draws since its entry, wherever they are drawn
    // (the clip library's, spritesheets.js, when a trigger makes a barrel
    // clip); a tick's trace also holds those of the timers' listener and of
    // the network's handlers before the frame.
    const own = result.output.draws;
    const head = JSON.stringify({label: directory + "#" + entry.ordinal, directory, tick: entry.tick,
      complete, lite,
      draws: own ? own.map(draw => hexOf(draw.value)) : draws?.[entry.tick]?.map(([draw]) => draw) ?? null,
      draw_sites: own ? own.map(draw => Number(draw.site.split(":")[1]))
        : draws?.[entry.tick]?.map(([, site]) => site) ?? null,
      clocks: clocks?.[entry.tick] ?? null,
      performance: performances?.[entry.tick] ?? null,
      clock: entry.clock});
    emit(head.slice(0, -1) + ",\"input\":" + entry.input + ",\"output\":" +
      JSON.stringify(wholeSample(light, result.output)) + ",\"returned\":" +
      JSON.stringify(decodeHoles(result.returned, result.returned.args[0])) + "}");
    entry.input = "";
  }
  return true;
}
for (const directory of [...fixtures, ...local.complete]) {
  if (wholeFrame) {
    if (emitWholeFrame(directory)) found = true;
    continue;
  }
  const inputs = load(join(directory, "inputs.bin.gz"));
  const group = inputs.get(line);
  if (!group) continue;
  found = true;
  const draws = line === place("phys_hit") ? physHitDraws(directory)
    : line === place("collision") ? collisionDraws(directory) : null;
  const traced = line === place("phys_hit") || line === place("collision") ? staticGlobals(inputs, place("trace_point_no_ragdolls"), ["i3"]) : null;
  const grid = line === place("phys_hit") || line === place("collision") || line === place("trace_point_no_ragdolls") ? staticGlobals(inputs, place("get_near_box_bsp_at"), []) : null;
  const allOutputs = load(join(directory, "expected.bin.gz"));
  const outputs = allOutputs.get(line);
  assert.equal(group.pairs.length, outputs.length);
  if (physicsLines.has(line)) {
    const lite = staticGlobals(inputs, place("get_lite_phys"), []);
    const grid = staticGlobals(inputs, place("get_near_box_bsp_at"), []);
    const traced = staticGlobals(inputs, place("trace_point_no_ragdolls"), ["i3"]);
    const ticks = group.pairs.map(pair => pair.tick);
    const sites = line === place("physics") ? physicsDrawSites(directory) : null;
    const draws = line === place("physics") ? physicsDraws(directory)
      : line === place("hurt") ? siteDraws(directory, [place("hurt.1")])
        : line === place("hurt_nopain") ? siteDraws(directory, [...randomSites(place("hurt_nopain"),
          place("hurt_nopain.end")), place("make_dying.1")])
          : line === place("effect") ? siteDraws(directory, randomSites(place("effect"),
            place("effect.end"))) : null;
    for (const [index, pair] of group.pairs.entries()) {
      const result = outputs[index];
      assert.equal(pair.ordinal, result.ordinal);
      const tick = pair.tick;
      const calls = line === place("physics") || line === place("physics2")
        ? {
          once: ticks.filter(value => value === tick).length === 1,
          phys_hit: firstInTick(inputs, allOutputs, place("phys_hit"), tick),
          physics2: firstInTick(inputs, allOutputs, place("physics2"), tick),
          original_position: firstInTick(inputs, allOutputs, place("get_atom_original_position"), tick),
          hurt: firstInTick(inputs, allOutputs, place("hurt"), tick),
          effect: firstInTick(inputs, allOutputs, place("effect"), tick),
        }
        : line === place("record_atom_interpolation") ? pushCalls(inputs, allOutputs, tick) : null;
      emit(JSON.stringify({label: directory + "#" + pair.ordinal, directory, tick,
        complete: group.count === group.pairs.length && !group.incomplete,
        lite, world: traced && grid && {...traced, ...grid}, calls,
        draws: draws?.[tick] ?? null, draw_sites: sites?.[tick], clock: callClock(inputs, pair),
        input: holeSample(group, pair.input), output: holeSample(group, result.output),
        returned: decodeHoles(result.returned, result.returned.args[0])}));
    }
    continue;
  }
  if (triggerRunner) {
    for (const [index, pair] of group.pairs.entries()) {
      const result = outputs[index];
      assert.equal(pair.ordinal, result.ordinal);
      emit(JSON.stringify({label: directory + "#" + pair.ordinal, directory, tick: pair.tick,
        complete: group.count === group.pairs.length && !group.incomplete,
        draws: result.output.draws?.map(draw => hexOf(draw.value)) ?? null,
        draw_sites: result.output.draws?.map(draw => draw.site) ?? null,
        clock: callClock(inputs, pair),
        // Captures older than the time zone's pin ran on a host with no
        // local zone, so in UTC (the dates map, target/custom-trigger87).
        time_zone: pair.input.timeZone ?? "UTC",
        input: wholeSample(group, pair.input), output: wholeSample(group, result.output),
        returned: decodeHoles(result.returned, result.returned.args[0])}));
    }
    continue;
  }
  if (frameLines.has(line)) {
    const lite = /\d+-lite(\/|$)/.test(directory);
    const draws = line === place("hurt_barrel") ? drawsFromSite(directory, randomSites(place("hurt_barrel"),
      place("hurt_barrel.end")))
      : bulletLines.has(line) ? null
      : siteDraws(directory, randomSites(line, frameLines.get(line)));
    for (const [index, pair] of group.pairs.entries()) {
      const result = outputs[index];
      assert.equal(pair.ordinal, result.ordinal);
      const callDraws = bulletLines.has(line)
        ? result.output.draws?.map(draw => hexOf(draw.value)) ?? null
        : draws?.[pair.tick] ?? null;
      emit(JSON.stringify({label: directory + "#" + pair.ordinal, directory, tick: pair.tick,
        complete: group.count === group.pairs.length && !group.incomplete, lite,
        draws: callDraws, clock: callClock(inputs, pair),
        input: holeSample(group, pair.input), output: holeSample(group, result.output),
        returned: decodeHoles(result.returned, result.returned.args[0])}));
    }
    continue;
  }
  if (playerLines.has(line)) {
    // get_lite_phys is a call, not a recorded global: the setting is in the directory name.
    const lite = /\d+-lite(\/|$)/.test(directory);
    // The death block draws at frame2.js:35128, 35142, 35196 and 35216; the
    // bot control block at its own sites and in random_element (7261).
    // The fire block at its own sites and in its callees (fireDraws).
    const draws = line === place("update_death") ? siteDraws(directory, [place("say_death_line.1"),
      place("throw_april_grenades.1"), place("shake_view"), place("shake_view#2")])
      : line === place("control_bot") ? siteDraws(directory, [place("random_element.1"),
        ...randomSites(place("control_bot"), place("control_bot.end"))])
      : line === place("update_fire") ? fireDraws(directory)
      : line === place("update_surroundings") ? surroundingsDraws(directory)
      : line === place("player_logic") ? observed(directory, observation => playerLogicDraws(observation, tick => {
        const pair = group.pairs.find(found => found.tick === tick);
        const slot = pair && holeSample(group, pair.input).globals.mp_myid;
        return typeof slot === "string" ? Buffer.from(slot, "hex").readDoubleBE() : null;
      }))
        : laterBlocks.has(line) ? blockDraws(directory, line) : null;
    if (line === place("player_logic")) {
      const world = mapWorld(directory, group.globals);
      const ticks = tickWorlds(inputs, group);
      for (const [index, pair] of group.pairs.entries()) {
        const result = outputs[index];
        assert.equal(pair.ordinal, result.ordinal);
        const tickDraws = draws?.[pair.tick];
        emit(JSON.stringify({label: directory + "#" + pair.ordinal, directory, tick: pair.tick,
          complete: group.count === group.pairs.length && !group.incomplete, lite,
          draws: tickDraws ?? null, ambiguous: tickDraws === null,
          clock: typeof pair.input.clock === "number" ? hexOf(pair.input.clock) : null,
          world: world && {...world.globals, ...ticks.get(pair.tick)?.globals},
          world_objects: ticks.get(pair.tick)?.objects ?? {}, world_source: world?.source ?? null,
          input: holeSample(group, pair.input), output: holeSample(group, result.output),
          returned: decodeHoles(result.returned, result.returned.args[0])}));
      }
      continue;
    }
    for (const [index, pair] of group.pairs.entries()) {
      const result = outputs[index];
      assert.equal(pair.ordinal, result.ordinal);
      // The bot block's line traces read boxes, doors and atoms it does not
      // name: the first trace_line call of the tick holds them, else that of
      // the latest earlier tick, else the first one.
      const trace = line === place("control_bot") || line === place("update_fire") || line === place("shoot_bullet")
        ? lastTrace(inputs, allOutputs, pair.tick) : null;
      emit(JSON.stringify({label: directory + "#" + pair.ordinal, directory, tick: pair.tick,
        complete: group.count === group.pairs.length && !group.incomplete, lite, trace,
        draws: draws?.[pair.tick] ?? null, clock: callClock(inputs, pair), input: holeSample(group, pair.input), output: holeSample(group, result.output),
        returned: decodeHoles(result.returned, result.returned.args[0])}));
    }
    continue;
  }
  for (const [index, pair] of group.pairs.entries()) {
    const result = outputs[index];
    assert.equal(pair.ordinal, result.ordinal);
    const label = directory + "#" + pair.ordinal;

    if (line === place("collision")) {
      assert.deepEqual(result.returned.args, [["undefined"]], label);
      function contact(graph) {
        const globals = Object.fromEntries(group.globals.map((key, slot) =>
          [names.get(key) ?? key, decode(graph, graph.globals[slot])]));
        const [player, ...args] = graph.args.map(value => decode(graph, value));
        return {globals, player, args};
      }
      emit(JSON.stringify({label, directory, tick: pair.tick,
        complete: group.count === group.pairs.length && !group.incomplete,
        draws: draws?.[pair.tick] ?? null, clock: callClock(inputs, pair),
        world: traced && grid && {...traced, ...grid},
        input: contact(pair.input), output: contact(result.output)}));
      continue;
    }
    if (line === place("phys_hit")) {
      function hit(graph) {
        return {globals: namedGlobals(group, graph), args: graph.args.map(value => decode(graph, value))};
      }
      // The settings of the hurt_my_player a hard landing calls (24800),
      // from the tick's first call.
      // The hurt (16730) and hurt_nopain (16273) calls of this landing are
      // those of the tick whose characters' health is what this call
      // leaves: they hold the globals, chains and character properties hurt
      // and its breaks read, which phys_hit's samples do not. Hurt's values
      // come first, as it runs first.
      const health = globals => JSON.stringify(globals.mens?.map(character =>
        [character?.hp_legs, character?.hp_arms, character?.hp_body, character?.hp_head]));
      const leaves = health(namedGlobals(group, result.output));
      // Hurt's samples do not record the health: hurt calls hurt_nopain
      // once (16947), so the calls pair by their order in the tick when
      // both counts agree.
      const inTick = line => inputs.get(line)?.pairs.filter(candidate => candidate.tick === pair.tick) ?? [];
      const nopainCalls = inTick(place("hurt_nopain"));
      const hurtCalls = inTick(place("hurt"));
      const nopainIndex = nopainCalls.findIndex(candidate =>
        health(holeSample(inputs.get(place("hurt_nopain")), candidate.input).globals) === leaves);
      const paired = nopainIndex >= 0 && hurtCalls.length === nopainCalls.length;
      const nopainCall = paired ? holeSample(inputs.get(place("hurt_nopain")), nopainCalls[nopainIndex].input).globals : null;
      const hurtCall = paired ? holeSample(inputs.get(place("hurt")), hurtCalls[nopainIndex].input).globals : null;
      const landing = hurtCall && nopainCall ? {...nopainCall, ...hurtCall,
        mens: hurtCall.mens.map((character, index) => ({...nopainCall.mens[index], ...character}))} : null;
      const callees = {
        hurt_my_player: firstInTick(inputs, allOutputs, place("hurt_my_player"), pair.tick)?.input.globals ?? null,
        landing,
      };
      emit(JSON.stringify({label, directory, tick: pair.tick,
        complete: group.count === group.pairs.length && !group.incomplete,
        draws: draws?.[pair.tick] ?? null, clock: callClock(inputs, pair),
        world: traced && grid && {...traced, ...grid}, callees,
        input: hit(pair.input), output: hit(result.output),
        returned: decode(result.returned, result.returned.args[0])}));
      continue;
    }
    if (line === place("check_cross_simple") || line === place("trace_point_no_ragdolls")) {
      const sample = graph => ({globals: namedGlobals(group, graph),
        args: graph.args.map(value => decode(graph, value))});
      emit(JSON.stringify({label, grid, input: sample(pair.input),
        output: sample(result.output),
        returned: decode(result.returned, result.returned.args[0])}));
      continue;
    }
    if (line === place("get_near_box_bsp_at")) {
      assert.deepEqual(pair.input.globals, result.output.globals, label);
      assert.deepEqual(pair.input.objects, result.output.objects, label);
      const globals = Object.fromEntries(group.globals.map((key, slot) =>
        [names.get(key) ?? key, decode(pair.input, pair.input.globals[slot])]));
      emit(JSON.stringify({label, globals,
        args: pair.input.args.map(value => decode(pair.input, value)),
        exit: result.output.args.map(value => decode(result.output, value)),
        returned: decode(result.returned, result.returned.args[0])}));
      continue;
    }
    assert.deepEqual(pair.input, result.output, label);
    if (line === place("get_lite_phys")) {
      assert.equal(pair.input.args.length, 0);
      assert.equal(group.globals.length, 1);
      console.log(label, pair.input.globals[0], result.returned.args[0]);
      continue;
    }
    if (line === place("dist2_d")) {
      assert.equal(pair.input.args.length, 4);
      console.log(label, ...pair.input.args.map(bits), bits(result.returned.args[0]));
      continue;
    }
    assert.equal(pair.input.args.length, 1);
    assert.equal(group.globals.length, 0);
    console.log(label, bits(pair.input.args[0]), bits(result.returned.args[0]));
  }
}
if (!found && local.complete.length === 0 && local.incomplete.length === 0) {
  console.error("replay-values " + line + ": skipped, no evidence: no committed fixture holds it and no " +
    "capture exists under " + localRoots.join(", ") + " (see tools/oracle/README.md)");
  process.exitCode = NO_EVIDENCE;
}
