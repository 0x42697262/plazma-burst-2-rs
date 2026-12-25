import { parse } from "acorn";
import { ancestor, full } from "acorn-walk";
import { readFileSync } from "node:fs";
import { place } from "#mapping/places";

/**
 * The draws of a tick taken by PlayerLogic (frame2.js:33269) and its
 * callees. The game loop `$cHIIH` (frame2.js:38276) calls physics, the
 * door, bullet and other logic, then PlayerLogic (38489), then the flakes,
 * the effects and the guns, so a tick's draws are those before
 * PlayerLogic, PlayerLogic's, and those after it, in that order. A trace
 * records each draw's Math.random site, not its caller. A site belongs to
 * PlayerLogic when its function is reached, through direct references to
 * declared functions, from PlayerLogic only; before or after when reached
 * only from the loop's code before or after the call (or when it lies in
 * the loop itself on that side); shared when reached from both
 * (hurt, effect, make_dying …). PlayerLogic's draws are those after the
 * last draw before it and before the first draw after it. A shared draw
 * between that bound and PlayerLogic's first or last own draw (or any
 * shared draw in a tick without an own draw) has no decidable caller:
 * the tick is ambiguous.
 */
const playerLogicLine = place("player_logic");
const loopLine = place("on_enter_frame");

/**
 * The hunt scan's draw (frame2.js:33902) lies in the local player's
 * controls, `if(i==mp_myid&&!mp_half_bot)` (33845), so only the iteration
 * of slot `mp_myid` takes it. siteKinds checks that no line of
 * PlayerLogic before it draws or reaches a function that draws. When
 * `mp_myid` is 0, that iteration is the first, so nothing PlayerLogic
 * draws precedes it: the tick's draws before it are not PlayerLogic's.
 */
const huntScanLine = place("HUNT_SCAN_CHANCE");

type Kind = "player" | "before" | "after" | "outside" | "shared";

let kinds: ((site: number) => Kind) | undefined;

function siteKinds(): (site: number) => Kind {
  if (kinds) return kinds;
  const program = parse(readFileSync("game/scripts/frame2.js", "utf8"), {
    ecmaVersion: "latest", locations: true, allowReturnOutsideFunction: true,
  });
  const declarations = [];
  ancestor(program, { FunctionDeclaration(node) { declarations.push(node); } });
  const byName = new Map();
  for (const declaration of declarations)
    if (!byName.has(declaration.id.name)) byName.set(declaration.id.name, declaration);
  const referenced = new Map();
  for (const declaration of declarations) {
    const names = new Set<string>();
    full(declaration.body, node => {
      if (node.type === "Identifier" && byName.has(node.name)) names.add(node.name);
    });
    referenced.set(declaration, names);
  }
  function reach(roots: Iterable<string>) {
    const seen = new Set(roots);
    const queue = [...seen];
    while (queue.length) {
      for (const name of referenced.get(byName.get(queue.pop()))) {
        if (!seen.has(name)) {
          seen.add(name);
          queue.push(name);
        }
      }
    }
    return seen;
  }
  const playerLogic = declarations.find(node => node.loc.start.line === playerLogicLine);
  const loop = declarations.find(node => node.loc.start.line === loopLine);
  let call;
  full(loop.body, node => {
    if (node.type === "CallExpression" && node.callee.type === "Identifier" &&
      node.callee.name === playerLogic.id.name) {
      if (call) throw Error("PlayerLogic is called twice in the game loop");
      call = node;
    }
  });
  if (!call) throw Error("PlayerLogic is not called in the game loop");
  const before = new Set<string>();
  const after = new Set<string>();
  full(loop.body, node => {
    if (node.type !== "Identifier" || !byName.has(node.name) || node.name === playerLogic.id.name) return;
    if (node.start < call.start) before.add(node.name);
    else if (node.start >= call.end) after.add(node.name);
  });
  const lines = readFileSync("game/scripts/frame2.js", "utf8").split("\n");
  const draws = node => lines.slice(node.loc.start.line - 1, node.loc.end.line).some(text => text.includes("Math.random"));
  const prefix = new Set<string>();
  full(playerLogic.body, node => {
    if (node.type === "Identifier" && byName.has(node.name) && node.loc.start.line < huntScanLine) prefix.add(node.name);
  });
  const prefixDraws = lines.slice(playerLogicLine - 1, huntScanLine - 1).some(text => text.includes("Math.random")) ||
    [...reach(prefix)].some(name => draws(byName.get(name)));
  if (prefixDraws || !lines[huntScanLine - 1].includes("Math.random"))
    throw Error("PlayerLogic may draw before its hunt scan at " + huntScanLine);
  const fromPlayer = reach([playerLogic.id.name]);
  const fromBefore = reach(before);
  const fromAfter = reach(after);
  const owner = (site: number) => declarations.reduce((best, node) =>
    node.loc.start.line <= site && site <= node.loc.end.line &&
      (!best || node.loc.start.line > best.loc.start.line) ? node : best, undefined);
  const cache = new Map<number, Kind>();
  kinds = (site: number) => {
    if (cache.has(site)) return cache.get(site);
    const declaration = owner(site);
    let kind: Kind;
    if (declaration === loop) {
      kind = site < call.loc.start.line ? "before" : "after";
    } else {
      const name = declaration?.id.name;
      const player = fromPlayer.has(name);
      const early = fromBefore.has(name);
      const late = fromAfter.has(name);
      if (player && !early && !late) kind = "player";
      else if (player) kind = "shared";
      else if (early && !late) kind = "before";
      else if (late && !early) kind = "after";
      else kind = "outside";
    }
    cache.set(site, kind);
    return kind;
  };
  return kinds;
}

