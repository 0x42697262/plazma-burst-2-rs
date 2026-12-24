import test from "node:test";
import assert from "node:assert/strict";
import {
  EVENT_TAG,
  FIELD,
  INPUT_TAG,
  START_KIND,
  TARGET,
  type InputEntry,
  type StartState,
  type StreamEntry,
  PREAMBLE_FRAME,
  ROLE,
  STOCK,
  emptySample,
  readRecording,
  recordingParts,
  writeRecording,
  type RecordingParts,
  type Sample,
} from "#oracle/recording";
import {
  difficultyOf,
  inputAtStart,
  settingOwnershipOf,
  divergenceAt,
  inputsOf,
  missingPageState,
  rejectionsOf,
  replayPlan,
  sampleOf,
  type CharacterReading,
} from "#oracle/recording-check";

import { pageParts } from "#oracle/replay-page";
import { inputSpecOf } from "#oracle/replay-drive";

const BUILD = "v1769098419";
const EVERY_FIELD = 0b11_1111_1111;

const sample = (fields: Partial<Sample>): Sample => ({ ...emptySample(), ...fields });

/** A synthetic singleplayer replay recording of two frames of slot 0. */
function parts(): RecordingParts {
  return {
    version: 2,
    header: {
      gameBuild: BUILD,
      mapId: "c2a",
      matchId: "",
      role: ROLE.singleplayer,
      ranked: false,
      startTime: 1_800_000_000_000,
      localSlot: 0,
      filter: "all",
      presentFields: EVERY_FIELD,
    },
    replay: {
      seed: 1769098419,
      firstRandoms: [0.25, 0.5],
      randomCallsBefore: 0,
      complete: true,
      stock: 0,
      settings: "",
    },
    chunks: [
      {
        kind: "stream",
        frame: PREAMBLE_FRAME,
        restart: false,
        entries: [
          { kind: "date", value: 1_800_000_006_400 },
          { kind: "date", value: 1_800_000_006_400 },
          { kind: "performance", value: 12.25 },
          { kind: "performance", value: 0.1 + 0.2 },
          { kind: "random", count: 40 },
          { kind: "toolRandom", count: 2 },
        ],
      },
      { kind: "player", slot: 0, loginHash: new Uint8Array(8), team: 0, isLocal: true },
      { kind: "string", index: 0, text: "gun_rifle" },
      {
        kind: "frame",
        frame: {
          frame: 0,
          time: 0,
          step: 1000,
          fps: 30,
          flags: 0,
          records: [
            {
              slot: 0,
              mask: EVERY_FIELD & ~(1 << FIELD.delta),
              sample: sample({
                horizontal: 800,
                vertical: -1600,
                velocityHorizontal: 0,
                velocityVertical: 150,
                aimHorizontal: 100,
                aimVertical: 0,
                keys: 0b10,
                state: 0b100,
                hp: 100,
                gun: 0,
                control: 100,
                crouch: 0,
              }),
            },
          ],
        },
      },
      {
        kind: "stream",
        frame: 1,
        restart: false,
        entries: [
          { kind: "date", value: 1_800_000_006_433 },
          { kind: "random", count: 3 },
          { kind: "command", text: "movelog mark here" },
        ],
      },
      {
        kind: "frame",
        frame: {
          frame: 1,
          time: 33,
          step: 1000,
          fps: 30,
          flags: 0,
          records: [
            {
              slot: 0,
              mask: (1 << FIELD.delta) | (1 << FIELD.velocity),
              sample: sample({ velocityHorizontal: 250, velocityVertical: 140 }),
              delta: [20, -3],
            },
          ],
        },
      },
      { kind: "event", event: { frame: 1, tag: EVENT_TAG.mark, label: "here" } },
      { kind: "event", event: { frame: 1, tag: EVENT_TAG.end } },
    ],
  };
}

