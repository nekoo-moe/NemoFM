# Verification record · December 15, 2026

Windows host, Intel Core i3-6100, native release daemon, loopback WebSockets and Playwright Chromium headless. Short samples used the bundled FLAC with the fader muted, word synchronization active, no optional camera pan and no OBS process.

| Preset | Canvas | Overlay updates | Sample | Updates/s | Browser callback p95 |
|---|---|---:|---:|---:|---:|
| Low | 1280 × 720 | 121 | 4.010 s | 30.2 | 16.7 ms |
| Balanced | 1920 × 1080 | 120 | 4.012 s | 29.9 | 16.7 ms |
| High | 1920 × 1080 | 239 | 4.012 s | 59.6 | 16.8 ms |

[Raw sample](screenshots/baseline.json). The metrics query counts overlay draw calls after the rate cap. Callback p95 describes browser animation opportunities before that cap. These measurements are not encoded video FPS or a guarantee under load. The [exploratory sample](screenshots/before-timing.json) measured browser callbacks only, while compiling and with full-frame motion. Use ?drift on High to opt into that motion. It can cost significant frame time.

## Evidence

- [Rain master](screenshots/rain-1080.jpg), [lower resolution](screenshots/rain-720.jpg) and [earlier pass](screenshots/before-720.jpg). Checked both full frames. Reduced the hotspot behind the clock and aligned the clipped lyric foreground with its base text.
- [Amber](screenshots/amber-1080.jpg), [vote](screenshots/vote.jpg), [Dreamscape and full queue rejection](screenshots/dream-full.jpg), [Midnight Transit without artwork or lyrics](screenshots/transit-instrumental.jpg). First two queue rows fall back to upcoming tracks when no one has requested songs.
- [Vietnamese and mixed scripts](screenshots/unicode.jpg), [long title layout](screenshots/title-layout.jpg). The title stress case substitutes text in the rendered browser only. The lyric stress case goes through the real SQLite import. The long line was enlarged to preserve hierarchy.
- [1440 × 900 studio](screenshots/studio.jpg) and [simulated disconnect](screenshots/disconnected.jpg). Playwright exercised the dashboard pause and resume controls. Landscape supersedes portrait QA.
- Deterministic tests cover permissions, migration and settings reload, vote uniqueness, duplicate and owned requests, TTML overlap, enhanced timing, version rejection, client drift, RTT, pause and stale sequence handling. The opt-in public LRCLIB search test passed separately from the offline suite.
- Native integration covers device frame advancement, nonzero source analysis, seek, pause, resume, stop, WebSocket reconnect, concurrent duplicate requests, ownership, Vietnamese aliases, skip, stale playback rejection, playlist import and queue ordering. The TikTok package import and event constants were checked without connecting to a real livestream.

## Boundaries

- No live TikTok session, OBS capture, acoustic loopback measurement, extended soak, GPU-specific benchmark or device hot-unplug test. The 50 ms synchronization goal remains unverified. The connector is unofficial, best effort and read-only.
- Native audio currently targets floating-point devices. Files decode in memory with a 32 million frame limit per track. Long recordings or unsupported codecs can fail. Preload is best effort. Stream restarts can leave a gap. No crossfade or sample-exact gapless guarantee. RMS normalization is not LUFS mastering.
- No automatic video segment matching, QRC, translation generation, complete TTML dialect support, independent multi-agent staging or restricted lyric services. Plain text displays a static excerpt. Remaining provider details are in [compatibility](provider-compatibility.md).
- The service is local only. Keys rotate on restart and are kept in a local file and session storage. SQLite stores a rolling event log, not a complete audit trail. Large rescans, preloads and library snapshots can delay control responses. The built-in photo scenes have no generated artwork, procedural weather simulation or album-driven color extraction. The visualizer uses three measured frequency bands plus RMS.

## Current regression checks

With simulation running, run `node web/qa.mjs` for scene captures and [fresh timing samples](screenshots/timing.json) and `node web/type-qa.mjs` for [computed styles and actual Chromium font selection](screenshots/typography.json). The latter exercises 1080p and 720p, long Vietnamese text, line transitions and syllables. The table above records the initial baseline.

`node web/youtube.test.mjs` runs a real search and native playback with simulation volume set to zero. It checks the device clock, pause, resume, stale commands and seek availability. `node web/nemo-live.mjs` exercises search replacement, playback and dashboard reload in Chromium. Run sequentially on the simulation server. Both tests require network access and the bridge.
