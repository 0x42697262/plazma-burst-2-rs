/**
 * The original joined to a local private lobby server.
 *
 * Usage: node tools/oracle/lobby.ts <new output directory> [step …]
 *
 * `PB2_LOBBY_COMMAND` is the command that starts the lobby server (its
 * own checkout, run as it is: `node <checkout>/src/server/index.ts`); this
 * tool adds `--config` and `--data` pointing into the output directory,
 * where it writes the server's settings (port 2053 on 127.0.0.1, the
 * password `PB2_LOBBY_PASSWORD`, no map downloads) and the server keeps
 * its certificate. Chrome reaches it under the game's own lobby host
 * (`vvvv.plazmaburst2.com`, mapped to 127.0.0.1 by a host rule), so the
 * game's files and addresses stay as served. The game's login parameters
 * (`loaderInfo.parameters` `l` and `p`, which the site fills from its
 * cookies, flash.js:10–13) are given the nickname and password once the
 * start screens are past, as a player's page gets them.
 *
 * Each step is a click `x,y` (then 400 ms), `tap:x,y` (a click alone), `name` (types the campaign nickname),
 * `drag:x1,y1,x2,y2` (drag the left button), `login` (gives the login parameters), `text:<text>` (types text into the
 * focused field), `selectall` (Ctrl+A), `wait:<ms>` (advances virtual time) or `shot:<name>`
 * (a screenshot into the output directory). Every websocket frame the
 * page sends and receives is written to `frames.jsonl`, with the number
 * of ticks recorded when it was seen.
 *
 * `PB2_LOBBY_TICKS=<count>`: after the steps, the level of the match is
 * waited for at its first dispatch and `count` ticks are recorded
 * (`entry.pb2trace`), each sampled whole with `PB2_SCOPE=whole` and
 * `PB2_SAMPLE_RANGE`, as `whole.ts` samples an authored map, with the keys
 * of the scene `PB2_LOBBY_SCENE` (input.ts `held`, `entry` by default:
 * none).
 *
 * `PB2_LOBBY_SECOND="<step> …"`: before the steps, a second client (its
 * own browser context, nickname `PB2_LOBBY_SECOND_NICKNAME`, `Second` by
 * default) starts at the first page's virtual time and plays these steps;
 * from then on every grant of virtual time to the first page is given to
 * the second too, right after it (sample.ts `afterAdvance`), so both
 * clocks and the server's stay equal. Its websocket frames go to
 * `frames-second.jsonl`. Only the first page is sampled. The second
 * client plays first, so it can create the match the first joins and
 * whose first dispatch the first then records.
 *
 * `PB2_LOBBY_THIRD="<step> …"`: after the second client's steps and
 * before the first's, a third client (nickname `Third`) plays these
 * steps, and gets every grant of virtual time after the second; with
 * `PB2_LOBBY_THIRD_CLICK="<tick>:<x>,<y>"` it moves its pointer there at
 * that recorded tick, presses the left button four ticks later and lets
 * it go the tick after (the match browser's spectate button of a row
 * makes it join as a spectator while the first page is recorded). Its
 * websocket frames go to `frames-third.jsonl`.
 *
 * When the command starts `node`, the server runs on the page's clock
 * (lobby-clock.ts): it is given `--import lobby-clock-preload.ts` and an
 * IPC channel, set to the page's `Date.now()` before the page loads and
 * after each grant of virtual time. `PB2_LOBBY_CLOCK=wall` leaves it on
 * the wall clock, as target/mp-whole3 ran.
 */
