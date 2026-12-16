import test from "node:test";
import assert from "node:assert/strict";
import { Timeline } from "./src/clock.ts";
const tick = { instance: "x", seq: 1, playing: true, pos: 1, rate: 1 };
test("interpolation, RTT and stale rejection", () => {
  const t = new Timeline();
  t.rtt = 20;
  t.accept(tick, 40);
  assert.equal(t.read(140), 1.11);
  assert.equal(t.accept(tick, 145), false);
  t.accept({ ...tick, seq: 2, playing: false, pos: 8 }, 150);
  assert.equal(t.read(500), 8);
  t.accept({ ...tick, seq: 3, instance: "y", pos: 0 }, 550);
  assert.equal(t.read(550), 0.01);
});
test("lost socket freezes and reconnected snapshot wins", () => {
  const t = new Timeline();
  t.accept(tick, 10);
  assert.equal(t.read(2000), 1.32);
  t.tick = undefined;
  assert.ok(t.accept({ ...tick, pos: 9 }, 2010));
  assert.equal(t.read(2010), 9);
});
