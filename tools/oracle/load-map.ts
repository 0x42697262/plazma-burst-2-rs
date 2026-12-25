import { parse } from "acorn";
import { ancestor, base } from "acorn-walk";
import { readFileSync } from "node:fs";
import { writeFile } from "node:fs/promises";
import { serialize } from "node:v8";
import { gzipSync } from "node:zlib";
import type { CDPSession } from "playwright-core";
import { onmadeReferences } from "#oracle/gun-scripts";
import { sampleValues } from "#oracle/sample-values";
import { place } from "#mapping/places";

/**
 * Samples LoadMap (`$ееААT`, frame2.js:10515–14565) while the observer loads
 * an authored or campaign map: the globals and properties it and its
 * callees reference, at its first statement, at top-level statements of its
 * try block (one checkpoint after each translated section) and at its
 * return. Each sample also holds `Date.now()` and the `Math.random` draws
 * made since the first statement, with the line that drew them. At the
 * return it also reads the map text and the elements the original XML
 * reader (`$сАеMО`, libs/xml.js:8–140) makes of it, in for-in order.
 */
export const LOAD_MAP_LINE = place("load_map");

/** The return statements of LoadMap. */
export const RETURNS = [place("report_error.1"), place("load_map#2")];

/**
 * Statements of the try block at which a sample is taken: the try block's
 * first statement (10561), the first statement after pass one over the
 * elements (11446), the ledge loop (11502), the second pass's preparation
 * (11659), the statement after the second pass (12664), the third pass's
 * preparation (12682), the spawn matching (12770), the decorations (12808),
 * the lamps (12906), the box edges (13145 and 13375), the light (13818)
 * and the statement after it (14306).
 */
export const CHECKPOINTS = [place("start"), place("size_grid"), place("place_box_ledges.1"),
  place("place_door_ledges"), place("second_pass"), place("after_second_pass"), place("third_pass"),
  place("place_in_vehicles"), place("add_decor_lamps"), place("set_bounds"), place("draw_box_edges"),
  place("set_snow_flag"), place("light"), place("start_level")];

/**
 * Callees whose globals and properties are also recorded, every function of
 * frame2.js LoadMap calls and the ones they call that create state:
 * push_synonym (10413), the trigger action setter (14734), create_barrel
 * (15127), create_point (6990), connect (7128), the atom hash (6912, 6924),
 * the grid insertion of a box (10299), the vehicle constructor (15158),
 * trace_line_no_doors (19154), no_mouse (3785), the switch redraw (37847),
 * the character constructor (7283), update_char_props (9172), the gun
 * spawn (8574), spawn_player_immediately (24126), changed_gun (19739),
 * update_lightmap (10155), trace_bg (9146) and its falloff (9158),
 * gen_flakes (5764), the post-load steps (1028, 1230), the song (721), the
 * custom image (403, 692), put_in_car (14742), int (703), number_limited
 * (10458), decode_uid (10421), the decoration check (10444), the traces
 * (5651, 5728, 19636, 19570), link_surface (5713), update_weps (4953),
 * the blood overlays (20532), inc_badge (1262), gc_time (358), the cheat
 * reset (3624), the final step (14566) and play_sound_full (3723).
 */
const CALLEES = [place("push_synonym"), place("add_trigger_action"), place("create_barrel"),
  place("create_point"), place("connect"), place("atom_hash_key"), place("atom_hash_cell"),
  place("add_near_box_bsp"), place("create_vehicle"), place("trace_line_no_doors"), place("no_mouse"),
  place("restart_button"),
  place("create_player"), place("update_char_props"), place("make_gun_by_class"),
  place("spawn_player_immediately"), place("changed_gun"), place("update_lightmap"), place("trace_bg"),
  place("trace_bg_falloff"), place("gen_flakes"), place("StartGameTimer"),
  place("reset_multiplayer_interface"), place("custom_song_register"), place("request_custom_image"),
  place("find_custom_image_object"), place("put_in_car"), place("int"),
  place("number_limited"), place("decode_uid"), place("has_frame_label"), place("precache"),
  place("vertical_trace"), place("trace_point_only_boxes"), place("check_cross_simple_opti"),
  place("link_surface"), place("update_weps"), place("reset_blood_overlays"), place("inc_badge"),
  place("gc_time"), place("ShowNoAch"), place("start_frame_clock"), place("play_sound_full")];

