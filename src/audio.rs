use anyhow::{Context, Result, ensure};
use cpal::{
    Stream,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};
use rustfft::{FftPlanner, num_complex::Complex32};
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
    },
};
use symphonia::core::{audio::SampleBuffer, formats::FormatReader, meta::StandardTagKey as Tag};

#[derive(Clone, Serialize, Deserialize, Debug, Default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub isrc: String,
    pub duration: f64,
    pub art: bool,
}
type Probe = (Box<dyn FormatReader>, Track, Option<Vec<u8>>);
fn open(path: &Path) -> Result<Probe> {
    let src = symphonia::core::io::MediaSourceStream::new(
        Box::new(std::fs::File::open(path)?),
        Default::default(),
    );
    let mut p = symphonia::default::get_probe().format(
        &Default::default(),
        src,
        &Default::default(),
        &Default::default(),
    )?;
    let c = &p.format.default_track().context("No audio")?.codec_params;
    let name = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let (artist, title) = name.split_once(" - ").unwrap_or(("Unknown artist", name));
    let mut t = Track {
        id: path.to_string_lossy().into(),
        artist: artist.into(),
        title: title.into(),
        duration: c.n_frames.unwrap_or(0) as f64 / c.sample_rate.unwrap_or(44100).max(1) as f64,
        ..Default::default()
    };
    if let (Some(tb), Some(n)) = (c.time_base, c.n_frames) {
        let tm = tb.calc_time(n);
        t.duration = tm.seconds as f64 + tm.frac;
    }
    let mut art = std::fs::read(path.with_extension("jpg")).ok();
    for meta in [
        p.metadata.get().and_then(|m| m.current().cloned()),
        p.format.metadata().current().cloned(),
    ]
    .into_iter()
    .flatten()
    {
        for tag in meta.tags() {
            let v = tag.value.to_string();
            match tag.std_key {
                Some(Tag::TrackTitle) => t.title = v,
                Some(Tag::Artist) => t.artist = v,
                Some(Tag::Album) => t.album = v,
                Some(Tag::IdentIsrc) => t.isrc = v,
                _ => (),
            }
        }
        if art.is_none() {
            art = meta.visuals().first().map(|v| v.data.to_vec())
        }
    }
    t.art = art.is_some();
    Ok((p.format, t, art))
}
pub fn scan(dir: &Path, out: &mut Vec<Track>) -> Result<()> {
    for item in std::fs::read_dir(dir)? {
        let path = item?.path();
        if path.is_symlink() {
            continue;
        }
        if path.is_dir() {
            scan(&path, out)?
        } else if matches!(
            path.extension()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_lowercase()
                .as_str(),
            "flac" | "wav" | "mp3" | "ogg" | "m4a" | "aac" | "opus" | "mp4"
        ) {
            match open(&path) {
                Ok((_, t, _)) => out.push(t),
                Err(e) => eprintln!("{}: {e}", path.display()),
            }
        }
    }
    Ok(())
}
pub struct Audio {
    frames: Vec<[f32; 2]>,
    rate: u32,
    pub art: Option<Vec<u8>>,
    gain: f32,
}
impl Audio {
    pub fn duration(&self) -> f64 {
        self.frames.len() as f64 / self.rate as f64
    }
    pub fn decode(id: &str) -> Result<Arc<Self>> {
        let (mut f, _, art) = open(Path::new(id))?;
        let track = f.default_track().context("No track")?;
        let tid = track.id;
        let mut decoder =
            symphonia::default::get_codecs().make(&track.codec_params, &Default::default())?;
        let mut frames = vec![];
        let mut rate = 0;
        let mut power = 0.;
        loop {
            let packet = match f.next_packet() {
                Ok(p) => p,
                Err(symphonia::core::errors::Error::IoError(e))
                    if e.kind() == std::io::ErrorKind::UnexpectedEof =>
                {
                    break;
                }
                Err(e) => return Err(e.into()),
            };
            if packet.track_id() != tid {
                continue;
            }
            let data = decoder.decode(&packet)?;
            rate = data.spec().rate;
            let n = data.spec().channels.count();
            ensure!(
                n > 0 && rate > 0 && frames.len() < 32_000_000,
                "Audio exceeds decode budget"
            );
            let mut buf = SampleBuffer::<f32>::new(data.capacity() as u64, *data.spec());
            buf.copy_interleaved_ref(data);
            for v in buf.samples().chunks_exact(n) {
                frames.push([v[0], v[1 % n]]);
                power += f64::from(v[0]).powi(2)
            }
        }
        ensure!(!frames.is_empty(), "Empty audio");
        let gain = (0.11 / (power / frames.len() as f64).sqrt()).clamp(0.25, 3.) as f32;
        Ok(Arc::new(Self {
            frames,
            rate,
            art,
            gain,
        }))
    }
}
pub fn devices() -> Vec<String> {
    cpal::default_host()
        .output_devices()
        .into_iter()
        .flatten()
        .filter_map(|d| d.name().ok())
        .collect()
}
#[derive(Default)]
pub struct Clock {
    frame: AtomicUsize,
    pub paused: AtomicBool,
    pub volume: AtomicUsize,
    latency: AtomicUsize,
    pub failed: AtomicBool,
}
pub struct Output {
    pub clock: Arc<Clock>,
    rate: u32,
    _stream: Stream,
}
impl Output {
    pub fn start(
        audio: Arc<Audio>,
        name: &str,
        pos: f64,
        volume: usize,
        paused: bool,
        normalize: bool,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let dev = if name.is_empty() {
            host.default_output_device()
        } else {
            host.output_devices()?
                .find(|d| d.name().ok().as_deref() == Some(name))
        }
        .context("Output unavailable")?;
        let config: cpal::StreamConfig = dev.default_output_config()?.into();
        let channels = config.channels as usize;
        let rate = config.sample_rate.0;
        let clock = Arc::new(Clock::default());
        clock.frame.store((pos * rate as f64) as usize, Relaxed);
        clock.volume.store(volume, Relaxed);
        clock.paused.store(paused, Relaxed);
        let c = clock.clone();
        let err = clock.clone();
        let ratio = audio.rate as f64 / rate as f64;
        let stream = dev.build_output_stream(
            &config,
            move |out: &mut [f32], info| {
                let ts = info.timestamp();
                if let Some(d) = ts.playback.duration_since(&ts.callback) {
                    c.latency.store(d.as_micros() as usize, Relaxed)
                }
                if c.paused.load(Relaxed) {
                    out.fill(0.);
                    return;
                }
                let initial = c.frame.load(Relaxed);
                let mut frame = initial;
                let volume =
                    c.volume.load(Relaxed) as f32 / 100. * if normalize { audio.gain } else { 1. };
                for sample in out.chunks_exact_mut(channels) {
                    let x = frame as f64 * ratio;
                    let i = x as usize;
                    if let Some(a) = audio.frames.get(i) {
                        let b = audio.frames.get(i + 1).unwrap_or(a);
                        for (j, s) in sample.iter_mut().enumerate() {
                            let k = j % 2;
                            *s = ((a[k] + (b[k] - a[k]) * x.fract() as f32) * volume).clamp(-1., 1.)
                        }
                    } else {
                        sample.fill(0.)
                    }
                    frame += 1;
                }
                let _ = c.frame.compare_exchange(initial, frame, Relaxed, Relaxed);
            },
            move |_| err.failed.store(true, Relaxed),
            None,
        )?;
        stream.play()?;
        Ok(Self {
            clock,
            rate,
            _stream: stream,
        })
    }
    pub fn latency(&self) -> f64 {
        self.clock.latency.load(Relaxed) as f64 / 1e6
    }
    pub fn position(&self) -> f64 {
        (self.clock.frame.load(Relaxed) as f64 / self.rate as f64 - self.latency()).max(0.)
    }
    pub fn seek(&self, t: f64) {
        self.clock
            .frame
            .store((t * self.rate as f64) as usize, Relaxed)
    }
}
impl Default for Meter {
    fn default() -> Self {
        Self {
            planner: FftPlanner::new(),
            levels: [0.; 4],
        }
    }
}
pub struct Meter {
    planner: FftPlanner<f32>,
    levels: [f32; 4],
}
impl Meter {
    pub fn read(&mut self, a: &Audio, t: f64, playing: bool) -> [f32; 4] {
        let mut data = [Complex32::default(); 1024];
        let mut v = [0f32; 4];
        if playing {
            for (i, (s, f)) in data
                .iter_mut()
                .zip(a.frames.iter().skip((t * a.rate as f64) as usize))
                .enumerate()
            {
                let x = (f[0] + f[1]) * 0.5;
                v[0] += x * x / 1024.;
                s.re = x * (std::f32::consts::PI * i as f32 / 1024.).sin().powi(2)
            }
            self.planner.plan_fft_forward(1024).process(&mut data);
            for (i, x) in data[..512].iter().enumerate() {
                v[match i * a.rate as usize / 1024 {
                    0..=200 => 1,
                    201..=2500 => 2,
                    _ => 3,
                }] += x.norm_sqr() / 196608.
            }
        }
        for (s, x) in self.levels.iter_mut().zip(v) {
            let delta = x.sqrt() - *s;
            *s += delta * if delta > 0. { 0.45 } else { 0.12 }
        }
        self.levels
    }
}
