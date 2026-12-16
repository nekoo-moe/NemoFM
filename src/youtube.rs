use crate::audio::Track;
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};
use std::{
    process::Stdio,
    time::{Duration, Instant},
};
use tokio::{io::AsyncWriteExt, process::Command, sync::Semaphore};

// Only the isolated NemoMusic executable links the account and catalog libraries.
struct Batch {
    key: Option<String>,
    at: Instant,
    rows: Vec<Value>,
}
static SONGS: std::sync::Mutex<std::collections::VecDeque<Batch>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());
pub fn approved(request: &Value) -> Option<Value> {
    let id = request["video"].as_str()?;
    SONGS
        .lock()
        .ok()?
        .iter()
        .rev()
        .flat_map(|b| &b.rows)
        .find(|s| s["video"] == id)
        .cloned()
}
pub async fn catalog(request: Value) -> Result<Value> {
    static LOCK: Semaphore = Semaphore::const_new(2);
    let _permit = tokio::time::timeout(Duration::from_secs(8), LOCK.acquire())
        .await
        .context("NemoMusic is already handling a request")??;
    let action = request["action"].as_str().context("Missing action")?;
    let query = request["query"].as_str().unwrap_or_default().trim();
    ensure!(
        matches!(
            action,
            "login" | "status" | "search" | "playlists" | "playlist" | "liked"
        ) && query.len() <= 512,
        "Invalid catalog request"
    );
    if action == "search" {
        ensure!(
            !crate::originals::alternate(query),
            "Original recordings only. Search for the song title and artist."
        );
    }
    let key = (action == "search").then(|| query.trim().to_lowercase());
    if let Some(ref q) = key {
        let cache = SONGS
            .lock()
            .map_err(|_| anyhow::anyhow!("Catalog unavailable"))?;
        if let Some(batch) = cache
            .iter()
            .rev()
            .find(|b| b.key.as_ref() == Some(q) && b.at.elapsed() < Duration::from_secs(120))
        {
            return Ok(json!({"songs":batch.rows}));
        }
    }
    let exe = std::env::current_dir()?.join("nemo-bridge/target/debug/nemofm-nemo.exe");
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .context("Build the NemoMusic bridge with scripts/build-nemo.ps1 first")?;
    let input = json!({"action":action,"query":query}).to_string();
    child
        .stdin
        .take()
        .context("Missing input pipe")?
        .write_all(input.as_bytes())
        .await?;
    let timeout = if action == "login" { 630 } else { 35 };
    let output = tokio::time::timeout(Duration::from_secs(timeout), child.wait_with_output())
        .await
        .context("NemoMusic timed out")??;
    ensure!(
        output.status.success(),
        "NemoMusic could not open the catalog"
    );
    let mut result: Value =
        serde_json::from_slice(&output.stdout).context("Invalid catalog response")?;
    if let Some(error) = result["error"].as_str() {
        anyhow::bail!("{}", error)
    }
    let mut cache = SONGS
        .lock()
        .map_err(|_| anyhow::anyhow!("Catalog unavailable"))?;
    if action == "login" {
        cache.clear();
    }
    if let Some(rows) = result["songs"].as_array_mut() {
        rows.retain(|row| {
            let field = |k: &str| row[k].as_str().unwrap_or_default();
            crate::originals::allowed(
                field("title"),
                field("artist"),
                field("album"),
                Some(field("video")),
            )
        });
        if action == "search" {
            crate::search::rank(query, rows);
        }
        if !rows.is_empty() {
            if cache.len() >= 32 {
                cache.pop_front();
            }
            cache.push_back(Batch {
                key,
                at: Instant::now(),
                rows: rows.clone(),
            });
        }
    }
    Ok(result)
}