test("a written recording reads back", () => {
  const recording = readRecording(writeRecording(parts()));
  assert.equal(recording.version, 2);
  assert.equal(recording.header?.mapId, "c2a");
  assert.deepEqual(recording.replay?.firstRandoms, [0.25, 0.5]);
  assert.deepEqual(recording.strings, ["gun_rifle"]);
  assert.equal(recording.players[0]?.afterFrame, -1);
  assert.equal(recording.frames.length, 2);
  const second = recording.frames[1]?.slots.get(0);
  assert.equal(second?.horizontal, 820);
  assert.equal(second?.vertical, -1603);
  assert.equal(second?.velocityHorizontal, 250);
  assert.equal(second?.keys, 0b10);
  assert.deepEqual(recording.streams[0]?.entries, [
    { kind: "date", value: 1_800_000_006_400 },
    { kind: "date", value: 1_800_000_006_400 },
    { kind: "performance", value: 12.25 },
    { kind: "performance", value: 0.1 + 0.2 },
    { kind: "random", count: 40 },
    { kind: "toolRandom", count: 2 },
  ]);
  assert.equal(recording.streams[1]?.entries[0]?.kind, "date");
  assert.equal(recording.truncated, false);
  assert.deepEqual(rejectionsOf(recording, BUILD), []);
  const again = readRecording(writeRecording(recordingParts(recording)));
  assert.deepEqual(again.frames, recording.frames.map((frame) => ({
    ...frame,
    records: frame.records.map((record) => ({ ...record, mask: record.mask === 0b110 ? 0b101 : record.mask })),
  })));
  assert.deepEqual(again.streams, recording.streams);
  assert.deepEqual(again.events, recording.events);
});

test("a cut last chunk and unknown chunks are left out", () => {
  const bytes = writeRecording(parts());
  const unknown = Uint8Array.from([99, 2, 0, 0, 0, 7, 7]);
  const joined = new Uint8Array(bytes.length + unknown.length + 3);
  joined.set(bytes);
  joined.set(unknown, bytes.length);
  joined.set([4, 50, 0], bytes.length + unknown.length);
  const recording = readRecording(joined);
  assert.equal(recording.truncated, true);
  assert.equal(recording.frames.length, 2);
  assert.throws(() => readRecording(new TextEncoder().encode("PB2MX\u0002")), /Not a/u);
  assert.throws(() => readRecording(Uint8Array.from([80, 66, 50, 77, 76, 6])), /format 6/u);
});

test("the plan splits the stream by frame and counts the random calls", () => {
  const plan = replayPlan(readRecording(writeRecording(parts())));
  assert.equal(plan.seed, 1769098419);
  assert.equal(plan.fps, 30);
  assert.equal(plan.lowPhysics, false);
  assert.equal(plan.preamble.length, 6);
  assert.equal(plan.randomsBeforeFirstFrame, 42);
  assert.equal(plan.frames[1]?.gameRandoms, 3);
  assert.equal(plan.frames[1]?.toolRandoms, 0);
  assert.equal(plan.frames[0]?.randomsAtEnd, 42);
  assert.equal(plan.frames[1]?.randomsAtEnd, 45);
  assert.equal(plan.frames[1]?.lastDate, 1_800_000_006_433);
  assert.equal(plan.frames[1]?.lastPerformance, 0.1 + 0.2);
  assert.equal(plan.dateBeforeFirstFrame, 1_800_000_006_400);
  assert.deepEqual(plan.strings, ["gun_rifle"]);
  assert.deepEqual(inputsOf(plan.frames[1]?.slots.get(0) ?? emptySample()), { keys: ["D"], firing: false });
});

test("reads after the last sample are not part of its frame", () => {
  const stopped = parts();
  stopped.chunks.splice(-1, 0, {
    kind: "stream",
    frame: 1,
    restart: false,
    entries: [{ kind: "random", count: 5 }, { kind: "toolRandom", count: 1 }],
  });
  const recording = readRecording(writeRecording(stopped));
  assert.equal(recording.streams.at(-1)?.afterSample, true);
  const plan = replayPlan(recording);
  assert.equal(plan.frames[1]?.randomsAtEnd, 45);
  assert.deepEqual(readRecording(writeRecording(recordingParts(recording))).streams, recording.streams);
});

