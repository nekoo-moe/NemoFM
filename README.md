# NemoFM · Night Radio

Local Windows music broadcast, native audio and a 16∶9 OBS stage. See the [1080p capture](docs/screenshots/rain-1080.jpg), [720p capture](docs/screenshots/rain-720.jpg), [Amber Rain](docs/screenshots/amber-1080.jpg) and [studio](docs/screenshots/studio.jpg).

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

For broadcast capture, use a single output route. Capture nemofm-nemo.exe for YouTube Music, nemofm.exe for local music, or the shared audio device once. Do not combine device and application capture. Use authorized recordings. Audience requests and votes are available in local mode.

### Original recordings

NemoFM excludes marked remixes and alternate versions during library indexing and catalog lookup. Local requests and YouTube search reject remix terms. Song selection uses server-returned IDs. Nơi Này Có Anh is pinned to Sơn Tùng M-TP's catalog recording qHpE45b4INk. Local copies must match the artist and title. Other tracks rely on labels in the title, artist, album and local path. Mislabelled audio can pass and words like “Mix” can cause false matches.

## Program a station

- Put authorized FLAC, WAV, MP3, Ogg Vorbis or supported AAC/M4A files in music/. Use Artist - Title as the basename if tags are missing. Add same-name .jpg, .lrc, .ttml or .txt files and select Rescan. The bundled three original instrumental tracks include one with Vietnamese verse scored to the melody. No synthetic singing. Keep at least one playable track.
- Studio allows queueing, removal, moving up, switching devices, skip and seek. The queue playlist importer accepts UTF-8 M3U with paths relative to music/ or rooted at music/. Only indexed items are accepted. An empty queue falls back to library rotation. Repeat takes priority over automatic advance.
- Lyrics can import a track override to SQLite. Embedded timestamps use seconds internally. Set Local only to prevent metadata requests. Local first may send track title and artist to LRCLIB if no local file matches. Positive offsets show words earlier. Use the song-specific adjustment for an alternate intro.
- Broadcast changes the packed photos or imports one JPEG or muted looping MP4 up to 128 MiB. Use a codec supported by your browser source. Uploading replaces the custom file for that format. The side margin setting accepts 4–10 percent.
- Audience connects the unofficial reader to a channel name without @. It may contact third-party services used by tiktok-live-connector. No account cookies or access keys are requested by NemoFM. Confirm platform permissions first. Stream commands include !play, !request title - artist, !nhac, !skip, !boqua, !queue, !now, !remove, !huy and !help. Feedback appears on the overlay. No messages are posted to TikTok. Configure extra command aliases in exported settings, for example `"aliases":{"!song":"!play"}`. Blocked IDs and track restrictions affect future requests.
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

Open Broadcast → Sucrose Store and search for “Pond Rain”. Choose “Tải và dùng” to download and apply an MP4. NemoFM reads the public [Sucrose catalog](https://github.com/Taiizor/Store) on demand. Each page checks eight entries and displays non-adult, directly hosted MP4s only. Downloads are limited to 128 MiB, checked in the browser, and stored under `wallpapers/`. Saved shortcuts are local to this browser. “Use imported MP4” restores the last manual video import. Check the creator’s broadcast permissions for each wallpaper.

