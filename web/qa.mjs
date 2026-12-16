import { chromium } from "playwright";
import { readFile, writeFile } from "node:fs/promises";
import assert from "node:assert/strict";
const token = (await readFile("simulation.token", "utf8")).trim();
const host = "http://127.0.0.1:3792";
async function op(op, fields = {}) {
  const r = await fetch(host + "/admin", {
    method: "POST",
    headers: { "content-type": "application/json", "x-aura": token },
    body: JSON.stringify({ op, ...fields }),
  });
  if (!r.ok) throw Error(await r.text());
  return r.json();
}
const sim = (user, msg) =>
  op("simulate", { user, name: user, msg, event: "chat" });
const info = await op("info");
assert.ok(info.sim);
const [song, second, third] = info.tracks;
const initial = {
  ...info.settings,
  volume: 0,
  scene: "rain",
  quality: "Balanced",
  threshold: 30,
  provider: "Local only",
  cooldown: 0,
};
const set = (v) => op("settings", { value: { ...initial, ...v } });
await set({});
for (const r of info.queue) await op("remove", { id: r.id });
await op("play", { id: song.id });
await op("seek", { value: 31 });
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  const folder = "docs/screenshots/";
  page.on("pageerror", (err) => console.error(err));
  await page.goto(host + "/overlay?metrics");
  await page.waitForSelector(".word");
  await page.evaluate(() => document.fonts.ready);
  async function shot(name, width = 1280, height = 720, delay = 700) {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(delay);
    await page.screenshot({ path: folder + name + ".jpg", quality: 92 });
  }
  await op("seek", { value: 32 });
  await shot("rain-1080", 1920, 1080);
  await op("seek", { value: 31.6 });
  await shot("rain-720");
  if (!process.argv.includes("--quick")) {
    const stats = {};
    for (const [quality, width, height] of [
      ["Low", 1280, 720],
      ["Balanced", 1920, 1080],
      ["High", 1920, 1080],
    ]) {
      await set({ quality });
      await page.setViewportSize({ width, height });
      await page.waitForTimeout(2000);
      stats[quality] = await page.evaluate(async () => {
        const el = document.querySelector(".stage");
        const before = Number(el.dataset.frame || 0);
        let times = [];
        let start = performance.now(),
          last = start;
        while (last - start < 4000) {
          const now = await new Promise(requestAnimationFrame);
          times.push(now - last);
          last = now;
        }
        times.sort((a, b) => a - b);
        return {
          updates: Number(el.dataset.frame) - before,
          frames: times.length,
          elapsed: last - start,
          p95: times[Math.floor(times.length * 0.95)],
        };
      });
    }
    await writeFile(folder + "timing.json", JSON.stringify(stats, null, 2));
    await set({ scene: "amber" });
    await op("seek", { value: 42 });
    await shot("amber-1080", 1920, 1080, 2100);
    await page.reload();
    await page.waitForSelector(".word");
    await sim("linh", "!skip");
    await sim("linh", "!skip");
    await sim("mai", "!boqua");
    await shot("vote");
    await op("add", { id: second.id });
    await op("add", { id: third.id });
    await set({ scene: "dream", capacity: 2 });
    await sim("sang", "!play test");
    await shot("dream-full", 1280, 720, 1900);
    await op("next");
    await set({ scene: "transit" });
    await shot("transit-instrumental", 1280, 720, 2000);
    await op("play", { id: song.id });
    await set({});
    await op("seek", { value: 30 });
    await page.goto(host + "/dashboard#" + token);
    await page.waitForSelector(".workspace");
    await shot("studio", 1440, 900, 1800);
    await page.getByRole("button", { name: "Audience", exact: true }).click();
    await page
      .getByText(/Disconnected/)
      .first()
      .waitFor();
    await shot("disconnected", 1440, 900);
    await page.getByRole("button", { name: "Pause", exact: true }).click();
    await page
      .getByRole("button", { name: "Play", exact: true })
      .first()
      .waitFor();
    await page
      .getByRole("button", { name: "Play", exact: true })
      .first()
      .click();
    await page.getByRole("button", { name: "Pause", exact: true }).waitFor();

    await page.goto(host + "/overlay?metrics");
    await page.waitForSelector(".word");
    await op("simulate", { event: "Disconnected" });
    await op("import", {
      id: song.id,
      text: "[00:00.00]Những ngày mưa anh vẫn nghe tiếng chuyến tàu cuối cùng lặng lẽ đi qua thành phố của chúng mình\n[01:00.00]Đêm nay 東京 · 서울 · 雨",
    });
    await op("seek", { value: 10 });
    await shot("unicode");
    await page
      .locator(".track>span")
      .evaluate(
        (el) =>
          (el.textContent =
            "Một buổi tối rất dài ở thành phố nơi chúng mình đã gặp nhau lần đầu tiên trên chuyến tàu đêm"),
      );
    await shot("title-layout");

    await op("import", {
      id: song.id,
      text: await readFile(song.id.replace(/flac$/, "lrc"), "utf8"),
    });
    await op("seek", { value: 30 });
    await op("pause");
  }
  console.log(await page.locator("body").innerText());
} finally {
  await browser.close();
}
