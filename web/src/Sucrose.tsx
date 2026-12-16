import React, { useEffect, useState } from "react";
const root = "https://raw.githubusercontent.com/Taiizor/Store/develop/src/";
type Entry = { name: string; path: string; cover: string };
type Item = Entry & { url: string; author: string };
type Collection = Record<
  string,
  { Wallpapers: Record<string, { Adult: boolean; Cover: string }> }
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
type Library = Record<string, { name: string; scene: string }>;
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
          if (
            data.Type !== 3 ||
            typeof data.Source !== "string" ||
            !safe(data.Source) ||
            !/\.mp4$/i.test(data.Source)
          )
            return;
          return {
            ...e,
            url: base(e.path) + encodeURIComponent(data.Source),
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
            : "Trang này không có MP4 tương thích.",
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
      const r = await fetch(item.url, {
        signal: AbortSignal.timeout(90000),
        redirect: "error",
        credentials: "omit",
      });
      const limit = 128 * 1024 * 1024;
      if (!r.ok || !r.body) throw Error("Không tải được MP4");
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
      const file = new Blob(parts, { type: "video/mp4" });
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
      const res = await fetch("/upload", {
        method: "POST",
        headers: { "x-aura": stationKey, "x-sucrose": "1" },
        body: file,
      });
      if (!res.ok) throw Error("Không lưu được video");
      const name = await res.text();
      const next = { ...saved, [item.path]: { name: item.name, scene: name } };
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
      {open && (
        <>
          <p>
            MP4 · tối đa 128 MB ·{" "}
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
            {message || (loading || !catalog.length ? "Đang tìm MP4…" : "")}
          </p>
          <div className="scenes">
            {items.map((i) => (
              <button
                key={i.path}
                disabled={!!busy}
                onClick={() => download(i)}
              >
                <img
                  loading="lazy"
                  src={base(i.path) + encodeURIComponent(i.cover)}
                  alt=""
                />
                {i.name} · {i.author}
                <br />
                {busy === i.path
                  ? "Đang tải…"
                  : saved[i.path]
                    ? "Tải lại và dùng"
                    : "Tải và dùng"}
              </button>
            ))}
          </div>
        </>
      )}
    </section>
  );
}
