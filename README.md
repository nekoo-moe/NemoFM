# NemoFM
**English** · [Tiếng Việt](README.vi.md)

NemoFM is a Windows music station for TikTok LIVE. Viewers request tracks in chat. The host controls playback in a private dashboard, while a separate browser overlay shows synchronized lyrics, artwork, queue positions and skip votes.

[Install](#install) · [TikTok LIVE Studio](#live) · [Cloudflare Tunnel](#tunnel) · [Chat commands](#commands) · [Troubleshooting](#help)

![NemoFM Studio on the host PC with a 16:9 preview and local library](docs/screenshots/nemofm-local.png)

| Setup | Where to run NemoFM | Overlay source |
|---|---|---|
| One PC | Same PC as LIVE Studio | `http://127.0.0.1:3791/overlay` |
| Two PCs, short test | Host PC | [Temporary tunnel](#temporary) |
| Two PCs, regular shows | Host PC | [Your own domain](#domain) |

<a id="install"></a>
## Install on Windows x64

Use a Windows desktop session with a working audio output. Install [Git](https://git-scm.com/download/win), [Rust via rustup](https://rustup.rs/) with the stable MSVC toolchain, [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with **Desktop development with C++** and the Windows SDK, [CMake](https://cmake.org/download/) on `PATH`, [Node.js](https://nodejs.org/) 22.23+ with npm, and [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/) for sign-in.

Open a new PowerShell window. The first build downloads dependencies and compiles the web interface, NemoMusic helper and station engine.

~~~powershell
git clone https://github.com/nekoo-moe/NemoFM.git
Set-Location NemoFM
.\scripts\build.ps1
.\target\release\nemofm.exe --paused
~~~

1. Open the private dashboard link printed in the terminal. Alternatively, open [Dashboard](http://127.0.0.1:3791/dashboard) and enter the key from `station.token`. A normal restart generates a new key.
2. In **Studio**, select an output and play a bundled track. Open [Overlay](http://127.0.0.1:3791/overlay) to check the playback clock.
3. Keep the terminal open. Stop with `Ctrl+C`. For future sessions, run the last command again or double-click `Start-NemoFM.cmd` to start with playback enabled.

> **Keep the station key private.** Never capture the terminal or dashboard on stream. Keep token files, databases, settings exports and sign-in data off GitHub.

### Choose music and visuals

- **YouTube Music** — Select **Đăng nhập** to use your [NemoMusic](https://github.com/nekoo-moe/NemoMusic) library. Search by title and artist, then choose **Phát** or **+ Hàng đợi**. The first two waiting songs preload silently. **Đóng** clears the YouTube Music queue and returns to the paused local player.
- **Studio** — Add FLAC, WAV, MP3, Ogg Vorbis or supported AAC/M4A files to `music/`, then select **Rescan**. Keep at least one playable local track. Pair `Artist - Title.flac` with matching `.jpg`, `.lrc`, `.ttml` or `.txt` files.
- **Lyrics** — Choose local files or online providers including Better Lyrics, AMLL and LRCLIB. Online lookups may send track metadata. **Local only** disables them. Positive offsets show lyrics earlier.
- **Broadcast** — Choose a photo, import a muted looping video or browse the [Sucrose Store](https://github.com/Taiizor/Store). Browser support varies. Try the GIF preview if a wallpaper cannot be embedded. For application wallpapers, capture only the intended Sucrose window and keep Broadcast open.

Use music and visuals you have permission to broadcast. The original-recording filter uses metadata and may miss mislabeled remixes.

<a id="live"></a>
## Set up TikTok LIVE Studio

![TikTok LIVE Studio on a rented PC previewing the portrait overlay](docs/screenshots/tiktok-live-studio.png)

1. Create a scene. Choose **Mobile view** for portrait or a landscape scene for widescreen. Add a **Link** source using the overlay URL for your setup. On a second PC, [configure the tunnel](#tunnel) first.
2. Set the browser source size to **1080 × 1920** for portrait, **1920 × 1080** for landscape or **1280 × 720** for lower load. Start at 30 FPS. Fit the source to the scene and check the mobile preview. NemoFM follows the browser viewport. If the Link source cannot change size, capture a separate browser window sized to the target aspect ratio.
3. **Route audio once.** On one PC, capture system audio or capture the apps individually (`nemofm-nemo.exe` for YouTube Music, `nemofm.exe` for local tracks). On two PCs, send the host's audio output to an input on the broadcast PC using an audio interface or network audio software. Select that input in LIVE Studio and verify the meters before going live.
4. Start the LIVE in TikTok. On the host, open **Dashboard → Audience**, enter the TikTok username **without @**, and select **Connect**. Wait for **Connected**, then ask a viewer to send `!play Mở Lời boum`. Check for the viewer's name next to the queued track.

**ON AIR** describes local playback. **Connected** describes the TikTok chat connection. Comments sent before connection are not replayed.

<a id="tunnel"></a>
## Cloudflare Tunnel for two PCs

Run `cloudflared` on the **NemoFM host**. On the broadcast PC, `127.0.0.1` points back to the broadcast PC. The tunnel carries the overlay and its live data over HTTPS and WebSocket, **not the music audio**.

> The dashboard, control API and overlay share port 3791. Protect the entire hostname. Never port-forward 3791, bypass authentication for the whole site or put the station key in the overlay URL.

Download the [official Windows x64 binary](https://github.com/cloudflare/cloudflared/releases/latest/download/cloudflared-windows-amd64.exe) to the host. In a separate PowerShell window, run the following from the download folder. Keep this window open for a temporary tunnel.

~~~powershell
.\cloudflared-windows-amd64.exe --version
Invoke-RestMethod http://127.0.0.1:3791/health
~~~

<a id="temporary"></a>
### A. Temporary URL without a domain

When the health check returns `ok`, replace the sample address with your email. Use a build that supports [email-restricted Quick Tunnels](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/do-more-with-tunnels/trycloudflare/). If the flag is unavailable, update the binary or use option B.

~~~powershell
.\cloudflared-windows-amd64.exe tunnel --url http://127.0.0.1:3791 --allowed-mail you@example.com
~~~

Append `/overlay` to the generated URL, for example `https://random-host.trycloudflare.com/overlay`. Authenticate on the broadcast PC. The URL changes when you restart the tunnel. Use this only for testing.

<a id="domain"></a>
### B. Stable URL with a Cloudflare domain

1. Choose a hostname such as `fm.example.com`. Before publishing it, go to **Zero Trust → Access controls → Applications**. Create a [self-hosted Access application](https://developers.cloudflare.com/cloudflare-one/access-controls/applications/http-apps/self-hosted-public-app/) for the entire hostname and allow only your broadcast operators' emails.
2. In [Cloudflare Dashboard](https://dash.cloudflare.com/), open **Networking → Tunnels → Create Tunnel**. Name it `NemoFM`, select Windows x64 and follow the [installation instructions](https://developers.cloudflare.com/tunnel/get-started/) on the host. Run the supplied service command as Administrator. Keep its token private.
3. Once the tunnel is **Healthy**, publish the hostname with service type **HTTP** and origin **`127.0.0.1:3791`**. Leave the path empty so `/ws`, scripts, fonts and backgrounds load on the same host.
4. In a private browser window, check that `https://fm.example.com/overlay` requires sign-in. Authenticate and verify that lyrics and the clock advance. If the Link source cannot complete sign-in, capture the authenticated browser window in LIVE Studio.

<a id="commands"></a>
## Viewer commands

| Chat message | Result |
|---|---|
| `!play Mở Lời boum` | Search YouTube Music and queue a matching original recording. |
| `!nhac Nguyễn Văn Mười` · `!request Feel It d4vd` | Alternative request commands. Include the artist for a closer match. |
| `!now` | Show the current track. |
| `!queue` | Show the next track. |
| `!remove` · `!huy` | Cancel your pending search or queued track. |
| `!skip` · `!boqua` | Add a skip vote for the current song. |
| `!help` | Show a short command list. |

NemoFM displays feedback on the overlay. It uses the unofficial [TikTok LIVE Connector](https://github.com/zerodytrash/TikTok-Live-Connector) and does not post replies to chat.

### Queue rules and defaults

- **One waiting song per viewer**, up to 25 queued tracks. The default request cooldown is 15 seconds. Each song plays for up to six minutes.
- **Follow + share + 200 likes** moves your song up one place, once per LIVE. Gifts totaling **10 verified coins** move it to **#2**. Position **#1 stays locked**. If your song is already #1 or #2, the boost and coins are preserved.
- **30 skip messages** advance the track. The same viewer can send multiple messages. Duplicate deliveries of the same message ID count once.
- The overlay lists the first four songs. A request or promotion outside the top four briefly shows the song's actual position.

<a id="help"></a>
## Troubleshooting

| Symptom | First check |
|---|---|
| No requests | Check **Audience → Connected**, the account name and the YouTube Music queue. Ask for a fresh command after connecting. The local library queue is separate. |
| Overlay works but audio is silent | Check the host output, remote audio input and LIVE Studio meters. Test after disconnecting Remote Desktop. |
| Frozen lyrics | Check playback, the tunnel sign-in and WebSocket access to `/ws`. Refresh the Link source. |
| Track fails to load | Try a second original recording. The first run may download yt-dlp. Some recordings are unavailable in certain regions or require an account. |

## Development

Stop the running instance before rebuilding. Run these checks from the repository root.

~~~powershell
cargo test --workspace
cargo test --manifest-path nemo-bridge/Cargo.toml --locked
npm.cmd test --prefix web
node --test web/events.test.mjs
~~~

For a rehearsal, run `.\scripts\start.ps1 -Simulate`. Use port `3792` and `simulation.token`. The simulation uses a separate database and disables real TikTok connections, but shares media files with the live station. Run only one mode at a time.

[Architecture](docs/architecture.md) · [OBS](docs/obs.md) · [QA](docs/verification.md) · [Providers](docs/provider-compatibility.md) · [Credits and licenses](THIRD_PARTY_NOTICES.md)

## License

NemoFM source code is licensed under the [GNU General Public License v3.0 only](LICENSE) (`GPL-3.0-only`). Third-party code, fonts, artwork and music retain their respective licenses. See [third-party notices](THIRD_PARTY_NOTICES.md).

