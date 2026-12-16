use nemo_audio::{
    decoder::supported_stream_codecs,
    player::{Player, PlayerDeps},
    sink::{DeviceSinkFactory, OutputSelection},
};
use nemo_core::{
    audio::Origin,
    player::{PlayState, PlayerCommand as Cmd, PlayerEvent},
    track::{Track, TrackId, VideoId},
};
use nemo_ytm::{
    resolver::{StreamStore, persisted_chain_with},
    stream::HttpStreamOpener,
    ytdlp::{YtDlpResolver, locate_yt_dlp},
};
use serde_json::{Value, json};
use std::{
    io::BufRead,
    sync::Arc,
    time::{Duration, Instant},
};

use nemo_audio::sink::{AudioSink, SinkError, SinkFactory};
use nemo_core::{
    audio::{AudioFormat, Codec},
    services::{ByteSource, StreamOpener},
    stream::{ResolvedStream, StreamError, StreamResolver},
};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

// NemoMusic calls SinkFactory after opening and probing the decoder. Hold
// prepared tracks here so no device opens and no samples elapse while queued.
struct Gate {
    device: DeviceSinkFactory,
    released: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
}
impl SinkFactory for Gate {
    fn open(&self, format: AudioFormat) -> Result<Box<dyn AudioSink>, SinkError> {
        self.ready.store(true, Relaxed);
        while !self.released.load(Relaxed) {
            std::thread::park_timeout(Duration::from_millis(10));
        }
        self.device.open(format)
    }
}
struct CheckedOpener {
    http: HttpStreamOpener,
    opus: Arc<AtomicBool>,
}
fn container(header: &[u8; 12]) -> Option<Codec> {
    if header.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) || header.starts_with(b"OggS") {
        Some(Codec::Opus)
    } else if &header[4..8] == b"ftyp" {
        Some(Codec::Aac)
    } else {
        None
    }
}
impl StreamOpener for CheckedOpener {
    fn open(&self, stream: &ResolvedStream) -> Result<Box<dyn ByteSource>, StreamError> {
        let mut bytes = self.http.open(stream)?;
        let mut header = [0; 12];
        bytes
            .read_exact(&mut header)
            .and_then(|_| bytes.rewind())
            .map_err(|_| StreamError::Network("Incomplete audio header".into()))?;
        let kind = container(&header);
        if matches!(stream.info.codec, Codec::Opus | Codec::Aac) && kind.is_none() {
            return Err(StreamError::Network("Invalid audio container".into()));
        }
        self.opus.store(kind == Some(Codec::Opus), Relaxed);
        complete_source(bytes)
    }
}

struct Buffered(std::io::Cursor<Vec<u8>>);
impl std::io::Read for Buffered {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(out)
    }
}
impl std::io::Seek for Buffered {
    fn seek(&mut self, pos: std::io::SeekFrom) -> std::io::Result<u64> {
        self.0.seek(pos)
    }
}
impl ByteSource for Buffered {
    fn byte_len(&self) -> Option<u64> {
        Some(self.0.get_ref().len() as u64)
    }
}

