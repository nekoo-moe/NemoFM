import { memo, useEffect, useRef, useState } from "react";
import { displayTime } from "./clock.ts";

type Song = {
  video: string;
  title: string;
  artist: string;
  album: string;
  duration: number;
};
type Playlist = { title: string; id: string };
type ResponseData = {
  connected?: boolean;
  songs?: Song[];
  playlists?: Playlist[];
  instance?: string;
};
async function call(
  token: string,
  op: string,
  params: object = {},
): Promise<ResponseData> {
  const response = await fetch("/admin", {
    method: "POST",
    headers: { "x-aura": token, "Content-Type": "application/json" },
    body: JSON.stringify({ op, ...params }),
  });
  const data = await response.json();
  if (!response.ok)
    throw new Error(typeof data === "string" ? data : "Request failed");
  return data;
}
export const NemoMusic = memo(function NemoMusic({
  token,
  active,
  queued,
  enqueue,
}: {
  token: string;
  active: string;
  queued: { video: string }[];
  enqueue: (video: string) => void;
}) {
  const [connected, connect] = useState(false),
    [busy, setBusy] = useState(""),
    [message, report] = useState(""),
    [songs, show] = useState<Song[]>([]),
    [lists, setLists] = useState<Playlist[]>([]),
    [query, setQuery] = useState(""),
    [opening, setOpening] = useState("");
  const version = useRef(0),
    timer = useRef<number | undefined>(undefined),
    pending = useRef(Promise.resolve()),
    last = useRef("");
  function cancel() {
    window.clearTimeout(timer.current);
    version.current++;
    last.current = "";
    show([]);
    setLists([]);
    report("");
  }
  function catalog(action: string, q = "") {
    cancel();
    if (action !== "search") setQuery("");
    const current = version.current;
    last.current = q;
    setBusy(action);
    pending.current = pending.current.then(async () => {
      if (current !== version.current) return;
      try {
        const data = await call(token, "nemo", { action, query: q });
        if (current !== version.current) return;
        if (typeof data.connected === "boolean") connect(data.connected);
        if (data.playlists) {
          setLists(data.playlists);
          if (!data.playlists.length) report("Không có danh sách phát.");
        }
        if (data.songs) {
          show(data.songs);
          if (!data.songs.length)
            report(
              "Không tìm thấy bản gốc phù hợp. Thử nhập tên bài hoặc nghệ sĩ.",
            );
        }
      } catch (error) {
        if (current === version.current) {
          last.current = "";
          report(String(error));
        }
      } finally {
        if (current === version.current) setBusy("");
      }
    });
  }
  useEffect(() => {
    catalog("status");
    return () => {
      version.current++;
      window.clearTimeout(timer.current);
    };
  }, [token]);
  async function open(song: Song) {
    if (opening) return;
    setOpening(song.video);
    report("");
    try {
      await call(token, "ytOpen", { video: song.video });
    } catch (e) {
      report(String(e));
    } finally {
      setOpening("");
    }
  }
  const clean = (v: string) => v.trim().replace(/\s+/g, " ");
  const locked = busy === "login" || busy === "status";
  return (
    <section className="nemo">
      <h2>YouTube Music</h2>
      <p>
        NemoMusic · {connected ? "Đã đăng nhập" : "Chưa đăng nhập"} · Chỉ bản
        gốc
      </p>
      <div className="actions">
        <button disabled={locked} onClick={() => catalog("login")}>
          {connected ? "Đăng nhập lại" : "Đăng nhập"}
        </button>
        <button
          disabled={locked || !connected}
          onClick={() => catalog("liked")}
        >
          Đã thích
        </button>
        <button
          disabled={locked || !connected}
          onClick={() => catalog("playlists")}
        >
          Danh sách phát
        </button>
      </div>
      <form
        onSubmit={(e) => {
          e.preventDefault();
          const q = clean(query);
          if (q && q !== last.current) catalog("search", q);
        }}
      >
        <input
          type="search"
          aria-label="Tìm nhạc"
          placeholder="Tên bài hát hoặc nghệ sĩ, có dấu hoặc không dấu"
          value={query}
          disabled={locked}
          required
          maxLength={160}
          onChange={(e) => {
            const v = e.target.value;
            setQuery(v);
            cancel();
            setBusy("");
            const q = clean(v);
            if (q.length >= 2)
              timer.current = window.setTimeout(
                () => catalog("search", q),
                360,
              );
          }}
        />
        <button disabled={locked || !clean(query)}>Tìm</button>
      </form>
      {busy && (
        <p role="status">
          {busy === "login"
            ? "Hoàn tất đăng nhập trong cửa sổ NemoMusic…"
            : busy === "search"
              ? "Đang tìm…"
              : "Đang tải…"}
        </p>
      )}
      {message && <p role="status">{message}</p>}
      {lists.map((p) => (
        <div className="row" key={p.id}>
          <span>{p.title}</span>
          <button onClick={() => catalog("playlist", p.id)}>Xem bài hát</button>
        </div>
      ))}
      {songs.map((song) => (
        <div className="row" key={song.video}>
          <span>
            {song.title}
            <small>
              {song.artist}
              {song.album && song.album !== song.title
                ? " · " + song.album
                : ""}
              {song.duration > 0 ? " · " + displayTime(song.duration) : ""}
            </small>
          </span>
          <button
            disabled={queued.some((q) => q.video === song.video)}
            onClick={() => enqueue(song.video)}
          >
            + Hàng đợi
          </button>
          <button
            disabled={!!opening}
            className={active === "yt:" + song.video ? "selected" : ""}
            onClick={() => open(song)}
          >
            {opening === song.video
              ? "Đang mở…"
              : active === "yt:" + song.video
                ? "Phát lại"
                : "Phát"}
          </button>
        </div>
      ))}
    </section>
  );
});
