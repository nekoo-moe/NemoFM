# Runtime

One Rust executable hosts Axum, the local library, queue policy, device output and SQLite. The nemofm-lyrics crate is separate for parser and provider tests. The overlay is silent. A native helper handles YouTube Music audio on the default device. An optional Node child reads TikTok events through stdout without access to a dashboard key via arguments. It uses a bounded recent-ID set, one-second event throttling and reconnect delay from 1 to 60 seconds.

## Playback

Symphonia probes tags and artwork, decodes complete files to immutable stereo float buffers and preloads one candidate. CPAL writes the sole device stream. Source rate conversion uses linear interpolation. Precomputed RMS gain and level clamping are optional normalization. No mutex, network, allocation or log call in the output closure. Atomic frame advancement and callback timestamps estimate audible time. Device error flags trigger reopening. RustFFT reads an adjacent 1024-sample window on the control side for RMS and three smoothed frequency bands. This measures source energy before the device fader.

CPAL exposes the frame position and output timestamps needed here. Rodio would add another sink abstraction. Linear interpolation avoids a Rubato pipeline but is less suitable for aggressive downsampling. There is no FFmpeg process. Seek and skip are serialized. A fresh UUID identifies each new play, stale remote lyric tasks are aborted, and viewer commands are bound to the playback snapshot at ingress.

## State

The engine owns the only mutable station. Axum sends authenticated operations through a bounded queue of 64 with individual replies. Separate latest-value watch channels carry station changes, artwork and 80 ms clock updates. Slow connections skip intermediate state and have a send deadline. Position packets include compact analysis, instance, track, sequence, monotonic seconds, rate, device latency and play flag. No PCM goes to the browser. The browser measures echo RTT, interpolates against its own time origin, slews small differences and limits extrapolation on loss to 320 ms. Reconnection requests a fresh snapshot by opening a new socket.

SQLite schema version 1 uses WAL. Queue, configuration, current item and recent items are serialized together. Position checkpoints are written with state changes and at ten-second intervals. Imports, indexed track data and a rolling 1000-entry UTC event history use separate tables. Local media paths are library IDs. Moving a file changes its ID. Remote results are memory-only. The service assumes a trusted Windows user profile and a private workspace. /health reports HTTP liveness, not audio quality.

The authenticated catalog endpoint invokes the pinned NemoMusic account bridge. Only catalog fields and status cross into the studio. A bounded cache resolves selected IDs against filtered server metadata. NemoMusic runs the player in a separate process. Commands and device clock samples travel over private pipes. The engine terminates the child on close, song replacement or shutdown. A failed or finished stream restores the paused local station. The player uses the NemoMusic StreamStore under %LOCALAPPDATA%/NemoFM/cache, which contains expiring private stream metadata. Do not publish this folder. The executable checks cached streams before reuse.
