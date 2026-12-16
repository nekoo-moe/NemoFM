import { chromium } from "playwright";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
const browser = await chromium.launch();
const url = "http://127.0.0.1:3792";
const token = (await readFile("simulation.token", "utf8")).trim();
const page = await browser.newPage();
try {
  for (const [name, selector] of Object.entries({
    lyrics: ".word",
    "now-playing": ".record",
    queue: "aside",
    visualizer: ".meter",
    notifications: ".notice",
  })) {
    await page.goto(url + "/overlay/" + name);
    await page.waitForSelector(".stage");
    if (name === "notifications")
      await fetch(url + "/admin", {
        method: "POST",
        headers: { "content-type": "application/json", "x-aura": token },
        body: JSON.stringify({
          op: "simulate",
          event: "chat",
          user: "qa",
          name: "Operator",
          msg: "!now",
        }),
      });
    await page.waitForSelector(selector, { timeout: 5000 });
    assert.equal(await page.locator(".scene,video,audio").count(), 0);
    assert.equal(
      await page
        .locator(".stage")
        .evaluate((el) => getComputedStyle(el).backgroundColor),
      "rgba(0, 0, 0, 0)",
    );
    console.log("PASS", name);
  }
} finally {
  await browser.close();
}
