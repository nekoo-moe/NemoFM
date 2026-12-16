import test from "node:test";
import assert from "node:assert/strict";
import { eventFor } from "./events.mjs";
test("catalog prices, streak finalization and stable identities", () => {
  const data = {
    common: { msgId: "232" },
    user: { userId: "9876543210123456789" },
    giftId: "431",
    extendedGiftInfo: { id: 431, type: 1, diamond_count: 2 },
    repeatCount: 3,
    groupId: "19",
    fanTicketCount: 9876,
  };
  assert.equal(eventFor("gift", data), undefined);
  data.repeatEnd = 1;
  const gift = eventFor("gift", data);
  assert.equal(gift.coins, 6);
  assert.equal(gift.user, data.user.userId);
  assert.equal(gift.streak, "9876543210123456789/431/19");
  assert.equal(
    eventFor("gift", { ...data, gift: { diamondCount: 3 } }),
    undefined,
  );
  assert.equal(
    eventFor("gift", { ...data, extendedGiftInfo: null }),
    undefined,
  );
  assert.equal(
    eventFor("gift", {
      ...data,
      extendedGiftInfo: { id: 431, type: 2, diamondCount: 5 },
      repeatCount: 1,
      repeatEnd: 0,
    }).coins,
    5,
  );
  assert.equal(eventFor("like", { ...data, count: 12, total: 4000 }).count, 12);
});
test("TikTok v3 chat and reactions retain the same viewer identity", () => {
  const data = {
    common: { msgId: "134" },
    user: { id: "9876543210123456789", displayId: "viewer1", nickname: "Độ" },
    content: "!play mở lời boum",
  };
  assert.equal(eventFor("chat", data)?.msg, data.content);
  assert.equal(eventFor("chat", data)?.name, "viewer1");
  for (const event of ["like", "follow", "share"])
    assert.equal(eventFor(event, { ...data, count: 5 })?.user, data.user.id);
  assert.equal(eventFor("chat", { ...data, content: "hi" }), undefined);
  assert.equal(eventFor("chat", { ...data, common: {} }), undefined);
  assert.equal(eventFor("chat", { ...data, user: { id: "0" } }), undefined);
  assert.equal(eventFor("chat", { ...data, user: {userId: "22"}, content: undefined, comment: "!skip" })?.msg, "!skip");
});
