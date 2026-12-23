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
import { divergenceAt, heldKeys, rejectionsOf, replayPlan, sampleOf, type CharacterReading } from "#oracle/recording-check";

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
  assert.deepEqual(heldKeys(plan.frames[1]?.slots.get(0) ?? emptySample()), { keys: ["D"], firing: false });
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
  assert.match(reasons.join("\n"), /fly_sweep_ragdoll=0\.5/u);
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
  ...fields,
});

test("the first divergent frame and field are reported", () => {
  const plan = replayPlan(readRecording(writeRecording(parts())));
  const second = plan.frames[1];
  assert.ok(second);
  assert.equal(sampleOf(reading({})).horizontal, 820);
  assert.equal(divergenceAt(second, [reading({})], EVERY_FIELD), null);
  assert.deepEqual(divergenceAt(second, [reading({ vertical: -200 })], EVERY_FIELD), {
    frame: 1,
    slot: 0,
    field: "vertical",
    expected: -1603,
    actual: -1600,
  });
  assert.equal(divergenceAt(second, [reading({ velocityVertical: 0 })], EVERY_FIELD & ~(1 << FIELD.velocity)), null);
  assert.equal(divergenceAt(second, [], EVERY_FIELD)?.field, "slot");
});
