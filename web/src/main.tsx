import { Activity, Cover, type Banner } from "./Activity";
import { Wallpaper } from "./Wallpaper";
import React, { useEffect, useState } from "react";
import { createRoot } from "react-dom/client";
import { Timeline, displayTime } from "./clock.ts";
import { webSocketUrl } from "./connection.ts";
import { Dashboard } from "./Dashboard";
import "@fontsource/be-vietnam-pro/400.css";
import "@fontsource/be-vietnam-pro/500.css";
import "@fontsource/be-vietnam-pro/600.css";
import "@fontsource/be-vietnam-pro/700.css";
import { Verse, paintWords } from "./Verse";
import "./lyrics.css";
import "./stage.css";
import "./portrait.css";
export type Track = {
  id: string;
  title: string;
  artist: string;
  duration: number;
  art: boolean;
};
type Part = { start: number; end: number; text: string };
type Line = Part & {
  parts: Part[];
  bg: boolean;
  agent: string;
  translation: string;
  roman: string;
};
export type Station = {
  track: Track;
  instance: string;
  seekable: boolean;
  scene: string;
  revision: number;
  quality: string;
  lines: Line[];
  offset: number;
  source: string;
  centered: boolean;
  safe: number;
  duration: number;
  name: string;
  needed: number;
  votes: number;
  banner?: Banner;
  queueCount?: number;
  cover?: string;
  next: {
    position?: number;
    focus?: boolean;
    cover?: string;
    video?: string;
    title: string;
    artist: string;
    name: string;
  }[];
  notice: string;
  error: string;
};
export const timeline = new Timeline();
const route = location.pathname.split("/")[2] || "full",
  full = route === "full",
  dash = location.pathname === "/dashboard";
