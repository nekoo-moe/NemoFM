import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { setTimeout as wait } from "node:timers/promises";
const key = (await readFile("simulation.token", "utf8")).trim();
async function api(op, params = {}) {
  const res = await fetch("http://127.0.0.1:3792/admin", {
    method: "POST",
    headers: { "x-aura": key, "content-type": "application/json" },
    body: JSON.stringify({ op, ...params }),
  });
  const data = await res.json();
  if (!res.ok) throw Error(op + " " + data);
  return data;
}
const info = await api("info");
assert.ok(info.sim);
const ws = new WebSocket("ws://127.0.0.1:3792/ws");
let station, clock;
ws.onmessage = (e) => {
  const x = JSON.parse(e.data);
  if (x.type === "clock") clock = x;
  else station = x;
};
async function until(check) {
  for (let i = 0; i < 600; i++) {
    if (await check()) return;
    await wait(100);
  }
  throw Error(station?.error || "timeout");
}
try {
  await until(() => station && clock);
  if (station.track.id.startsWith("yt:"))
    await api("ytClose", { instance: station.instance });
  await api("pause");
  await api("settings", { value: { ...info.settings, volume: 0 } });
  await until(async () => (await api("info")).prepared.length === 2);
  for (const q of info.youtubeQueue) await api("ytRemove", { video: q.video });
  const songs = [];
  for (const query of [
    "dạo bước hongkong 1999",
    "du bao thoi tiet hom nay mua",
    "Chạy ngay đi",
    "Die With A Smile",
  ]) {
    const {
      songs: [song],
    } = await api("nemo", { action: "search", query });
    assert.ok(song);
    songs.push(song);
  }
  await api("ytOpen", { video: songs[0].video });
  for (const { video } of songs.slice(1)) await api("ytAdd", { video });
  await until(() => clock.playing && clock.pos > 1);
  await until(
    async () =>
      (await api("info")).youtubeQueue.filter((p) => p.ready).length === 2,
  );
  const queued = (await api("info")).youtubeQueue;
  console.log(
    "preloaded",
    queued.map((x) => [x.title, x.ready]),
  );
  assert.deepEqual(
    queued.map((x) => x.ready),
    [true, true, false],
  );
  for (const song of songs.slice(1)) {
    await until(async () => (await api("info")).youtubeQueue[0]?.ready);
    const t = Date.now();
    await api("ytNext", { instance: station.instance });
    await until(
      () =>
        clock.trackId === "yt:" + song.video && clock.playing && clock.pos > 0,
    );
    console.log(song.title, Date.now() - t, "ms", clock.pos);
    assert.ok(clock.pos < 1);
    await until(() => clock.pos > 1);
  }
} finally {
  if (station?.track.id.startsWith("yt:"))
    await api("ytClose", { instance: station.instance });
  ws.close();
}
