import { chromium } from "playwright";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
const host = "http://127.0.0.1:3792";
const token = (await readFile("simulation.token", "utf8")).trim();
const api = async (op, data = {}) => {
  const r = await fetch(host + "/admin", {
    method: "POST",
    headers: { "x-aura": token, "content-type": "application/json" },
    body: JSON.stringify({ op, ...data }),
  });
  assert.ok(r.ok);
  return r.json();
};
const info = await api("info");
assert.ok(info.sim);
await api("settings", { value: { ...info.settings, volume: 0 } });
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
try {
  await page.goto(host + "/dashboard#" + token);
  await page.locator("nav button", { hasText: "YouTube Music" }).click();
  const box = page.getByRole("searchbox");
  await box.fill("dự báo thời tiết");
  await page.waitForTimeout(420);
  await box.fill("đạo của anh vừa");
  await box.press("Enter");
  const row = page.locator(".nemo .row").first();
  await row.getByText("Đao Của Anh Vừa", { exact: false }).waitFor();
  console.log("matched", await row.innerText());
  assert.equal(await page.locator(".nemo iframe").count(), 0);
  await row.getByRole("button", { name: "Phát", exact: true }).click();
  await page
    .locator(".transport")
    .getByText("Tạm dừng")
    .waitFor({ timeout: 65000 });
  await page.waitForFunction(
    () => Number(document.querySelector('[aria-label="Tua"]')?.value) > 2,
  );
  await page.screenshot({
    path: "docs/screenshots/nemomusic.jpg",
    quality: 88,
  });
  console.log("UI player reached", await page.getByLabel("Tua").inputValue());
  await page.locator(".transport").getByText("Tạm dừng").click();
  await page.locator(".transport").getByText("Tiếp tục").waitFor();
  await page.reload();
  await page.locator(".transport").getByText("Tiếp tục").waitFor();
  console.log("PASS search, playback, pause and reload");
} finally {
  const close = page.locator(".transport").getByText("Đóng", { exact: true });
  if (await close.isVisible()) await close.click();
  await browser.close();
}