// A successful first range doesn't guarantee the CDN will serve the rest.
// Fail inside open(), while NemoMusic can still invalidate the URL and retry.
fn complete_source(mut bytes: Box<dyn ByteSource>) -> Result<Box<dyn ByteSource>, StreamError> {
    const MAX_BUFFER: u64 = 16 * 1024 * 1024;
    let Some(len) = bytes.byte_len().filter(|n| *n <= MAX_BUFFER) else {
        return Ok(bytes);
    };
    let mut data = vec![0; len as usize];
    bytes.read_exact(&mut data).map_err(|e| {
        if std::env::var_os("NEMO_DIAG").is_some() {
            eprintln!("incomplete stream: {e}");
        }
        StreamError::Network("Incomplete audio stream".into())
    })?;
    Ok(Box::new(Buffered(std::io::Cursor::new(data))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read, Seek, SeekFrom};

    struct Sample(Cursor<Vec<u8>>, bool);
    impl Read for Sample {
        fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
            if self.1 && self.0.position() == 262144 {
                return Err(std::io::Error::other("HTTP status 403"));
            }
            self.0.read(out)
        }
    }
    impl Seek for Sample {
        fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
            self.0.seek(pos)
        }
    }
    impl ByteSource for Sample {
        fn byte_len(&self) -> Option<u64> {
            Some(262145)
        }
    }
    #[test]
    fn reject_refused_or_truncated_tail_before_ready() {
        for denied in [true, false] {
            let input = Sample(Cursor::new(vec![1; 262144]), denied);
            assert!(matches!(
                complete_source(Box::new(input)),
                Err(StreamError::Network(_))
            ));
        }
    }
    #[test]
    fn buffered_song_can_seek_and_rewind() {
        let input = Sample(Cursor::new(vec![7; 262145]), false);
        let mut data = complete_source(Box::new(input)).unwrap();
        assert_eq!(data.stream_position().unwrap(), 0);
        assert_eq!(data.seek(SeekFrom::End(-1)).unwrap(), 262144);
        let mut b = [0];
        data.read_exact(&mut b).unwrap();
        assert_eq!(b, [7]);
        data.rewind().unwrap();
    }
}
// Device latency can leave the reported position a few frames short of
// duration forever. Only finish after sustained lack of forward progress.
struct TailClock {
    anchor: f64,
    since: Instant,
}
impl TailClock {
    fn new() -> Self {
        Self {
            anchor: 0.,
            since: Instant::now(),
        }
    }
    fn finished(
        &mut self,
        now: Instant,
        playing: bool,
        pos: f64,
        duration: Option<Duration>,
    ) -> bool {
        if !playing || pos < 0.1 || (pos - self.anchor).abs() > 0.025 {
            self.anchor = pos;
            self.since = now;
            return false;
        }
        let idle = now.duration_since(self.since);
        match duration {
            Some(d) => pos + 4. >= d.as_secs_f64() && idle >= Duration::from_millis(1200),
            None => idle >= Duration::from_secs(5),
        }
    }
}

#[test]
fn tail_latency_and_pause() {
    let mut clock = TailClock::new();
    let now = Instant::now();
    let len = Some(Duration::from_secs(158));
    let mut check =
        |ms, active, pos| clock.finished(now + Duration::from_millis(ms), active, pos, len);
    assert!(!check(0, true, 10.));
    assert!(!check(2500, true, 10.));
    assert!(!check(2600, true, 157.90));
    assert!(!check(5000, false, 157.90));
    assert!(!check(5100, true, 157.948));
    assert!(!check(6000, true, 157.949));
    assert!(check(6400, true, 157.948));
}

