import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { setTimeout as wait } from "node:timers/promises";
const key = (await readFile("simulation.token", "utf8")).trim();
const endpoint = "http://127.0.0.1:3792";
const req = (v, token = key) =>
  fetch(endpoint + "/admin", {
    method: "POST",
    headers: { "x-aura": token, "content-type": "application/json" },
    body: JSON.stringify(v),
  });
const api = async (op, fields = {}) => {
  let r = await req({ op, ...fields });
  assert.ok(r.ok, await r.clone().text());
  return r.json();
};
assert.equal((await req({ op: "next" }, "bad")).status, 401);
const info = await api("info");
assert.ok(info.sim);
const frames = [],
  states = [];
function connect() {
  const socket = new WebSocket("ws://127.0.0.1:3792/ws");
  socket.onmessage = (e) => {
    const m = JSON.parse(e.data);
    (m.type === "station" ? states : frames).push(m);
  };
  return socket;
}
let socket = connect();
try {
  const [song, next, third] = info.tracks;
  const settings = {
    ...info.settings,
    volume: 0,
    threshold: 30,
    percent: 0,
    cooldown: 0,
    provider: "Local only",
  };
  await api("settings", { value: settings });
  for (const q of info.queue) await api("remove", { id: q.id });
  for (let i = 0; i < 3; i++) await api("play", { id: song.id });
  await api("seek", { value: 20 });
  await wait(800);
  assert.ok(frames.at(-1).playing && frames.at(-1).pos > 20);
  assert.ok(frames.some((f) => f.levels[0] > 0));
  await api("pause");
  await wait(400);
  const pos = frames.at(-1).pos;
  await wait(350);
  assert.equal(frames.at(-1).pos, pos);
  const first = states.at(-1).instance;
  socket.close();
  socket = connect();
  await wait(450);
  assert.equal(states.at(-1).instance, first);
  await api("resume");
  const cmd = (user, msg) =>
    api("simulate", { event: "chat", user, name: user, msg });
  for (const user of [
    "linh",
    ...Array.from({ length: 6 }, (_, i) => "user" + i),
  ]) {
    await api("simulate", { event: "gift", user, coins: 2 });
  }
  await Promise.all(
    Array.from({ length: 6 }, (_, i) => cmd("user" + i, "!play " + next.title)),
  );
  const q = (await api("info")).queue;
  assert.equal(q.length, 1);
  await cmd("other", "!huy");
  assert.equal((await api("info")).queue.length, 1);
  await cmd(q[0].user, "!remove");
  assert.equal((await api("info")).queue.length, 0);
  await cmd("linh", "!request " + third.title + " - " + third.artist);
  for (let n = 0; n < 29; n++) await cmd("A", n === 0 ? "!boqua" : "!skip");
  await wait(200);
  assert.equal(states.at(-1).votes, 29);
  await cmd("A", "!skip");
  await wait(400);
  assert.equal(states.at(-1).track.id, third.id);
  assert.equal(states.at(-1).votes, 0);
  assert.notEqual(states.at(-1).instance, first);
  assert.equal(
    (
      await req({
        op: "simulate",
        event: "chat",
        user: "stale",
        msg: "!skip",
        instance: first,
      })
    ).status,
    400,
  );
  await api("playlist", { text: "#EXTM3U\n" + song.id + "\n" + next.id });
  assert.deepEqual(
    (await api("info")).queue.map((r) => r.id),
    [song.id, next.id],
  );
  await api("up", { id: next.id });
  assert.equal((await api("info")).queue[0].id, next.id);
  for (const r of (await api("info")).queue) await api("remove", { id: r.id });
  await api("stop");
  await wait(300);
  assert.equal(frames.at(-1).pos, 0);
  await api("play", { id: song.id });
  await api("seek", { value: 30 });
  console.log(
    "PASS authorization, device frames, FFT, pause, seek, socket reconnect, concurrent requests, ownership, aliases, votes, skip, stop",
  );
} finally {
  await api("pause");
  socket.close();
}
