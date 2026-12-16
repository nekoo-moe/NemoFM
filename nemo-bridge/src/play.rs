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

    use nemo_core::audio::Codec;
    let mut volume = song["volume"].as_u64().unwrap_or(25).min(100) as u8;
    let started_at = Instant::now();
    'attempt: for (attempt, codec) in [None, Some(Codec::Aac), Some(Codec::Opus)]
        .into_iter()
        .enumerate()
    {
        // Keep the same codec selection and stream checks as NemoMusic.
        let installed = locate_yt_dlp();
        let fallback = installed
            .clone()
            .map_or_else(YtDlpResolver::new, YtDlpResolver::with_program)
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
                std::path::PathBuf::from(dir).join("NemoFM/cache/music.json"),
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
            resolver,
            request: nemo_core::stream::StreamRequest {
                prefer_codec: codec,
                ..Default::default()
            },
            opener: Arc::new(HttpStreamOpener::default()),
            segments: None,
            sink_factory: Arc::new(DeviceSinkFactory::new(OutputSelection {
                device: None,
                options: Default::default(),
            })),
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
            std::thread::sleep(Duration::from_millis(if playing { 100 } else { 200 }));
        }
    }
}
