# Upstream study

Inspected shallow Git checkouts before writing the parser. Reproduce with git clone and git checkout at the revisions below. The live integration now vendors Braccato motionCurves.ts under MIT.

## [Better Lyrics](https://github.com/better-lyrics/better-lyrics/tree/49a08ac3ba02deb5352cc904fc18f60c3478bc69/src/modules/lyrics) · GPLv3

Revision 49a08ac3ba02deb5352cc904fc18f60c3478bc69. In providers/shared.ts, priority is separate from the source map, per-key caches are versioned (2.2.0), in-flight answers coalesce, and Unison has separate cache semantics. providerList.ts retains disabled keys. unified.ts brokers SSE results and metadata, normalizes ISRC, resolves source waiters, and renews JWTs through Turnstile. unison.ts separates personalized votes from lookup and revalidation by video. ytCaptions.ts selects manual language tracks. These rely on infrastructure or video context that local audio lacks.

lyrics.ts coordinates pins, aborted requests, prefetch and segment remapping. selection.ts defers tentative winners through a quiet period. sourceAgreement.ts counts one best text per source and requires at least two supporters and a strict majority at similarity ≥0.5. segmentMap.ts follows counterpart segment boundaries, shifts nested parts and accounts for gaps over five seconds. An offset alone cannot correct edits inside a video.

NemoFM independently implements pending remote work with cancellation on change, preference modes, exact recording gates before sync ranking, explicit local overrides, and manual millisecond offsets. No YouTube intercepts, cross-source voting, automatic video mapping, extension cache or extension code. Two possible answers with no trusted video reference do not justify a majority heuristic. This source distribution contains no Better Lyrics derivative files. If porting GPL code later, preserve notices and make the covered combined work and corresponding source available under GPLv3 as applicable.

## [Braccato](https://github.com/better-lyrics/braccato/tree/eddfba2f3cc3021ec47c7fa411ff5d069918610d/packages) · MIT

Revision eddfba2f3cc3021ec47c7fa411ff5d069918610d. core 1.22.0 renderer.ts composes a host-injected document/window, styles, rendered lines and per-instance animation engine. engine/tick.ts coordinates culling, line lifecycle and scrolling. engine/clock.ts handles steps in Gecko playhead reports with a 60 ms resync threshold and limited slew. highlight 0.3.2 is syntax highlighting and editing, not karaoke playback. parsers 0.4.3 contains plain, LRC/enhanced, TTML, QRC, SRT, format detection, credit recognition and gap processing. lrc.ts treats timed empty lines as stops and supports trailing background groups.

NemoFM adapts the line/part model and gap semantics in independent Rust code, measures in seconds, and keeps a small fixed verse in the DOM. The full scrolling engine, browser parser and editor would duplicate the Rust timeline or introduce unneeded layout. Verse.tsx uses bakeMotion directly from the MIT source. Its XML reader supports a subset of TTML, without a claim of format equivalence.

## Lyric typography and timing

Better Lyrics delegates rendering in [lyricsRenderer.ts](https://github.com/better-lyrics/better-lyrics/blob/49a08ac3ba02deb5352cc904fc18f60c3478bc69/src/modules/ui/lyricsRenderer.ts). Its [font declarations](https://github.com/better-lyrics/better-lyrics/blob/49a08ac3ba02deb5352cc904fc18f60c3478bc69/public/fonts/fonts.css) include Satoshi Variable normal 300–900. public/css/blyrics/misc.css adds multilingual fallbacks. The pinned @braccato/core 2.0.0-beta.22 dist/styles/variables.css and lyrics.css specify a Satoshi-led stack, Noto Sans fallbacks, 3rem, 700, 1.333 line height and no extra tracking. White active lines gain full opacity versus 0.3, with 0.95 to 1 scaling and 0.33/0.5 second fades.

In Chromium, the bundled Satoshi switched to Arial for part of the Vietnamese U+1EA0–U+1EF9 range. NemoFM self-hosts [Be Vietnam Pro](https://github.com/bettergui/BeVietnamPro) via Fontsource under OFL. The fallback order is Noto Sans, Segoe UI, Roboto, Arial and sans-serif. Weight stays 700 throughout. The fixed anchor replaces scale changes. A short rise and fade respect reduced motion.

[Braccato engine](https://github.com/better-lyrics/braccato/tree/eddfba2f3cc3021ec47c7fa411ff5d069918610d/packages/core/src/engine) letterPlans.ts, sweepPlans.ts and lineScroll.ts informed the renderer. Each timed unit maps playback progress to a linear mask from −20/−10% through 140/150%. Contiguous syllables share a wrapping group. Untimed text has no invented syllable timings.
