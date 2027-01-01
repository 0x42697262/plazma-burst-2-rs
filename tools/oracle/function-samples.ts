import { sampleValues } from "#oracle/sample-values";
import type { CDPSession } from "playwright-core";
import { physicsScope, scopeName } from "#oracle/physics-scope";
import { writeFile } from "node:fs/promises";
import { serialize } from "node:v8";
import { gzipSync } from "node:zlib";
import { place, placeOf } from "#mapping/places";
import { foreignBreakpoints } from "#oracle/boundary";

const capacity = 200;
/**
 * Keys whose samples also record the Math.random count and, at the exit,
 * the draws since the entry (recordDraws): bullet_logic (frame2.js:28390),
 * the trigger runner (actions.js:47) and the frame (38276), whose tick in
 * a match also holds the draws of the network's handlers and the timers'
 * listener before it.
 */
const drawRecorded = new Set<number | string>([place("bullet_logic"), placeOf("exec_trigger"), place("on_enter_frame")]);

/**
 * `PB2_SIDE_EFFECT_CHECK=0` reads a sample without debug-evaluate's side
 * effect check, which makes one whole frame of a campaign level take 20 s
 * instead of 2. sampleValues reads data descriptors and calls only the two
 * getters it names, whose closures return a kept value; the game's proxies
 * (libs/tools.js:3–39, 4548–4551 of frame2.js) trap only get, with
 * Reflect.get. input-script.ts compares every tick of a run sampled this
 * way with an unsampled run of the same input, so a sample that changed
 * the game would show there.
 */
const sideEffectCheck = process.env.PB2_SIDE_EFFECT_CHECK !== "0";

/** Keep the first invocation and a deterministic reservoir over subsequent calls. */
export function sampleSlot(ordinal: number) {
  if (ordinal <= capacity) return ordinal - 1;
  let hash = Math.imul(ordinal, 0x9e3779b1);
  hash = Math.imul(hash ^ (hash >>> 16), 0x85ebca6b);
  const slot = 1 + ((hash >>> 0) % (ordinal - 1));
  if (slot < capacity) return slot;
}

async function readReturn(session: CDPSession, remote, plan) {
  if (remote.objectId) {
    const result = await session.send("Runtime.callFunctionOn", {
      objectId: remote.objectId,
      functionDeclaration: `function() { return (${sampleValues.toString()})([this],[],${JSON.stringify(plan.properties)},false,${JSON.stringify(plan.displaySkipped)},${plan.limit}); }`,
      returnByValue: true, throwOnSideEffect: true,
    });
    if (result.exceptionDetails) throw Error("Unreadable return at " + plan.line);
    return result.result.value;
  }
  let value = remote.value;
  if (remote.unserializableValue !== undefined)
    value = Number(remote.unserializableValue);
  return sampleValues([value], [], []);
}

/**
 * Globals the page defines as accessors on globalThis (flash.js:3564–3565),
 * whose getters a side-effect-free evaluation refuses to call: read the
 * data they return instead. `currentFrameLabel` returns
 * `stage.frame_to_label[stage.currentFrame]` (flash.js:952–967) once the
 * label table is built; an unbuilt table, which the getter would build,
 * fails the sample.
 */
const frameLabel = `(() => {
    const own = key => Object.getOwnPropertyDescriptor(stage, key);
    const labels = own("frame_to_label")?.value;
    const frame = own("currentFrame");
    if (!labels || !frame || !("value" in frame)) throw Error("Unreadable currentFrameLabel");
    return labels[frame.value];
  })()`;
/**
 * The page's network state that the connections' per-frame work
 * (connection.js:877–1240, libs/flash.js:387–420) and the handlers of the
 * messages it receives read and write, as one JSON text under readable
 * keys, numbers as the hex of their bits (`null` before the multiplayer
 * class exists): every connection of `$ММ.connections` with its queues of
 * reliable messages (`{uid, data, time}`), the ids of its reply callbacks
 * (`$pА1АН`, functions, recorded by id only), its acknowledgement and
 * ping state and its socket's `connected`; which of them the lobby
 * (`$eA0рc`), the main server (`$ceTOI`) and a player-hosted match
 * (`$HТIeН`) connection are; the class statics the outgoing sync and the
 * handlers keep; and the page loop's time from which a frame runs the
 * connections (`$сoОMTp`, main.js:72, 84–87); `performance.now()`, which
 * virtual time holds still through a task as it holds `Date.now()`, so the
 * sent state's clock (libs/flash.js:593) reads it; and whether the two HUD
 * layers the handler of the received state shows (libs/flash.js:1213–1257)
 * exist and are shown (sampling the clips whole closed Chrome); and
 * `network_report_allowed` (`$АlАTl`, frame2.js:17057), which lets the sent
 * state carry the damage report (libs/flash.js) and the report's answer
 * sets again.
 */
