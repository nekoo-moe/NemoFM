import { useLayoutEffect, useRef } from "react";
import type { Station } from "./main";

type Part = Station["lines"][number]["parts"][number];

// Keep separately timed syllables inside their word. Spaces stay outside
// the sweep so the entire interval paints visible letters.
function groupParts(parts: Part[]) {
  const groups: Part[][] = [];
  for (const part of parts) {
    const last = groups.at(-1);
    if (
      !last ||
      /\s$/.test(last[last.length - 1].text) ||
      /^\s/.test(part.text)
    )
      groups.push([part]);
    else last.push(part);
  }
  return groups;
}

// Braccato core's linear swipe ramp, evaluated against the audio playhead.
// The two mask stops travel together, one tenth of the cell width apart.
export function paintWords(root: HTMLElement, seconds: number) {
  root.querySelectorAll<HTMLElement>(".word").forEach((el) => {
    const start = Number(el.dataset.start),
      end = Number(el.dataset.end);
    const progress = Math.max(
      0,
      Math.min(1, (seconds - start) / Math.max(0.001, end - start)),
    );
    const edge = (160 * progress - 20).toFixed(2) + "%";
    if (el.style.getPropertyValue("--edge-lit") !== edge)
      el.style.setProperty("--edge-lit", edge);
  });
}

function TimedText({ parts }: { parts: Part[] }) {
  return groupParts(parts).map((group, i) => (
    <span className="word-group" key={i}>
      {group.map((p, j) => {
        const text = p.text.trim();
        return (
          <span key={j}>
            {/^\s/.test(p.text) && " "}
            {text && (
              <span className="word" data-start={p.start} data-end={p.end}>
                {text}
                <span aria-hidden="true">{text}</span>
              </span>
            )}
            {text && /\s$/.test(p.text) && " "}
          </span>
        );
      })}
    </span>
  ));
}

export function Verse({ s, time }: { s: Station; time: number }) {
  const lines = s.lines.filter((l) => !l.bg);
  const plain = lines[0]?.start < 0;
  const i = plain ? 0 : lines.findLastIndex((l) => l.start <= time);
  const current = lines[i];
  const active = current && (plain || time < current.end);
  const text = active ? current.text : lines.length ? "" : s.track.title;
  const sub = s.lines.find(
    (l) => l !== current && l.start >= 0 && l.start <= time && time < l.end,
  );
  const parts =
    active && !plain && current.parts.map((p) => p.text).join("") === text
      ? current.parts
      : [];
  const extra = active && (current.translation || current.roman || sub?.text);
  const ref = useRef<HTMLElement>(null);
  const row = s.instance + ":" + i + ":" + !!active;
  useLayoutEffect(() => {
    const verse = ref.current!;
    const line = verse.querySelector<HTMLElement>(".current")!;
    // Fit actual glyphs once per line, never during the word sweep.
    function fit() {
      line.style.removeProperty("font-size");
      const limit = window.innerWidth * 0.089;
      if (line.scrollHeight <= limit && line.scrollWidth <= line.clientWidth)
        return;
      let lo = 1.45,
        hi = 4.05;
      for (let step = 0; step < 8; step++) {
        const size = (lo + hi) / 2;
        line.style.fontSize = size + "vw";
        if (line.scrollHeight > limit || line.scrollWidth > line.clientWidth)
          hi = size;
        else lo = size;
      }
      line.style.fontSize = lo + "vw";
    }
    fit();
    document.fonts.addEventListener("loadingdone", fit);
    window.addEventListener("resize", fit);
    return () => {
      document.fonts.removeEventListener("loadingdone", fit);
      window.removeEventListener("resize", fit);
    };
  }, [row, text, parts.length]);
  useLayoutEffect(() => {
    paintWords(ref.current!, time);
  }, [time, row, text]);
  return (
    <section
      ref={ref}
      className={"verse" + (s.centered ? " centered" : "")}
      key={row}
    >
      <div className="neighbor prior">{lines[i - 1]?.text}</div>
      <div className="current">
        {parts.length ? (
          <TimedText parts={parts} />
        ) : (
          text || (
            <span className="break">
              ••• {lines[i + 1] && Math.ceil(lines[i + 1].start - time)}
            </span>
          )
        )}
      </div>
      <div className="following">
        {extra && (
          <div className="subline">
            {[sub?.text, current.translation, current.roman]
              .filter(Boolean)
              .join(" · ")}
          </div>
        )}
        <div className="neighbor">{lines[i + 1]?.text}</div>
        {!extra && <div className="neighbor faint">{lines[i + 2]?.text}</div>}
      </div>
    </section>
  );
}