test("recordings that changed the game are rejected", () => {
  const changed = parts();
  if (changed.replay) {
    changed.replay.stock = (1 << STOCK.hooks) | (1 << STOCK.mods) | (1 << STOCK.settings);
    changed.replay.settings = "fly_sweep_ragdoll=0.5";
  }
  changed.header.gameBuild = "v1";
  changed.chunks.push({ kind: "stream", frame: 2, restart: false, entries: [{ kind: "command", text: "give gun_bfg" }] });
  const reasons = rejectionsOf(readRecording(writeRecording(changed)), BUILD);
  assert.equal(reasons.length, 5);
  assert.match(reasons[0] ?? "", /build v1; the oracle serves v1769098419/u);
  assert.match(reasons.join("\n"), /Hooks/u);
  assert.match(reasons.join("\n"), /Mods/u);
  assert.match(reasons.join("\n"), /settings differ from their defaults: fly_sweep_ragdoll\. .*--settings-inert/u);
  assert.equal(rejectionsOf(readRecording(writeRecording(changed)), BUILD, { settingsInert: true }).length, 4);
  assert.match(reasons.join("\n"), /frame 2 may change the game: give gun_bfg/u);
  const multiplayer = parts();
  multiplayer.header.role = ROLE.player;
  delete multiplayer.replay;
  assert.deepEqual(rejectionsOf(readRecording(writeRecording(multiplayer)), BUILD), [
    "Not a replay recording: no REPLAY chunk",
  ]);
});

const reading = (fields: Partial<CharacterReading>): CharacterReading => ({
  slot: 0,
  horizontal: 102.5,
  vertical: -200.375,
  velocityHorizontal: 2.5,
  velocityVertical: 1.4,
  aimHorizontal: 202.5,
  aimVertical: -200.375,
  moveHorizontal: 1,
  moveVertical: 0,
  firing: false,
  limp: false,
  dead: false,
  dying: false,
  onGround: true,
  crouch: 0,
  vehicle: -1,
  hp: 100,
  maxHp: 100,
  stability: 1,
  gunModel: "gun_rifle",
  ...fields,
});

test("the first divergent frame and field are reported", () => {
  const plan = replayPlan(readRecording(writeRecording(parts())));
  const second = plan.frames[1];
  assert.ok(second);
  assert.equal(sampleOf(reading({})).horizontal, 820);
  assert.equal(divergenceAt(second, [reading({})], EVERY_FIELD, plan.strings), null);
  assert.deepEqual(divergenceAt(second, [reading({ vertical: -200 })], EVERY_FIELD, plan.strings), {
    frame: 1,
    slot: 0,
    field: "vertical",
    expected: -1603,
    actual: -1600,
  });
  assert.equal(divergenceAt(second, [reading({ velocityVertical: 0 })], EVERY_FIELD & ~(1 << FIELD.velocity), plan.strings), null);
  assert.equal(divergenceAt(second, [], EVERY_FIELD, plan.strings)?.field, "slot");
});

test("aim, the local keys and the gun model are compared", () => {
  const plan = replayPlan(readRecording(writeRecording(parts())));
  const second = plan.frames[1];
  assert.ok(second);
  const compare = (fields: Partial<CharacterReading>) => divergenceAt(second, [reading(fields)], EVERY_FIELD, plan.strings, 0);
  assert.equal(compare({}), null);
  assert.deepEqual(compare({ aimHorizontal: 203.1 }), { frame: 1, slot: 0, field: "aimHorizontal", expected: 100, actual: 101 });
  assert.equal(compare({ aimHorizontal: 202.9 }), null);
  assert.equal(compare({ moveHorizontal: -1 })?.field, "keys");
  assert.equal(divergenceAt(second, [reading({ moveHorizontal: -1 })], EVERY_FIELD, plan.strings, 3), null);
  assert.deepEqual(compare({ gunModel: null }), { frame: 1, slot: 0, field: "gun", expected: "gun_rifle", actual: null });
});