const networkSnapshot = `(() => {
    if (typeof $ММ === "undefined") return null;
    const view = new DataView(new ArrayBuffer(8));
    const value = (item, depth = 0) => {
      if (item === undefined) return ["undefined"];
      if (item === null || typeof item === "string" || typeof item === "boolean") return item;
      if (typeof item === "number") { view.setFloat64(0, item); return { bits: view.getBigUint64(0).toString(16).padStart(16, "0") }; }
      if (typeof item === "function") return ["function"];
      if (depth > 4) return ["deep"];
      if (item instanceof Map) return { map: [...item].map(([key, entry]) => [value(key), value(entry, depth + 1)]) };
      if (item instanceof Set) return { set: [...item].map(entry => value(entry, depth + 1)) };
      if (Array.isArray(item)) return { array: [...item.keys()].map(index => index in item ? value(item[index], depth + 1) : ["hole"]) };
      return { object: Object.keys(item).map(key => [key, value(item[key], depth + 1)]) };
    };
    const message = item => item && { uid: value(item.uid), data: value(item.data), time: value(item.time) };
    const connection = item => ({
      serial: value(item.$еОMlM), closed: item.$TlHр1, server_side: item.$с0А0О,
      peer: Boolean(item.$сc1оc), peer_connected: item.$сc1оc ? item.$сc1оc.connected : null, socket: Boolean(item.socket), socket_connected: item.socket ? item.socket.connected : null,
      outgoing: item.$ОOe0A.map(message), unreliable_out: item.$MТTМM, last_sent: value(item.$eеcА1), has_sent: item.$НрeАе,
      last_handled: value(item.$T0ТсТ), must_answer: item.$cIMАТ, acknowledged: value(item.$ТТрсН),
      last_packed: value(item.$IHОHp), resend_after: value(item.$рpo1p),
      received: [...item.$oсpМ1].map(([key, entry]) => [value(key), message(entry)]),
      next_callback: value(item.$lсIсM), callbacks: [...item.$pА1АН.keys()].map(key => value(key)),
      incoming: item.$O1MMр.map(message), unreliable_in: item.$eМОсM,
      ever_received: item.$НAрМА, last_send: value(item.$еpНАТ), send_budget: value(item.$oрMTl),
      budget_time: value(item.$lо10M), ping_samples: item.$cМOАA.map(sample => ({ value: value(sample.value), time: value(sample.time) })),
      ping: value(item.ping), ping_request_after: value(item.$ОcО1p), on_receive: value(item.$оМTIe),
      user: value(item.$ppO0l), match: item.$eоIIH === null ? null : ["match"], slot: value(item.$ОMlТI),
      server_state: item.$HАНeT === null ? null : ["state"], closing: value(item.$llHTА),
    });
    const connections = $ММ.connections;
    const indexOf = item => item === null || item === undefined ? value(item) : connections.indexOf(item);
    return JSON.stringify({
      connections: connections.map(connection),
      lobby: indexOf($ММ.$eA0рc), main: indexOf($ММ.$ceTOI), hosted: indexOf($ММ.$HТIeН),
      server: $ММ.$T0еcр, sent_properties: value($ММ.$IHМTeA), queued_events: value($ММ.$pрlIHM),
      bot_owners_after: value($ММ.$pоeAоI), sync_clock_base: value($ММ.$1МАTMH), sync_paused: value($ММ.$НМMМoT),
      bytes_received: value($ММ.$TоМcc), bytes_sent: value($ММ.$lТеТО), message_log: value($ММ.$НеAAO.length),
      queued_messages: $ММ.$АТcoTl.map(([item, owner]) => [message(item), indexOf(owner)]), connection_due: typeof $сoОMTp === "undefined" ? ["undefined"] : value($сoОMTp),
      performance_now: value(performance.now()),
      hud_layer_chat: globalThis.$cIlMM0 ? globalThis.$cIlMM0.visible : null,
      hud_layer_bars: globalThis.$МН0Hp0 ? globalThis.$МН0Hp0.visible : null,
      network_report_allowed: typeof $АlАTl === "undefined" ? ["undefined"] : $АlАTl,
    });
  })()`;
/**
 * `currentLabel` is a getter of the page too (flash.js:3566), returning
 * `stage.currentLabel`, which returns `currentFrameLabel` (968–970): the
 * same data. The trigger runner reads it first (actions.js:66).
 */