import { spawn } from "node:child_process";
import { mkdir, writeFile, appendFile, readdir, rm, symlink } from "node:fs/promises";
import { once } from "node:events";
import { dirname, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { launch, serve } from "#oracle/browser";
import { observe, advance, afterAdvance, readState } from "#oracle/sample";
import { checkNames } from "#oracle/names";
import { captureWindows } from "#oracle/windows";
import { record } from "#oracle/trace";
import { build } from "#oracle/source";
import { place, placeOf } from "#mapping/places";

const output = process.argv[2];
if (!output) throw Error("Supply new output directory");
const steps = process.argv.slice(3);
const command = process.env.PB2_LOBBY_COMMAND;
if (!command) throw Error("Set PB2_LOBBY_COMMAND");
const password = process.env.PB2_LOBBY_PASSWORD ?? "oracle-pass";
const nickname = process.env.PB2_LOBBY_NICKNAME ?? "Observer";
/** The steps of a second client, which joins after the first's steps (space-separated). */
const secondSteps = (process.env.PB2_LOBBY_SECOND ?? "").split(" ").filter(Boolean);
const secondNickname = process.env.PB2_LOBBY_SECOND_NICKNAME ?? "Second";
/** The steps of a third client, after the second's (space-separated). */
const thirdSteps = (process.env.PB2_LOBBY_THIRD ?? "").split(" ").filter(Boolean);
/** `PB2_LOBBY_THIRD_CLICK="<tick>:<x>,<y>"`: the click the third client makes while ticks are recorded. */
const thirdClick = (() => {
  const found = /^(\d+):(\d+),(\d+)$/.exec(process.env.PB2_LOBBY_THIRD_CLICK ?? "");
  return found ? { tick: Number(found[1]), x: Number(found[2]), y: Number(found[3]) } : null;
})();
/** The ticks between the third client's pointer move and its press. */
const thirdPressAfter = 4;
/**
 * Whether another client than the first is being granted virtual time:
 * its grant runs the grant hooks again, where no other client takes one.
 */
let clientGranting = false;
/**
 * `PB2_LOBBY_DUEL="b40,a100"`: the ticks at which the second (`b`) or the
 * first (`a`) client fires at the other, each aiming at the other's body
 * on every grant while ticks are recorded.
 */
const duel = (process.env.PB2_LOBBY_DUEL ?? "").split(",").filter(Boolean)
  .map((shot) => ({ client: shot[0], tick: Number(shot.slice(1)) }));
/**
 * Whether the first page logs its input events and sounds' ends
 * (`page-inputs.jsonl`): in a duel where it fires, or with
 * `PB2_LOBBY_LOG=1`.
 */
const logsInputs = duel.some((shot) => shot.client === "a") || process.env.PB2_LOBBY_LOG === "1";
/** `PB2_LOBBY_SECOND_CHAT="<tick>:<text>"`: the chat line the second client sends while ticks are recorded. */
const secondChat = (() => {
  const found = /^(\d+):(.+)$/.exec(process.env.PB2_LOBBY_SECOND_CHAT ?? "");
  return found ? { tick: Number(found[1]), text: found[2] as string } : null;
})();
/**
 * `PB2_LOBBY_FAIL="<path>,…"`: the first page's request of a game file
 * whose path ends with a `<path>` fails, as a lost connection fails it,
 * and nothing else is served for it: a sound failed so never gets its data
 * (`library_sounds[name].data` stays `null`, the game has no retry), and
 * its `play` gives no channel whenever the game plays it. A held request
 * cannot stand in for a late one: the recorded ticks advance virtual time
 * only while no fetch is pending (sample.ts `advance`).
 */
const failedPaths = (process.env.PB2_LOBBY_FAIL ?? "").split(",").filter(Boolean);
/** The requests `PB2_LOBBY_FAIL` failed, for `failed.json`. */
const failedRequests: string[] = [];
/**
 * `PB2_LOBBY_DELAY="<path>:<tick>,…"`: the first page's request of a game
 * file whose path ends with `<path>` is held without answering until
 * `ticksRecorded >= tick`, while virtual time advances without pausing for
 * pending fetches (`advanceDuringFetches`), so the sound stays without data
 * until after that tick and then arrives and decodes mid-match.
 */
const delayedPaths = (process.env.PB2_LOBBY_DELAY ?? "")
  .split(",")
  .filter(Boolean)
  .map((entry) => {
    const colon = entry.lastIndexOf(":");
    if (colon <= 0) throw Error("Invalid PB2_LOBBY_DELAY entry: " + entry);
    const releaseTick = Number(entry.slice(colon + 1));
    if (!Number.isInteger(releaseTick) || releaseTick < 0)
      throw Error("Invalid PB2_LOBBY_DELAY tick: " + entry);
    return { path: entry.slice(0, colon), releaseTick };
  });
/** The held requests waiting to be released at their target tick. */
const heldRequests: Array<{ path: string; releaseTick: number; released: boolean; release: () => void }> = [];
/** The requests `PB2_LOBBY_DELAY` held, with their requested and released ticks, for `delayed.json`. */
const delayedRequests: Array<{ path: string; requestedAtTick: number; releasedAtTick?: number }> = [];
/** The ticks a duel's press lasts. */
const duelPress = 4;
const pressed = new Set<string>();
const released = new Set<string>();
/** The tick at which each client of a duel takes its rocket launcher. */
const duelSwitch = 5;

/**
 * The input events the first page of a duel got, for `page-inputs.jsonl`:
 * each as the page's own log took it ([`installInputLog`]), with the
 * page's dispatch count when the events arrived
 * (`Math.random.dispatches()`); the page handles them before its next
 * dispatch.
 */
const firstInputs: Record<string, unknown>[] = [];
/** Whether the first page's input log is installed: it is drained after every grant from then on. */
let inputLogged = false;
/**
 * The first line of each page timer's function the replays run between
 * ticks, by the name of its call: the level's badge (`setTimeout` of
 * 2000 ms at the level's start, frame2.js:10597–10607).
 */
const pageTimerPlaces: [string, number][] = [["award_level_badge", place("page_timer.award_level_badge")]];
/** The key of the first page's input log on its window: a symbol, which no game code enumerates. */
const INPUT_LOG = "pb2.oracle.inputs";
/** The key of the first page's peer-packet log on its window. */
const PEER_LOG = "pb2.oracle.peers";
const peerPlaces = {
  receive: Number(String(placeOf("connection.peer_receive")).split(":")[1]),
  send: Number(String(placeOf("connection.peer_send")).split(":")[1]),
};
/** The WebRTC peer packets logged on the first page, for `peer-frames.jsonl`. */
const peerFrames: Record<string, unknown>[] = [];

/**
 * Wraps `AudioBufferSourceNode.prototype` before the page starts any
 * sound (including menu music started before `gaming`), so every sound
 * whose `ended` event fires while `window[Symbol.for(key)]` holds the
 * input log writes its `library_sounds` name, how many `ended` listeners
 * the page's code holds on it then, whether the page stopped it, and
 * the page's dispatch count. The wrapped methods call the native ones
 * with the same arguments.
 */
const installAudioLog = (key: string) => {
  const sources = new WeakMap<AudioBufferSourceNode, { listeners: Set<unknown>; stopped: boolean }>();
  const sourceOf = (node: AudioBufferSourceNode) => {
    let found = sources.get(node);
    if (!found) {
      found = { listeners: new Set(), stopped: false };
      sources.set(node, found);
    }
    return found;
  };
  const soundName = (buffer: AudioBuffer | null) => {
    if (typeof library_sounds === "undefined") return null;
    for (const [name, sound] of Object.entries(library_sounds as Record<string, { data?: unknown }>))
      if (buffer !== null && sound?.data === buffer) return name;
    return null;
  };
  const bufferSource = AudioBufferSourceNode.prototype as unknown as Record<string, unknown>;
  const nativeStart = AudioBufferSourceNode.prototype.start;
  const nativeStop = AudioScheduledSourceNode.prototype.stop;
  const nativeAdd = EventTarget.prototype.addEventListener;
  const nativeRemove = EventTarget.prototype.removeEventListener;
  Object.defineProperty(bufferSource, "start", {
    configurable: true, writable: true,
    value: function (this: AudioBufferSourceNode, ...args: number[]) {
      const source = sourceOf(this);
      nativeAdd.call(this, "ended", () => {
        const log = (window as unknown as Record<symbol, Record<string, unknown>[] | undefined>)[Symbol.for(key)];
        if (!log) return;
        log.push({ type: "ended", sound: soundName(this.buffer), listeners: source.listeners.size,
          stopped: source.stopped, counter: Math.random.dispatches() });
      });
      return nativeStart.apply(this, args as [number?, number?, number?]);
    },
  });
  Object.defineProperty(bufferSource, "stop", {
    configurable: true, writable: true,
    value: function (this: AudioBufferSourceNode, ...args: number[]) {
      sourceOf(this).stopped = true;
      return nativeStop.apply(this, args as [number?]);
    },
  });
  Object.defineProperty(bufferSource, "addEventListener", {
    configurable: true, writable: true,
    value: function (this: AudioBufferSourceNode, type: string, listener: unknown, ...rest: unknown[]) {
      if (type === "ended") sourceOf(this).listeners.add(listener);
      return nativeAdd.call(this, type, listener as EventListener, ...(rest as []));
    },
  });
  Object.defineProperty(bufferSource, "removeEventListener", {
    configurable: true, writable: true,
    value: function (this: AudioBufferSourceNode, type: string, listener: unknown, ...rest: unknown[]) {
      if (type === "ended") sourceOf(this).listeners.delete(listener);
      return nativeRemove.call(this, type, listener as EventListener, ...(rest as []));
    },
  });
};

/**
 * Logs every key, button and pointer event the window gets, in the
 * capture phase before the game's own handlers (the page's `onkeydown`,
 * `onmousedown`, the body's `pointermove`), as the page receives it: the
 * key, `pageX` and `pageY`, the window's inner size, whether the log
 * panel (`log_panel`, `$сcТAс`) shows, and whether the stage's mouse down
 * and up listeners hold the game's handlers (`mouse_down` `$1ТoОH`,
 * `m_release` `$МAсAT`). The game replaces the global `addEventListener`
 * with the stage's (flash.js:3571), so the window's own is called.
 * The listener only reads.
 */
const installInputLog = (key: string) => {
  const log: Record<string, unknown>[] = [];
  Object.defineProperty(window, Symbol.for(key), { value: log });
  const listened = (type: string, handler: string) => {
    const listeners = stage.listeners?.[MouseEvent[type]];
    return Array.isArray(listeners) && listeners.includes(globalThis[handler]);
  };
  for (const type of ["keydown", "keyup", "mousedown", "mouseup", "pointermove"])
    EventTarget.prototype.addEventListener.call(window, type, (event: KeyboardEvent & PointerEvent) => {
      const panel = globalThis.$сcТAс;
      log.push({
        type, counter: Math.random.dispatches(), keyCode: event.keyCode ?? null, key: event.key ?? null, ctrlKey: event.ctrlKey ?? null,
        pageX: event.pageX ?? null, pageY: event.pageY ?? null,
        innerWidth: window.innerWidth, innerHeight: window.innerHeight,
        logPanel: panel ? Boolean(panel.visible) : null,
        mouseDown: listened("MOUSE_DOWN", "$1ТoОH"), mouseUp: listened("MOUSE_UP", "$МAсAT"),
      });
    }, true);
};

/** The entries the first page's input log took since the last read. */
const drainInputLog = (key: string) =>
  (window as unknown as Record<symbol, Record<string, unknown>[]>)[Symbol.for(key)].splice(0);

/** The weapon slot that holds a client's rocket launcher, or `null`. */
const rocketSlot = () => {
  if (typeof $0Ме1А === "undefined") return null;
  const me = $0Ме1А[$НAlНc];
  if (!me) return null;
  for (let slot = 0; slot <= 9; slot++) {
    const gun = $ОpMрс[me[$ОT1Iр + slot]];
    if (gun && gun.model === "gun_rl") return slot;
  }
  return null;
};

/** What a client holds and where the players are, for `duel.jsonl`. */
const duelView = () => {
  if (typeof $0Ме1А === "undefined") return null;
  const me = $0Ме1А[$НAlНc];
  const gun = me && $ОpMрс[me[$МАТОе]];
  return {
    myid: $НAlНc, label: globalThis.currentLabel,
    players: $0Ме1А.filter((player) => player && player.$HМ0М1).map((player) => [player[$eТоM], player[$рHОМ], player[$МIIро], player.io]),
    held: me ? me[$МАТОе] : null, gun: gun ? [gun.model, gun.ready] : null,
    game: [game.x, game.y, $оМMОО],
  };
};

/**
 * The page position of the other player's body in a client's page: the
 * other of the slots 0 and 1 (the two clients), its place 30 above its position
 * through the game's scale and layer (`mouseX` is that stage position,
 * main.js:1309–1310, inverted), or `null`.
 */
const aimAtOther = () => {
  if (typeof $0Ме1А === "undefined" || globalThis.currentLabel !== "gaming") return null;
  const other = $0Ме1А[$НAlНc === 0 ? 1 : 0];
  if (!other || !other.io) return null;
  const stageX = other[$eТоM] * $оМMОО + game.x;
  const stageY = (other[$рHОМ] - 30) * $оМMОО + game.y;
  const factor = game_canvas.width / 800 * $pHсOТc;
  return { x: stageX * factor + $TpplАТ, y: stageY * factor + $HlсMАТ };
};
/** The game's lobby host (net's lobby address starts, flash.js) and port. */
const lobbyHost = "vvvv.plazmaburst2.com";
const lobbyPort = 2053;
await checkNames();
await mkdir(output);
const serverDirectory = resolve(output, "server");
await mkdir(serverDirectory);
await writeFile(
  serverDirectory + "/server.json",
  JSON.stringify({
    name: "oracle lobby",
    port: lobbyPort,
    bind: "127.0.0.1",
    password,
    max_players: 8,
    download_maps: false,
    random_maps: [],
    cheat_reports: "log",
    welcome: "",
  }),
);
const [program, ...commandArgs] = command.split(" ");
/**
 * `PB2_LOBBY_MAPS=<folder>`: the server plays the maps of that folder
 * (`<id>.xml`) instead of its checkout's own. The server reads its maps
 * from `data/maps` of the folder its code lives in, with no option, so
 * it runs from `<output>/root`: a link to each entry of its checkout but
 * `data`, which is a new folder holding only `maps`, a link to each map
 * given (no credentials or other local data); node keeps the links'
 * paths (`--preserve-symlinks`), so the code finds that folder.
 */
const mapsFolder = process.env.PB2_LOBBY_MAPS;
let programArgs = commandArgs;
if (mapsFolder) {
  const script = commandArgs.find((arg) => arg.endsWith(".ts") || arg.endsWith(".js"));
  if (!script) throw Error("PB2_LOBBY_MAPS needs the server's script in PB2_LOBBY_COMMAND");
  const checkout = resolve(dirname(script), "../..");
  const root = resolve(output, "root");
  await mkdir(resolve(root, "data", "maps"), { recursive: true });
  for (const entry of await readdir(checkout)) {
    if (entry === "data") continue;
    await symlink(resolve(checkout, entry), resolve(root, entry));
  }
  for (const map of await readdir(resolve(mapsFolder))) {
    if (map.endsWith(".xml")) await symlink(resolve(mapsFolder, map), resolve(root, "data", "maps", map));
  }
  programArgs = ["--preserve-symlinks", "--preserve-symlinks-main",
    ...commandArgs.map((arg) => arg === script ? resolve(root, relative(checkout, resolve(script))) : arg)];
}
const onPageClock = process.env.PB2_LOBBY_CLOCK !== "wall" && /(^|\/)node$/.test(program);
const preload = fileURLToPath(new URL("lobby-clock-preload.ts", import.meta.url));
const clockArgs = onPageClock ? ["--import", preload] : [];
const lobby = spawn(program, [...clockArgs, ...programArgs, "--config", serverDirectory + "/server.json", "--data", serverDirectory], {
  stdio: ["pipe", "pipe", "pipe", ...(onPageClock ? ["ipc" as const] : [])],
});
/** Moves the server's clock to `now` and waits until its due timers ran. */
const setServerClock = async (now: number) => {
  if (!onPageClock) return;
  const answered = new Promise<void>((done) => {
    const listen = (message: { ack?: number }) => {
      if (message?.ack !== now) return;
      lobby.off("message", listen);
      done();
    };
    lobby.on("message", listen);
  });
  lobby.send({ now });
  await answered;
};
const serverLog: string[] = [];
lobby.stderr.on("data", (chunk) => serverLog.push(String(chunk)));
await new Promise<void>((ready, failed) => {
  const timer = setTimeout(() => failed(Error("The lobby server did not start: " + serverLog.join(""))), 30000);
  lobby.stdout.on("data", (chunk) => {
    serverLog.push(String(chunk));
    if (serverLog.join("").includes('Type "help"')) {
      clearTimeout(timer);
      ready();
    }
  });
  lobby.once("exit", (code) => failed(Error("The lobby server ended " + code + ": " + serverLog.join(""))));
});
let browser: Awaited<ReturnType<typeof launch>> | undefined;
const { server, origin } = await serve();
const frames = output + "/frames.jsonl";
const tickCount = Number(process.env.PB2_LOBBY_TICKS ?? 0);
let ticksRecorded = 0;
let complete = false;
let serverFrozen = false;
try {
  browser = await launch(true, undefined, false, [
    "--host-resolver-rules=MAP " + lobbyHost + " 127.0.0.1",
  ]);
  const context = await browser.newContext({
    ignoreHTTPSErrors: true,
    viewport: { width: 800, height: 600 },
    serviceWorkers: "block",
  });
  const blocked: string[] = [];
  await context.route("**/*", async (route) => {
    const url = new URL(route.request().url());
    if (url.origin === origin && failedPaths.some((path) => url.pathname.endsWith(path))) {
      failedRequests.push(url.pathname);
      return route.abort("connectionfailed");
    }
    const delayed = url.origin === origin
      ? delayedPaths.find((entry) => url.pathname.endsWith(entry.path))
      : undefined;
    if (delayed) {
      const recordEntry: { path: string; requestedAtTick: number; releasedAtTick?: number } = {
        path: url.pathname,
        requestedAtTick: ticksRecorded,
      };
      delayedRequests.push(recordEntry);
      await new Promise<void>((resolveRelease) => {
        heldRequests.push({
          path: url.pathname,
          releaseTick: delayed.releaseTick,
          released: false,
          release: () => {
            recordEntry.releasedAtTick = ticksRecorded;
            resolveRelease();
          },
        });
      });
      try {
        return await route.continue();
      } catch {
        return;
      }
    }
    if (url.origin === origin || url.hostname === lobbyHost) return route.continue();
    blocked.push(url.origin + url.pathname);
    await route.abort();
  });
  const page = await context.newPage();
  const session = await context.newCDPSession(page);
  afterAdvance.push(async () => {
    if (!serverFrozen) await setServerClock(await page.evaluate(() => Date.now()));
  });
  await observe(page);
  await session.send("Network.enable");
  await session.send("Debugger.enable");
  const note = async (direction: string, payload: string) => {
    await appendFile(frames, JSON.stringify({ direction, payload, ticks: ticksRecorded }) + "\n");
  };
  session.on("Network.webSocketFrameReceived", (event) => void note("received", event.response.payloadData));
  session.on("Network.webSocketFrameSent", (event) => void note("sent", event.response.payloadData));
  const drainPeerLog = async () => {
    const taken = await page.evaluate((key: string) => {
      const symbol = Symbol.for(key);
      const list = (window as unknown as Record<symbol, Record<string, unknown>[]>)[symbol];
      return list ? list.splice(0, list.length) : [];
    }, PEER_LOG);
    for (const entry of taken) peerFrames.push({ ...entry, ticks: ticksRecorded });
  };
  await page.addInitScript((key: string) => {
    Object.defineProperty(window, Symbol.for(key), { value: [] });
  }, PEER_LOG);
  if (logsInputs) {
    await page.addInitScript(installAudioLog, INPUT_LOG);
  }
  await session.send("Debugger.setBreakpointByUrl", {
    urlRegex: "/scripts/connection[.]js",
    lineNumber: peerPlaces.receive - 1,
    columnNumber: 0,
    condition: `(window[Symbol.for(${JSON.stringify(PEER_LOG)})].push({ direction: "received", connection: $ММ.connections.indexOf(this), packet: data.toString() }), false)`,
  });
  await session.send("Debugger.setBreakpointByUrl", {
    urlRegex: "/scripts/connection[.]js",
    lineNumber: peerPlaces.send - 1,
    columnNumber: 0,
    condition: `(window[Symbol.for(${JSON.stringify(PEER_LOG)})].push({ direction: "sent", connection: $ММ.connections.indexOf(this), packet: $HТM1O }), false)`,
  });
  const delay = (budget: number) => advance(session, budget, "advance", true);
  await session.send("Emulation.setVirtualTimePolicy", { policy: "pause", initialVirtualTime: 1800000000 });
  await setServerClock(1800000000 * 1000);
  await page.goto(origin, { timeout: 30000, waitUntil: "commit" });
  await delay(5000);
  for (let attempt = 0; attempt < 100; attempt++) {
    if (await page.evaluate(() => globalThis.currentLabel === "name_prompt")) break;
    await delay(250);
  }
  await delay(1000);
  /** Plays `clientSteps` on a client's page and session, as `name`. */
  const play = async (client: typeof page, clientSession: typeof session, name: string, clientSteps: string[]) => {
    // An input event waits for a frame: virtual time moves on while it is sent.
    const mouse = async (params: { type: "mouseMoved" | "mousePressed" | "mouseReleased"; x: number; y: number; button?: "left"; clickCount?: number }) => {
      const sent = clientSession.send("Input.dispatchMouseEvent", params);
      await delay(1);
      await sent;
    };
    for (const step of clientSteps) {
      const isTap = step.startsWith("tap:");
      const [horizontal, vertical] = step.replace("tap:", "").split(",").map(Number);
      if (step === "name") await clientSession.send("Input.insertText", { text: name });
      else if (step === "login")
        await client.evaluate(
          ({ login, secret }) => {
            globalThis.loaderInfo.parameters.l = login;
            globalThis.loaderInfo.parameters.p = secret;
          },
          { login: name, secret: password },
        );
      else if (step.startsWith("text:")) await clientSession.send("Input.insertText", { text: step.slice(5) });
      else if (step === "selectall") {
        const sent = client.keyboard.press("Control+a");
        await delay(1);
        await sent;
      }
      else if (step === "freeze") serverFrozen = true;
      else if (step === "unfreeze") serverFrozen = false;
      else if (step === "logs_on") {
        await client.evaluate(() => {
          (globalThis as unknown as Record<string, unknown>).TRACK_MP_LOGS = 1;
        });
      } else if (step === "wait_gaming") {
        for (let attempt = 0; attempt < 200; attempt++) {
          const cur = await client.evaluate(() => String(globalThis.currentLabel ?? ""));
          if (cur === "gaming") break;
          await delay(100);
        }
        await delay(500);
      } else if (step.startsWith("keydown:") || step.startsWith("keyup:")) {
        const isDown = step.startsWith("keydown:");
        const name = step.slice(isDown ? 8 : 6);
        const special: Record<string, { key: string; code: string; windowsVirtualKeyCode: number }> = {
          Tab: { key: "Tab", code: "Tab", windowsVirtualKeyCode: 9 },
          Alt: { key: "Alt", code: "AltLeft", windowsVirtualKeyCode: 18 },
          Control: { key: "Control", code: "ControlLeft", windowsVirtualKeyCode: 17 },
          Escape: { key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 },
          Enter: { key: "Enter", code: "Enter", windowsVirtualKeyCode: 13 },
        };
        const fields = special[name] ?? { key: name.toLowerCase(), code: "Key" + name.toUpperCase(), windowsVirtualKeyCode: name.toUpperCase().charCodeAt(0) };
        const sent = clientSession.send("Input.dispatchKeyEvent", { type: isDown ? "keyDown" : "keyUp", ...fields });
        await delay(1);
        await sent;
        await delay(17);
      } else if (step.startsWith("dump:")) {
        const tag = step.slice(5);
        const info = await client.evaluate(() => {
          const g = globalThis as unknown as Record<string, unknown>;
          const gameClip = g.game as { x?: number; y?: number; scaleX?: number } | undefined;
          const lag = g["$1Mpео"] as { visible?: boolean; val?: { text?: string } } | undefined;
          const score = g["$lITeI"] as {
            visible?: boolean;
            f1?: { text?: string }; f2?: { text?: string }; f3?: { text?: string };
            f4?: { text?: string }; f5?: { text?: string }; f6?: { text?: string }; f7?: { text?: string };
          } | undefined;
          const hero = (g["$сМоо0"] as Array<{ y?: number; alpha?: number; currentFrame?: number; f1?: { text?: string }; f2?: { text?: string }; f3?: { text?: string }; f4?: { text?: string }; f5?: { text?: string } }> | undefined) ?? [];
          const logs = g["$сcТAс"] as {
            visible?: boolean;
            $o1OоMО?: { text?: string };
            $НIAHHo?: { children?: Array<{ text?: string; textColor?: string; y?: number }> };
          } | undefined;
          return {
            now: Date.now(),
            label: g.currentLabel,
            game: gameClip ? { x: gameClip.x, y: gameClip.y, scale: gameClip.scaleX } : null,
            lag: lag ? { visible: Boolean(lag.visible), text: lag.val?.text ?? "" } : null,
            scoreboard: score ? {
              visible: Boolean(score.visible),
              footer: [score.f1?.text, score.f2?.text, score.f3?.text, score.f4?.text, score.f5?.text, score.f6?.text, score.f7?.text],
              rows: hero.map((row) => ({
                y: row.y, alpha: row.alpha, frame: row.currentFrame,
                cols: [row.f1?.text, row.f2?.text, row.f3?.text, row.f4?.text, row.f5?.text],
              })),
            } : null,
            logs: logs ? {
              visible: Boolean(logs.visible),
              title: logs.$o1OоMО?.text ?? "",
              lines: (logs.$НIAHHo?.children ?? []).map((child) => ({
                text: child.text ?? "", color: child.textColor ?? "", y: child.y ?? 0,
              })),
            } : null,
          };
        });
        await writeFile(output + "/" + tag + ".json", JSON.stringify(info, null, 2) + "\n");
      } else if (step.startsWith("wait:")) {
        const total = Number(step.slice(5));
        for (let spent = 0; spent < total; spent += 250) await delay(Math.min(250, total - spent));
      } else if (step.startsWith("drag:")) {
        const [x1, y1, x2, y2] = step.slice(5).split(",").map(Number);
        await mouse({ type: "mouseMoved", x: x1, y: y1 });
        await delay(50);
        await mouse({ type: "mousePressed", button: "left", clickCount: 1, x: x1, y: y1 });
        await delay(50);
        await mouse({ type: "mouseMoved", x: x2, y: y2 });
        await delay(100);
        await mouse({ type: "mouseReleased", button: "left", clickCount: 1, x: x2, y: y2 });
        for (let frame = 0; frame < 4; frame++) await delay(100);
      } else if (step.startsWith("shot:")) {
        const frame = await clientSession.send("HeadlessExperimental.beginFrame", { screenshot: { format: "png" } });
        if (frame.screenshotData)
          await writeFile(output + "/" + step.slice(5) + ".png", Buffer.from(frame.screenshotData, "base64"));
        await appendFile(output + "/labels.txt", step.slice(5) + " " + (await client.evaluate(() => globalThis.currentLabel)) + "\n");
      } else if (Number.isFinite(horizontal) && Number.isFinite(vertical)) {
        const position = { x: horizontal, y: vertical };
        await mouse({ type: "mouseMoved", ...position });
        await delay(130);
        await mouse({ type: "mousePressed", button: "left", clickCount: 1, ...position });
        await delay(17);
        await mouse({ type: "mouseReleased", button: "left", clickCount: 1, ...position });
        if (!isTap) for (let frame = 0; frame < 4; frame++) await delay(100);
      } else throw Error("Unknown step " + step);
    }
  };
  if (secondSteps.length > 0) {
    const second = await browser.newContext({
      ignoreHTTPSErrors: true,
      viewport: { width: 800, height: 600 },
      serviceWorkers: "block",
    });
    await second.route("**/*", async (route) => {
      const url = new URL(route.request().url());
      if (url.origin === origin || url.hostname === lobbyHost) return route.continue();
      blocked.push(url.origin + url.pathname);
      await route.abort();
    });
    const secondPage = await second.newPage();
    const secondSession = await second.newCDPSession(secondPage);
    await secondSession.send("Network.enable");
    const secondNote = async (direction: string, payload: string) => {
      await appendFile(output + "/frames-second.jsonl", JSON.stringify({ direction, payload, ticks: ticksRecorded }) + "\n");
    };
    secondSession.on("Network.webSocketFrameReceived", (event) => void secondNote("received", event.response.payloadData));
    secondSession.on("Network.webSocketFrameSent", (event) => void secondNote("sent", event.response.payloadData));
    const now = await page.evaluate(() => Date.now());
    await secondSession.send("Emulation.setVirtualTimePolicy", { policy: "pause", initialVirtualTime: now / 1000 });
    /** The input events sent to the first page, awaited after its next grant. */
    let firstPending: Promise<unknown>[] = [];
    afterAdvance.push(async (budget, policy, controlFrames) => {
      if (clientGranting) return;
      clientGranting = true;
      try {
        await Promise.all(firstPending);
        firstPending = [];
        if (inputLogged) {
          const taken = await page.evaluate(drainInputLog, INPUT_LOG);
          for (const input of taken) firstInputs.push(input);
        }
        const secondEvents = duel ? await duelEvents(page, secondPage, firstPending) : [];
        secondEvents.push(...secondChatEvents());
        await advance(secondSession, budget, policy, controlFrames);
        await Promise.all(secondEvents);
      } finally {
        clientGranting = false;
      }
    });
    /**
     * `PB2_LOBBY_SECOND_CHAT=<tick>:<text>`: at that recorded tick the
     * second client presses Enter (which opens the chat), two ticks later
     * presses the key of each character of the text (the game's key handler
     * types into its chat) and two ticks after that presses Enter again,
     * which sends it; the events run in the grant that follows.
     */
    const secondChatEvents = () => {
      if (secondChat === null || ticksRecorded === 0) return [];
      const enter = { windowsVirtualKeyCode: 13, code: "Enter", key: "Enter" };
      const press = () => [
        secondSession.send("Input.dispatchKeyEvent", { type: "keyDown", ...enter }),
        secondSession.send("Input.dispatchKeyEvent", { type: "keyUp", ...enter }),
      ];
      if (ticksRecorded === secondChat.tick || ticksRecorded === secondChat.tick + 4) return press();
      if (ticksRecorded !== secondChat.tick + 2) return [];
      const typed: Promise<unknown>[] = [];
      for (const character of secondChat.text) {
        const code = character === "-" ? 189 : character.toUpperCase().charCodeAt(0);
        const key = { windowsVirtualKeyCode: code, key: character, text: character };
        typed.push(secondSession.send("Input.dispatchKeyEvent", { type: "keyDown", ...key }));
        typed.push(secondSession.send("Input.dispatchKeyEvent", { type: "keyUp", ...key }));
      }
      return typed;
    };
    /**
     * While ticks are recorded, each client aims at the other's body, and
     * presses the left button for `duelPress` ticks at each tick of the
     * duel that names it (`b40` the second, `a100` the first). The first
     * page's events go out now and run in its next grant; the second's
     * run in the grant that follows.
     */
    const duelEvents = async (firstPage: typeof page, otherPage: typeof page, pending: Promise<unknown>[]) => {
      const sent: Promise<unknown>[] = [];
      if (ticksRecorded === 0) return sent;
      for (const [client, clientSession, mark] of [[firstPage, session, "a"], [otherPage, secondSession, "b"]] as const) {
        // A client with no shot gets no input: the first page's input
        // handlers run between its ticks, which its replays do not run.
        if (!duel.some((shot) => shot.client === mark)) continue;
        const target = await client.evaluate(aimAtOther);
        if (duel.some((shot) => shot.client === mark && shot.tick === ticksRecorded))
          await appendFile(output + "/duel.jsonl", JSON.stringify({ tick: ticksRecorded, client: mark, target,
            seen: await client.evaluate(duelView) }) + "\n");
        if (!target) continue;
        const events: Promise<unknown>[] = [];
        if (ticksRecorded === duelSwitch || ticksRecorded === duelSwitch + 1) {
          const slot = await client.evaluate(rocketSlot);
          if (slot !== null) {
            const key = { windowsVirtualKeyCode: 48 + slot, code: "Digit" + slot, key: String(slot) };
            const type = ticksRecorded === duelSwitch ? "keyDown" : "keyUp";
            events.push(clientSession.send("Input.dispatchKeyEvent", { type, ...key }));
          }
        }
        events.push(clientSession.send("Input.dispatchMouseEvent", { type: "mouseMoved", ...target }));
        for (const shot of duel) {
          if (shot.client !== mark) continue;
          if (ticksRecorded === shot.tick && !pressed.has(mark + shot.tick))
            events.push(clientSession.send("Input.dispatchMouseEvent", { type: "mousePressed", button: "left", clickCount: 1, ...target }));
          if (ticksRecorded === shot.tick) pressed.add(mark + shot.tick);
          if (ticksRecorded === shot.tick + duelPress && !released.has(mark + shot.tick))
            events.push(clientSession.send("Input.dispatchMouseEvent", { type: "mouseReleased", button: "left", clickCount: 1, ...target }));
          if (ticksRecorded === shot.tick + duelPress) released.add(mark + shot.tick);
        }
        if (mark === "a") pending.push(...events);
        else sent.push(...events);
      }
      return sent;
    };
    await secondPage.goto(origin, { timeout: 30000, waitUntil: "commit" });
    await delay(5000);
    for (let attempt = 0; attempt < 100; attempt++) {
      if (await secondPage.evaluate(() => globalThis.currentLabel === "name_prompt")) break;
      await delay(250);
    }
    await delay(1000);
    await play(secondPage, secondSession, secondNickname, secondSteps);
  }
  if (thirdSteps.length > 0) {
    const third = await browser.newContext({
      ignoreHTTPSErrors: true,
      viewport: { width: 800, height: 600 },
      serviceWorkers: "block",
    });
    await third.route("**/*", async (route) => {
      const url = new URL(route.request().url());
      if (url.origin === origin || url.hostname === lobbyHost) return route.continue();
      blocked.push(url.origin + url.pathname);
      await route.abort();
    });
    const thirdPage = await third.newPage();
    const thirdSession = await third.newCDPSession(thirdPage);
    await thirdSession.send("Network.enable");
    const thirdNote = async (direction: string, payload: string) => {
      await appendFile(output + "/frames-third.jsonl", JSON.stringify({ direction, payload, ticks: ticksRecorded }) + "\n");
    };
    thirdSession.on("Network.webSocketFrameReceived", (event) => void thirdNote("received", event.response.payloadData));
    thirdSession.on("Network.webSocketFrameSent", (event) => void thirdNote("sent", event.response.payloadData));
    const now = await page.evaluate(() => Date.now());
    await thirdSession.send("Emulation.setVirtualTimePolicy", { policy: "pause", initialVirtualTime: now / 1000 });
    /** The third client's pointer events of the click at this recorded tick. */
    const thirdClickEvents = () => {
      if (thirdClick === null || ticksRecorded === 0) return [];
      const position = { x: thirdClick.x, y: thirdClick.y };
      if (ticksRecorded === thirdClick.tick)
        return [thirdSession.send("Input.dispatchMouseEvent", { type: "mouseMoved", ...position })];
      if (ticksRecorded === thirdClick.tick + thirdPressAfter)
        return [thirdSession.send("Input.dispatchMouseEvent", { type: "mousePressed", button: "left", clickCount: 1, ...position })];
      if (ticksRecorded === thirdClick.tick + thirdPressAfter + 1)
        return [thirdSession.send("Input.dispatchMouseEvent", { type: "mouseReleased", button: "left", clickCount: 1, ...position })];
      return [];
    };
    afterAdvance.push(async (budget, policy, controlFrames) => {
      if (clientGranting) return;
      clientGranting = true;
      try {
        const events = thirdClickEvents();
        await advance(thirdSession, budget, policy, controlFrames);
        await Promise.all(events);
      } finally {
        clientGranting = false;
      }
    });
    await thirdPage.goto(origin, { timeout: 30000, waitUntil: "commit" });
    await delay(5000);
    for (let attempt = 0; attempt < 100; attempt++) {
      if (await thirdPage.evaluate(() => globalThis.currentLabel === "name_prompt")) break;
      await delay(250);
    }
    await delay(1000);
    await play(thirdPage, thirdSession, "Third", thirdSteps);
  }
  await play(page, session, nickname, steps);
  if (tickCount > 0) {
    const ready = () => {
      if (globalThis.currentLabel !== "gaming" || !Math.random.dispatches()) return false;
      if (typeof $ММ !== "undefined" && $ММ[$OpНpp]?.p2p) {
        const hosted = $ММ.$HТIeН;
        if (!hosted || !hosted.$сc1оc || !hosted.$сc1оc.connected || !hosted.$НAрМА) return false;
      }
      return true;
    };
    for (let attempt = 0; attempt < 2000 && !(await page.evaluate(ready)); attempt++) await delay(17);
    if (!(await page.evaluate(ready))) throw Error("The match did not start");
    if (logsInputs) {
      await page.evaluate(installInputLog, INPUT_LOG);
      inputLogged = true;
      // The page's timers the replays run between ticks: a breakpoint
      // whose condition logs the run (`type: "timer"`, the call, the
      // dispatch count) and never pauses.
      for (const [call, line] of pageTimerPlaces) {
        const entry = `{ type: "timer", call: ${JSON.stringify(call)}, counter: Math.random.dispatches() }`;
        await session.send("Debugger.setBreakpointByUrl", {
          urlRegex: "/scripts/frame2[.]js", lineNumber: line - 1, columnNumber: 0,
          condition: `(window[Symbol.for(${JSON.stringify(INPUT_LOG)})].push(${entry}), false)`,
        });
      }
    }
    const first = await readState(page);
    await drainPeerLog();
    const snapshots = await captureWindows(session, output);
    const counted = {
      beforeTick: async (index: number) => {
        await drainPeerLog();
        await snapshots.beforeTick(index);
      },
      afterTick: async () => {
        await drainPeerLog();
        ticksRecorded++;
        for (const held of heldRequests) {
          if (!held.released && ticksRecorded >= held.releaseTick) {
            held.released = true;
            held.release();
          }
        }
      },
    };
    const isHosted = await page.evaluate(() => Boolean(typeof $ММ !== "undefined" && $ММ[$OpНpp]?.p2p));
    const trace = await record(page, session, tickCount, first.rate, first.lite, process.env.PB2_LOBBY_SCENE ?? "entry",
      { name: "lobby", hash: "", campaign: true, advanceDuringFetches: delayedPaths.length > 0, allowLaterStart: isHosted }, undefined, counted);
    await drainPeerLog();
    await snapshots.finish();
    if (inputLogged) {
      const taken = await page.evaluate(drainInputLog, INPUT_LOG);
      for (const input of taken) firstInputs.push(input);
    }
    await writeFile(output + "/entry.pb2trace", JSON.stringify(trace) + "\n", { flag: "wx" });
    if (logsInputs)
      await writeFile(output + "/page-inputs.jsonl", firstInputs.map((input) => JSON.stringify(input) + "\n").join(""), { flag: "wx" });
  }
  await drainPeerLog();
  if (peerFrames.length > 0)
    await writeFile(output + "/peer-frames.jsonl", peerFrames.map((entry) => JSON.stringify(entry) + "\n").join(""), { flag: "wx" });
  await writeFile(output + "/blocked.json", JSON.stringify(blocked, null, 1));
  if (failedPaths.length > 0) await writeFile(output + "/failed.json", JSON.stringify(failedRequests, null, 1));
  if (delayedPaths.length > 0) await writeFile(output + "/delayed.json", JSON.stringify(delayedRequests, null, 1));
  complete = true;
} catch (error) {
  console.error(error);
  process.exitCode = 1;
} finally {
  for (const held of heldRequests) {
    if (!held.released) {
      held.released = true;
      held.release();
    }
  }
  await browser?.close();
  server.close();
  if (lobby.connected) lobby.disconnect();
  if (lobby.exitCode === null && lobby.signalCode === null) {
    const ended = once(lobby, "exit");
    lobby.kill("SIGINT");
    await ended;
  }
  // The server's root of links goes once it ended: the capture's readers
  // walk the output folder. `rm` removes the links, not what they name.
  if (mapsFolder) await rm(resolve(output, "root"), { recursive: true, force: true });
  await writeFile(output + "/server.log", serverLog.join(""));
  await writeFile(output + "/manifest.json", JSON.stringify({ build, steps, complete, clock: onPageClock ? "page" : "wall", page_timers: pageTimerPlaces.map(([call]) => call) }, null, 2));
}