pub fn run() {
    let Ok(rt) = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    else {
        return;
    };
    let handle = rt.handle();
    let mut input = std::io::stdin().lock().lines();
    let Some(Ok(line)) = input.next() else { return };
    let Ok(song) = serde_json::from_str::<Value>(&line) else {
        return;
    };
    let id = song["video"].as_str().unwrap_or_default();
    let Ok(video) = VideoId::parse(id) else {
        return;
    };
    let seconds = song["duration"].as_f64().unwrap_or_default();
    let track = Track {
        id: TrackId(id.into()),
        title: song["title"].as_str().unwrap_or_default().into(),
        artists: vec![song["artist"].as_str().unwrap_or_default().into()],
        album: None,
        duration: (seconds > 0. && seconds <= 86400.).then(|| Duration::from_secs_f64(seconds)),
        origin: Origin::YoutubeMusic,
        video_id: Some(video),
        local_path: None,
        artwork: Default::default(),
        source_url: None,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    drop(input);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if tx.send(v).is_err() {
                break;
            }
        }
        std::process::exit(0)
    });

    let released = Arc::new(AtomicBool::new(song["preload"] != true));
    let ready = Arc::new(AtomicBool::new(false));
    let opus = Arc::new(AtomicBool::new(false));
    let mut alternate = Codec::Aac;
    let warm = HttpStreamOpener::default();
    std::thread::spawn(move || warm.prepare());
    let mut volume = song["volume"].as_u64().unwrap_or(25).min(100) as u8;
    let mut started_at = Instant::now();
    'attempt: for attempt in 0..3 {
        let codec = match attempt {
            0 => None,
            1 => Some(alternate),
            _ => Some(if alternate == Codec::Aac {
                Codec::Opus
            } else {
                Codec::Aac
            }),
        };
        ready.store(false, Relaxed);
        // Keep the same codec selection and stream checks as NemoMusic.
        let installed = locate_yt_dlp();
        let fallback = installed
            .clone()
            .map_or_else(YtDlpResolver::new, YtDlpResolver::with_program)
            .with_fast_args(attempt < 2)
            .with_handle(handle.clone());
        if installed.is_none() {
            nemo_ytm::ytdlp::managed::start_in_background(
                true,
                false,
                None,
                fallback.program_slot(),
            );
        }
        let store = std::env::var_os("LOCALAPPDATA").map(|dir| {
            Arc::new(StreamStore::open(
                std::path::PathBuf::from(dir)
                    .join("NemoFM/cache/tracks")
                    .join(format!("{id}.json")),
            ))
        });
        let codecs = match codec {
            Some(ref c) => std::slice::from_ref(c),
            None => supported_stream_codecs(),
        };
        let resolver = persisted_chain_with(
            fallback.with_allowed_codecs(codecs),
            codecs,
            handle,
            if codec.is_none() { store } else { None },
            None,
        );
        let player = Player::spawn(PlayerDeps {
            resolver: resolver.clone(),
            request: nemo_core::stream::StreamRequest {
                prefer_codec: codec,
                ..Default::default()
            },
            opener: Arc::new(CheckedOpener {
                http: HttpStreamOpener::default(),
                opus: opus.clone(),
            }),
            segments: None,
            sink_factory: Arc::new(Gate {
                ready: ready.clone(),
                released: released.clone(),
                device: DeviceSinkFactory::new(OutputSelection {
                    device: None,
                    options: Default::default(),
                }),
            }),
            local: None,
            offline: None,
            url_resolver: None,
            device_enumerator: None,
            device_watch_interval: None,
        });
        let mut events = player.subscribe();
        player.send(Cmd::SetVolume(volume));
        player.send(Cmd::Play(track.clone()));

        let mut started = false;
        let mut tail = TailClock::new();
        loop {
            while let Ok(v) = rx.try_recv() {
                let n = v["value"].as_f64().unwrap_or_default();
                player.send(match v["op"].as_str().unwrap_or_default() {
                    "activate" => {
                        volume = v["value"].as_u64().unwrap_or(0).min(100) as u8;
                        player.send(Cmd::SetVolume(volume));
                        released.store(true, Relaxed);
                        started_at = Instant::now();
                        continue;
                    }
                    "pause" => Cmd::Pause,
                    "resume" => Cmd::Resume,
                    "seek" => {
                        let state = player.snapshot();
                        let Some(duration) = state.duration else {
                            continue;
                        };
                        if duration.is_zero() || state.live {
                            continue;
                        }
                        Cmd::Seek(Duration::from_secs_f64(n.clamp(0., duration.as_secs_f64())))
                    }
                    "volume" => {
                        volume = n.clamp(0., 100.) as u8;
                        Cmd::SetVolume(volume)
                    }
                    _ => return,
                });
            }
            while let Some(event) = events.try_next() {
                let err = match event {
                    PlayerEvent::Failed { message } => {
                        // Only retry startup. Never replay an already audible song from the beginning.
                        if !started && attempt < 2 && started_at.elapsed() < Duration::from_secs(40)
                        {
                            if let Some(video) = track.video_id.as_ref() {
                                resolver.stream_failed(video);
                            }
                            if attempt == 0 {
                                alternate = if opus.load(Relaxed) {
                                    Codec::Aac
                                } else {
                                    Codec::Opus
                                };
                            }
                            if std::env::var_os("NEMO_DIAG").is_some() {
                                eprintln!("startup attempt {} failed: {}", attempt + 1, message);
                            }
                            continue 'attempt;
                        }
                        message
                    }
                    PlayerEvent::OutputOpenFailed { .. } => {
                        "Không mở được thiết bị phát âm thanh".to_string()
                    }
                    _ => continue,
                };
                println!("{}", json!({"error":err}));
                return;
            }
            if ready.load(Relaxed) && !released.load(Relaxed) {
                println!("{}", json!({"ready":true,"pos":0,"playing":false}));
                std::thread::sleep(Duration::from_millis(40));
                continue;
            }
            let s = player.snapshot();
            let playing = s.state == PlayState::Playing;
            let pos = player.position().as_secs_f64();
            started |= playing && pos > 0.;
            if started
                && (s.state == PlayState::Stopped
                    || tail.finished(Instant::now(), playing, pos, s.duration))
            {
                println!("{}", json!({"ended":true}));
                return;
            }
            if !started && started_at.elapsed() > Duration::from_secs(60) {
                println!(
                    "{}",
                    json!({"error":"NemoMusic không tải được âm thanh trong 60 giây"})
                );
                return;
            }
            println!(
                "{}",
                json!({"pos":pos,"playing":playing,"duration":s.duration.map_or(0.,|d|d.as_secs_f64())})
            );
            std::thread::sleep(Duration::from_millis(if playing { 80 } else { 40 }));
        }
    }
}

