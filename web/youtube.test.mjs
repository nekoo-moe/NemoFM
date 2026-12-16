import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { setTimeout as wait } from "node:timers/promises";
const token = (await readFile("simulation.token", "utf8")).trim();
const base = "http://127.0.0.1:3792";
async function send(op, args = {}, code = 200) {
  const r = await fetch(base + "/admin", {
    method: "POST",
    headers: { "x-aura": token, "content-type": "application/json" },
    body: JSON.stringify({ op, ...args }),
  });
  assert.equal(r.status, code, op);
  return r.json();
}
const info = await send("info");
assert.ok(info.sim);
const ws = new WebSocket(base.replace("http", "ws") + "/ws");
let station, clock;
ws.onmessage = (e) => {
  const v = JSON.parse(e.data);
  if (v.type === "clock") clock = v;
  else station = v;
};
const until = async (fn) => {
  for (let i = 0; i < 480; i++) {
    if (fn()) return;
    await wait(100);
  }
  throw Error(station?.error || "player timeout");
};
try {
  await until(() => station && clock);
  if (station.track.id.startsWith("yt:"))
    await send("ytClose", { instance: station.instance });
  await send("settings", { value: { ...info.settings, volume: 0 } });
  await send("pause");
  await send("ytOpen", { video: "niUlUguhDNw" }, 400);
  await send("nemo", { action: "search", query: "Noi Nay Co Anh Remix" }, 400);
  for (const [query, id] of [
    ["dạo bước hongkong 1999", "_6ZHq_nAwKc"],
    ["du bao thoi tiet hom nay mua", "i7ZyZHIY2Jw"],
  ]) {
    const { songs } = await send("nemo", { action: "search", query });
    console.log(query, songs.length, songs[0]?.title, songs[0]?.video);
    assert.equal(songs[0]?.video, id);
    const { instance } = await send("ytOpen", { video: id });
    await until(
      () => clock.instance === instance && clock.playing && clock.pos > 1,
    );
    console.log("playing", station.track.title, clock.pos, station.duration);
    await send("pause", { instance });
    await until(() => clock.instance === instance && !clock.playing);
    await send("resume", { instance: "old" }, 400);
    await send("resume", { instance });
    await until(() => clock.playing && clock.pos > 2);
    if (station.seekable) {
      await send("seek", { instance, value: 20 });
      await until(() => clock.pos > 19);
    } else {
      await send("seek", { instance, value: 20 }, 400);
      await until(() => clock.playing && clock.pos > 3);
    }
    console.log("position", clock.pos, "seekable", station.seekable);
    await send("ytClose", { instance });
    await until(() => !station.track.id.startsWith("yt:") && !clock.playing);
  }
} finally {
  if (station?.track.id.startsWith("yt:"))
    await send("ytClose", { instance: station.instance }).catch(() => {});
  ws.close();
}