const accessorGlobals: Record<string, string> = {
  currentFrameLabel: frameLabel,
  currentLabel: frameLabel,
  /**
   * The loading of the sound library (libs/audio.js:87–190): whether the
   * sound list has been read (`library_sounds_structure_loaded`) and the
   * sounds of `library_sounds` whose `data` is still `null` (the fetch or
   * the decoding pending, or failed), whose `play` gives no channel
   * (`_play`, 105–112). One JSON text, the names sorted.
   */
  "sounds.library": `(() => {
    if (typeof library_sounds === "undefined") return undefined;
    const pending = Object.keys(library_sounds).filter((name) => !library_sounds[name].data).sort();
    const structure = typeof library_sounds_structure_loaded !== "undefined" && library_sounds_structure_loaded === true;
    return JSON.stringify({ structure_loaded: structure, pending });
  })()`,
  /**
   * The cursor's lines `ch1` to `ch4` (`myCursor.ch1`…) as the page holds
   * them: for each (null where it is missing) its own `visible`, `alpha`,
   * `scaleX` and `scaleY`, each its data value, `["accessor"]` for an
   * accessor or `["absent"]` where the line has no such own property. One
   * JSON text, numbers as the hex of their bits.
   */
  "cursor.lines": `(() => {
    if (typeof myCursor === "undefined" || !myCursor) return undefined;
    const hex = (number) => { if (typeof number !== "number") return number === undefined ? ["undefined"] : number; const view = new DataView(new ArrayBuffer(8)); view.setFloat64(0, number); let text = ""; for (let index = 0; index < 8; index++) text += view.getUint8(index).toString(16).padStart(2, "0"); return { bits: text }; };
    return JSON.stringify(["ch1", "ch2", "ch3", "ch4"].map((name) => {
      const line = myCursor[name];
      if (!line) return null;
      const data = (key) => {
        const descriptor = Object.getOwnPropertyDescriptor(line, key);
        if (!descriptor) return ["absent"];
        if (!("value" in descriptor)) return ["accessor"];
        return typeof descriptor.value === "boolean" ? descriptor.value : hex(descriptor.value);
      };
      return { visible: data("visible"), alpha: data("alpha"), scale_x: data("scaleX"), scale_y: data("scaleY") };
    }));
  })()`,
  /**
   * Statics of the multiplayer class `$ММ`, a lexical binding the sampler
   * cannot reach as a global, that the frame's lag display reads
   * (frame2.js:38358): the match's details and the pending player-hosted
   * connection, recorded under these readable keys.
   */
  "multiplayer.match_details": `(() => { if (typeof $ММ === "undefined") return undefined; return $ММ[$OpНpp]; })()`,
  "multiplayer.pending_connection": `(() => { if (typeof $ММ === "undefined") return undefined; return $ММ.$HТIeН; })()`,
  /**
   * The ping of the lobby's connection `$ММ.$eA0рc`, which the answer of
   * the respawn queue reads (frame2.js:42294–42302); `null` with no
   * connection.
   */
  "multiplayer.lobby_connection.ping": `(() => { if (typeof $ММ === "undefined") return undefined; const connection = $ММ.$eA0рc; return connection === null || connection === undefined ? connection : connection.ping; })()`,
  "multiplayer.network": networkSnapshot,
  /**
   * The match's details whole, as one JSON text in the network
   * snapshot's encoding (numbers as the hex of their bits, objects as
   * their own keys in order): the partial updates the server sends write
   * any path of them (libs/flash.js:3292–3299, 7229–7296), such as
   * `coop_state`, which the listed keys leave out.
   */
  "multiplayer.match_details.whole": `(() => {
    if (typeof $ММ === "undefined") return undefined;
    const details = $ММ[$OpНpp];
    if (details === null || details === undefined) return details;
    const view = new DataView(new ArrayBuffer(8));
    const value = (item, depth = 0) => {
      if (item === undefined) return ["undefined"];
      if (item === null || typeof item === "string" || typeof item === "boolean") return item;
      if (typeof item === "number") { view.setFloat64(0, item); return { bits: view.getBigUint64(0).toString(16).padStart(16, "0") }; }
      if (typeof item === "function") return ["function"];
      if (depth > 4) return ["deep"];
      if (Array.isArray(item)) return { array: [...item.keys()].map(index => index in item ? value(item[index], depth + 1) : ["hole"]) };
      return { object: Object.keys(item).map(key => [key, value(item[key], depth + 1)]) };
    };
    return JSON.stringify(value(details));
  })()`,
};

/**
 * Globals read with the closure variables of a function the page keeps:
 * `hud.coop_timer`, the co-op timer of a multiplayer HUD
 * (`globalThis.coop_timer`, `$1c0oоо`) and the two locals of
 * `HUD.update_coop_timer` (screens/GameScene.js:923–1040), the seconds it
 * last showed (`$1ТpоM`) and the co-op state it last saw (`$рAоAlp`),
 * which no expression reaches: the debugger reads them from the
 * function's scopes (`Runtime.getProperties`, `[[Scopes]]`). One JSON
 * text, numbers as the hex of their bits: whether the clip exists and has
 * a parent, its `visible`, its text field's text and colour, and the two
 * locals.
 */
