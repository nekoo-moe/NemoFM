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
        Ok(bytes)
    }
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
            if started && s.state == PlayState::Stopped {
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
