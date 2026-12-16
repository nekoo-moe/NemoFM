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