test("pauses, mid-level starts, restarts and departed slots", () => {
  const paused = parts();
  const frameOne = paused.chunks.findIndex((chunk) => chunk.kind === "frame" && chunk.frame.frame === 1);
  const moved = paused.chunks[frameOne];
  if (moved?.kind === "frame") moved.frame.frame = 3;
  paused.chunks.splice(frameOne, 0, { kind: "stream", frame: 2, restart: false, entries: [{ kind: "random", count: 2 }] });
  const pausedRecording = readRecording(writeRecording(paused));
  assert.deepEqual(rejectionsOf(pausedRecording, BUILD), []);
  const plan = replayPlan(pausedRecording);
  assert.deepEqual(plan.frames.map((frame) => [frame.frame, frame.written]), [[0, true], [1, false], [2, false], [3, true]]);
  assert.equal(plan.frames[2]?.randomsAtEnd, 47);

  const midLevel = parts();
  midLevel.chunks.splice(3, 0, { kind: "stream", frame: 0, restart: false, entries: [{ kind: "date", value: 1_800_000_006_401 }] });
  assert.match(rejectionsOf(readRecording(writeRecording(midLevel)), BUILD)[0] ?? "", /middle of a level/u);

  const restarted = parts();
  restarted.chunks.splice(-1, 0, { kind: "event", event: { frame: 1, tag: EVENT_TAG.roundRestart } });
  const restartedRecording = readRecording(writeRecording(restarted));
  assert.match(rejectionsOf(restartedRecording, BUILD)[0] ?? "", /restarted at frame 1/u);
  assert.deepEqual(rejectionsOf(restartedRecording, BUILD, { fromRestart: true }), []);
  const fromRestart = replayPlan(restartedRecording, { fromRestart: true });
  assert.equal(fromRestart.frames[0]?.frame, 1);
  assert.equal(fromRestart.randomsBeforeFirstFrame, 45);

  const departed = parts();
  departed.chunks.splice(-2, 0, { kind: "event", event: { frame: 1, tag: EVENT_TAG.playerLeft, slot: 0 } });
  departed.chunks.splice(-2, 0, { kind: "frame", frame: { frame: 2, time: 66, step: 1000, fps: 30, flags: 0, records: [] } });
  const departedRecording = readRecording(writeRecording(departed));
  assert.equal(departedRecording.frames[1]?.slots.has(0), true);
  assert.equal(departedRecording.frames[2]?.slots.has(0), false);
});

test("a replay names the page state the recording does not hold", () => {
  const missing = missingPageState({ difficulty: null, save: null });
  assert.equal(missing.length, 2);
  assert.match(missing[0] ?? "", /--difficulty impossible\|hard\|normal\|easy/u);
  assert.match(missing[1] ?? "", /--save fresh/u);
  assert.deepEqual(missingPageState({ difficulty: "normal", save: "fresh" }), []);
  assert.match(missingPageState({ difficulty: "brutal", save: {} })[0] ?? "", /unknown difficulty/u);
});

/** A START chunk as the version 3 recorder writes it. */
const startOf = (fields: Partial<StartState> = {}): StartState => ({
  kind: START_KIND.levelStart,
  pageFrame: 4047,
  randomCalls: 42,
  dateReads: 3,
  performanceReads: 2,
  streamBytes: 30,
  difficulty: 2,
  multiplayer: false,
  mapHash: Uint8Array.from({ length: 32 }, (_, index) => index),
  mapBytes: 10702,
  gameSettings: '{"LOW_HPS":false,"fpsChoice":2,"lowPhysics":true}',
  view: { innerWidth: 1836, innerHeight: 1046, pixelRatio: 1.25, canvasWidth: 1836, canvasHeight: 918, canvasLeft: 0, canvasTop: 64, canvasScale: 1 },
  pointerLock: TARGET.none,
  gamePointerX: 424.69873366013076,
  gamePointerY: 219.68103213507626,
  storage: [
    { name: "plazma_burst2", flags: 1, bytes: 30, text: '{"plays":3,"first_login_proof":"x"}' },
    { name: "pb2dev_kv", flags: 2, bytes: 4635, text: "" },
  ],
  ...fields,
});

