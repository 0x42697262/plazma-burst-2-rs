/**
 * Installs the oracle's `VirtualClock` (lobby-clock.ts) in the local
 * private lobby server's Node: `node --import <this file> <server>`.
 * `Date`, `performance.now`, `setTimeout`, `setInterval` and their
 * clears of the main realm read and run on it, and each `vm` context the
 * server makes gets a `Date` on it too (the game's server code runs in
 * one with its own `Date`). Without an IPC channel it changes nothing.
 */
import vm from "node:vm";
import { VirtualClock } from "#oracle/lobby-clock";

if (process.send) {
  const realDateNow = Date.now.bind(Date);
  const realSetTimeout = globalThis.setTimeout;
  const realClearTimeout = globalThis.clearTimeout;
  const realSetImmediate = globalThis.setImmediate;
  const performanceOrigin = realDateNow() - performance.now();
  let pump: ReturnType<typeof realSetTimeout> | undefined;
  const clock: VirtualClock = new VirtualClock(realDateNow, () => schedulePump());
  /** Before the oracle sets the clock, a real timer runs the due timers. */
  function schedulePump() {
    if (clock.isDriven()) return;
    if (pump !== undefined) realClearTimeout(pump);
    pump = undefined;
    const first = clock.earliest();
    if (!first) return;
    pump = realSetTimeout(() => {
      pump = undefined;
      clock.runOne(clock.now());
      schedulePump();
    }, Math.max(0, first.due - clock.now()));
  }
  const now = () => clock.now();
  /** A `Date` of `realm` whose clock reads `now`. */
  function clockDate(RealDate: DateConstructor): DateConstructor {
    return new Proxy(RealDate, {
      construct(target, args, newTarget) {
        if (args.length === 0) return Reflect.construct(target, [now()], newTarget);
        return Reflect.construct(target, args, newTarget);
      },
      apply() {
        return new RealDate(now()).toString();
      },
      get(target, key, receiver) {
        if (key === "now") return now;
        return Reflect.get(target, key, receiver);
      },
    });
  }
  globalThis.Date = clockDate(Date);
  Object.defineProperty(performance, "now", { value: () => now() - performanceOrigin, configurable: true, writable: true });
  Object.assign(globalThis, {
    setTimeout: (callback: (...args: unknown[]) => void, delay?: unknown, ...args: unknown[]) => clock.add(callback, delay, false, args),
    setInterval: (callback: (...args: unknown[]) => void, delay?: unknown, ...args: unknown[]) => clock.add(callback, delay, true, args),
    clearTimeout: (timer: unknown) => clock.clear(timer),
    clearInterval: (timer: unknown) => clock.clear(timer),
  });
  const createContext = vm.createContext;
  vm.createContext = ((...args: Parameters<typeof vm.createContext>) => {
    const context = createContext(...args);
    const install = vm.runInContext("(clockDate) => { globalThis.Date = clockDate(Date); }", context);
    install(clockDate);
    return context;
  }) as typeof vm.createContext;
  process.on("disconnect", () => {
    clock.release();
    schedulePump();
  });
  process.on("message", async (message: { now?: number }) => {
    if (typeof message?.now !== "number") return;
    if (pump !== undefined) realClearTimeout(pump);
    pump = undefined;
    await clock.advance(message.now, () => new Promise((resume) => realSetImmediate(resume)));
    process.send?.({ ack: message.now });
  });
}
