import React, { useState, useEffect } from "react";
export type Page = {
  kind: "web" | "url" | "youtube" | "application";
  src: string;
  preview: string;
};
export const raw =
  "https://raw.githubusercontent.com/Taiizor/Store/develop/src/";
export function youtubeLink(input: string) {
  const url = new URL(input);
  if (!/^(www\.|music\.|m\.)?(youtube\.com|youtu\.be)$/.test(url.hostname))
    throw Error("Liên kết YouTube không hợp lệ");
  const video =
    url.searchParams.get("v") || url.pathname.split("/").pop() || "";
  const list = url.searchParams.get("list");
  const params = new URLSearchParams({
    autoplay: "1",
    mute: "1",
    loop: "1",
    controls: "0",
    playsinline: "1",
    origin: location.origin,
  });
  if (list && /^[\w-]+$/.test(list)) {
    params.set("list", list);
    params.set("listType", "playlist");
  } else if (/^[\w-]{11}$/.test(video)) params.set("playlist", video);
  else throw Error("Không tìm thấy video");
  return (
    "https://www.youtube-nocookie.com/embed/" +
    (/^[\w-]{11}$/.test(video) ? video : "videoseries") +
    "?" +
    params
  );
}
function WindowFeed({ preview }: { preview: string }) {
  const ref = React.useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    let stopped = false,
      timer = 0;
    async function frame() {
      try {
        const r = await fetch("/window", { cache: "no-store" });
        const c = ref.current;
        if (r.status === 200 && c) {
          const image = await createImageBitmap(await r.blob());
          c.width = image.width;
          c.height = image.height;
          c.getContext("2d")?.drawImage(image, 0, 0);
          image.close();
        } else if (c) c.width = 0;
      } catch {
      } finally {
        if (!stopped) timer = window.setTimeout(frame, 80);
      }
    }
    void frame();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);
  return (
    <>
      <img className="photo visible" src={preview} />
      <canvas className="photo visible" ref={ref} />
    </>
  );
}
export function Wallpaper({ scene }: { scene: string }) {
  const [page, set] = useState<Page>(),
    [html, content] = useState("");
  useEffect(() => {
    const ctl = new AbortController();
    const signal = ctl.signal;
    async function load() {
      const p: Page = await (await fetch("/" + scene, { signal })).json();
      if (!p.preview.startsWith(raw)) return;
      set(p);
      if (p.kind !== "web" || !p.src.startsWith(raw)) return;
      const r = await fetch(p.src, {
        signal,
        credentials: "omit",
        redirect: "error",
      });
      if (!r.ok) return;
      const base = new URL(".", p.src).href.replace(
        raw,
        "https://cdn.jsdelivr.net/gh/Taiizor/Store@develop/src/",
      );
      const text = await r.text();
      // Opaque origin. No station credentials or same-origin access for wallpaper code.
      content(
        `<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src https: data: blob: 'unsafe-inline' 'unsafe-eval'; object-src 'none'; frame-src 'none'; form-action 'none'"><base href="${base}"><style>body{margin:0;overflow:hidden}</style>` +
          text,
      );
    }
    load().catch(() => {});
    return () => ctl.abort();
  }, [scene]);
  if (!page) return null;
  if (page.kind === "application") return <WindowFeed preview={page.preview} />;
  const youtube = page.kind === "youtube";
  let src = "";
  try {
    if (youtube) src = youtubeLink(page.src);
    else if (page.kind === "url" && new URL(page.src).protocol === "https:")
      src = page.src;
  } catch {}
  return (
    <>
      <img className="photo visible" src={page.preview} />
      {(src || html) && (
        <iframe
          className="photo visible"
          title="Sucrose"
          style={{ border: 0, pointerEvents: "none" }}
          sandbox={
            youtube ? "allow-scripts allow-same-origin" : "allow-scripts"
          }
          allow={youtube ? "autoplay" : "autoplay 'none'"}
          referrerPolicy="strict-origin-when-cross-origin"
          src={src || undefined}
          srcDoc={html || undefined}
        />
      )}
    </>
  );
}

export async function shareWindow(key: string, signal: AbortSignal) {
  const stream = await navigator.mediaDevices.getDisplayMedia({
    audio: false,
    video: { displaySurface: "window", frameRate: 12 },
  });
  const track = stream.getVideoTracks()[0];
  if (track.getSettings().displaySurface !== "window" || signal.aborted) {
    track.stop();
    throw Error("Chỉ chọn cửa sổ hình nền Sucrose");
  }
  const input = document.createElement("video"),
    canvas = document.createElement("canvas");
  input.muted = true;
  input.srcObject = stream;
  const headers = { "x-aura": key };
  signal.addEventListener("abort", () => track.stop(), { once: true });
  try {
    await input.play();
    while (track.readyState === "live" && !signal.aborted) {
      canvas.width = Math.min(1280, input.videoWidth);
      canvas.height = Math.round(
        (canvas.width * input.videoHeight) / input.videoWidth,
      );
      canvas
        .getContext("2d")
        ?.drawImage(input, 0, 0, canvas.width, canvas.height);
      const body = await new Promise<Blob | null>((ok) =>
        canvas.toBlob(ok, "image/jpeg", 0.82),
      );
      if (
        body &&
        !(await fetch("/window", { method: "POST", headers, body, signal })).ok
      )
        throw Error("Không gửi được hình nền");
      await new Promise((ok) => setTimeout(ok, 85));
    }
  } finally {
    track.stop();
    input.srcObject = null;
    await fetch("/window", { method: "POST", headers });
  }
}
