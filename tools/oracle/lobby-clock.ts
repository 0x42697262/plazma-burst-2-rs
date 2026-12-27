/**
 * The clock of the local private lobby server, driven by the oracle.
 *
 * The page runs under Chrome's virtual time, which moves only when the
 * oracle grants it and stands still while the sampler holds the page, so
 * a server on the wall clock sees the client's time drift from its own.
 * The game's connection code on the server compares the two (the client
 * sends its `performance.now()` with each tick, libs/flash.js:593, and the
 * server compares its elapsed `Date.now()` with the client's,
 * libs/flash.js:1133–1172) and disconnects the client after seven checks
 * that differ by more than 1.2 s: target/mp-whole3 was disconnected at
 * its tick 12.
 *
 * `lobby-clock-preload.ts`, given to the server's Node with `--import`,
 * installs a `VirtualClock`: `Date`, `performance.now` and the timers of
 * the main realm and of every `vm` context read and run on it. Until the
 * oracle's first `{ now }` message (over the IPC channel `lobby.ts`
 * opens) it follows the wall clock, so the server starts as usual; from
 * then on it moves only to the times the oracle sends, Chrome's
 * `Date.now()` after each grant, running the timers due on the way one
 * task at a time, and answers `{ ack }` once they ran. When the oracle
 * closes the channel the clock follows the wall clock again from where it
 * stands, so the server's shutdown, which waits on a timer, runs.
 */

/** Node's largest timer delay; a larger or invalid delay is 1 ms. */
const TIMEOUT_MAX = 2 ** 31 - 1;

type Callback = (...args: unknown[]) => void;

/** One timer of the clock, shaped like Node's `Timeout`. */
export class VirtualTimer {
  readonly id: number;
  due: number;
  readonly delay: number;
  readonly repeat: boolean;
  readonly callback: Callback;
  readonly args: unknown[];
  order: number;
  active = true;
  private readonly clock: VirtualClock;

  constructor(clock: VirtualClock, id: number, delay: number, repeat: boolean, callback: Callback, args: unknown[]) {
    this.clock = clock;
    this.id = id;
    this.delay = delay;
    this.repeat = repeat;
    this.callback = callback;
    this.args = args;
    this.due = clock.now() + delay;
    this.order = clock.nextOrder();
  }

  ref() {
    return this;
  }

  unref() {
    return this;
  }

  hasRef() {
    return true;
  }

  refresh() {
    this.due = this.clock.now() + this.delay;
    this.order = this.clock.nextOrder();
    this.clock.changed();
    return this;
  }

  close() {
    this.clock.clear(this);
    return this;
  }

  [Symbol.toPrimitive]() {
    return this.id;
  }
}

/** A clock that follows the wall clock until it is first set. */
export class VirtualClock {
  private readonly wallClock: () => number;
  private readonly onChange: () => void;
  private set: number | null = null;
  private offset: number | null = null;
  private lastId = 0;
  private lastOrder = 0;
  readonly timers = new Map<number, VirtualTimer>();

  /**
   * `wallClock` is the real `Date.now`; `onChange` is called when the
   * earliest timer may have changed, so the wall clock's pump can be set
   * again.
   */
  constructor(wallClock: () => number, onChange: () => void = () => {}) {
    this.wallClock = wallClock;
    this.onChange = onChange;
  }

  /** The time in milliseconds since the epoch. */
  now() {
    if (this.offset !== null) return this.wallClock() + this.offset;
    return this.set ?? this.wallClock();
  }

  /** Whether the oracle sets the clock. */
  isDriven() {
    return this.set !== null && this.offset === null;
  }

  /**
   * The oracle lets the clock go: from its time it follows the wall
   * clock again, so the server's timers (its shutdown's among them) run.
   */
  release() {
    if (this.set === null || this.offset !== null) return;
    this.offset = this.set - this.wallClock();
    this.onChange();
  }

  nextOrder() {
    this.lastOrder++;
    return this.lastOrder;
  }

  changed() {
    this.onChange();
  }

  /** `setTimeout` or `setInterval`. */
  add(callback: Callback, delay: unknown, repeat: boolean, args: unknown[]) {
    let milliseconds = Number(delay);
    if (!(milliseconds >= 1 && milliseconds <= TIMEOUT_MAX)) milliseconds = 1;
    this.lastId++;
    const timer = new VirtualTimer(this, this.lastId, milliseconds, repeat, callback, args);
    this.timers.set(timer.id, timer);
    this.onChange();
    return timer;
  }

  /** `clearTimeout` and `clearInterval`: a timer or its id. */
  clear(timer: unknown) {
    let id = Number.NaN;
    if (timer instanceof VirtualTimer) id = timer.id;
    else if (typeof timer === "number" || typeof timer === "string") id = Number(timer);
    const found = this.timers.get(id);
    if (!found) return;
    found.active = false;
    this.timers.delete(id);
    this.onChange();
  }

  /** The timer due first (by due time, then by the order it was set). */
  earliest() {
    let first: VirtualTimer | undefined;
    for (const timer of this.timers.values())
      if (!first || timer.due < first.due || (timer.due === first.due && timer.order < first.order)) first = timer;
    return first;
  }

  /**
   * Runs one timer due at or before `time`, with the clock at its due time
   * (never moved back); `false` when none is due.
   */
  runOne(time: number) {
    const timer = this.earliest();
    if (!timer || timer.due > time) return false;
    if (this.isDriven() && this.set !== null && timer.due > this.set) this.set = timer.due;
    if (timer.repeat) {
      timer.due = this.now() + timer.delay;
      timer.order = this.nextOrder();
    } else {
      timer.active = false;
      this.timers.delete(timer.id);
    }
    try {
      timer.callback(...timer.args);
    } finally {
      if (timer.repeat && timer.active) timer.due = Math.max(timer.due, this.now() + timer.delay);
    }
    return true;
  }

  /**
   * Sets the clock to `time` (never back), running each timer due on the
   * way in its own task: `yieldTask` lets the microtasks and the I/O its
   * callback started run before the next.
   */
  async advance(time: number, yieldTask: () => Promise<void>) {
    if (this.offset !== null) return;
    if (this.set === null) this.set = Math.max(time, this.wallClock());
    while (this.runOne(time)) await yieldTask();
    if (time > this.set) this.set = time;
  }
}