const input = (fields: Partial<InputEntry> & { tag: number }): StreamEntry => ({
  kind: "input",
  input: { flags: 0, target: TARGET.body, ...fields },
});

/** Every kind of version 3 input entry, with whole, float32 and double coordinates. */
const v3Inputs = (): StreamEntry[] => [
  input({ tag: INPUT_TAG.view, target: TARGET.window, innerWidth: 1836, innerHeight: 1046, pixelRatio: 1.25, clientWidth: 1836, clientHeight: 1046, scrollX: 0, scrollY: 0 }),
  input({ tag: INPUT_TAG.keyDown, code: "KeyD", key: "d", keyCode: 68, which: 68, location: 0, repeat: false, composing: false }),
  input({ tag: INPUT_TAG.keyUp, flags: 1 | 32, code: "KeyF", key: "F", keyCode: 70, which: 70, location: 1, repeat: true, composing: false }),
  input({ tag: INPUT_TAG.pointerMove, button: -1, buttons: 0, clientX: 1069, clientY: 486, pageX: 1069, pageY: 486, movementX: 0, movementY: 0 }),
  input({ tag: INPUT_TAG.pointerMove, button: -1, buttons: 1, clientX: 1069.5999755859375, clientY: 486.20001220703125, pageX: 1069.5999755859375, pageY: 486.20001220703125, movementX: 0.6, movementY: -1 }),
  input({ tag: INPUT_TAG.mouseDown, target: TARGET.canvas, button: 2, buttons: 2, clientX: 0.1 + 0.2, clientY: 3, pageX: 10.5, pageY: 3, movementX: 0, movementY: 0 }),
  input({ tag: INPUT_TAG.wheel, button: 0, buttons: 0, clientX: 4, clientY: 5, pageX: 4, pageY: 5, movementX: 0, movementY: 0, deltaMode: 0, deltaX: 0, deltaY: -100, deltaZ: 0 }),
  input({ tag: INPUT_TAG.blur, target: TARGET.window }),
  input({ tag: INPUT_TAG.visibility, target: TARGET.document, state: 1 }),
  input({ tag: INPUT_TAG.pointerLock, target: TARGET.document, lockTarget: TARGET.none }),
  input({ tag: INPUT_TAG.input, target: TARGET.textField, flags: 64, value: "" }),
  { kind: "input", input: { tag: INPUT_TAG.gamePointer, flags: 0, target: TARGET.none, x: 424.69873366013076, y: 219.68103213507626 } },
  { kind: "input", input: { tag: INPUT_TAG.gamePointer, flags: 0, target: TARGET.none, x: 424.69873366013076, y: 300 } },
];

/** The two-frame recording as version 3: inputs, repeated and coarse clock values, START and the REPLAY additions. */
function partsV3(): RecordingParts {
  const written = parts();
  if (written.replay)
    written.replay = {
      ...written.replay,
      stock: 1 << STOCK.binds,
      features: "console_core,movelog",
      capabilities: "movelog.record,movelog.replay",
      settingOwners: "",
      binds: "shift+f=tp",
    };
  const preamble = written.chunks[0];
  if (preamble?.kind === "stream")
    preamble.entries.push(
      { kind: "performance", value: 1234.5000000000002 },
      { kind: "performance", value: 1234.5000000000002 },
      { kind: "performance", value: 1234.5000000000002 },
      { kind: "performance", value: 1250.0000000000005 },
      ...v3Inputs(),
    );
  written.version = 3;
  written.chunks.splice(1, 0, { kind: "start", start: startOf() });
  return written;
}

