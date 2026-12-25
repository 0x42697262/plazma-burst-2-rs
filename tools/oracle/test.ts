import { difference } from "#oracle/differences";
import { encode } from "#oracle/binary";
import { checkDraw } from "#oracle/compare";
import { checkCache } from "#oracle/cache";
import { readFile } from "node:fs/promises";
import test from "node:test";
import assert from "node:assert/strict";
import { checkStep, projection } from "#oracle/trace";
import { identifier } from "#oracle/names";
import { held } from "#oracle/input";
import { valueCaptures } from "#oracle/captures";
import { existsSync, mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync } from "node:fs";
import { inventoryRandomSites, sourceRandomSites } from "#oracle/random-sites";
import { pinChallenge } from "#oracle/source";
import { tmpdir } from "node:os";
import { join } from "node:path";

test("only consecutive ticks pass", () => {
  checkStep(4, 5);
  for (const counter of [3, 4, 6, NaN])
    assert.throws(() => checkStep(4, counter));
});
test("unknown names fail", () => assert.throws(() => identifier("unknown")));
test("walk contains an idle interval", () => {
  assert.deepEqual(
    [0, 8, 16].map((step) => held("walk", step, 24)),
    [["D"], [], ["A"]],
  );
});
test("campaign verification checks the inline level and packed levels", async () => {
  const manifest = JSON.parse(
    await readFile("maps/campaign/manifest.json", "utf8"),
  );
  const loaded: Record<string, string> = {};
  for (const { id } of manifest.maps)
    loaded[id] = await readFile("maps/campaign/" + id + ".map", "utf8");
  assert.equal(await checkCache(loaded), manifest.maps[0].sha256);
  await assert.rejects(
    checkCache({ ...loaded, c40a: "changed" }),
    /mismatch c40a/,
  );
  await assert.rejects(
    checkCache({ ...loaded, c0a: "changed" }),
    /mismatch c0a/,
  );
  delete loaded.c1a;
  await assert.rejects(checkCache(loaded), /Incomplete/);
});

test("stack columns point to the random method and draws are half-open", () => {
  const lines = ["if(Math.random())"];
  const site = "scripts/frame2.js:1:9";
  const half = "3fe0000000000000";
  checkDraw(site, half, lines);
  assert.throws(() => checkDraw("scripts/frame2.js:1:8", half, lines));
  assert.throws(() => checkDraw(site, "3ff0000000000000", lines));
  assert.throws(() => checkDraw(site, "0000", lines));
});

test("authored maps reject unknown names and changed game geometry", async () => {
  const { authored, maps, verifyParsed } = await import("#oracle/authored");
  await assert.rejects(authored("../floor"), /Unknown test map/);
  for (const name of maps) {
    const map = await authored(name);
    const state = {
      source: map.body.toString(),
      players: map.players,
      boxes: structuredClone(map.boxes),
      extra: structuredClone(map.extra),
    };
    const page = { evaluate: async () => state };
    assert.equal((await verifyParsed(page, map)).hash, map.hash);
    state.boxes[0][0]++;
    await assert.rejects(verifyParsed(page, map), /Loaded map differs/);
    state.boxes[0][0]--;
    for (const tag of Object.keys(map.extra)) {
      if (tag === "enemy") state.players++;
      else state.extra[tag]++;
      await assert.rejects(verifyParsed(page, map), /Loaded map differs/);
      if (tag === "enemy") state.players--;
      else state.extra[tag]--;
    }
  }
});

test("repeat comparison ignores only returned draw bits", () => {
  const tick = {
    input: { draws: ["0000000000000000"], elapsed: 17 },
    expected: { drawCount: 1, origins: ["target"] },
  };
  const trace = {
    schema: 1,
    initial: { values: ["0000000000000000"] },
    ticks: [tick],
  };
  const original = projection(trace);
  tick.input.draws[0] = "3fe0000000000000";
  assert.deepEqual(projection(trace), original);
  tick.expected.origins[0] = "impact";
  assert.notEqual(projection(trace).projectedTrace, original.projectedTrace);
  trace.initial.values[0] = "0000000000000001";
  assert.notEqual(projection(trace).initial, original.initial);
  tick.input.draws.pop();
  assert.throws(() => projection(trace), /Inconsistent draw count/);
});

