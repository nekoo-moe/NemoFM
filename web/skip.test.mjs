import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
import { setTimeout as wait } from "node:timers/promises";
const key = (await readFile("simulation.token", "utf8")).trim();
const host = "http://127.0.0.1:3792";
async function api(op, params = {}) {
  const res = await fetch(host + "/admin", {
    method: "POST",
    headers: { "x-aura": key, "content-type": "application/json" },
    body: JSON.stringify({ op, ...params }),
  });
  assert.equal(res.status, 200, op);
  return res.json();
}
const info = await api("info");
assert.ok(
  info.sim && info.platform === "Disconnected" && !info.youtubeQueue.length,
);
const socket = new WebSocket(host.replace("http", "ws") + "/ws");
let state, clock;
socket.onmessage = (e) => {
  const x = JSON.parse(e.data);
  if (x.type === "station") state = x;
  else clock = x;
};
async function until(fn) {
  for (let i = 0; i < 100; i++) {
    if (fn()) return;
    await wait(40);
  }
  throw Error("timeout");
}
await until(() => state && clock);
assert.ok(!clock.playing && !state.track.id.startsWith("yt:"));
const first = state.instance;
const serial = Date.now();
const skip = (n) =>
  api("simulate", {
    event: "chat",
    user: "12345",
    name: "test",
    msg: n === 15 ? "!boqua" : "!skip",
    id: String(serial + n),
    instance: first,
  });
try {
  await api("settings", {
    value: { ...info.settings, volume: 0, threshold: 30, percent: 0 },
  });
  for (let i = 1; i <= 29; i++) await skip(i);
  await skip(29);
  await until(() => state.votes === 29);
  assert.equal(state.instance, first);
  assert.equal(state.needed, 30);
  await skip(30);
  await until(() => state.instance !== first);
  assert.equal(state.votes, 0);
  console.log(
    "PASS 29 messages + duplicate held, 30th from same viewer switched and reset",
  );
} finally {
  await api("pause");
  await api("settings", { value: info.settings });
  socket.close();
}