test("version 3 reads back: inputs, clock forms, START and the REPLAY additions", () => {
  const recording = readRecording(writeRecording(partsV3()));
  assert.equal(recording.version, 3);
  assert.deepEqual(recording.start, startOf());
  assert.equal(recording.replay?.binds, "shift+f=tp");
  assert.equal(recording.replay?.capabilities, "movelog.record,movelog.replay");
  const entries = recording.streams[0]?.entries ?? [];
  assert.deepEqual(entries.slice(6, 10), [
    { kind: "performance", value: 1234.5000000000002 },
    { kind: "performance", value: 1234.5000000000002 },
    { kind: "performance", value: 1234.5000000000002 },
    { kind: "performance", value: 1250.0000000000005 },
  ]);
  assert.deepEqual(entries.slice(10), v3Inputs());
  assert.deepEqual(readRecording(writeRecording(recordingParts(recording))).start, recording.start);
  assert.deepEqual(readRecording(writeRecording(recordingParts(recording))).streams, recording.streams);
  const old = parts();
  const version2 = readRecording(writeRecording(old));
  assert.equal(version2.version, 2);
  assert.equal(version2.start, null);
  assert.equal(version2.replay?.features, undefined);
  assert.throws(() => writeRecording({ ...partsV3(), version: 2 }), /version 3/u);
});

test("version 3 stores coarse and repeated clock values compactly", () => {
  const unit = 2 ** -42;
  const coarse = Array.from({ length: 100 }, (_, index): StreamEntry => ({ kind: "performance", value: (10001 + index) / 10 + unit * (index % 3) }));
  assert.ok(coarse.some((entry) => entry.kind === "performance" && Math.round(entry.value * 1000) / 1000 !== entry.value));
  const size = (version: number) => {
    const written = parts();
    written.version = version;
    const preamble = written.chunks[0];
    if (preamble?.kind === "stream") preamble.entries = coarse;
    return writeRecording(written).length;
  };
  assert.ok(size(3) + 300 < size(2), size(3) + " against " + size(2));
  const written = parts();
  const preamble = written.chunks[0];
  if (preamble?.kind === "stream") preamble.entries = coarse;
  assert.deepEqual(readRecording(writeRecording(written)).streams[0]?.entries, coarse);
});

test("version 3 recordings are judged by their START and setting owners", () => {
  const v3 = partsV3();
  if (v3.replay) {
    v3.replay.stock |= 1 << STOCK.settings;
    v3.replay.settings = "fly=sweep; movelog_auto=true; zoom_lock=on";
    v3.replay.settingOwners = "fly=movement.fly; movelog_auto=movelog.record; zoom_lock=camera";
    v3.replay.features = "camera,console_core,movelog";
  }
  const recording = readRecording(writeRecording(v3));
  assert.deepEqual(settingOwnershipOf(recording), {
    inert: ["fly=movement.fly"],
    recorder: ["movelog_auto=movelog.record"],
    active: ["zoom_lock=camera"],
  });
  const reasons = rejectionsOf(recording, BUILD);
  assert.deepEqual(reasons, ["Console setting zoom_lock=camera belonged to a feature that was on, so it may have changed the game"]);
  const midLevel = partsV3();
  const startChunk = midLevel.chunks.find((chunk) => chunk.kind === "start");
  if (startChunk?.kind === "start") startChunk.start = startOf({ kind: START_KIND.midLevel, pointerLock: TARGET.canvas });
  const midReasons = rejectionsOf(readRecording(writeRecording(midLevel)), BUILD).join("\n");
  assert.match(midReasons, /middle of a level/u);
  assert.match(midReasons, /pointer was locked/u);
  const fpsChange = partsV3();
  const second = fpsChange.chunks.find((chunk) => chunk.kind === "frame" && chunk.frame.frame === 1);
  if (second?.kind === "frame") second.frame.fps = 60;
  assert.deepEqual(rejectionsOf(readRecording(writeRecording(fpsChange)), BUILD), []);
});

test("the difficulty comes from START, else from the save's switches", () => {
  assert.deepEqual(difficultyOf(startOf()), { name: "normal", from: "START" });
  const save = (fields: Record<string, boolean>) =>
    startOf({ difficulty: 0, storage: [{ name: "plazma_burst2", flags: 1, bytes: 1, text: JSON.stringify(fields) }] });
  assert.equal(difficultyOf(save({ LOW_HPS: false, easy_mode: false, pro_bots: false }))?.name, "normal");
  assert.equal(difficultyOf(save({ LOW_HPS: true, easy_mode: false, pro_bots: true }))?.name, "impossible");
  assert.equal(difficultyOf(save({ LOW_HPS: false, easy_mode: true, pro_bots: false }))?.name, "easy");
  assert.equal(difficultyOf(save({ LOW_HPS: false, easy_mode: false, pro_bots: true }))?.name, "hard");
  assert.equal(difficultyOf(startOf({ difficulty: 0, storage: [] })), null);
});