#[test]
fn stream_headers() {
    assert_eq!(container(b"<!DOCTYPE ht"), None);
    assert_eq!(container(b"\0\0\0 ftypM4A "), Some(Codec::Aac));
    assert_eq!(
        container(&[26, 69, 223, 163, 0, 0, 0, 0, 0, 0, 0, 0]),
        Some(Codec::Opus)
    );
}

#[test]
#[ignore = "uses the network and local stream cache; set NEMO_TEST_VIDEOS to space-separated IDs"]
fn decode_to_eof() {
    use nemo_audio::stream_decoder::StreamDecoder;
    let rt = tokio::runtime::Runtime::new().unwrap();
    let codecs = supported_stream_codecs();
    for id in std::env::var("NEMO_TEST_VIDEOS")
        .unwrap()
        .split_whitespace()
    {
        let video = VideoId::parse(id).unwrap();
        let store = StreamStore::open(
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
                .join("NemoFM/cache/tracks")
                .join(format!("{id}.json")),
        );
        let fallback = YtDlpResolver::with_program(locate_yt_dlp().unwrap())
            .with_fast_args(true)
            .with_handle(rt.handle().clone())
            .with_allowed_codecs(codecs);
        let resolver =
            persisted_chain_with(fallback, codecs, rt.handle(), Some(Arc::new(store)), None);
        let opener = CheckedOpener {
            http: HttpStreamOpener::default(),
            opus: Arc::new(AtomicBool::new(false)),
        };
        let open = || {
            let stream = rt.block_on(resolver.resolve(&video)).unwrap();
            opener.open(&stream)
        };
        let source = open()
            .or_else(|_| {
                resolver.stream_failed(&video);
                open()
            })
            .unwrap();
        let mut decoder = StreamDecoder::open(source, None).unwrap();
        let format = decoder.info().format;
        let mut block = Vec::new();
        let mut samples = 0u64;
        while decoder.next_block(&mut block).unwrap() {
            samples += block.len() as u64;
        }
        let seconds = samples as f64 / format.channels as f64 / format.sample_rate as f64;
        eprintln!("{id} {:?} decoded {seconds:.2}s", decoder.info().codec);
        assert!(seconds > 0.0);
    }
}
