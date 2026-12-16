# NemoFM · Night Radio

NemoFM plays music on Windows and turns TikTok LIVE comments into song requests. The browser overlay shows synchronized lyrics, the queue and skip votes in landscape or portrait.

## Two-PC setup

### NemoFM Studio on the local PC

The host controls playback and previews the 16:9 overlay alongside the music library.

![NemoFM Studio showing Dư Âm, the upcoming tracks and playback controls](docs/screenshots/nemofm-local.png)

### TikTok LIVE Studio on the rented PC

The Link source displays the 9:16 overlay through Cloudflare Tunnel. The tunnel carries the visuals. Audio from the local player needs a separate route to the broadcast PC.

![TikTok LIVE Studio preview with portrait lyrics, album artwork, request instructions and the next track](docs/screenshots/tiktok-live-studio.png)

More overlay examples · [1080p](docs/screenshots/rain-1080.jpg) · [720p](docs/screenshots/rain-720.jpg) · [Amber Rain](docs/screenshots/amber-1080.jpg)

## First run

Install stable Rust MSVC, Visual Studio C++ build tools with Windows SDK, CMake for the bundled Opus decoder, and Node 22.23 or newer with npm. Use PowerShell from the project directory. With the existing release build you can start directly. A clean build downloads locked dependencies.

~~~powershell
.\scripts\build.ps1
.\scripts\start.ps1
~~~

