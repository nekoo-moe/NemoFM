import { readFile } from "node:fs/promises";
import { setTimeout as wait } from "node:timers/promises";
import assert from "node:assert/strict";
import { eventFor } from "./events.mjs";
const token = (await readFile("simulation.token", "utf8")).trim();
const host = "http://127.0.0.1:3792";
async function api(op, args = {}) {
  const r = await fetch(host + "/admin", {
    method: "POST",
    headers: { "x-aura": token, "Content-Type": "application/json" },
    body: JSON.stringify({ op, ...args }),
  });
  const data = await r.json();
  if (!r.ok) throw Error(data);
  return data;
}
const info = await api("info");
assert.ok(info.sim);
const ws = new WebSocket(host.replace("http", "ws") + "/ws");
let station,
  clock,
  serial = Date.now();
const banners = new Set();
ws.onmessage = (e) => {
  const s = JSON.parse(e.data);
  if (s.type === "clock") clock = s;
  else {
    station = s;
    if (s.banner) banners.add(s.banner.kind);
  }
};
const until = async (fn, label) => {
  for (let i = 0; i < 300; i++) {
    if (await fn()) return;
    await wait(200);
  }
  throw Error(label + " " + station?.error + " " + station?.notice);
};
function emit(event, user, fields = {}) {
  const row = eventFor(event, {
    common: { msgId: String(++serial) },
    user: {
      userId: String(user),
      uniqueId: ["", "linh", "minh", "hoa", "nam"][user],
    },
    ...fields,
  });
  return api("simulate", row);
}
const queue = async () => (await api("info")).youtubeQueue;
try {
  await until(() => station && clock, "init");
  if (station.track.id.startsWith("yt:"))
    await api("ytClose", { instance: station.instance });
  await api("pause");
  await api("settings", {
    value: { ...info.settings, volume: 0, provider: "Best sync", cooldown: 0 },
  });
  await api("simulate", { event: "Connected", room: String(serial) });
  for (const [i, title] of [
    "Đao của anh vừa",
    "Nội Bài",
    "Chạy Ngay Đi",
    "Nơi Này Có Anh",
  ].entries())
    await emit("chat", i + 1, { comment: "!play " + title });
  await until(async () => (await queue()).length === 4, "4 requests");
  console.log("accepted", await queue());
  await emit("follow", 4);
  await emit("share", 4);
  await emit("like", 4, { count: 200 });
  assert.equal((await queue())[2].name, "nam");
  const gift = {
    giftId: "88",
    extendedGiftInfo: { id: 88, type: 1, diamond_count: 5 },
    repeatCount: 2,
    repeatEnd: 1,
    groupId: "10",
  };
  await emit("gift", 4, gift);
  await emit("gift", 4, gift);
  assert.equal((await queue())[1].name, "nam");
  await until(
    async () => (await queue()).slice(0, 2).every((s) => s.ready),
    "preload",
  );
  assert.deepEqual(
    (await queue()).map((q) => q.ready),
    [true, true, false, false],
  );
  await api("ytNext", { instance: station.instance });
  await until(
    () => station.name === "linh" && clock.playing && clock.pos > 1,
    "first",
  );
  await emit("chat", 3, { comment: "!remove" });
  await emit("chat", 3, { comment: "!play Dạo Bước HongKong 1999" });
  await until(
    async () => (await queue()).length === 3,
    "request during playback",
  );
  await api("ytNext", { instance: station.instance });
  await until(
    () => station.name === "nam" && clock.playing && clock.pos > 1,
    "second",
  );
  await until(() => banners.has("gift"), "gift notice");
  console.log(
    "banners",
    Array.from(banners),
    "lyrics",
    station.source,
    station.lines.length,
    station.lines.some((l) => l.parts.length),
  );
  for (const key of ["search", "song", "like", "follow", "share", "gift"])
    assert.ok(banners.has(key), key);
} finally {
  if (station?.track.id.startsWith("yt:"))
    await api("ytClose", { instance: station.instance });
  await api("simulate", { event: "ended" });
  await api("settings", { value: info.settings });
  ws.close();
}