const query = new URLSearchParams(location.search);
export function Logo() {
  return (
    <div className="logo">
      <svg viewBox="0 0 50 40">
        {[8, 20, 32, 21, 11, 25, 36, 22, 9].map((h, i) => (
          <path key={i} d={`M${3 + i * 5.5} ${20 - h / 2}v${h}`} />
        ))}
      </svg>
      NemoFM
    </div>
  );
}
function Icon({ path }: { path: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.65"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d={path} />
    </svg>
  );
}
function VideoScene({ scene, revision }: Pick<Station, "scene" | "revision">) {
  const ref = React.useRef<HTMLVideoElement>(null);
  const [portrait, setPortrait] = useState(
    () => matchMedia("(orientation: portrait)").matches,
  );
  useEffect(() => {
    const orientation = matchMedia("(orientation: portrait)");
    const update = () => setPortrait(orientation.matches);
    orientation.addEventListener("change", update);
    return () => orientation.removeEventListener("change", update);
  }, []);
  useEffect(() => {
    const video = ref.current!;
    video.defaultMuted = video.muted = true;
    const resume = () => {
      if (video.paused && !video.error) void video.play().catch(() => {});
    };
    resume();
    video.addEventListener("canplay", resume);
    document.addEventListener("visibilitychange", resume);
    const timer = window.setInterval(resume, 2000);
    return () => {
      video.removeEventListener("canplay", resume);
      document.removeEventListener("visibilitychange", resume);
      clearInterval(timer);
    };
  }, [portrait, scene, revision]);
  const mobile = portrait && scene.startsWith("wallpapers/");
  return (
    <video
      ref={ref}
      key={scene + revision + portrait}
      className="photo visible"
      muted
      loop
      autoPlay
      playsInline
      poster="/rain.jpg"
    >
      {mobile && (
        <source
          type='video/webm; codecs="vp9"'
          src={"/wallpapers/portrait/" + scene.slice(11) + ".webm?" + revision}
        />
      )}
      <source src={"/" + scene + "?" + revision} />
    </video>
  );
}
function Scene({ s }: { s: Station }) {
  const scenes = ["rain", "amber", "dream", "transit"];
  const scene = s.scene;
  return (
    <div className="scene">
      {scenes.map((id) => (
        <div
          key={id}
          className={"photo " + id + (id === scene ? " visible" : "")}
          style={{ backgroundImage: "url(/" + id + ".jpg)" }}
        />
      ))}
      {scene === "custom.jpg" && (
        <img className="photo visible" src={"/custom.jpg?" + s.revision} />
      )}
      {scene.endsWith(".json") && <Wallpaper key={scene} scene={scene} />}
      {scene.endsWith(".gif") && (
        <img className="photo visible" src={"/" + scene} />
      )}
      {/\.(mp4|webm)$/.test(scene) && (
        <VideoScene scene={scene} revision={s.revision} />
      )}
      <div className="light" />
      <div className="shade" />
    </div>
  );
}
function Meter() {
  return (
    <div className="meter">
      {Array.from({ length: 15 }, (_, i) => (
        <i key={i} />
      ))}
    </div>
  );
}
function Overlay({ s, online }: { s: Station; online: boolean }) {
  const [time, setTime] = useState(
      () => timeline.read(performance.now()) + s.offset / 1000,
    ),
    [now, setNow] = useState(new Date());
  const [playing, setPlaying] = useState(false);
  useEffect(() => {
    let last = 0,
      frame = 0,
      slow = 0,
      index = "",
      second = -1;
    const root = document.querySelector<HTMLElement>(".stage")!;
    let fps = Math.min(
      s.quality === "High" ? 60 : 30,
      Number(query.get("fps")) || 60,
    );
    const draw = (t: number) => {
      frame = requestAnimationFrame(draw);
      if (t - last < 1000 / fps - 1) return;
      slow =
        t - last > (1000 / fps) * 1.45 ? slow + 1 : Math.max(0, slow - 0.5);
      if (slow > 12) {
        fps = 30;
        root.classList.add("Low");
      }
      last = t;
      if (query.has("metrics"))
        root.dataset.frame = String((Number(root.dataset.frame) || 0) + 1);
      const tick = timeline.tick;
      if (!tick || tick.instance !== s.instance) return;
      const pos = Math.max(0, Math.min(timeline.read(t), s.duration));
      const lyric = pos + s.offset / 1000;
      const idx = s.lines.findLastIndex((l) => l.start <= lyric);
      const key =
        idx +
        ":" +
        (lyric < (s.lines[idx]?.end ?? 0)) +
        ":" +
        Math.floor(lyric);
      if (key !== index) {
        setTime(lyric);
        index = key;
      }
      if (second !== Math.floor(t / 500)) {
        second = Math.floor(t / 500);
        setNow(new Date());
        setPlaying(tick.playing);
        const el = document.getElementById("position");
        if (el) el.textContent = displayTime(pos);
      }
      const bar = document.getElementById("progress");
      if (bar)
        bar.style.transform = "scaleX(" + pos / Math.max(1, s.duration) + ")";
      if (full || route === "lyrics") paintWords(root, lyric);
      if (s.quality !== "Low")
        root
          .querySelector<HTMLElement>(".light")
          ?.style.setProperty(
            "opacity",
            String(Math.min(0.16, tick.levels[0] * 0.8)),
          );
      root
        .querySelectorAll<HTMLElement>(".meter i")
        .forEach(
          (el, i) =>
            (el.style.transform =
              "scaleY(" +
              Math.min(
                1,
                0.06 +
                  tick.levels[1 + (i % 3)] * 6 * (1 - Math.abs(i - 7) / 10),
              ) +
              ")"),
        );
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [s]);
  return (
    <main
      className={
        "stage " +
        (query.has("drift") ? "pan " : "") +
        s.quality +
        (query.has("guides") ? " guides" : "")
      }
      style={{ "--edge": s.safe + "vw" } as React.CSSProperties}
    >
      {full && (
        <>
          <Scene s={s} />
          <header>
            <Logo />
            <span className="station">Night Radio</span>
            <div className="air">
              <b className={online && playing ? "on" : ""} />
              {!online || s.error ? "OFFLINE" : playing ? "ON AIR" : "PAUSED"}
            </div>
            <time>
              {now.toLocaleTimeString("en-GB", {
                hour: "2-digit",
                minute: "2-digit",
              })}
            </time>
          </header>
        </>
      )}
      {(full || route === "lyrics") && <Verse s={s} time={time} />}
      {(full || route === "now-playing") && (
        <article className="record">
          {s.track.id.startsWith("yt:") && (
            <Cover video={s.track.id.slice(3)} cover={s.cover} />
          )}
          {s.track.art && <img alt="" src={"/art?" + s.instance} />}
          <div className="meta">
            <div className="track">
              <span>{s.track.title}</span>
              {playing && !s.track.id.startsWith("yt:") && <Meter />}
            </div>
            <div className="artist">
              {s.track.artist}
              {s.name && " · @" + s.name}
            </div>
            <div className="progress">
              <span id="position">00:00</span>
              <div>
                <i id="progress" />
              </div>
              {displayTime(s.duration)}
            </div>
          </div>
        </article>
      )}
      {(full || route === "queue") && s.next.length > 0 && (
        <aside aria-label="Tiếp theo">
          <div className="eyebrow">
            <Icon path="M3 5h18M3 11h11M3 17h8M17 13l5 3.5-5 3.5z" />
            Tiếp theo
            {!!s.queueCount && (
              <span className="waiting">{s.queueCount} bài chờ</span>
            )}
          </div>
          {s.next.map((q, i) => (
            <div
              className={
                "up" +
                (q.focus ? " requested" : "") +
                (i === 4 ? " extra-request" : "")
              }
              key={q.video || i}
            >
              <small>{String(q.position ?? i + 1).padStart(2, "0")}</small>
              <Cover {...q} />
              <strong>{q.title}</strong>
              {i === 0 && q.video && (
                <svg
                  className="locked"
                  aria-label="Đã khóa vị trí đầu"
                  viewBox="0 0 16 16"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.5"
                >
                  <rect x="3" y="7" width="10" height="8" rx="2" />
                  <path d="M5 7V5a3 3 0 0 1 6 0v2" />
                </svg>
              )}
              <span>{q.name ? "@" + q.name : q.artist}</span>
            </div>
          ))}
        </aside>
      )}
      {full && (
        <footer>
          <Icon path="M8 17V5l12-2v12M8 9l12-2M8 17a3 3 0 1 1-6 0 3 3 0 0 1 6 0M20 15a3 3 0 1 1-6 0 3 3 0 0 1 6 0" />
          <span className="request-help">
            <b>!play</b> tên bài · Theo dõi + chia sẻ + 200 tim ↑1 · 10 xu → #2
          </span>
          <div className="vote">
            <Icon path="M5 5l10 7-10 7zM19 5v14" />
            <span>
              Gửi <b>!skip</b> để chuyển bài
            </span>
            <div className="marks">
              {Array.from({ length: Math.min(10, s.needed) }, (_, i) => (
                <i
                  key={i}
                  className={
                    (i + 1) / Math.min(10, s.needed) <= s.votes / s.needed
                      ? "lit"
                      : ""
                  }
                />
              ))}
            </div>
            {s.votes} / {s.needed}
          </div>
        </footer>
      )}
      {(full || route === "notifications") && s.banner && (
        <Activity key={JSON.stringify(s.banner)} b={s.banner} />
      )}
      {(full || route === "notifications") && !s.banner && s.notice && (
        <div className="notice">{s.notice}</div>
      )}
      {route === "visualizer" && <Meter />}
    </main>
  );
}
function App() {
  const [state, set] = useState<Station>(),
    [online, status] = useState(false);
  useEffect(() => {
    let socket: WebSocket | undefined,
      retryTimer: number | undefined,
      connectionTimer: number | undefined,
      stableTimer: number | undefined,
      attempts = 0,
      alive = true;

    function clearConnectionTimers() {
      if (connectionTimer !== undefined) window.clearTimeout(connectionTimer);
      if (stableTimer !== undefined) window.clearTimeout(stableTimer);
      connectionTimer = undefined;
      stableTimer = undefined;
    }

    function scheduleReconnect() {
      if (!alive || retryTimer !== undefined) return;
      const previous = socket;
      socket = undefined;
      clearConnectionTimers();
      if (previous) {
        previous.onopen = null;
        previous.onmessage = null;
        previous.onerror = null;
        previous.onclose = null;
        if (previous.readyState !== WebSocket.CLOSED) previous.close();
      }
      status(false);
      const delay = Math.min(8000, 250 * 2 ** attempts);
      attempts = Math.min(attempts + 1, 5);
      retryTimer = window.setTimeout(() => {
        retryTimer = undefined;
        connect();
      }, delay);
    }

    function connect() {
      if (!alive || socket) return;
      let current: WebSocket;
      try {
        current = new WebSocket(
          webSocketUrl(window.location.protocol, window.location.host),
        );
      } catch (error) {
        console.warn(
          "WebSocket connection could not be created; retrying",
          error,
        );
        scheduleReconnect();
        return;
      }
      socket = current;
      connectionTimer = window.setTimeout(() => {
        if (current.readyState === WebSocket.CONNECTING) {
          console.warn("WebSocket connection timed out; retrying");
          scheduleReconnect();
        }
      }, 10000);
      current.onopen = () => {
        if (socket !== current) return;
        if (connectionTimer !== undefined) window.clearTimeout(connectionTimer);
        connectionTimer = undefined;
        status(true);
        stableTimer = window.setTimeout(() => {
          if (socket === current) attempts = 0;
        }, 10000);
        ping();
      };
      current.onmessage = (e) => {
        if (socket !== current || typeof e.data !== "string" || !e.data) return;
        if (e.data.startsWith("pong")) {
          timeline.rtt = performance.now() - Number(e.data.slice(4));
          return;
        }
        let m;
        try {
          m = JSON.parse(e.data);
        } catch (error) {
          console.error("Ignoring malformed WebSocket message", error);
          return;
        }
        if (m.type === "station") set(m as Station);
        else if (m.type === "clock") timeline.accept(m, performance.now());
        else console.warn("Ignoring unrecognized WebSocket message", m);
      };
      current.onerror = () => {
        if (socket === current) {
          console.warn("WebSocket connection failed; retrying");
          scheduleReconnect();
        }
      };
      current.onclose = () => {
        if (socket === current) scheduleReconnect();
      };
    }

    function ping() {
      if (socket?.readyState === WebSocket.OPEN) {
        try {
          socket.send("ping" + performance.now());
        } catch (error) {
          console.warn("WebSocket ping failed; retrying", error);
          scheduleReconnect();
        }
      }
    }
    connect();
    const interval = window.setInterval(ping, 3000);
    return () => {
      alive = false;
      if (retryTimer !== undefined) window.clearTimeout(retryTimer);
      window.clearInterval(interval);
      clearConnectionTimers();
      const previous = socket;
      socket = undefined;
      if (previous) {
        previous.onopen = null;
        previous.onmessage = null;
        previous.onerror = null;
        previous.onclose = null;
        if (previous.readyState !== WebSocket.CLOSED) previous.close();
      }
    };
  }, []);
  return state ? (
    dash ? (
      <Dashboard s={state} online={online} />
    ) : (
      <Overlay s={state} online={online} />
    )
  ) : full ? (
    <div className="tuning">NemoFM</div>
  ) : null;
}
createRoot(document.getElementById("root")!).render(<App />);