The engine starts playing immediately. Follow the **private dashboard URL printed in the terminal**. The fragment contains a fresh key, removed from the address bar on load. Keep that terminal private. For a separate tab use the key in station.token. Open [the overlay](http://127.0.0.1:3791/overlay) to view the public output. The server listens only on IPv4 loopback. Stop with Ctrl+C. Close the running executable before rebuilding on Windows.

For practice, run `.\scripts\start.ps1 -Simulate` instead. Use port 3792 and simulation.token. This uses a separate SQLite database, disables real channel connections and enables Audience test events. Media files including custom uploads are shared. Avoid running both modes at once on the same device.

## YouTube Music

Open **YouTube Music** in the private studio. Choose **Đăng nhập** for your NemoMusic library. The Windows account service uses the same WebView2 profile and credential store as NemoMusic. Search by title or artist, with or without Vietnamese diacritics, or open **Đã thích** or **Danh sách phát**. Select **Phát**. Switch songs directly in the results. **Đóng** returns to the paused local station.

NemoFM starts NemoMusic's native audio engine in nemofm-nemo.exe on the default Windows output. The helper uses NemoMusic's installer for its checksum-checked yt-dlp dependency if missing. Playback uses the standard resolver, without sending account cookies from the studio. Premium-only or unavailable recordings may fail. A disabled seek bar indicates an unindexed source. Keep NemoFM running. The dashboard can be reloaded during playback.

For broadcast capture, use a single output route. Capture nemofm-nemo.exe for YouTube Music, nemofm.exe for local music, or the shared audio device once. Do not combine device and application capture. Use authorized recordings. TikTok requests search YouTube Music during playback. Each viewer can queue one song. Following, sharing and 200 likes together boost a song one place once per LIVE. Ten cumulative verified gift coins promote it to position two. Songs play for at most six minutes.

### Original recordings

NemoFM excludes marked remixes and alternate versions during library indexing and catalog lookup. Local requests and YouTube search reject remix terms. Song selection uses server-returned IDs. Nơi Này Có Anh is pinned to Sơn Tùng M-TP's catalog recording qHpE45b4INk. Local copies must match the artist and title. Other tracks rely on labels in the title, artist, album and local path. Mislabelled audio can pass and words like “Mix” can cause false matches.

## Program a station

- Put authorized FLAC, WAV, MP3, Ogg Vorbis or supported AAC/M4A files in music/. Use Artist - Title as the basename if tags are missing. Add same-name .jpg, .lrc, .ttml or .txt files and select Rescan. The bundled three original instrumental tracks include one with Vietnamese verse scored to the melody. No synthetic singing. Keep at least one playable track.
- Studio allows queueing, removal, moving up, switching devices, skip and seek. The queue playlist importer accepts UTF-8 M3U with paths relative to music/ or rooted at music/. Only indexed items are accepted. An empty queue falls back to library rotation. Repeat takes priority over automatic advance.
- Lyrics can import a track override to SQLite. Embedded timestamps use seconds internally. Set Local only to prevent metadata requests. Local first can query Better Lyrics, AMLL and LRCLIB if no local file matches. Online queries may send song title, artist, album and duration. Set BETTER_LYRICS_API_KEY on the server if available. Positive offsets show words earlier. Use the song-specific adjustment for an alternate intro.
- Broadcast changes the packed photos or imports one JPEG or muted looping MP4 up to 128 MiB. Use a codec supported by your browser source. Uploading replaces the custom file for that format. The side margin setting accepts 4–10 percent.
- Audience connects the unofficial reader to a channel name without @. It may contact third-party services used by tiktok-live-connector. No account cookies or access keys are requested by NemoFM. Confirm platform permissions first. Stream commands include !play, !request title - artist, !nhac, !skip, !boqua, !queue, !now, !remove, !huy and !help. Feedback appears on the overlay. No messages are posted to TikTok. Configure extra command aliases in exported settings, for example `"aliases":{"!song":"!play"}`. Blocked IDs and track restrictions affect future requests. Skip counts individual chat messages, including repeated sends by the same viewer. The default threshold is 30 per song. Duplicate delivery of the same message ID counts once.
- System displays the Rust process CPU and memory, device latency, browser RTT and retained event history. Treat exported settings, local SQLite databases and token files as private. No remote administration. On-air means the local program is running, independent of TikTok connectivity.

## Verification

~~~powershell
cargo fmt --check
cargo clippy --workspace --all-targets
cargo test --workspace
cargo test --test lrclib -- --ignored
cargo build --release
npm.cmd test --prefix web
npm.cmd run build --prefix web
~~~

For browser checks, start the simulation with the bundled music, install the matching Chromium with `web\node_modules\.bin\playwright.cmd install chromium`, then run `node web/integration.mjs` and `node web/qa.mjs` from the repository root. These tests change only the simulation database, including volume, queue and imported lyrics. Reset the volume before listening. The optional score generator requires Python, NumPy and SoundFile. Audio is already included.

See [architecture](docs/architecture.md), [OBS setup](docs/obs.md), [QA and limits](docs/verification.md), [provider matrix](docs/provider-compatibility.md) and [credits](THIRD_PARTY_NOTICES.md).

## Sucrose Store

Open Broadcast → Sucrose Store. Search the [public catalog](https://github.com/Taiizor/Store) by title or category. The adult filter stays on. Each page checks eight entries.

- GIF and browser-compatible MP4/WebM files download to `wallpapers/` (128 MiB per file).
- URL, Web and YouTube save a local reference and need a connection. HTTPS sites and videos must permit framing. Web runs sandboxed and some projects need Sucrose-specific APIs. Use “Dùng GIF xem trước” for an animated preview if the source is incompatible.
- Application uses window capture. Run a trusted wallpaper in Sucrose, select the wallpaper in NemoFM and choose “Chọn cửa sổ Sucrose”. Only share the intended window. Keep Broadcast open. Switching tabs in NemoFM stops sharing. NemoFM does not launch downloaded executables.

Shortcuts are local to the browser. “Use imported MP4” restores your manual video. Check the creator’s broadcast permissions.

## Music queue

Use “+ Hàng đợi” on search results or playlists and “Phát hàng đợi” to start. The first two waiting tracks are prepared silently. “Đã tải trước” means the stream has passed the decoder probe. “Bài tiếp” advances immediately. “Đóng” clears this session queue and returns to the paused local station. The separate local request queue also prepares its next two tracks. Run `node web/queue.test.mjs` with the simulation server running to verify transitions at volume zero.

