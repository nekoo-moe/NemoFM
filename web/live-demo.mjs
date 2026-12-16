// Timed rehearsal against the isolated --simulate server. No TikTok connection.
import { readFile, access } from "node:fs/promises";
import { setTimeout as wait } from "node:timers/promises";
import { eventFor } from "./events.mjs";
const host = "http://127.0.0.1:3792";
const key = (await readFile("simulation.token", "utf8")).trim();
async function api(op, params = {}) {
  const r = await fetch(host + "/admin", {
    method: "POST",
    headers: { "x-aura": key, "content-type": "application/json" },
    body: JSON.stringify({ op, ...params }),
    signal: AbortSignal.timeout(7000),
  });
  const data = await r.json();
  if (!r.ok) throw Error(String(data));
  return data;
}
const before = await api("info");
if (
  !before.sim ||
  before.platform !== "Disconnected" ||
  before.youtubeQueue.length
)
  throw Error("Need an idle simulation server");
const ws = new WebSocket("ws://127.0.0.1:3792/ws");
let owned = false,
  state,
  clock,
  serial = Date.now(),
  done = false,
  lastTitle = "",
  lastBanner = "";
const start = Date.now();
const elapsed = () => Math.floor((Date.now() - start) / 1000);
const log = (...args) => console.log(elapsed(), ...args);
ws.onclose = () => (done = true);
ws.onmessage = (e) => {
  const x = JSON.parse(e.data);
  if (x.type === "clock") {
    clock = x;
    return;
  }
  state = x;
  const title = x.track.title + " · " + x.name;
  if (lastTitle !== title) {
    log("track", title);
    lastTitle = title;
  }
  const banner = JSON.stringify(x.banner);
  if (x.banner && banner !== lastBanner)
    log(
      "overlay",
      x.banner.kind,
      x.banner.name,
      x.banner.title || x.banner.text,
      x.banner.position || "",
    );
  lastBanner = banner;
};
const people =
  "linh.chill minhtrang kai.music moka_05 haan minh.anh ca.phe kem.dau bao.ngoc nam_97 thaovy neon.sky meo.mun kiet_le gao.nho nhatminh heo_con summer.ng".split(
    " ",
  );
const songs = [
  "Đao Của Anh Vừa",
  "Nội Bài",
  "Chạy Ngay Đi",
  "Nơi Này Có Anh",
  "Dạo Bước HongKong 1999",
  "dự báo thời tiết hôm nay mưa",
  "Chúng Ta Của Tương Lai",
  "Có Chắc Yêu Là Đây",
  "Mất Kết Nối",
  "Hẹn Một Mai",
  "Blinding Lights",
  "Shape of You",
  "Die With A Smile",
  "Chìm Sâu",
  "Tháng Tư Là Lời Nói Dối Của Em",
  "Sóng Gió",
  "Bạc Phận",
  "505 Arctic Monkeys",
];
async function emit(kind, i, fields = {}) {
  const row = eventFor(kind, {
    common: { msgId: String(++serial) },
    user: { userId: String(710000 + i), uniqueId: people[i] },
    ...fields,
  });
  if (!row) throw Error("bad event");
  await api("simulate", row);
}
const request = (i) => emit("chat", i, { comment: "!play " + songs[i] });
const gift = (i, count) =>
  emit("gift", i, {
    giftId: "88",
    extendedGiftInfo: { id: 88, type: 1, diamond_count: 1 },
    repeatCount: count,
    repeatEnd: 1,
    groupId: String(++serial),
  });
const likes = (i, count) => emit("like", i, { count });
let previous = "",
  wasPlaying = false,
  started = false,
  changedAt = 0,
  instance = "";
async function inspect() {
  const info = await api("info");
  const q = info.youtubeQueue;
  const order = q
    .map((x) => x.name + (x.ready ? "*" : x.failed ? "!" : ""))
    .join(" ");
  if (order !== previous) {
    log("queue", order);
    previous = order;
  }
  if (info.platform === "Disconnected") {
    done = true;
    return;
  }
  if (!started && q[0]?.ready) {
    await api("ytNext", { instance: state.instance });
    started = true;
  }
  if (state.instance !== instance) {
    instance = state.instance;
    changedAt = elapsed();
    wasPlaying = false;
  }
  if (clock?.playing) wasPlaying = true;
  if (started && elapsed() - changedAt > 7 && !state.track.id.startsWith("yt:"))
    done = true;
  return q;
}
try {
  for (let n = 0; n < 80 && (!state || !clock); n++) await wait(100);
  if (!state || !clock || clock.playing || state.track.id.startsWith("yt:"))
    throw Error("Simulation not paused");
  const settings = {
    ...before.settings,
    volume: 12,
    provider: "Best sync",
    threshold: 30,
    percent: 0,
    cooldown: 15,
    capacity: 25,
  };
  if (
    process.argv[2] &&
    /^wallpapers\/[a-f\d-]+\.(mp4|webm)$/.test(process.argv[2])
  ) {
    await access(process.argv[2]);
    settings.scene = process.argv[2];
  }
  await api("settings", { value: settings });
  owned = true;
  await api("simulate", { event: "Connected", room: String(start) });
  const actions = [
    [0, () => request(0)],
    [4, () => request(1)],
    [9, () => request(2)],
    [14, () => request(3)],
    [19, () => request(4)],
    [23, () => request(5)],
    [25, () => emit("follow", 4)],
    [28, () => emit("share", 4)],
    [31, () => likes(4, 120)],
    [35, () => likes(4, 80)],
    [40, () => gift(4, 4)],
    [44, () => gift(4, 6)],
    [49, () => request(6)],
    [55, () => request(7)],
    [61, () => emit("follow", 4)],
    [63, () => likes(4, 87)],
  ];
  for (let t = 72; t < 870; t += 64) {
    const i = (8 + (t - 72) / 64) % people.length;
    for (let v = 0; v < settings.threshold; v++)
      actions.push([
        t + v / 3,
        async () => {
          if (clock.playing && wasPlaying && elapsed() - changedAt > 30)
            await emit("chat", (i + v + 4) % people.length, {
              comment: "!skip",
            });
        },
      ]);
    actions.push(
      [t + 12, () => request(i)],
      [t + 19, () => emit("follow", i)],
      [t + 23, () => emit("share", i)],
      [t + 27, () => likes(i, 156)],
      [t + 31, () => likes(i, 44)],
      [t + 36, () => gift(i, 10)],
      [t + 42, () => likes((i + 3) % 18, 69)],
      [t + 47, () => emit("share", (i + 4) % 18)],
      [t + 51, () => emit("follow", (i + 5) % 18)],
      [t + 57, () => gift((i + 6) % 18, 3)],
    );
  }
  let viewers = -1;
  const deadline = Number(process.env.DEMO_END_MS || start + 900000);
  while (!done && Date.now() < deadline && elapsed() < 900) {
    const t = elapsed();
    if (Math.floor(t / 8) !== viewers) {
      viewers = Math.floor(t / 8);
      await api("simulate", {
        event: "viewers",
        count: Math.round(84 + Math.min(220, t) + 28 * Math.sin(t / 17)),
      });
    }
    while (actions.length && actions[0][0] <= t) {
      const [, action] = actions.shift();
      await action().catch((e) => log(e.message));
    }
    await inspect();
    await wait(950);
  }
} finally {
  if (owned) {
    if (state.track.id.startsWith("yt:"))
      await api("ytClose", { instance: state.instance }).catch(() => {});
    await api("simulate", { event: "ended" }).catch(() => {});
    await api("settings", { value: before.settings }).catch(() => {});
  }
  ws.close();
  log("done");
}
