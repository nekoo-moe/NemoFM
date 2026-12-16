// The room's gift catalog supplies the unit price. Never use fan tickets or earnings.
export function eventFor(event, d) {
  const user = String(d.user?.id ?? d.user?.userId ?? "");
  const id = String(d.common?.msgId ?? "");
  if (!/^[1-9]\d*$/.test(user) || !id || id === "0") return;
  const row = {
    event,
    user,
    name: d.user.displayId || d.user.uniqueId || d.user.nickname || "viewer",
    id,
    following: [1, 2].includes(Number(d.user?.followInfo?.followStatus)),
  };
  if (event === "chat") {
    const content = d.content ?? d.comment;
    if (typeof content !== "string") return;
    const msg = content.trim().replace(/\s+/gu, " ");
    if (!msg.startsWith("!")) return;
    return { ...row, msg };
  }
  if (event === "like")
    return Number.isSafeInteger(d.count) && d.count > 0
      ? { ...row, count: d.count }
      : undefined;
  if (event !== "gift") return row;
  const entry = d.extendedGiftInfo;
  if (!entry || !d.giftId || String(entry.id) !== String(d.giftId)) return;
  const price = Number(entry.diamond_count ?? entry.diamondCount);
  if (
    !Number.isSafeInteger(price) ||
    price <= 0 ||
    (d.gift?.diamondCount > 0 && price !== d.gift.diamondCount)
  )
    return;
  const type = Number(entry.type ?? d.gift?.type);
  if (!Number.isSafeInteger(type)) return;
  const streak = type === 1;
  if (streak && Number(d.repeatEnd) !== 1) return;
  const count = Number(d.repeatCount);
  if (
    !Number.isSafeInteger(count) ||
    count < 1 ||
    !Number.isSafeInteger(count * price)
  )
    return;
  const group = String(d.groupId ?? "");
  return {
    ...row,
    coins: price * count,
    streak:
      streak && group && group !== "0"
        ? [user, d.giftId, group].join("/")
        : null,
  };
}