function references(statement) {
  const locals = new Set<string>(statement.params.map(parameter => parameter.left?.name ?? parameter.name));
  const names = new Set<string>();
  const computed = new Set<string>();
  const properties = new Set<string>();
  ancestor(statement.body, {
    FunctionDeclaration(node) { locals.add(node.id.name); },
    VariableDeclarator(node) {
      if (node.id.type === "Identifier") locals.add(node.id.name);
    },
    Identifier(node) { names.add(node.name); },
    AssignmentExpression(node) {
      if (node.left.type === "Identifier") names.add(node.left.name);
    },
    UpdateExpression(node) {
      if (node.argument.type === "Identifier") names.add(node.argument.name);
    },
    MemberExpression(node) {
      if (!node.computed) properties.add(node.property.name);
      else if (node.property.type === "Identifier") computed.add(node.property.name);
      else if (node.property.type === "Literal") properties.add(String(node.property.value));
    },
    Property(node) {
      if (!node.computed && node.key.type === "Identifier") properties.add(node.key.name);
      else if (node.computed && node.key.type === "Identifier") computed.add(node.key.name);
    },
  }, { ...base, Function() {} });
  return { locals, names, computed, properties };
}

/** The globals, properties and computed keys a sample reads. */
export function loadMapPlan() {
  const program = parse(readFileSync("game/scripts/frame2.js", "utf8"), {
    ecmaVersion: "latest", locations: true, allowReturnOutsideFunction: true,
  });
  const declarations = new Map();
  for (const statement of program.body)
    if (statement.type === "FunctionDeclaration") declarations.set(statement.loc.start.line, statement);
  const declared = new Set([...declarations.values()].map(statement => statement.id.name));
  const loader = declarations.get(LOAD_MAP_LINE);
  if (!loader) throw Error("No LoadMap at " + LOAD_MAP_LINE);
  const globals = new Set<string>();
  // A sample is read in LoadMap's frame, where its own locals shadow globals.
  const own = references(loader).locals;
  const properties = new Set<string>(["length", "children", "graphics", "draw_operations"]);
  const computed = new Set<string>();
  for (const line of [LOAD_MAP_LINE, ...CALLEES]) {
    const statement = declarations.get(line);
    if (!statement) throw Error("No declaration at " + line);
    const found = references(statement);
    for (const name of found.names)
      if (!found.locals.has(name) && !own.has(name) && !declared.has(name)) globals.add(name);
    for (const name of found.properties) properties.add(name);
    for (const name of found.computed) if (!found.locals.has(name)) computed.add(name);
  }
  // The onmade script of each gun class (guns.js), which make_gun_by_class
  // calls at 9039, writes its clip's stats.
  const onmade = onmadeReferences();
  for (const name of onmade.properties) properties.add(name);
  for (const name of onmade.computed) {
    computed.add(name);
    globals.add(name);
  }
  const statements = loader.body.body.find(node => node.type === "TryStatement").block.body;
  const lines = new Set(statements.map(node => node.loc.start.line));
  for (const line of CHECKPOINTS) if (!lines.has(line)) throw Error("No top-level statement at " + line);
  const builtins = new Set(["Math", "Infinity", "undefined", "NaN", "Error", "Date", "Object", "isNaN",
    "parseFloat", "parseInt", "setTimeout", "globalThis", "Sprite", "Graphics", "Matrix", "Bitmap",
    "BitmapData", "ColorTransform", "SpriteSheets", "Mouse", "ChatNewMsg", "TrackNaNProperty",
    "CreateLibraryBitmapData", "GetBitmapPattern", "location", "console", "String", "Number",
    "Array", "Boolean", "JSON", "Map", "Set", "document", "window", "performance"]);
  return {
    globals: [...globals].filter(name => !builtins.has(name)).sort(),
    properties: [...properties].sort(),
    computed: [...computed].filter(name => globals.has(name)).sort(),
    entry: loader.body.body[0].loc.start,
    end: loader.loc.end.line,
  };
}

/** Elements of the original reader for the text LoadMap parsed. */
function readElements() {
  const parsed = new $сАеMО($MTep + root.$НМcрТр + $TOАТ);
  return parsed.children().map(element => element.attributes().map(attribute => {
    const value = attribute.value();
    return [attribute[$оIlО](), typeof value === "function" ? ["function"] : value];
  }));
}

