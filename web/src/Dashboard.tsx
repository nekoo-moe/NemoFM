import { NemoMusic } from "./NemoMusic";
import { Sucrose } from "./Sucrose";
import React, { useEffect, useState } from "react";
import { Logo, timeline, type Station, type Track } from "./main";
import { displayTime } from "./clock.ts";
import "./desk.css";
type Config = {
  scene: string;
  revision: number;
  quality: string;
  provider: string;
  offset: number;
  offsets: Record<string, number>;
  volume: number;
  device: string;
  threshold: number;
  percent: number;
  capacity: number;
  cooldown: number;
  max_seconds: number;
  safe: number;
  repeat: boolean;
  normalize: boolean;
  shuffle: boolean;
  centered: boolean;
  blocked: string[];
  banned: string[];
  artists: string[];
  moderators: string[];
};
type Info = {
  youtubeQueue: {
    name?: string;
    video: string;
    title: string;
    artist: string;
    ready: boolean;
    failed: boolean;
  }[];
  tracks: Track[];
  settings: Config;
  devices: string[];
  queue: { priority: number; user: string; name: string; id: string }[];
  sim: boolean;
  platform: string;
  logs: string[];
  cpu: number;
  memory: number;
  viewers: number;
  loading: boolean;
};
const url = location.origin + "/overlay";
const scenes: Record<string, string> = {
  rain: "Rainy Window",
  amber: "Amber Rain",
  dream: "Dreamscape",
  transit: "Midnight Transit",
};
export function Dashboard({ s, online }: { s: Station; online: boolean }) {
  const [key, setKey] = useState(
    location.hash.slice(1) || sessionStorage.getItem("key") || "",
  );

  const [info, setInfo] = useState<Info>(),
    [tab, setTab] = useState("Studio"),
    [error, show] = useState(""),
    [query, search] = useState(""),
    [time, update] = useState(0),
    [guides, toggle] = useState(false);
  const headers = { "x-aura": key };
  async function send(op: string, fields: object = {}) {
    try {
      const res = await fetch("/admin", {
        method: "POST",
        headers: { ...headers, "content-type": "application/json" },
        body: JSON.stringify({ op, ...fields }),
      });
      if (res.status === 401) {
        setKey("");
        setInfo(undefined);
        sessionStorage.removeItem("key");
      }
      const data = await res.json();
      if (!res.ok) throw Error(data);
      if (op === "info") setInfo(data);
      else {
        show("");
        await send("info");
      }
    } catch (e) {
      show(String(e));
    }
  }
  useEffect(() => {
    if (!key) return;
    sessionStorage.setItem("key", key);
    history.replaceState(null, "", "/dashboard");
    void send("info");
    const poll = setInterval(() => send("info"), 2500),
      clock = setInterval(() => update(timeline.read(performance.now())), 300);
    return () => {
      clearInterval(poll);
      clearInterval(clock);
    };
  }, [key]);
  if (!key || !info)
    return (
      <div className="desk login">
        <Logo />
        <form
          onSubmit={(e) => {
            e.preventDefault();
            setKey(String(new FormData(e.currentTarget).get("key")));
          }}
        >
          <input
            name="key"
            type="password"
            placeholder="Station key"
            required
          />
          <button>Unlock studio</button>
        </form>
        {error}
      </div>
    );
  const c = info.settings,
    id = s.track.id;
  const save = (changes: Partial<Config>) =>
    send("settings", { value: { ...c, ...changes } });
  const select = (
    k: "quality" | "provider" | "device",
    name: string,
    items: string[],
  ) => (
    <label>
      {name}
      <select value={c[k]} onChange={(e) => save({ [k]: e.target.value })}>
        {items.map((i) => (
          <option value={i} key={i}>
            {i || "System default"}
          </option>
        ))}
      </select>
    </label>
  );
  const check = (
    k: "repeat" | "shuffle" | "normalize" | "centered",
    name: string,
  ) => (
    <label>
      {name}
      <input
        type="checkbox"
        checked={c[k]}
        onChange={() => save({ [k]: !c[k] })}
      />
    </label>
  );
  const num = (
    k:
      | "threshold"
      | "percent"
      | "capacity"
      | "cooldown"
      | "max_seconds"
      | "offset"
      | "safe"
      | "track",
    name: string,
  ) => {
    const v = k === "track" ? c.offsets[id] || 0 : c[k];
    return (
      <label>
        {name}
        <input
          key={k + v + id}
          type="number"
          defaultValue={v}
          onBlur={(e) => {
            const n = Number(e.target.value);
            if (n !== v)
              save(
                k === "track"
                  ? { offsets: { ...c.offsets, [id]: n } }
                  : { [k]: n },
              );
          }}
        />
      </label>
    );
  };
  const play = timeline.tick?.playing;
  const control = (op: string, value?: number) =>
    send(op, { instance: s.instance, value });
  const results = info.tracks.filter((t) =>
    (t.title + " " + t.artist).toLowerCase().includes(query.toLowerCase()),
  );
  const file = (
    name: string,
    accept: string,
    fn: (f: File) => Promise<unknown>,
  ) => (
    <label className="upload">
      {name}
      <input
        type="file"
        accept={accept}
        onChange={(e) => {
          const f = e.target.files?.[0];
          if (f) fn(f).catch((e) => show(String(e)));
          e.target.value = "";
        }}
      />
    </label>
  );
  return (
    <div className="desk">
      <nav>
        <Logo />
        {[
          "Studio",
          "YouTube Music",
          "Broadcast",
          "Lyrics",
          "Audience",
          "System",
        ].map((t) => (
          <button
            key={t}

            className={tab === t ? "selected" : ""}
            onClick={() => setTab(t)}
          >
            {t}
          </button>
        ))}
        <span>
          {info.sim ? "Simulation · " : ""}
          {online ? "Engine online" : "Reconnecting"}
        </span>
        <a href="/overlay" target="_blank">
          Open overlay ↗
        </a>
      </nav>
      <div className="workspace">
        <div className="left">
          <iframe
            title="Program"
            src={"/overlay" + (guides ? "?guides" : "")}
          />
          <div className="bar">
            <span>PROGRAM &nbsp; / &nbsp; 16:9</span>
            <button onClick={() => toggle(!guides)}>
              {guides ? "Hide guides" : "Safe area"}
            </button>
            <button
              onClick={() =>
                navigator.clipboard
                  .writeText(url)
                  .then(() => show("Overlay URL copied"))
                  .catch((e) => show(String(e)))
              }
            >
              Copy OBS URL
            </button>
          </div>
          {!!info.youtubeQueue?.length && (
            <>
              <h3>
                YouTube Music · {info.youtubeQueue.length}
                <button onClick={() => control("ytNext")}>
                  {id.startsWith("yt:") ? "Bài tiếp" : "Phát hàng đợi"}
                </button>
              </h3>
              {info.youtubeQueue.map((song, i) => (
                <div key={song.video} className="row">
                  <span>
                    {i + 1}. {song.title}
                    <small>
                      {song.name && "@" + song.name + " · "}
                      {song.artist} ·{" "}
                      {song.ready
                        ? "Đã tải trước"
                        : song.failed
                          ? "Thử lại khi phát"
                          : i < 2
                            ? "Đang tải trước…"
                            : "Đang chờ"}
                    </small>
                  </span>
                  <button
                    onClick={() => send("ytRemove", { video: song.video })}
                  >
                    Bỏ
                  </button>
                </div>
              ))}
            </>
          )}
          <h3>
            Request queue{" "}
            <small>
              {info.queue.length} / {c.capacity}
            </small>
          </h3>
          {!info.queue.length && (
            <p>No pending requests. Library rotation is active.</p>
          )}
          {info.queue.map((r, i) => (
            <div key={r.id} className="row">
              <span>
                {i + 1}　{info.tracks.find((t) => t.id === r.id)?.title}　
                {r.name}{" "}
                {r.user && ["Standard", "Priority", "Express"][r.priority]}
              </span>
              <button
                disabled={!i || !!r.user || !!info.queue[i - 1]?.user}
                onClick={() => send("up", { id: r.id })}
              >
                Move up
              </button>
              <button onClick={() => send("remove", { id: r.id })}>
                Remove
              </button>
            </div>
          ))}
        </div>
        <div className="right">
          {(error || s.error) && (
            <button className="error" onClick={() => show("")}>
              {error || s.error}
            </button>
          )}
          {tab === "YouTube Music" && (
            <NemoMusic
              token={key}
              active={id}
              queued={info.youtubeQueue || []}
              enqueue={(video) => send("ytAdd", { video })}
            />
          )}
          {tab === "Studio" && (
            <>
              <h2>
                Music library{" "}
                <button onClick={() => send("scan")}>Rescan</button>
              </h2>
              <input
                type="search"
                placeholder="Search title or artist"
                value={query}
                onChange={(e) => search(e.target.value)}
              />
              {!results.length && <p>No matching tracks</p>}
              {results.map((t) => (
                <div className="row" key={t.id}>
                  <span>
                    {t.title}
                    <small>
                      {t.artist}　{displayTime(t.duration)}
                    </small>
                  </span>
                  <button
                    disabled={c.banned.includes(t.id)}
                    onClick={() => send("play", { id: t.id })}
                  >
                    {id === t.id ? "Restart" : "Play"}
                  </button>
                  <button
                    disabled={
                      id === t.id ||
                      info.queue.some((q) => q.id === t.id) ||
                      c.banned.includes(t.id)
                    }
                    onClick={() => send("add", { id: t.id })}
                  >
                    + Queue
                  </button>
                </div>
              ))}
              <h3>Playback</h3>
              {check("repeat", "Repeat current track")}
              {check("shuffle", "Shuffle rotation")}
              {check("normalize", "RMS normalization")}
              {select("device", "Output", ["", ...info.devices])}
              {file("Queue playlist · M3U", ".m3u,.m3u8", async (f) =>
                send("playlist", { text: await f.text() }),
              )}
            </>
          )}
          {tab === "Broadcast" && (
            <>
              <h2>Scene</h2>
              <div className="scenes">
                {Object.entries(scenes).map(([k, v]) => (
                  <button
                    key={k}
                    className={c.scene === k ? "selected" : ""}
                    onClick={() => send("scene", { scene: k })}
                  >
                    <img src={"/" + k + ".jpg"} />
                    {v}
                  </button>
                ))}
              </div>
              {file(
                "Import scene · JPEG or MP4",
                "image/jpeg,video/mp4",
                async (f) => {
                  const r = await fetch("/upload", {
                    method: "POST",
                    headers,
                    body: f,
                  });
                  if (!r.ok) throw Error("Upload failed");
                  await send("scene", { scene: await r.text() });
                },
              )}
              <button onClick={() => send("scene", { scene: "custom.mp4" })}>
                Use imported MP4
              </button>
              <Sucrose
                stationKey={key}
                scene={c.scene}
                apply={async (scene) => {
                  await send("scene", { scene });
                }}
              />
              {select("quality", "Rendering", ["Low", "Balanced", "High"])}
              {num("safe", "Side margins (%)")}
              {check("centered", "Center lyrics")}
              <p>Low · 720p30　 Balanced · 1080p30　 High · 1080p60</p>
            </>
          )}
          {tab === "Lyrics" && (
            <>
              <h2>Lyrics</h2>
              <p>
                Best sync · Better Lyrics TTML, AMLL, QQ, Kugou, LRCLIB và lời
                cục bộ. Ưu tiên lời có thời gian từng âm tiết.
              </p>
              {select("provider", "Priority", [
                "Local first",
                "Local only",
                "LRCLIB first",
                "LRCLIB only",
                "Best sync",
              ])}
              <p>
                {info.loading ? "Searching…" : s.source} · {s.lines.length}{" "}
                lines
              </p>
              {num("offset", "Global offset (ms)")}
              {num("track", "Song offset (ms)")}
              {file("Import for this track", ".txt,.lrc,.ttml", async (f) =>
                send("import", { id, text: await f.text() }),
              )}
              <p>
                Positive offsets advance the text. Plain lyrics stay untimed.
              </p>
              {s.lines.map((l, i) => (
                <div className="row" key={i}>
                  <span>{l.text}</span>
                  {l.start >= 0 && (
                    <button onClick={() => send("seek", { value: l.start })}>
                      {displayTime(l.start)}
                    </button>
                  )}
                </div>
              ))}
            </>
          )}
          {tab === "Audience" && (
            <>
              <h2>TikTok LIVE</h2>
              <p>
                {info.platform} · {info.viewers} viewers
              </p>
              {info.sim ? (
                <>
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      const d = new FormData(e.currentTarget);
                      send("simulate", {
                        event: "chat",
                        name: d.get("user"),
                        user: d.get("user"),
                        msg: d.get("msg"),
                      });
                    }}
                  >
                    <input name="user" required placeholder="Viewer ID" />
                    <input name="msg" required placeholder="!play …" />
                    <button>Simulate</button>
                  </form>
                  {["Connected", "Disconnected", "failure"].map((event) => (
                    <button
                      key={event}
                      onClick={() => send("simulate", { event })}
                    >
                      {event === "failure" ? "Provider failure" : event}
                    </button>
                  ))}
                </>
              ) : (
                <form
                  onSubmit={(e) => {
                    e.preventDefault();
                    send("connect", {
                      name: new FormData(e.currentTarget).get("channel"),
                    });
                  }}
                >
                  <input
                    name="channel"
                    placeholder="Channel username"
                    required
                  />
                  <button>Connect</button>
                  <button
                    type="button"
                    onClick={() => send("connect", { name: "" })}
                  >
                    Disconnect
                  </button>
                </form>
              )}
              <h3>Request rules</h3>
              <p>
                Follow + share + 200 likes · Standard once per LIVE. Gifts · 2
                coins Priority / 5 Express. Moderator IDs can request without
                eligibility. Track limits still apply.
              </p>
              {(["artists", "moderators"] as const).map((field) => (
                <label key={field}>
                  {field === "artists" ? "Blocked artists" : "Moderator IDs"}
                  <input
                    key={c[field]?.join()}
                    defaultValue={c[field]?.join()}
                    placeholder="Comma separated"
                    onBlur={(e) =>
                      save({
                        [field]: e.target.value
                          .split(",")
                          .map((v) => v.trim())
                          .filter(Boolean),
                      })
                    }
                  />
                </label>
              ))}
              {num("threshold", "Số tin nhắn !skip để chuyển bài")}
              <p>
                Một người có thể gửi nhiều lần. Mỗi tin nhắn chỉ được tính một
                lần.
              </p>
              {num("percent", "Viewer percentage")}
              {num("capacity", "Queue limit")}
              <p>Giới hạn phát · 6 phút mỗi bài</p>
              {num("cooldown", "Cooldown (s)")}
              <label>
                Blocked IDs
                <input
                  key={c.blocked.join()}
                  defaultValue={c.blocked.join()}
                  placeholder="Comma separated"
                  onBlur={(e) =>
                    save({
                      blocked: e.target.value
                        .split(",")
                        .map((v) => v.trim())
                        .filter(Boolean),
                    })
                  }
                />
              </label>
              {info.tracks.map((t) => (
                <label key={t.id}>
                  Allow {t.title}
                  <input
                    type="checkbox"
                    checked={!c.banned.includes(t.id)}
                    onChange={(e) =>
                      save({
                        banned: e.target.checked
                          ? c.banned.filter((x) => x !== t.id)
                          : [...c.banned, t.id],
                      })
                    }
                  />
                </label>
              ))}
            </>
          )}
          {tab === "System" && (
            <>
              <h2>Engine health</h2>
              <p>
                CPU {info.cpu?.toFixed(1)}%　 RAM{" "}
                {Math.round(info.memory / 1048576)} MiB　 RTT{" "}
                {timeline.rtt.toFixed(1)} ms
              </p>
              <p>
                Device buffer {Math.round((timeline.tick?.latency || 0) * 1000)}{" "}
                ms
              </p>
              <a
                download="nemofm.json"
                href={
                  "data:application/json," +
                  encodeURIComponent(JSON.stringify(c, null, 2))
                }
              >
                Export settings
              </a>
              {file("Import settings", ".json", async (f) =>
                send("settings", { value: JSON.parse(await f.text()) }),
              )}
              <h3>Station log · UTC</h3>
              {info.logs.map((l, i) => (
                <p key={i}>{l}</p>
              ))}
            </>
          )}
        </div>
      </div>
      {id.startsWith("yt:") ? (
        <section className="transport">
          <div>
            {s.track.title}
            <small>{s.track.artist}</small>
          </div>
          <button
            className="selected"
            disabled={!play && time === 0}
            onClick={() => control(play ? "pause" : "resume")}
          >
            {play ? "Tạm dừng" : time > 0 ? "Tiếp tục" : "Đang tải…"}
          </button>
          <button onClick={() => control("ytClose")}>Đóng</button>
          {displayTime(time)}
          <input
            aria-label="Tua"
            type="range"
            min="0"
            max={s.duration}
            disabled={!s.duration || !s.seekable}
            title={
              s.seekable ? "Tua" : "Nguồn âm thanh này chỉ hỗ trợ phát liên tục"
            }
            step=".1"
            value={time}
            onChange={(e) => control("seek", +e.target.value)}
          />
          {displayTime(s.duration)}
          <label>
            Âm lượng{" "}
            <input
              type="range"
              value={c.volume}
              onChange={(e) => control("volume", +e.target.value)}
            />
          </label>
        </section>
      ) : (
        <section className="transport">
          <div>
            {s.track.title}
            <small>{s.track.artist}</small>
          </div>
          <button
            className="selected"
            onClick={() => send(play ? "pause" : "resume")}
          >
            {play ? "Pause" : "Play"}
          </button>
          <button onClick={() => send("stop")}>Stop</button>
          <button onClick={() => send("next")}>Skip</button>
          {displayTime(time)}
          <input
            aria-label="Seek"
            type="range"
            min="0"
            max={s.duration}
            step=".1"
            value={time}
            onChange={(e) => send("seek", { value: +e.target.value })}
          />
          {displayTime(s.duration)}
          <label>
            Volume{" "}
            <input
              type="range"
              value={c.volume}
              onChange={(e) => save({ volume: +e.target.value })}
            />
          </label>
        </section>
      )}
    </div>
  );
}
