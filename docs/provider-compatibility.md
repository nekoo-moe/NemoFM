# Provider audit

Evidence comes from the pinned files in [upstream analysis](upstream-analysis.md) and [LRCLIB reference](https://lrclib.net/docs.txt). Provider status in the studio identifies the selected source. Only local and LRCLIB are selectable.

| Source | Observed timing / payload | Access and metadata | NemoFM |
|---|---|---|---|
| Local | Plain, line and enhanced LRC, TTML spans | Same basename or studio import tied to local path | Available offline, imports in SQLite |
| LRCLIB | Plain or synced LRC in JSON | Public search, identified User-Agent, artist + title then duration, album and ISRC where supplied | Optional, process cache of 32 successful tracks. No persisted remote text. |
| Better Lyrics | Synced / rich keys | Unified video metadata, authenticated stream | Authentication required |
| Portato | Rich key | Same stream | Authentication required |
| Legato | Line key | Same stream | Authentication required |
| Spicy | Line / rich | Same stream | Authentication required |
| BiniLyrics | binimum line / rich keys | Same stream | Authentication required |
| Unison | Community variants, votes, reports | Video ID, direct revalidation and stream, personal actions depend on identity | Unsupported |
| YouTube captions | Timed manual caption tracks | Player track info and language | Unsupported |
| YouTube lyrics | Player-provided text | YouTube Music context | Unsupported |

For the restricted rows a standalone grant, format contract, redistribution rights, API quotas, attribution and cache permissions were not established. No requests, token reuse or cache for those services. Rich keys alone do not prove syllable granularity. No assumption that lyrics licenses cover broadcast. Obtain performance and display permissions.

LRCLIB documents approximate identified-client limits of 90 requests/min/IP and optional registration. HTTP 429, authentication errors, transient failures and no matches are distinct. Best sync prefers timed parts over timed lines over plain. Strict matching can reject legitimate spelling variants. Local first skips network for the bundled ensemble, and Local only disables remote fetching entirely. Plain lyrics are static. Full TTML profiles, QRC, automatic version alignment, separately scored syllables and translation lookup are unsupported.