const closureGlobals: Record<string, { owner: string; names: string[]; serialize?: Record<string, string>; build: (values: string) => string }> = {
  "hud.coop_timer": {
    owner: "HUD.$plО0H1",
    names: ["$1ТpоM", "$рAоAlp"],
    build: (values) => `(() => {
      const clip = globalThis.$1c0oоо;
      const field = clip ? clip.children[0] : null;
      const locals = ${values};
      return JSON.stringify({
        exists: Boolean(clip), parent: Boolean(clip && clip.parent), visible: clip ? clip.visible : null,
        text: field ? field.text : null, color: field ? field.textColor : null,
        seconds: locals["$1ТpоM"], state: locals["$рAоAlp"],
      });
    })()`,
  },
  // `hud.team_buttons`: the locals of the multiplayer HUD's block
  // (screens/GameScene.js:3–16, 1040–1043) that `HUD.make_coop_timer`
  // (`HUD.$ТНООH`) closes over: the widest team caption it measured
  // (`$ee0оMе`), whether the team buttons were last shown (`$оOlOlT`)
  // and the buttons (`$0р0pТо`, a Map by team), each as its team, its
  // caption's text, colour and measured width (`$Il0MТp`'s graphics bounds times
  // its scale, as 1219–1220 reads it), its score's text (`$OelMcН`) and
  // its frame, its visibility and whether it left the display list.
  "hud.team_buttons": {
    owner: "HUD.$ТНООH",
    names: ["$ee0оMе", "$0р0pТо", "$оOlOlT"],
    serialize: {
      "$0р0pТо": `function () {
        const hex = (number) => { const view = new DataView(new ArrayBuffer(8)); view.setFloat64(0, number); let text = ""; for (let index = 0; index < 8; index++) text += view.getUint8(index).toString(16).padStart(2, "0"); return { bits: text }; };
        const buttons = [];
        for (const [team, button] of this) {
          const caption = button.$Il0MТp;
          const bounds = caption.graphics ? caption.graphics.bounds : null;
          buttons.push({
            team: hex(Number(team)),
            caption: caption.text,
            color: caption.textColor,
            width: bounds ? hex((bounds.x2 - bounds.x1) * caption.scaleX) : null,
            score: String(button.$OelMcН.text),
            frame: hex(button.currentFrame),
            visible: button._visible,
            removed: Boolean(button.isRemoved),
          });
        }
        return buttons;
      }`,
    },
    build: (values) => `(() => {
      const locals = ${values};
      return JSON.stringify({ widest: locals["$ee0оMе"], buttons: locals["$0р0pТо"] ?? null, shown: locals["$оOlOlT"] ?? ["undefined"] });
    })()`,
  },
};

/**
 * Globals read from the closure of a method each character holds:
 * `characters.voice_stop_time`, the local `$оlо1е` of each character's
 * `stop_voice` (`$Нc0eМ`, frame2.js:8152–8199), the `Date.now()` of the
 * bot's last sent state. One JSON text: a list by character, the value
 * (a number as the hex of its bits), or null where the character or its
 * method is missing.
 */
const characterClosureGlobals: Record<string, { list: string; method: string; name: string }> = {
  "characters.voice_stop_time": { list: "$0Ме1А", method: "$Нc0eМ", name: "$оlо1е" },
};

/** The closure variable `name` of `list[i][method]` for each element of `list`. */
async function characterClosureValues(session: CDPSession, callFrameId: string, closure: { list: string; method: string; name: string }) {
  const length = await session.send("Debugger.evaluateOnCallFrame", {
    callFrameId, expression: `(typeof ${closure.list} === "undefined" ? 0 : ${closure.list}.length)`, throwOnSideEffect: true, returnByValue: true,
  });
  const count = Number(length.result.value) || 0;
  const values: unknown[] = [];
  for (let index = 0; index < count; index++) {
    const owner = `(${closure.list}[${index}] ? ${closure.list}[${index}].${closure.method} : undefined)`;
    const found = await closureValues(session, callFrameId, owner, [closure.name]);
    values.push(closure.name in found ? found[closure.name] : null);
  }
  return JSON.stringify(values);
}

/**
 * The game's own timer lists `timeouts` (`$I1МTl`, frame2.js:42142) and
 * `pause_timeouts` (`$TIcOрТ`), whose closures `f` a sample records as
 * `["function"]`: `timeouts.calls` names each entry's function by the
 * place where it is written (its `[[FunctionLocation]]`) and records the
 * closure variables of a run of the respawn point search, the locals of
 * the respawn queue's answer (frame2.js:42270–42320) each run reads and
 * writes: the request's `load_count` (`$1MАТAО`), the answer's
 * `Date.now()` (`$ееeМp`), the deadline (`$с0сoМe`), the level's width in
 * cells (`$IA0eТе`), the points kept (`$TeTTOo`, each with its fields
 * named by the weight the score gives them, frame2.js:42557–42565: 32
 * `$OОHО1p`, 16 `$HeoH1Т`, 8 `$ОTeМIс`, 4 `$eOОMАо`, 4 `$НM0eMp`, 2
 * `$HTOМо0`, 1 `$ОlАoIН`, 0.25 `$Оp1Мce`), the hashes drawn (`$сAHMlc`, a Set) and the three counters
 * (`$1eHeMO`, `$сНpАO0`, `$АHAHIН`). One JSON text: per list, per entry,
 * `{ kind, file, line, locals }`, numbers as the hex of their bits.
 */