export async function watchLoadMap(session: CDPSession, output: string) {
  const plan = loadMapPlan();
  await session.send("Debugger.enable");
  const stops = new Map<string, { line: number; exit: boolean }>();
  const entry = await session.send("Debugger.setBreakpointByUrl", {
    urlRegex: "/scripts/frame2[.]js", lineNumber: plan.entry.line - 1, columnNumber: plan.entry.column,
  });
  if (entry.locations.length !== 1 || entry.locations[0].lineNumber !== plan.entry.line - 1)
    throw Error("Missing LoadMap entry");
  stops.set(entry.breakpointId, { line: plan.entry.line, exit: false });
  // PB2_LOAD_MAP_CHECKPOINTS (comma-separated lines) samples only those
  // checkpoints, for maps whose samples take long.
  const only = process.env.PB2_LOAD_MAP_CHECKPOINTS?.split(",").map(Number);
  for (const line of CHECKPOINTS.filter(line => !only || only.includes(line))) {
    const point = await session.send("Debugger.setBreakpointByUrl", {
      urlRegex: "/scripts/frame2[.]js", lineNumber: line - 1,
    });
    if (point.locations.length !== 1 || point.locations[0].lineNumber !== line - 1)
      throw Error("Moved checkpoint " + line);
    stops.set(point.breakpointId, { line, exit: false });
  }
  // The return of a failed load (14550) and of a finished one (14564).
  for (const line of RETURNS) {
    const point = await session.send("Debugger.setBreakpointByUrl", {
      urlRegex: "/scripts/frame2[.]js", lineNumber: line - 1,
    });
    if (point.locations.length !== 1 || point.locations[0].lineNumber !== line - 1)
      throw Error("Missing LoadMap return " + line);
    stops.set(point.breakpointId, { line, exit: true });
  }
  const samples = [];
  let failure;
  let firstCount;
  let readable: number[] | undefined;
  const unreadable: string[] = [];
  const keys = [...plan.properties.map(key => JSON.stringify(key)), ...plan.computed];
  const globals = plan.globals.map(name =>
    `(() => { if (typeof ${name} === "undefined") return undefined; return ${name}; })()`);
  async function paused(event) {
    try {
      const key = event.hitBreakpoints?.find(id => stops.has(id));
      if (!key) throw Error("Unexpected pause");
      const stop = stops.get(key);
      const frame = event.callFrames[0];
      if (frame.functionName !== "$ееААT") throw Error("Wrong frame at " + stop.line);
      const evaluate = async (expression: string, throwOnSideEffect = true) => {
        const result = await session.send("Debugger.evaluateOnCallFrame", {
          callFrameId: frame.callFrameId, expression, returnByValue: true, throwOnSideEffect, timeout: 60000,
        });
        if (result.exceptionDetails) throw Error("Unreadable values at " + stop.line + ": " +
          JSON.stringify(result.exceptionDetails).slice(0, 300));
        return result.result.value;
      };
      const count = await evaluate("Math.random.count()", false);
      if (firstCount === undefined) firstCount = count;
      const draws = await evaluate(`Math.random.recent(${count - firstCount})`, false);
      // A global behind a getter with side effects cannot be read: it is
      // left out of every sample and listed in the capture.
      if (!readable) {
        readable = [];
        const pending = [[...globals.keys()]];
        while (pending.length) {
          const slots = pending.pop();
          const result = await session.send("Debugger.evaluateOnCallFrame", {
            callFrameId: frame.callFrameId, returnByValue: true, throwOnSideEffect: true,
            expression: `([${slots.map(slot => globals[slot]).join(",")}], 0)`,
          });
          if (!result.exceptionDetails) readable.push(...slots);
          else if (slots.length === 1) unreadable.push(plan.globals[slots[0]]);
          else pending.push(slots.slice(0, slots.length >> 1), slots.slice(slots.length >> 1));
        }
        readable.sort((left, right) => left - right);
      }
      const values = await evaluate(
        `(${sampleValues.toString()})([],[${readable.map(slot => globals[slot]).join(",")}],[${keys.join(",")}].filter(key => typeof key === "string" || typeof key === "number"),false)`);
      // LoadMap's local stop address, which its catch reports.
      const stopAddress = await evaluate("$Мe0ТIp");
      const sample = { line: stop.line, exit: stop.exit, draws, values, stopAddress };
      if (stop.exit) {
        Object.assign(sample, {
          text: await evaluate("root.$НМcрТр"),
          elements: await evaluate("(" + readElements.toString() + ")()", false),
        });
      }
      samples.push(sample);
      if (process.env.PB2_LOAD_MAP_VERBOSE) console.error("sampled", stop.line, values.objects.length, draws.length);
    } catch (error) {
      if (process.env.PB2_LOAD_MAP_VERBOSE) console.error(error);
      failure ??= error;
    } finally {
      await session.send("Debugger.resume");
    }
  }
  session.on("Debugger.paused", paused);
  return {
    async finish() {
      session.off("Debugger.paused", paused);
      for (const breakpointId of stops.keys()) await session.send("Debugger.removeBreakpoint", { breakpointId });
      if (failure) throw failure;
      if (!samples.some(sample => sample.exit)) throw Error("LoadMap did not return");
      await writeFile(output + "/load-map.bin.gz",
        gzipSync(serialize({ globals: readable.map(slot => plan.globals[slot]), unreadable, properties: plan.properties, computed: plan.computed, samples })),
        { flag: "wx" });
    },
  };
}
