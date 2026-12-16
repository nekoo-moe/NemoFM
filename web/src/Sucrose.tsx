import React, { useEffect, useState } from "react";
import { raw as root, shareWindow, youtubeLink } from "./Wallpaper";
const types = ["GIF", "URL", "Web", "Video", "YouTube", "Application"];
type Entry = { name: string; path: string; cover: string; live: string };
type Item = Entry & { url: string; author: string; type: number };
type Collection = Record<
  string,
  {
    Wallpapers: Record<string, { Adult: boolean; Cover: string; Live: string }>;
  }
>;
const safe = (s: string) => !!s && !/[\\/]/.test(s) && s !== "." && s !== "..";
const base = (path: string) =>
  root + path.split("/").map(encodeURIComponent).join("/") + "/";
async function get(url: string, signal: AbortSignal) {
  const response = await fetch(url, {
    signal: AbortSignal.any([signal, AbortSignal.timeout(15000)]),
    redirect: "error",
    credentials: "omit",
  });
  if (!response.ok) throw Error("Không tải được danh mục");
  return response.json();
}
const storage = "nemofm.sucrose.v1";
type Library = Record<string, { name: string; scene: string; type?: number }>;
function library(): Library {
  try {
    return JSON.parse(localStorage.getItem(storage) || "{}");
  } catch {
    return {};
  }
}
export function Sucrose({
  stationKey,
  apply,
  scene,
}: {
  stationKey: string;
  apply: (name: string) => Promise<void>;
  scene: string;
}) {
  const [open, toggle] = useState(false),
    [catalog, setCatalog] = useState<Entry[]>([]),
    [query, search] = useState(""),
    [items, setItems] = useState<Item[]>([]),
    [page, turn] = useState(0),
    [loading, load] = useState(false),
    [busy, setBusy] = useState(""),
    [message, show] = useState(""),
    [saved, save] = useState(library);
  const [sharing, share] = useState<AbortController>();
  useEffect(() => () => sharing?.abort(), [sharing, scene]);
  const latestApply = React.useRef(apply);
  useEffect(() => {
    latestApply.current = apply;
  }, [apply]);
  const matches = catalog.filter((e) =>
    e.path.toLowerCase().includes(query.trim().toLowerCase()),
  );
  useEffect(() => {
    if (!open || catalog.length) return;
    const ctl = new AbortController();
    show("");
    get(root + "Store.json", ctl.signal)
      .then((data) => {
        const entries: Entry[] = [];
        for (const [category, c] of Object.entries(
          data.Categories as Collection,
        )) {
          for (const [key, v] of Object.entries(c.Wallpapers)) {
            if (v.Adult !== false || ![category, key, v.Cover].every(safe))
              continue;
            entries.push({
              name: key.replace(/-\d+$/, ""),
              path: category + "/" + key,
              cover: v.Cover,
              live: safe(v.Live) ? v.Live : v.Cover,
            });
          }
        }
        setCatalog(entries);
      })
      .catch(() => {
        if (!ctl.signal.aborted)
          show("Không tải được Sucrose. Đóng và mở lại để thử lại.");
      });
    return () => ctl.abort();
  }, [open, catalog.length]);
  useEffect(() => {
    if (!open || !catalog.length) return;
    const ctl = new AbortController();
    setItems([]);
    load(true);
    show("");
    const timer = setTimeout(async () => {
      const rows = await Promise.allSettled(
        matches.slice(page * 8, page * 8 + 8).map(async (e) => {
          const data = await get(base(e.path) + "SucroseInfo.json", ctl.signal);
          if (!types[data.Type] || typeof data.Source !== "string") return;
          const url = [1, 4].includes(data.Type)
            ? data.Source
            : base(e.path) +
              data.Source.split(/[\\/]/)
                .filter((part: string) => part !== ".")
                .map(encodeURIComponent)
                .join("/");
          if (
            ![1, 4].includes(data.Type) &&
            !new URL(url).href.startsWith(base(e.path))
          )
            return;
          return {
            ...e,
            type: Number(data.Type),
            url,
            author: String(data.Author || "Sucrose"),
          };
        }),
      );
      if (ctl.signal.aborted) return;
      const list: Item[] = [];
      for (const r of rows)
        if (r.status === "fulfilled" && r.value) list.push(r.value);
      setItems(list);
      load(false);
      if (!list.length)
        show(
          rows.some((r) => r.status === "rejected")
            ? "Không đọc được dữ liệu Sucrose."
            : "Không tìm thấy nền.",
        );
    }, 250);
    return () => {
      clearTimeout(timer);
      ctl.abort();
    };
  }, [open, catalog, query, page]);
  async function download(item: Item) {
    setBusy(item.path);
    show("");
    try {
      let file: Blob;
      const gif = item.type === 0;
      if (!gif && item.type !== 3) {
        if (item.type === 4) youtubeLink(item.url);
        if (item.type === 1 && new URL(item.url).protocol !== "https:")
          throw Error("URL cần HTTPS. Chọn bản GIF để dùng nền này.");
        const kind = ["", "url", "web", "", "youtube", "application"][
          item.type
        ];
        file = new Blob(
          [
            JSON.stringify({
              kind,
              src: item.url,
              preview: base(item.path) + encodeURIComponent(item.live),
            }),
          ],
          { type: "application/json" },
        );
      } else {
        const r = await fetch(item.url, {
          signal: AbortSignal.timeout(90000),
          redirect: "error",
          credentials: "omit",
        });
        const limit = 128 * 1024 * 1024;
        if (!r.ok || !r.body) throw Error("Không tải được tệp");
        const reader = r.body.getReader(),
          parts: BlobPart[] = [];
        let bytes = 0;
        for (;;) {
          const { done, value } = await reader.read();
          if (done) break;
          bytes += value.length;
          if (bytes > limit) {
            await reader.cancel();
            throw Error("Video vượt quá 128 MB");
          }
          parts.push(value);
        }
        file = new Blob(parts, {
          type: gif
            ? "image/gif"
            : item.url.toLowerCase().endsWith(".webm")
              ? "video/webm"
              : "video/mp4",
        });
        if (gif) {
          const img = new Image();
          img.src = URL.createObjectURL(file);
          try {
            await img.decode();
          } finally {
            URL.revokeObjectURL(img.src);
          }
        } else {
          const video = document.createElement("video");
          video.muted = true;
          const url = URL.createObjectURL(file);
          try {
            await new Promise<void>((ok, fail) => {
              const timeout = setTimeout(
                () => fail(Error("Video tải quá lâu")),
                10000,
              );
              video.onloadeddata = () => {
                clearTimeout(timeout);
                video.videoWidth ? ok() : fail(Error("Thiếu hình ảnh"));
              };
              video.onerror = () => {
                clearTimeout(timeout);
                fail(Error("Trình duyệt không giải mã được video"));
              };
              video.src = url;
              video.load();
            });
          } finally {
            URL.revokeObjectURL(url);
          }
        }
      }
      const res = await fetch("/upload", {
        method: "POST",
        headers: { "x-aura": stationKey, "x-sucrose": "1" },
        body: file,
      });
      if (!res.ok) throw Error("Không lưu được video");
      const name = await res.text();
      const next = {
        ...saved,
        [item.path]: { name: item.name, scene: name, type: item.type },
      };
      save(next);
      localStorage.setItem(storage, JSON.stringify(next));
      await latestApply.current(name);
    } catch (e) {
      show(String(e));
    } finally {
      setBusy("");
    }
  }
  return (
    <section>
      <h2>
        <button onClick={() => toggle(!open)}>
          Sucrose Store {open ? "−" : "+"}
        </button>
      </h2>
      {Object.values(saved).map((v) => (
        <button
          key={v.scene}
          className={scene === v.scene ? "selected" : ""}
          onClick={() => apply(v.scene)}
        >
          {v.name}
        </button>
      ))}
      {Object.values(saved).some((v) => v.scene === scene && v.type === 5) && (
        <>
          <p>
            Application · Mở nền trong Sucrose, sau đó chọn cửa sổ nền để đưa
            lên sóng. Giữ tab Broadcast mở. Khi dừng, bản xem trước sẽ thay thế.
          </p>
          <button
            onClick={async () => {
              if (sharing) {
                sharing.abort();
                return;
              }
              const ctl = new AbortController();
              share(ctl);
              try {
                await shareWindow(stationKey, ctl.signal);
              } catch (e) {
                if (!ctl.signal.aborted) show(String(e));
              } finally {
                share(undefined);
              }
            }}
          >
            {sharing ? "Dừng chia sẻ" : "Chọn cửa sổ Sucrose"}
          </button>
        </>
      )}
      {open && (
        <>
          <p>
            GIF · Video · Web · URL · YouTube · Application · 128 MB ·{" "}
            <a
              href="https://github.com/Taiizor/Store"
              target="_blank"
              rel="noreferrer"
            >
              Nguồn Sucrose
            </a>
          </p>
          <input
            type="search"
            placeholder="Tìm nền Sucrose"
            value={query}
            onChange={(e) => {
              search(e.target.value);
              turn(0);
            }}
          />
          <p>
            <button disabled={!page} onClick={() => turn(page - 1)}>
              Trước
            </button>{" "}
            {page + 1} / {Math.ceil(matches.length / 8) || 1}{" "}
            <button
              disabled={(page + 1) * 8 >= matches.length}
              onClick={() => turn(page + 1)}
            >
              Sau
            </button>
          </p>
          <p role="status">
            {message || (loading || !catalog.length ? "Đang tìm nền…" : "")}
          </p>
          <div className="scenes">
            {items.map((i) => (
              <div key={i.path}>
                <button
                  style={{ width: "100%" }}
                  disabled={!!busy}
                  onClick={() => download(i)}
                >
                  <img
                    loading="lazy"
                    src={base(i.path) + encodeURIComponent(i.cover)}
                    alt=""
                  />
                  {i.name} · {i.author} · {types[i.type]}
                  <br />
                  {busy === i.path
                    ? "Đang tải…"
                    : saved[i.path]
                      ? "Tải lại và dùng"
                      : [0, 3].includes(i.type)
                        ? "Tải và dùng"
                        : "Dùng nền"}
                </button>
                {i.type !== 0 && i.live.toLowerCase().endsWith(".gif") && (
                  <button
                    disabled={!!busy}
                    onClick={() =>
                      download({
                        ...i,
                        type: 0,
                        path: i.path + "#gif",
                        name: i.name + " · GIF",
                        url: base(i.path) + encodeURIComponent(i.live),
                      })
                    }
                  >
                    Dùng GIF xem trước
                  </button>
                )}
                <a
                  target="_blank"
                  rel="noreferrer"
                  href={
                    "https://github.com/Taiizor/Store/tree/develop/src/" +
                    i.path.split("/").map(encodeURIComponent).join("/")
                  }
                >
                  Nguồn
                </a>
              </div>
            ))}
          </div>
        </>
      )}
    </section>
  );
}