const timerKinds: Record<string, string> = {
  ["frame2.js:" + place("timeout.grenade_refill")]: "grenade_refill",
  ["frame2.js:" + place("timeout.ranked_kill")]: "ranked_kill",
  ["frame2.js:" + place("timeout.respawn_search_first")]: "respawn_search",
  ["frame2.js:" + place("timeout.respawn_search_again")]: "respawn_search",
  ["frame2.js:" + place("timeout.spawn_guns_later_1")]: "spawn_guns_later",
  ["frame2.js:" + place("timeout.spawn_guns_later_2")]: "spawn_guns_later",
  ["frame2.js:" + place("timeout.spawn_guns_later_3")]: "spawn_guns_later",
  ["frame2.js:" + place("timeout.spawn_guns_later_4")]: "spawn_guns_later",
};
const searchLocals = ["$1MАТAО", "$ееeМp", "$с0сoМe", "$IA0eТе", "$TeTTOo", "$сAHMlc", "$1eHeMO", "$сНpАO0", "$АHAHIН"];
const searchSerializers: Record<string, string> = {
  "$TeTTOo": `function () {
    const hex = (number) => { if (number === undefined) return ["undefined"]; const view = new DataView(new ArrayBuffer(8)); view.setFloat64(0, number); let text = ""; for (let index = 0; index < 8; index++) text += view.getUint8(index).toString(16).padStart(2, "0"); return { bits: text }; };
    return this.map((point) => ({
      x: hex(point[$eТоM]), y: hex(point[$рHОМ]), score: hex(point.$АlМ0еМ), time: hex(point.time), hash: hex(point.hash),
      blocked_above: hex(point.$OОHО1p), unsupported: hex(point.$HeoH1Т), near_water: hex(point.$ОTeМIс),
      near_harmful_water: hex(point.$eOОMАо), near_pusher: hex(point.$НM0eMp), projectile_exposure: hex(point.$HTOМо0),
      enemy_exposure: hex(point.$ОlАoIН), near_recent: hex(point.$Оp1Мce),
      keys: Object.keys(point),
    }));
  }`,
  "$сAHMlc": `function () {
    const hex = (number) => { const view = new DataView(new ArrayBuffer(8)); view.setFloat64(0, number); let text = ""; for (let index = 0; index < 8; index++) text += view.getUint8(index).toString(16).padStart(2, "0"); return { bits: text }; };
    return [...this].map(hex);
  }`,
};
const searchNames: Record<string, string> = {
  "$1MАТAО": "load_count", "$ееeМp": "started", "$с0сoМe": "deadline", "$IA0eТе": "columns", "$TeTTOo": "kept",
  "$сAHMlc": "hashes", "$1eHeMO": "scored", "$сНpАO0": "rescored", "$АHAHIН": "dropped",
};

/** The `timeouts.calls` text of the paused frame; `scripts` maps a script id to its file name. */
async function timerCalls(session: CDPSession, callFrameId: string, scripts: Map<string, string>) {
  const lists: unknown[] = [];
  for (const list of ["$I1МTl", "$TIcOрТ"]) {
    const length = await session.send("Debugger.evaluateOnCallFrame", {
      callFrameId, expression: `(typeof ${list} === "undefined" || !Array.isArray(${list}) ? -1 : ${list}.length)`, throwOnSideEffect: true, returnByValue: true,
    });
    const count = Number(length.result.value);
    if (count < 0) { lists.push(null); continue; }
    const entries: unknown[] = [];
    for (let index = 0; index < count; index++) {
      const owner = `(${list}[${index}] ? ${list}[${index}].f : undefined)`;
      const group = "timer-calls";
      let file: string | null = null;
      let line: number | null = null;
      try {
        const fn = await session.send("Debugger.evaluateOnCallFrame", { callFrameId, expression: owner, throwOnSideEffect: true, objectGroup: group });
        if (fn.result.objectId) {
          const own = await session.send("Runtime.getProperties", { objectId: fn.result.objectId, ownProperties: true });
          const location = own.internalProperties?.find((property) => property.name === "[[FunctionLocation]]")?.value?.value;
          if (location) {
            file = scripts.get(location.scriptId) ?? null;
            line = location.lineNumber + 1;
          }
        }
      } finally {
        await session.send("Runtime.releaseObjectGroup", { objectGroup: group });
      }
      const kind = timerKinds[file + ":" + line] ?? null;
      let locals: Record<string, unknown> | null = null;
      if (kind === "respawn_search") {
        const found = await closureValues(session, callFrameId, owner, searchLocals, searchSerializers);
        locals = Object.fromEntries(Object.entries(found).map(([name, value]) => [searchNames[name], value]));
      }
      entries.push({ kind, file, line, locals });
    }
    lists.push(entries);
  }
  return JSON.stringify(lists);
}

/** A closure variable as the snapshots encode it: a number as the hex of its bits. */
function encodeRemote(remote: { type: string; value?: unknown; unserializableValue?: string }) {
  if (remote.type === "undefined") return ["undefined"];
  if (remote.type !== "number") return remote.value ?? null;
  const number = remote.unserializableValue === undefined ? Number(remote.value) : Number(remote.unserializableValue);
  const buffer = Buffer.alloc(8);
  buffer.writeDoubleBE(remote.unserializableValue === "-0" ? -0 : number);
  return { bits: buffer.toString("hex") };
}