test("schema two compares startup, slot bits and ordered draw sites", () => {
  const trace = {
    schema: 2,
    initial: { counter: 1 },
    start: {
      loaded: { counter: 0, drawCounter: 0 },
      world: {
        counter: 1,
        drawCounter: 1,
        atoms: { ax: ["0000000000000000"] },
      },
      drawCounter: 1,
      startup: [{ site: "spawn", bits: "0000000000000000" }],
    },
    ticks: [
      {
        input: { draws: [] },
        expected: {
          counter: 2,
          world: { counter: 2, drawCounter: 1 },
          drawCount: 0,
          origins: [],
        },
      },
    ],
  };
  const original = projection(trace);
  trace.start.startup[0].bits = "3fe0000000000000";
  assert.deepEqual(projection(trace), original);
  trace.start.world.atoms.ax[0] = "8000000000000000";
  assert.notEqual(projection(trace).initial, original.initial);
  trace.start.startup.pop();
  assert.throws(() => projection(trace), /starting draw count/);
  assert.throws(
    () => projection({ ...trace, schema: 3 }),
    /Unsupported trace schema/,
  );
});

test("binary capture preserves signed zero and NaN payloads", () => {
  const data = encode(["8000000000000000", "7ff8000000000001", "absent"]);
  assert.equal(data.readUInt32BE(), data.length - 4);
  assert.equal(
    data.subarray(4).toString("hex"),
    "5bff80000000000000002cff7ff80000000000012c22616273656e74225d",
  );
});

test("raw comparison keeps encoding differences and names one-based ticks", () => {
  const input = Buffer.from('{"ticks":[{},{"input":{"elapsed":34}}]}');
  assert.equal(difference(input, Buffer.from(input)), undefined);
  assert.equal(difference(input, Buffer.from(input.toString().replace("34", "35"))), "tick 2.input.elapsed");
  assert.equal(difference(input, Buffer.from(input.toString()+"\n")), "different encoding or field order");
  assert.equal(difference(input, Buffer.from("{")), "invalid JSON");
  assert.equal(difference(input, Buffer.from('{"ticks":[{}]}')), "tick 2");
});
test("only finished value captures are replayed", () => {
  const root = mkdtempSync(join(tmpdir(), "captures-"));
  try {
    const capture = (name: string, files: string[], complete?: boolean) => {
      const directory = join(root, name);
      mkdirSync(directory, { recursive: true });
      for (const file of files) writeFileSync(join(directory, file), "");
      if (complete !== undefined)
        writeFileSync(join(directory, "manifest.json"), JSON.stringify({ complete }));
      return directory;
    };
    const values = ["inputs.bin.gz", "expected.bin.gz", "walk.pb2trace"];
    const finished = capture("move/walk", values, true);
    const failed = capture("move/jump", values, false);
    const running = capture("move/wall", ["inputs.bin.gz"]);
    const empty = capture("move/edge", []);
    const missing = capture("move/lip", ["inputs.bin.gz", "walk.pb2trace"], true);
    capture("scan/walk", ["walk.pb2trace", "windows.json"], true);
    assert.deepEqual(valueCaptures(root), {
      complete: [finished],
      incomplete: [empty, failed, missing, running],
    });
  } finally {
    rmSync(root, { recursive: true });
  }
});

test("the inventory's random sites stand in for frame2.js without game/", { skip: !existsSync("game/scripts/frame2.js") }, () => {
  const lines = readFileSync("game/scripts/frame2.js", "utf8").split("\n").length;
  assert.deepEqual(inventoryRandomSites(1, lines), sourceRandomSites(1, lines));
  assert.deepEqual(inventoryRandomSites(6101, 6672), sourceRandomSites(6101, 6672));
});

test("a downloaded page gets back the challenge ray and time it was pinned with", () => {
  const page = (ray: string, time: string) => Buffer.from("<p>é</p><script>window.__CF$cv$params={r:'" + ray +
    "',t:'" + time + "'};var u='/cdn-cgi/challenge-platform/scripts/jsd/main.js?ray=" + ray + "';</script>", "utf8");
  const pinned = pinChallenge("index.html", page("a6efc2935dd64e8b", "MTc5ODExNjkyMw=="));
  assert.deepEqual(pinned, page("a52a7b6cbbf937b5", "MTc5MzM2Mzk1OQ=="));
  const script = Buffer.from("window.__CF$cv$params={r:'a6efc2935dd64e8b',t:'MTc5ODExNjkyMw=='}");
  assert.equal(pinChallenge("scripts/main.js", script), script);
});

test("the load replay's page script gets the game loop's lines resolved, not a call to place", async () => {
  const { installLoadReplay } = await import("#oracle/load-page");
  const { place } = await import("#mapping/places");
  let content = "";
  const page = { addInitScript: async (script: { content: string }) => { content = script.content; } };
  await installLoadReplay(page as never, {} as never);
  const lines = JSON.stringify({ first: place("on_enter_frame"), last: place("on_enter_frame.end") });
  assert.ok(content.endsWith("," + lines + ");"));
  assert.ok(!/\bplace\("on_enter_frame/u.test(content));
});
