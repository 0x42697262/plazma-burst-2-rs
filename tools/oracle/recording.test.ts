import test from "node:test";
import assert from "node:assert/strict";
import {
  EVENT_TAG,
  FIELD,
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
  divergenceAt,
  inputsOf,
  missingPageState,
  rejectionsOf,
  replayPlan,
  sampleOf,
  type CharacterReading,
} from "#oracle/recording-check";

const BUILD = "v1769098419";
const EVERY_FIELD = 0b11_1111_1111;

const sample = (fields: Partial<Sample>): Sample => ({ ...emptySample(), ...fields });

/** A synthetic singleplayer replay recording of two frames of slot 0. */
function parts(): RecordingParts {
  return {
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
  assert.throws(() => readRecording(Uint8Array.from([80, 66, 50, 77, 76, 3])), /format 3/u);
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