/** The closure variables `names` of the function `owner` evaluates to, by name; missing ones are left out. */
async function closureValues(session: CDPSession, callFrameId: string, owner: string, names: string[], serialize: Record<string, string> = {}) {
  const group = "closure-globals";
  const found: Record<string, unknown> = {};
  try {
    const fn = await session.send("Debugger.evaluateOnCallFrame", {
      callFrameId, expression: owner, throwOnSideEffect: true, objectGroup: group,
    });
    if (fn.exceptionDetails || !fn.result.objectId) return found;
    const own = await session.send("Runtime.getProperties", { objectId: fn.result.objectId, ownProperties: false });
    const scopes = own.internalProperties?.find((property) => property.name === "[[Scopes]]")?.value?.objectId;
    if (!scopes) return found;
    const list = await session.send("Runtime.getProperties", { objectId: scopes, ownProperties: true });
    for (const scope of list.result) {
      if (!scope.value?.objectId) continue;
      const variables = await session.send("Runtime.getProperties", { objectId: scope.value.objectId, ownProperties: true });
      for (const variable of variables.result)
        if (names.includes(variable.name) && !(variable.name in found) && variable.value) {
          const serializer = serialize[variable.name];
          if (serializer && variable.value.objectId) {
            const result = await session.send("Runtime.callFunctionOn", {
              objectId: variable.value.objectId, functionDeclaration: serializer, returnByValue: true,
            });
            found[variable.name] = result.exceptionDetails ? null : result.result.value;
          } else found[variable.name] = encodeRemote(variable.value);
        }
    }
  } finally {
    await session.send("Runtime.releaseObjectGroup", { objectGroup: group });
  }
  return found;
}

/**
 * A computed key named by a variable that no statement has assigned yet,
 * such as the loop counter `$еТМ0O` of actions.js:4896, an implicit global:
 * reading it throws. Such a key reads as undefined and is left out.
 */
function guardedKey(key: string) {
  if (key.startsWith("\"")) return key;
  return `(typeof ${key} === "undefined" ? undefined : ${key})`;
}

/**
 * Every own key of the object a global names, spread into a sample's key
 * list: the keys of the level's variables come from the map, not the code.
 */
function ownKeys(name: string) {
  return `...(typeof ${name} === "object" && ${name} !== null ? Object.keys(${name}) : [])`;
}

/** The URL pattern of a game script for a breakpoint. */
function scriptPattern(file: string) {
  return "/scripts/" + file.replace(".", "[.]");
}

/**
 * `tickOf`: read the tick of a pause from the paused page instead of the
 * one `tick(index)` set, and sample only pauses whose tick it returns (a
 * replay from page load, replay-load.ts, numbers its ticks in the page);
 * a pause it returns null for resumes unrecorded.
 */
export type WatchOptions = { tickOf?: (callFrameId: string) => Promise<number | null> };