pub struct Playback {
    pub track: Track,
    pub position: f64,
    pub rate: f64,
    pub ready: bool,
    pub playing: bool,
    pub seekable: bool,
    pub seen: Instant,
    worker: Option<tokio::process::Child>,
    samples: tokio::sync::mpsc::Receiver<Value>,
    seq: u64,
}
impl Playback {
    pub fn start(v: &Value) -> Result<Self> {
        let video = v["video"].as_str().context("Missing video")?;
        ensure!(
            video.len() == 11
                && video
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)),
            "Invalid YouTube ID"
        );
        let text = |key: &str| {
            v[key]
                .as_str()
                .unwrap_or_default()
                .chars()
                .filter(|c| !c.is_control())
                .take(250)
                .collect::<String>()
        };
        let track = Track {
            id: format!("yt:{video}"),
            title: text("title"),
            artist: text("artist"),
            album: text("album"),
            duration: v["duration"].as_f64().unwrap_or_default().clamp(0., 86400.),
            ..Default::default()
        };
        ensure!(!track.title.is_empty(), "Missing song title");
        Ok(Self {
            track,
            position: 0.,
            rate: 1.,
            ready: false,
            playing: false,
            seekable: false,
            seen: Instant::now(),
            worker: None,
            samples: tokio::sync::mpsc::channel(1).1,
            seq: 0,
        })
    }
    pub async fn open(v: &Value, volume: usize) -> Result<Self> {
        use tokio::io::{AsyncBufReadExt, BufReader};
        let mut p = Self::start(v)?;
        let mut child =
            Command::new(std::env::current_dir()?.join("nemo-bridge/target/debug/nemofm-nemo.exe"))
                .arg("--play")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .kill_on_drop(true)
                .spawn()
                .context("NemoMusic player unavailable")?;
        let mut lines =
            BufReader::new(child.stdout.take().context("Missing player output")?).lines();
        let (tx, rx) = tokio::sync::mpsc::channel(16);
        tokio::spawn(async move {
            while let Ok(Some(line)) = lines.next_line().await {
                if let Ok(sample) = serde_json::from_str(&line)
                    && tx.send(sample).await.is_err()
                {
                    break;
                }
            }
        });
        p.worker = Some(child);
        p.samples = rx;
        let mut config = v.clone();
        config["volume"] = json!(volume);
        p.send(&config).await?;
        Ok(p)
    }
    pub async fn send(&mut self, v: &Value) -> Result<()> {
        let input = self
            .worker
            .as_mut()
            .and_then(|c| c.stdin.as_mut())
            .context("Player closed")?;
        input.write_all(format!("{v}\n").as_bytes()).await?;
        Ok(())
    }
    pub fn poll(&mut self) -> Result<(bool, bool)> {
        let mut changed = false;
        loop {
            match self.samples.try_recv() {
                Ok(mut sample) => {
                    if let Some(err) = sample["error"].as_str() {
                        anyhow::bail!("{err}")
                    }
                    if sample["ended"] == true {
                        return Ok((changed, true));
                    }
                    self.ready = sample["ready"] == true;
                    sample["seq"] = json!(self.seq + 1);
                    changed |= self.update(&sample)?;
                }
                Err(tokio::sync::mpsc::error::TryRecvError::Empty) => break,
                Err(_) => anyhow::bail!("NemoMusic đã dừng phát"),
            }
        }
        ensure!(
            self.seen.elapsed() < Duration::from_secs(15),
            "NemoMusic không phản hồi"
        );
        Ok((changed, false))
    }
    pub fn update(&mut self, v: &Value) -> Result<bool> {
        let seq = v["seq"].as_u64().context("Missing sequence")?;
        ensure!(seq > self.seq, "Old player update");
        let duration = v["duration"].as_f64().unwrap_or_default();
        let pos = v["pos"].as_f64().context("Missing position")?;
        ensure!(
            (0.0..=86400.).contains(&pos) && (0.0..=86400.).contains(&duration),
            "Invalid player time"
        );
        let seekable = duration > 0.;
        let change = seekable != self.seekable
            || (seekable && (self.track.duration - duration).abs() >= 0.25);
        self.seekable = seekable;
        if change && seekable {
            self.track.duration = duration
        }
        self.position = pos;
        self.rate = v["rate"].as_f64().unwrap_or(1.).clamp(0.25, 4.);
        self.playing = v["playing"] == true;
        self.seen = Instant::now();
        self.seq = seq;
        Ok(change)
    }
    pub fn estimate(&self) -> f64 {
        self.position
            + if self.playing {
                self.seen.elapsed().as_secs_f64().min(0.35) * self.rate
            } else {
                0.
            }
    }
}
#[test]
fn player_clock() {
    assert!(Playback::start(&json!({"video":"../localfile","title":"Other"})).is_err());
    let mut p = Playback::start(&json!({"video":"a1B34567890","title":"Hà Nội"})).unwrap();
    let sample = json!({"seq":3,"pos":43.2,"playing":false,"duration":186});
    assert!(p.update(&sample).unwrap());
    assert_eq!(p.estimate(), 43.2);
    assert!(p.update(&sample).is_err());
}