/**
 * Per tick of a trace, PlayerLogic's draws, or null when the tick is
 * ambiguous (see above). `localSlot(tick)` is the tick's `mp_myid`, or
 * null: where it is 0 and PlayerLogic's first own draw is the hunt scan,
 * its draws start there (huntScanLine).
 */
export function playerLogicDraws(observation, localSlot: (tick: number) => number | null = () => null): (string[] | null)[] {
  const kind = siteKinds();
  const site = (origin: string) => Number(origin.split(":")[1]);
  return observation.ticks.map((tick, index) => {
    const kinds: Kind[] = tick.expected.origins.map(origin => kind(site(origin)));
    const lastBefore = kinds.lastIndexOf("before");
    const firstAfter = kinds.indexOf("after");
    const first = kinds.indexOf("player");
    const last = kinds.lastIndexOf("player");
    const isOrdered = firstAfter < 0 || lastBefore < firstAfter;
    if (!isOrdered || (first >= 0 && (first < lastBefore || (firstAfter >= 0 && last > firstAfter))))
      throw Error("Draws out of the game loop's order in tick " + index);
    if (first < 0) {
      const window = kinds.slice(lastBefore + 1, firstAfter < 0 ? kinds.length : firstAfter);
      return window.includes("shared") ? null : [];
    }
    if (kinds.slice(first, last + 1).includes("outside"))
      throw Error("A draw outside PlayerLogic within its draws in tick " + index);
    const isFirstScan = site(tick.expected.origins[first]) === huntScanLine && localSlot(index) === 0;
    const start = isFirstScan ? first
      : kinds.slice(0, first).findLastIndex(found => found === "before" || found === "outside") + 1;
    const bound = kinds.findIndex((found, position) => position > last && (found === "after" || found === "outside"));
    const end = bound < 0 ? kinds.length : bound;
    const isAmbiguous = kinds.slice(start, first).includes("shared") ||
      kinds.slice(last + 1, end).includes("shared");
    return isAmbiguous ? null : tick.input.draws.slice(start, end);
  });
}
