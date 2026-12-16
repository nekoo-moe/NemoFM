import { chromium } from "playwright";
import { readFile, writeFile } from "node:fs/promises";
import assert from "node:assert/strict";
const host = "http://127.0.0.1:3792";
const token = (await readFile("simulation.token", "utf8")).trim();
const dir = process.argv[2] || "docs/screenshots";
async function op(op, fields = {}) {
  const r = await fetch(host + "/admin", {
    method: "POST",
    headers: { "content-type": "application/json", "x-aura": token },
    body: JSON.stringify({ op, ...fields }),
  });
  assert.ok(r.ok, op);
  return r.json();
}
const info = await op("info");
assert.ok(info.sim);
const song = info.tracks.find((t) => t.title === "Qua Ô Cửa");
const id = song.id,
  original = await readFile(id.replace(/flac$/, "lrc"), "utf8");
const long =
  "[00:00.00]Đêm nay ngoài ô cửa\n[00:10.00]Những ngày mưa anh vẫn nghe tiếng chuyến tàu cuối cùng lặng lẽ đi qua thành phố của chúng mình\n[00:20.00]Để trái tim tự kể những điều chưa nói\n[00:28.00]Mùa mưa ấy";
const rich =
  '<tt><body><p begin="0s" end="6s">Chiều muộn</p><p begin="6s" end="12s"><span begin="6s" end="7s">Mư</span><span begin="7s" end="9s">a </span><span begin="9s" end="12s">xuống</span></p><p begin="12s" end="18s">Đèn phố</p></body></tt>';
const browser = await chromium.launch();
const report = [];
try {
  await op("settings", {
    value: {
      ...info.settings,
      volume: 0,
      provider: "Local only",
      scene: "rain",
    },
  });
  await op("play", { id });
  await op("pause");
  const page = await browser.newPage();
  const c = await page.context().newCDPSession(page);
  await c.send("DOM.enable");
  await c.send("CSS.enable");
  await page.goto(host + "/overlay");
  const wait = (ms) => page.waitForTimeout(ms);
  async function seek(value) {
    await op("seek", { value });
    await wait(650);
  }
  async function fonts(selector) {
    const { nodeId } = await c.send("DOM.querySelector", {
      nodeId: (await c.send("DOM.getDocument")).root.nodeId,
      selector,
    });
    const { fonts } = await c.send("CSS.getPlatformFontsForNode", { nodeId });
    assert.ok(
      fonts.length &&
        fonts.every((f) => f.familyName === "Be Vietnam Pro" && f.isCustomFont),
      JSON.stringify(fonts),
    );
    return [...new Set(fonts.map((f) => f.postScriptName))];
  }
  async function verify(label) {
    await page.evaluate(() =>
      Promise.all(
        document
          .querySelector(".verse")
          .getAnimations()
          .map((a) => a.finished),
      ),
    );
    const data = await page.evaluate(() => {
      const current = document.querySelector(".current"),
        rect = current.getBoundingClientRect();
      const rows = Array.from(
        document.querySelectorAll(".current,.neighbor,.word,.word>span"),
      ).map((el) => {
        const s = getComputedStyle(el);
        return {
          family: s.fontFamily,
          weight: s.fontWeight,
          style: s.fontStyle,
          spacing: s.letterSpacing,
          height: +(parseFloat(s.lineHeight) / parseFloat(s.fontSize)).toFixed(
            3,
          ),
        };
      });
      return {
        width: innerWidth,
        label: current.textContent,
        center: (rect.top + rect.bottom) / 2 / innerHeight,
        styles: [...new Set(rows.map((r) => JSON.stringify(r)))].map((x) =>
          JSON.parse(x),
        ),
        fits:
          current.scrollWidth <= current.clientWidth + 1 &&
          document.querySelector(".following").getBoundingClientRect().bottom <
            document.querySelector(".record").getBoundingClientRect().top,
      };
    });
    assert.ok(
      data.fits && Math.abs(data.center - 0.395) < 0.001,
      JSON.stringify(data),
    );
    for (const row of data.styles) {
      assert.equal(row.style, "normal");
      assert.equal(row.spacing, "normal");
      assert.equal(row.weight, "700");
      assert.equal(row.height, 1.333);
      assert.ok(row.family.startsWith('"Be Vietnam Pro"'));
    }
    report.push({
      ...data,
      label,
      active: await fonts(
        (await page.locator(".word").count()) ? ".word" : ".current",
      ),
      previous: await fonts(".prior"),
      upcoming: await fonts(".following .neighbor"),
    });
  }
  for (const [width, height] of [
    [1920, 1080],
    [1280, 720],
  ]) {
    await page.setViewportSize({ width, height });
    await op("import", { id, text: original });
    await seek(31.9);
    await page.evaluate(() => document.fonts.ready);
    await verify("word");
    await op("resume");
    await page.waitForSelector(".air .on");
    await wait(120);
    await page.screenshot({
      path: dir + "/rain-" + height + ".jpg",
      quality: 95,
    });
    await seek(34.9);
    const samples = await page.evaluate(async () => {
      const samples = [],
        start = performance.now();
      while (performance.now() - start < 1200) {
        await new Promise(requestAnimationFrame);
        const e = document.querySelector(".current");
        samples.push({
          word: e.querySelector(".word")?.firstChild?.textContent,
          style: getComputedStyle(e).fontStyle,
          family: getComputedStyle(e).fontFamily,
          edge: parseFloat(
            e
              .querySelector(".word:last-of-type")
              ?.style.getPropertyValue("--edge-lit"),
          ),
          mask: getComputedStyle(e.querySelector(".word>span")).maskImage,
        });
      }
      return samples;
    });
    assert.ok(
      samples.every(
        (x) =>
          x.style === "normal" &&
          x.family.startsWith('"Be Vietnam Pro"') &&
          x.mask.includes("gradient"),
      ),
    );
    assert.deepEqual([...new Set(samples.map((x) => x.word))], ["Mình", "Một"]);
    assert.ok(new Set(samples.map((x) => x.edge)).size > 3);
    await verify("next line");
    await op("pause");
    await op("import", { id, text: long });
    await seek(13);
    await verify("long");
    await page.screenshot({
      path: dir + "/long-" + height + ".jpg",
      quality: 95,
    });
    await op("import", { id, text: rich });
    await seek(8);
    assert.equal(
      await page.locator(".word-group").first().locator(".word").count(),
      2,
    );
    await verify("syllable");
    const stops = await page
      .locator(".word")
      .evaluateAll((els) =>
        els.map((el) => parseFloat(el.style.getPropertyValue("--edge-lit"))),
      );
    assert.ok(
      stops[0] === 140 && stops[1] > 0 && stops[1] < 100 && stops[2] === -20,
    );
  }
  await writeFile(dir + "/typography.json", JSON.stringify(report, null, 2));
  console.log("Verified", report.length, "states", report[0]);
} finally {
  await op("pause");
  await op("import", { id, text: original });
  await browser.close();
}