/** Keep return breakpoints active and pair recursive invocations by stack depth. */
export async function watchFunctions(session: CDPSession, output: string, options: WatchOptions = {}) {
  const active = new Map();
  const pending = new Map();
  const samples = new Map();
  let failure;
  let tick = 0;
  // The player scope also reads data a clip inherits and a clip's visible
  // field (sample-values.ts); the physics scope keeps its own properties.
  // The whole frame runs PlayerLogic, so it reads them too.
  // The trigger runner's samples load into the same whole-frame state.
  const inherited = ["player", "whole", "trigger"].includes(scopeName());
  // A block may start where another ends: one breakpoint serves both.
  const located = new Map<string, string>();
  /** The file name of each script a breakpoint was set in, by script id (`timeouts.calls`). */
  const scriptFiles = new Map<string, string>();
  async function stopAt(line: number, column: number, plan, entry: boolean) {
    const where = plan.file + ":" + line + ":" + column;
    let breakpointId = located.get(where);
    if (!breakpointId) {
      const point = await session.send("Debugger.setBreakpointByUrl", {
        urlRegex: scriptPattern(plan.file), lineNumber: line - 1, columnNumber: column,
      });
      if (point.locations.length !== 1) throw Error("Missing breakpoint at " + where);
      // V8 moves a breakpoint to the next location it can break at.
      if (point.locations[0].lineNumber !== line - 1) throw Error("Moved breakpoint at " + where);
      scriptFiles.set(point.locations[0].scriptId, plan.file);
      breakpointId = point.breakpointId;
      located.set(where, breakpointId);
      active.set(breakpointId, []);
    }
    active.get(breakpointId).push({ plan, entry });
  }
  for (const plan of physicsScope()) {
    // play_sound_full reads the display timeline through a getter. At this
    // sound boundary record arguments and the return without invoking it.
    if (plan.line === place("play_sound_full")) {
      plan.globals = [];
      plan.computed = [];
      plan.properties = [];
    }
    // A block of a function ends at the first statement that can follow it.
    if (plan.block) {
      await stopAt(plan.entry.line, plan.entry.column, plan, true);
      for (const exit of plan.exits) await stopAt(exit.line, exit.column, plan, false);
      continue;
    }
    const point = await session.send("Debugger.setBreakpointByUrl", {
      urlRegex: scriptPattern(plan.file),
      lineNumber: plan.entry.line - 1,
      columnNumber: plan.entry.column,
    });
    if (point.locations.length !== 1) throw Error("Missing entry " + plan.key);
    active.set(point.breakpointId, [{ plan, entry: true }]);
    const start = point.locations[0];
    scriptFiles.set(start.scriptId, plan.file);
    const { locations } = await session.send("Debugger.getPossibleBreakpoints", {
      start, end: { scriptId: start.scriptId, lineNumber: plan.end },
      restrictToFunction: true,
    });
    const lines = new Set([plan.last, ...plan.returns].map(site => site.line - 1));
    let exits = 0;
    // V8 lists at most 1000 locations, which ends the search of a long
    // function early: the trigger runner (actions.js:47–6504) has its two
    // returns at 6499 and 6503, past that end, and its closing brace holds
    // no return location. Outside frame2.js, whose captures keep the
    // search above, the return locations of each return line are read
    // one line at a time.
    if (plan.file !== "frame2.js" && locations.length >= 1000) {
      locations.length = 0;
      for (const line of lines) {
        const found = await session.send("Debugger.getPossibleBreakpoints", {
          start: { scriptId: start.scriptId, lineNumber: line, columnNumber: 0 },
          end: { scriptId: start.scriptId, lineNumber: line + 1, columnNumber: 0 },
        });
        locations.push(...found.locations.filter(location => location.type === "return"));
      }
      lines.clear();
    }
    for (const location of locations) {
      if (location.type !== "return" && !lines.delete(location.lineNumber)) continue;
      if (location.lineNumber === start.lineNumber &&
          location.columnNumber === start.columnNumber) continue;
      const stop = await session.send("Debugger.setBreakpoint", { location });
      active.set(stop.breakpointId, [{ plan, entry: false }]);
      exits++;
    }
    // Long functions can list no return location; the closing brace holds it.
    if (exits === 0) {
      const stop = await session.send("Debugger.setBreakpoint", {
        location: { scriptId: start.scriptId, lineNumber: plan.end - 1, columnNumber: 0 },
      });
      if (stop.actualLocation.lineNumber !== plan.end - 1) throw Error("Missing exit " + plan.line);
      active.set(stop.breakpointId, [{ plan, entry: false }]);
    }
  }
  function discardPending(depth: number | string) {
    const unfinished = pending.get(depth);
    if (!unfinished) return;
    samples.get(unfinished.plan.key).incomplete++;
    pending.delete(depth);
  }

  async function paused(event) {
    if (event.hitBreakpoints?.length && event.hitBreakpoints.every(id => foreignBreakpoints.has(id))) return;
    try {
      const frame = event.callFrames[0];
      const key = event.hitBreakpoints?.find(id => active.has(id));
      // A `debugger` statement of the game pauses at no breakpoint, such as
      // removeChild's for a child the clip does not hold
      // (game/scripts/flash.js:1105-1112, which a trigger's rebuild of a
      // thrown grenade's plain object reaches, frame2.js:9113). Without a
      // debugger attached it does nothing: resume and record nothing.
      if (!key && event.reason === "other" && !event.hitBreakpoints?.length) return;
      if (!key) throw Error("Unexpected pause");
      if (options.tickOf) {
        const found = await options.tickOf(frame.callFrameId);
        if (found === null) return;
        tick = found;
      }
      // Exits before entries: a block that starts where another ends
      // records the other's exit first at the same pause.
      const stops = [...active.get(key)].sort((left, right) => Number(left.entry) - Number(right.entry));
      for (const { plan, entry } of stops) await record(event, frame, plan, entry);
    } catch (error) {
      failure ??= error;
      await session.send("Debugger.setSkipAllPauses", { skip: true });
    } finally {
      await session.send("Debugger.resume");
    }
  }

  async function record(event, frame, plan, entry: boolean) {
    if (frame.functionName !== plan.name) throw Error("Wrong frame at " + plan.line);
    // A block shares its frame with the function: pair it under its own key.
    const depth = plan.block ? "block " + plan.line : event.callFrames.length;
    // An exit reached without its block's entry belongs to another path.
    if (plan.block && !entry && pending.get(depth)?.plan !== plan) return;
    const finished = plan.block ? !entry : Boolean(frame.returnValue);
    if (entry) {
      if (!samples.has(plan.key))
        samples.set(plan.key, { count: 0, incomplete: 0, globals: plan.globals, pairs: [] });
      const group = samples.get(plan.key);
      const ordinal = ++group.count;
      // A new entry at this depth proves that the former frame has unwound.
      if (plan.block) discardPending(depth);
      else
        for (const previous of pending.keys())
          if (typeof previous === "number" && previous >= depth) discardPending(previous);
      pending.set(depth, { plan, ordinal, slot: sampleSlot(ordinal) });
    }
    const current = pending.get(depth);
    if (current?.plan !== plan) throw Error("Missing entry at " + plan.line);
    if (finished) pending.delete(depth);
    if (current.slot === undefined || (!entry && !finished)) return;
    const keys = [...plan.properties.map(key => JSON.stringify(key)), ...plan.computed.map(guardedKey),
      ...(plan.ownKeysOf ?? []).map(ownKeys)];
    const closures: Record<string, string> = {};
    for (const name of plan.globals) {
      const closure = closureGlobals[name];
      if (closure) closures[name] = closure.build(JSON.stringify(await closureValues(session, frame.callFrameId, closure.owner, closure.names, closure.serialize)));
      const perCharacter = characterClosureGlobals[name];
      if (perCharacter) closures[name] = JSON.stringify(await characterClosureValues(session, frame.callFrameId, perCharacter));
      if (name === "timeouts.calls") closures[name] = JSON.stringify(await timerCalls(session, frame.callFrameId, scriptFiles));
    }
    const globals = plan.globals.map(name => closures[name] ?? accessorGlobals[name] ??
      `(() => { if (typeof ${name} === "undefined") return undefined; return ${name}; })()`);
    const result = await session.send("Debugger.evaluateOnCallFrame", {
      callFrameId: frame.callFrameId, throwOnSideEffect: sideEffectCheck,
      expression: `(${sampleValues.toString()})([...arguments],[${globals.join(",")}],[${keys.join(",")}].filter(key => typeof key === "string" || typeof key === "number"),${inherited},${JSON.stringify(plan.displaySkipped)},${plan.limit})`,
      returnByValue: true, timeout: plan.limit === Infinity ? 3000 : 60000,
    });
    if (result.exceptionDetails) {
      // Name the globals that cannot be read alone, such as a getter that
      // debug-evaluate cannot prove free of side effects.
      const unreadable = [];
      const attempt = async (expression: string, keys: string[]) => {
        const single = await session.send("Debugger.evaluateOnCallFrame", {
          callFrameId: frame.callFrameId, throwOnSideEffect: true,
          expression: `(${sampleValues.toString()})([],[${expression}],[${keys.join(",")}],${inherited},${JSON.stringify(plan.displaySkipped)},${plan.limit})`,
          returnByValue: true, timeout: 60000,
        });
        return !single.exceptionDetails;
      };
      for (const [slot, expression] of globals.entries()) {
        if (await attempt(expression, [])) {
          if (await attempt(expression, keys)) continue;
          const failing = [];
          for (const key of keys) if (!(await attempt(expression, [key]))) failing.push(key);
          unreadable.push(plan.globals[slot] + " " + failing.join(" "));
        } else unreadable.push(plan.globals[slot]);
        if (unreadable.length >= 5) break;
      }
      throw Error("Unreadable values at " + plan.line + ": " +
        (result.exceptionDetails.exception?.description ?? result.exceptionDetails.text).slice(0, 300) +
        "; unreadable globals " + JSON.stringify(unreadable));
    }
    if (drawRecorded.has(plan.key)) await recordDraws(frame, result.result.value, entry ? null : current.input);
    if (entry) current.input = result.result.value;
    if (finished) {
      let returned = sampleValues([undefined], [], []);
      if (!plan.block) returned = await readReturn(session, frame.returnValue, plan);
      const { ordinal, input, slot } = current;
      samples.get(plan.key).pairs[slot] = {
        ordinal, tick, input, output: result.result.value, returned,
        returnLine: frame.location.lineNumber + 1,
      };
    }
  }

  /**
   * The Math.random count at a sample of a line in drawRecorded and, at
   * its exit, the draws since its entry with their sites (sample.ts
   * observe), which no trace tick can attribute to a call: bullet_logic's
   * callees draw at the same sites as the physics before it and the
   * PlayerLogic after it. `null` where the page does not observe draws.
   */
  async function recordDraws(frame, sample, input) {
    const counted = await session.send("Debugger.evaluateOnCallFrame", {
      callFrameId: frame.callFrameId, throwOnSideEffect: true, returnByValue: true, timeout: 3000,
      expression: `typeof Math.random.count === "function" ? Math.random.count() : null`,
    });
    sample.draw_count = counted.exceptionDetails ? null : counted.result.value;
    if (!input) return;
    const taken = typeof input.draw_count === "number" && typeof sample.draw_count === "number"
      ? sample.draw_count - input.draw_count : null;
    if (taken === null) {
      sample.draws = null;
      return;
    }
    const recent = await session.send("Debugger.evaluateOnCallFrame", {
      callFrameId: frame.callFrameId, throwOnSideEffect: true, returnByValue: true, timeout: 3000,
      expression: `(() => { try { return Math.random.recent(${taken}); } catch { return null; } })()`,
    });
    sample.draws = recent.exceptionDetails ? null : recent.result.value;
  }

  session.on("Debugger.paused", paused);
  async function finish() {
    if (failure) throw failure;
    for (const depth of pending.keys()) discardPending(depth);
    // The breakpoints go before the handler: a pause between the two
    // would wait for a handler that is gone.
    for (const breakpointId of active.keys())
      await session.send("Debugger.removeBreakpoint", { breakpointId });
    session.off("Debugger.paused", paused);
    const inputs = new Map();
    const expected = new Map();
    for (const [line, group] of samples) {
      const { count, incomplete, globals } = group;
      const pairs = group.pairs.filter(Boolean);
      if (!pairs.length) throw Error("No complete samples at " + line);
      pairs.sort((left, right) => left.ordinal - right.ordinal);
      inputs.set(line, { count, incomplete, globals, pairs: pairs.map(({ordinal, tick, input}) => ({ordinal, tick, input})) });
      expected.set(line, pairs.map(({ordinal, output, returned, returnLine}) =>
        ({ordinal, output, returned, returnLine})));
    }
    for (const [name, data] of [["inputs", inputs], ["expected", expected]])
      await writeFile(output + "/" + name + ".bin.gz", gzipSync(serialize(data)), { flag: "wx" });
  }
  return { finish, tick(index: number) { tick = index; } };
}
