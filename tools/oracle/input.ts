import type { CDPSession } from "playwright-core";

export const scenarios = [
  "blade",
  "clock",
  "tap",
  "aliases",
  "limp",
  "slow",
  "kinetic",
  "entry",
  "fall",
  "walk",
  "jump",
  "crouch",
  "wall",
  "drop",
  "jump_nan",
  "throw",
  "menu",
  "quicksave",
  "tab",
  "chat",
  "chat_open",
  "team_chat",
  "blade_quicksave",
  "drive_quicksave",
];
export function held(scene: string, step: number, count: number) {
  const phase = Math.floor((step * 6) / count);
  if (scene === "clock" && (step === 9 || step === 37)) return ["Z"];
  if (scene === "tap") {
    if (step === 8) return ["D", "W"];
    if (phase < 3) return ["D"];
  }
  if (scene === "aliases" && step % 12 < 6)
    return [
      ["A", "ArrowLeft", "ArrowRight", "ArrowDown", "ArrowUp", "Space"][phase],
    ];
  if (scene === "limp" && phase === 0) return ["X"];
  if (scene === "limp" && phase === 3) return ["D", "X"];
  if (scene === "kinetic" && phase < 2) return ["C"];
  if (scene === "slow") {
    if (step === 0 || step === 12) return ["Z"];
    if (step === 24) return ["PageUp"];
    if (step === 42) return ["PageDown"];
    if (phase === 2) return ["D"];
  }
  if (scene === "walk") {
    if (phase < 2) return ["D"];
    if (phase >= 4) return ["A"];
  }
  if (scene === "jump") {
    if (phase === 0) return ["W"];
    if (phase === 4) return ["D", "W"];
    if (phase >= 3) return ["D"];
  }
  if (scene === "crouch") {
    if (phase < 2) return ["S"];
    if (phase < 4) return ["S", "D"];
  }
  if (scene === "drop") {
    if (phase < 2) return ["D"];
    if (phase === 3) return ["V"];
    return [];
  }
  if (scene === "jump_nan" && step >= 10 && step < 13) return ["W"];
  if (scene === "throw" && step === 2) return ["G"];
  if (scene === "menu") {
    const keys = step >= 2 && step < 35 ? ["D"] : [];
    if (step === 5 || step === 20) keys.push("Escape");
    return keys;
  }
  if (scene === "quicksave") {
    const keys = (step >= 5 && step < 20) || (step >= 24 && step < 30) ? ["D"] : [];
    if (step === 3 || step === 22) keys.push("F5");
    if (step === 32 || step === 36 || step === 60) keys.push("F9");
    return keys;
  }
  // A match on a local private lobby server (lobby.ts): the player,
  // respawned by then, walks right, jumps, then walks left.
  if (scene === "lobby_walk") {
    if (step >= 20 && step < 100) return ["D"];
    if (step >= 100 && step < 104) return ["D", "W"];
    if (step >= 130 && step < 200) return ["A"];
    return [];
  }
  if (scene === "tab" && step === 5) return ["Tab"];
  if (scene === "chat") {
    const typed: Record<number, string> = { 5: "Enter", 7: "K", 9: "I", 11: "L", 13: "L", 15: "Enter" };
    return typed[step] ? [typed[step]] : [];
  }
  if (scene === "chat_open" && (step === 5 || step === 14)) return ["Enter"];
  if (scene === "team_chat" && step === 5) return ["T"];
  if (scene === "team_chat" && step === 14) return ["Enter"];
  // blade's button (trace.ts), then F5 while its shots and debris fly and
  // F9 later.
  if (scene === "blade_quicksave" && step === 28) return ["F5"];
  if (scene === "blade_quicksave" && step === 40) return ["F9"];
  // D drives the car the player sits in; F5 while it rolls and a timer's
  // delay is half counted, F9 later.
  if (scene === "drive_quicksave") {
    const keys = (step >= 3 && step < 22) || (step >= 26 && step < 34) || step >= 42 ? ["D"] : [];
    if (step === 14) keys.push("F5");
    if (step === 36) keys.push("F9");
    return keys;
  }
  if (scene === "wall") {
    if (phase < 4) return ["D"];
    return ["W"];
  }
  return [];
}

const codes: Record<string, number> = {
  Tab: 9,
  Enter: 13,
  Escape: 27,
  F5: 116,
  F9: 120,
  Space: 32,
  PageUp: 33,
  PageDown: 34,
  ArrowLeft: 37,
  ArrowUp: 38,
  ArrowRight: 39,
  ArrowDown: 40,
};
export function virtualCode(key: string) {
  return codes[key] ?? key.charCodeAt(0);
}
export async function transition(
  session: CDPSession,
  prior: string[],
  next: string[],
) {
  for (const key of new Set([...prior, ...next])) {
    if (prior.includes(key) === next.includes(key)) continue;
    let type: "keyDown" | "keyUp" = "keyUp";
    if (next.includes(key)) type = "keyDown";
    let label = key;
    let code = key;
    if (key.length === 1) {
      label = key.toLowerCase();
      code = "Key" + key;
    }
    if (key === "Space") label = " ";
    await session.send("Input.dispatchKeyEvent", {
      type,
      key: label,
      code,
      windowsVirtualKeyCode: virtualCode(key),
    });
  }
}
