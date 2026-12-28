import { idleInput, type FrameInput } from "#oracle/replay-drive";

/**
 * Scripted inputs for oracle-made recordings (pb2ml-play.ts `record`), by
 * frame: the input given before the dispatch that samples frame `index`
 * and then runs the tick whose result frame `index + 1` holds. Pointer
 * positions are stage units (0–800, 0–400); the player stands near the
 * middle of the view.
 */
type Script = (index: number) => FrameInput;

/** A pointer circling the view's middle, `radius` units out, one turn in `period` frames. */
function circle(index: number, radius: number, period: number): [number, number] {
  const angle = (index / period) * Math.PI * 2;
  return [400 + Math.cos(angle) * radius, 200 + Math.sin(angle) * radius * 0.6];
}

const step = (index: number, from: number, to: number) => index >= from && index < to;

export const scripts: Record<string, Script> = {
  /** Walk right, stop, walk left. */
  walk: (index) => {
    const input = idleInput();
    if (step(index, 5, 25)) input.keys = ["D"];
    if (step(index, 35, 50)) input.keys = ["A"];
    return input;
  },
  /** Aim around a circle, fire in bursts, walk and jump while aiming. */
  "aim-fire": (index) => {
    const input = idleInput();
    input.pointer = circle(index, 160, 40);
    input.button = step(index % 20, 4, 12) && index >= 10;
    if (step(index, 30, 45)) input.keys = ["D"];
    if (step(index, 50, 53)) input.keys = ["W"];
    if (step(index, 60, 75)) input.keys = ["A", "S"];
    return input;
  },
  /**
   * Pick up the grenade and the pistol with E, throw the grenade with the
   * button, press G (key_grenade, which nothing reads), switch guns with 1
   * and 2.
   */
  grenade: (index) => {
    const input = idleInput();
    input.pointer = [560, 120];
    if (step(index, 30, 34)) input.keys = ["E"];
    if (step(index, 36, 39)) input.keys = ["D"];
    if (step(index, 42, 46)) input.keys = ["E"];
    if (index === 50) input.press = ["1"];
    if (index === 54) input.press = ["2"];
    input.button = step(index, 58, 66);
    if (step(index, 70, 74)) input.keys = ["G"];
    if (index === 78) input.press = ["1"];
    input.button = input.button || step(index, 82, 86);
    return input;
  },
  /** Go limp with X standing, then while walking right. */
  limp: (index) => {
    const input = idleInput();
    input.pointer = circle(index, 120, 60);
    if (step(index, 5, 20)) input.keys = ["X"];
    if (step(index, 30, 45)) input.keys = ["D", "X"];
    if (step(index, 45, 55)) input.keys = ["D"];
    return input;
  },
  /** Slow motion: Z on and off, PageUp and PageDown, walking in between. */
  slowmo: (index) => {
    const input = idleInput();
    if (index === 4 || index === 20) input.keys = ["Z"];
    if (index === 30) input.keys = ["PageUp"];
    if (index === 45) input.keys = ["PageDown"];
    if (step(index, 8, 18) || step(index, 32, 42)) input.keys = [...input.keys, "D"];
    return input;
  },
  /** Kinetic: hold C, walk with it held, let go. */
  kinetic: (index) => {
    const input = idleInput();
    input.pointer = circle(index, 140, 50);
    if (step(index, 5, 30)) input.keys = ["C"];
    if (step(index, 15, 30)) input.keys = ["C", "D"];
    return input;
  },
  /** Walk, pause with P for 20 frames while still holding D, walk on. */
  pause: (index) => {
    const input = idleInput();
    if (step(index, 5, 60)) input.keys = ["D"];
    if (index === 20 || index === 40) input.press = ["P"];
    return input;
  },
  /**
   * Every input a version 3 recording adds (grenade map): aim around,
   * pick up with E, fire, the right button, X, Z, C and V, walking in
   * between; the pointer moves in fractions of a stage unit.
   */
  inputs: (index) => {
    const input = idleInput();
    input.pointer = circle(index, 150.37, 47);
    if (step(index, 8, 22)) input.keys = ["D"];
    if (step(index, 24, 30)) input.keys = ["E"];
    if (step(index, 32, 36)) input.keys = ["D"];
    if (step(index, 38, 44)) input.keys = ["E"];
    input.button = step(index, 48, 60) || step(index, 120, 126);
    input.rightButton = step(index, 62, 70);
    if (step(index, 72, 80)) input.keys = ["X"];
    if (index === 84 || index === 100) input.keys = ["Z"];
    if (step(index, 88, 96)) input.keys = ["C", "A"];
    if (step(index, 104, 108)) input.keys = ["V"];
    if (step(index, 110, 118)) input.keys = ["A", "W"];
    return input;
  },
  /**
   * The chat's commands on a campaign level with every level passed
   * (`--save-json '{"lvls_passed":42}'`): from frame 10 one key every
   * third frame, each command opened and sent with Enter: god, give all,
   * skin 5, skin enemies 3, grow.
   */
  cheats: (index) => {
    const input = idleInput();
    const typed = [..."Egod.", ..."Egive_all.", ..."Eskin_5.", ..."Eskin_enemies_3.", ..."Egrow."];
    const at = (index - 10) / 3;
    const letter = Number.isInteger(at) && at >= 0 ? typed[at] : undefined;
    if (letter === "E" || letter === ".") input.press = ["Enter"];
    else if (letter === "_") input.press = ["Space"];
    else if (letter) input.press = [letter.toUpperCase()];
    return input;
  },
  /** A campaign start: walk, jump, aim and fire. */
  campaign: (index) => {
    const input = idleInput();
    input.pointer = circle(index, 150, 70);
    if (step(index, 10, 60)) input.keys = ["D"];
    if (step(index, 30, 34)) input.keys = ["D", "W"];
    input.button = step(index % 30, 20, 26);
    return input;
  },
};

export function scriptInput(name: string, index: number): FrameInput {
  const script = scripts[name];
  if (!script) throw Error("Unknown script " + name);
  return script(index);
}
