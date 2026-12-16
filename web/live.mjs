import { eventFor } from "./events.mjs";
import {
  TikTokLiveConnection,
  WebcastEvent,
  ControlEvent,
} from "tiktok-live-connector";
const username = process.argv[2];
if (!username) throw Error("Missing channel");
const emit = (event, data = {}) =>
  process.stdout.write(JSON.stringify({ event, ...data }) + "\n");
let backoff = 1000;
async function run() {
  const live = new TikTokLiveConnection(username, {
    processInitialData: false,
    enableExtendedGiftInfo: true,
  });
  let closed = false;
  function retry() {
    if (closed) return;
    closed = true;
    emit("Reconnecting");
    live.removeAllListeners();
    live.on("error", () => {});
    Promise.resolve(live.disconnect()).catch((e) => console.error(e.message));
    setTimeout(run, backoff);
    backoff = Math.min(60000, backoff * 2);
  }
  live.on(ControlEvent.DISCONNECTED, retry);
  live.on(ControlEvent.ERROR, (e) => console.error(e.message));
  let room;
  const pending = [];
  function dispatch(event, data) {
    if (closed) return;
    if (!room) {
      pending.push([event, data]);
      return;
    }
    if (event === "viewers")
      return emit(event, { count: Number(data.total ?? data.viewerCount ?? 0) });
    const row = eventFor(event, data);
    if (row) emit(event, row);
  }
  for (const [kind, event] of Object.entries({
    CHAT: "chat",
    GIFT: "gift",
    LIKE: "like",
    FOLLOW: "follow",
    SHARE: "share",
    ROOM_USER: "viewers",
  })) {
    live.on(WebcastEvent[kind], (d) => dispatch(event, d));
  }
  live.on(WebcastEvent.STREAM_END, () => {
    closed = true;
    emit("ended");
    live.removeAllListeners();
    live.on("error", () => {});
    void live.disconnect();
  });
  try {
    const state = await live.connect();
    if (!closed) {
      room = String(state.roomId || live.roomId || "");
      if (!room || room === "0") throw Error("Missing room ID");
      emit("Connected", { room });
      for (const [event, data] of pending) dispatch(event, data);
      pending.length = 0;
      backoff = 1000;
    }
  } catch (e) {
    console.error(e.message);
    retry();
  }
}
run();
