import React from "react";
type CoverInfo = { video?: string; cover?: string };
export type Banner = CoverInfo & {
  kind: string;
  name: string;
  text: string;
  title: string;
  artist: string;
  position?: number;
  likes: number;
  share: boolean;
  follow: boolean;
  coins: number;
};
export function Cover({ video, cover }: CoverInfo) {
  if (!video || !/^[-\w]{11}$/.test(video)) return null;
  const fallback = "https://i.ytimg.com/vi/" + video + "/hqdefault.jpg";
  const src =
    cover &&
    /^https:\/\/(?:[\w-]+\.)*(?:googleusercontent\.com|ytimg\.com|ggpht\.com)\//.test(
      cover,
    )
      ? cover
      : fallback;
  return (
    <img
      key={src}
      src={src}
      alt=""
      referrerPolicy="no-referrer"
      onError={(e) => {
        const img = e.currentTarget;
        if (img.src !== fallback) img.src = fallback;
        else img.hidden = true;
      }}
    />
  );
}
export function Activity({ b }: { b: Banner }) {
  const search = b.kind === "search",
    song = b.kind === "song";
  return (
    <section className="activity" role="status">
      <div>
        <div className="eyebrow">
          {search
            ? "Đang tìm nhạc"
            : song
              ? "Đã thêm · #" + b.position
              : b.kind === "miss"
                ? "Yêu cầu nhạc"
                : "TikTok LIVE"}
        </div>
        <strong>
          @{b.name} {search ? "đang tìm" : song ? "" : b.text}
        </strong>
        {(search || song) && <div className="found">{b.title}</div>}
        {song ? (
          <small>{b.artist}</small>
        ) : b.position ? (
          <small>Đã lên vị trí #{b.position}</small>
        ) : b.kind === "gift" ? (
          <small>{b.coins}/10 xu · Ưu tiên #2</small>
        ) : typeof b.likes === "number" ? (
          <small>
            {b.follow ? "✓ " : ""}Theo dõi · {b.share ? "✓ " : ""}Chia sẻ ·{" "}
            {b.likes}/200 tim
          </small>
        ) : null}
      </div>
      {song && <Cover {...b} />}
    </section>
  );
}