test("the replay gives the page the events that reached the game, at their place in the stream", () => {
  const entries: StreamEntry[] = [{ kind: "date", value: 5 }, ...v3Inputs(), { kind: "date", value: 6 }];
  const { served, inputs } = pageParts(entries);
  assert.equal(served.length, entries.length);
  assert.deepEqual(
    inputs.map(({ at, input }) => [at, input.tag]),
    [
      [2, INPUT_TAG.keyDown],
      [4, INPUT_TAG.pointerMove],
      [5, INPUT_TAG.pointerMove],
      [6, INPUT_TAG.mouseDown],
      [7, INPUT_TAG.wheel],
      [8, INPUT_TAG.blur],
    ],
  );
  assert.deepEqual(served[3], [4, 0]);
  const key = inputSpecOf(2, inputs[0]?.input as InputEntry);
  assert.equal(key?.constructor, "KeyboardEvent");
  assert.deepEqual(key?.define, { keyCode: 68, which: 68 });
  const move = inputSpecOf(5, inputs[2]?.input as InputEntry);
  assert.equal(move?.constructor, "PointerEvent");
  assert.equal(move?.define.pageX, 1069.5999755859375);
  assert.equal(move?.define.movementX, 0.6);
  const right = inputSpecOf(6, inputs[3]?.input as InputEntry);
  assert.equal(right?.init.button, 2);
  assert.equal(right?.define.clientX, 0.1 + 0.2);
  assert.equal(right?.define.pageX, 10.5);
  const atStart = inputAtStart(entries);
  assert.deepEqual(atStart.keys.map((input) => input.code), ["KeyD"]);
  assert.equal(atStart.pointer?.clientX, 1069.5999755859375);
});

test("version 4 task markers are kept as task entries with their fields, and PAGE is read", () => {
  const bytes = writeRecording(partsV3());
  const tagged = (tag: number) => 7 | (tag << 3);
  const text = (value: string) => [value.length, ...new TextEncoder().encode(value)];
  const arrival = [...new Uint8Array(new Float64Array([12.5]).buffer)];
  const payload = [
    5, 0, 0, 0, 0,
    tagged(18), 2,
    tagged(19), 4, 16,
    tagged(21),
    tagged(22), 3, ...text("scripts/main.js"),
    tagged(23), 4, 0, ...text("flash_export/guns.png"), 9, ...arrival, ...text(""), 64, 32,
    tagged(24), 9, 0, ...text("success"), 3, 11,
    3 | (2 << 3),
  ];
  const stream = [7, payload.length, 0, 0, 0, ...payload];
  const f64 = (value: number) => [...new Uint8Array(new Float64Array([value]).buffer)];
  const pagePayload = [...f64(1000.5), ...f64(1766500000000), ...f64(12.25), 4, 0, ...new TextEncoder().encode("/h5/"), 3, 0, 0, 0, 0, 0];
  const page = [9, pagePayload.length, 0, 0, 0, ...pagePayload];
  const joined = new Uint8Array([...bytes, ...page, ...stream]);
  joined[5] = 4;
  const recording = readRecording(joined);
  assert.equal(recording.version, 4);
  const entries = recording.streams.at(-1)?.entries ?? [];
  assert.deepEqual(
    entries.map((entry) => entry.kind),
    ["task", "task", "task", "task", "task", "task", "random"],
  );
  assert.deepEqual(entries.at(-1), { kind: "random", count: 2 });
  assert.deepEqual(entries[0], { kind: "task", tag: 18, id: -1, app: false });
  assert.deepEqual(entries[1], { kind: "task", tag: 19, id: 1, app: false, delay: 16 });
  assert.deepEqual(entries[3], { kind: "task", tag: 22, script: { index: 2, src: "scripts/main.js" } });
  assert.deepEqual(entries[4], {
    kind: "task",
    tag: 23,
    resource: { what: 4, flags: 0, path: "flash_export/guns.png", size: 8, arrival: 12.5, detail: "", width: 64, height: 32 },
  });
  assert.deepEqual(entries[5], { kind: "task", tag: 24, event: { target: 9, flags: 0, type: "success", resultKind: 3, resultSize: 10 } });
  assert.deepEqual(recording.page, { timeOrigin: 1000.5, dateNow: 1766500000000, performanceNow: 12.25, path: "/h5/", observed: 3, storage: [], session: null });
});

