# OBS setup

1. Start NemoFM. Add a Browser Source pointing at http://127.0.0.1:3791/overlay. Copy OBS URL in Studio gives this same address. Keep the dashboard and key off screen.
2. Set the source and canvas to 1920 × 1080 at 30 fps for Balanced. Use 1280 × 720 and Low for less work. For High, set 60 fps in OBS as well. OBS dimensions are independent of the dashboard quality setting. Optional query parameters include ?fps=30, ?guides and ?drift (High only). Keep the guides out of the live program.
3. Capture nemofm.exe once with Application Audio Capture on Windows if supported. Alternatively capture the selected output through a dedicated virtual device. Avoid capturing both desktop audio and the same application signal. Overlay clients carry no program audio. Custom video backgrounds play muted.
4. Make a private recording. Compare the supplied melody note attacks with the syllables. Calibrate OBS audio delay and global lyric offset separately. Audio device buffer timing excludes added capture, encoding, player and network delay. Positive lyric offsets move the visual earlier. Test refresh and pause before broadcasting.
5. For transparent independent sources append /lyrics, /now-playing, /queue, /notifications or /visualizer to /overlay. Use the same canvas size on all. Each creates its own browser rendering load. Prefer one combined source where possible.

No OBS installation was found at the standard Windows location during verification. The browser routes are tested separately from OBS. Only broadcast music, artwork and lyrics you are authorized to use.