test("version 5 PAGE holds the fresh session, and its resource markers 11 to 19 are read", () => {
  const bytes = writeRecording(partsV3());
  const tagged = (tag: number) => 7 | (tag << 3);
  const text = (value: string) => [value.length, ...new TextEncoder().encode(value)];
  const f64 = (value: number) => [...new Uint8Array(new Float64Array([value]).buffer)];
  const payload = [
    5, 0, 0, 0, 0,
    tagged(23), 11, 0, ...text(""), 101, ...f64(40.5), ...text("SHA-256"),
    tagged(23), 16, 0, ...text(""), 0, ...f64(41), ...text("arrayBuffer"),
  ];
  const stream = [7, payload.length, 0, 0, 0, ...payload];
  const name = (value: string) => [value.length, 0, ...new TextEncoder().encode(value)];
  const save = "{}";
  const item = [...name("plazma_burst2"), 0, save.length, 0, 0, 0, save.length, 0, 0, 0, ...new TextEncoder().encode(save)];
  const session = [1, 3, 1, 0, ...name("plazma_burst2"), 1, 1, 0];
  const pagePayload = [...f64(1000.5), ...f64(1766500000000), ...f64(12.25), 4, 0, ...new TextEncoder().encode("/h5/"), 0, 0x78, 0, 0, 1, 0, ...item, ...session];
  const page = [9, pagePayload.length, 0, 0, 0, ...pagePayload];
  const joined = new Uint8Array([...bytes, ...page, ...stream]);
  joined[5] = 5;
  const recording = readRecording(joined);
  assert.equal(recording.version, 5);
  assert.deepEqual(recording.page?.session, { flags: 1, fresh: true, load: 3, copied: ["plazma_burst2"], databases: 0, caches: 0, workers: null });
  assert.deepEqual(recording.page?.storage, [{ name: "plazma_burst2", flags: 0, bytes: 2, text: "{}" }]);
  assert.equal(recording.page?.observed, 0x7800);
  const entries = recording.streams.at(-1)?.entries ?? [];
  assert.deepEqual(entries[0], { kind: "task", tag: 23, resource: { what: 11, flags: 0, path: "", size: 100, arrival: 40.5, detail: "SHA-256" } });
  assert.deepEqual(entries[1], { kind: "task", tag: 23, resource: { what: 16, flags: 0, path: "", size: -1, arrival: 41, detail: "arrayBuffer" } });
});

test("a version 6 file is refused", () => {
  const bytes = writeRecording(partsV3());
  bytes[5] = 6;
  assert.throws(() => readRecording(bytes), /Recording format 6; this reader reads 1 to 5/u);
});

test("page parts serve version 4 task markers only when asked, an app's past its tag", () => {
  const entries: StreamEntry[] = [
    { kind: "task", tag: 18, id: 1, app: false },
    { kind: "date", value: 5 },
    { kind: "task", tag: 19, id: 2, app: true, delay: 0 },
    { kind: "toolRandom", count: 1 },
  ];
  assert.deepEqual(pageParts(entries).served, [
    [0, 5],
    [3, 1],
  ]);
  const withMarkers = pageParts(entries, { markers: true });
  assert.deepEqual(withMarkers.served, [
    [5, 18],
    [0, 5],
    [5, 119],
    [3, 1],
  ]);
  assert.deepEqual(
    withMarkers.markers.map(({ at, entry }) => [at, entry.tag]),
    [
      [0, 18],
      [2, 19],
    ],
  );
});
