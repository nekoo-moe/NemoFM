mod requests;
use crate::{Reply, audio::*, queue::*};
use anyhow::{Context, Result, bail, ensure};
use nemofm_lyrics::{Line, parse, rank};
use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};
use std::{
    path::Path,
    sync::{Arc, atomic::Ordering::Relaxed},
    time::{Duration, Instant},
};
use sysinfo::{ProcessesToUpdate, System};
use tokio::sync::{mpsc, watch};
type Sender<T> = watch::Sender<Arc<T>>;
type Preload = tokio::task::JoinHandle<Result<Arc<Audio>>>;
const BROADCAST_LIMIT: f64 = 360.;
fn airtime(duration: f64) -> f64 {
    if duration > 0. {
        duration.min(BROADCAST_LIMIT)
    } else {
        BROADCAST_LIMIT
    }
}
#[test]
fn six_minute_limit() {
    assert_eq!(airtime(125.), 125.);
    assert_eq!(airtime(360.), 360.);
    assert_eq!(airtime(623.), 360.);
    assert_eq!(airtime(0.), 360.);
}
#[derive(Default)]
struct Pending {
    song: Value,
    worker: Option<crate::youtube::Playback>,
    failed: bool,
}
pub struct Engine {
    live: requests::Live,
    resume_local: bool,
    upcoming: std::collections::VecDeque<Pending>,
    db: Connection,
    station: Station,
    tracks: Vec<Track>,
    sim: bool,
    youtube: Option<crate::youtube::Playback>,
    output: Option<Output>,
    audio: Arc<Audio>,
    instance: String,
    snap: Sender<String>,
    ticks: Sender<String>,
    art: Sender<Vec<u8>>,
    seq: u64,
    start: Instant,
    lines: Vec<Line>,
    source: String,
    provider: Option<tokio::task::JoinHandle<Result<nemofm_lyrics::Answer, &'static str>>>,
    preload: Vec<(String, Preload)>,
    notice: String,
    notice_at: Instant,
    platform: String,
    connector: Option<tokio::process::Child>,
    system: System,
    devices: Vec<String>,
    error: String,
    events: Option<mpsc::Receiver<Value>>,
    paused: bool,
    position: f64,
    retry: Instant,
    cache: std::collections::HashMap<String, nemofm_lyrics::Answer>,
}
fn scan(db: &mut Connection) -> Result<Vec<Track>> {
    let mut tracks = vec![];
    crate::audio::scan(Path::new("music"), &mut tracks)?;
    tracks.retain(|t| {
        crate::originals::allowed(&t.title, &t.artist, &t.album, None)
            && !crate::originals::alternate(&t.id)
    });
    tracks.sort_by_key(|t| (!t.id.contains("Qua Ô Cửa"), t.title.clone()));
    let tx = db.transaction()?;
    tx.execute("DELETE FROM library", [])?;
    for t in &tracks {
        tx.execute(
            "INSERT INTO library VALUES(?,?)",
            [&t.id, &serde_json::to_string(t)?],
        )?;
    }
    tx.commit()?;
    Ok(tracks)
}
fn load(db: &Connection) -> Result<Station> {
    db.execute_batch(include_str!("../schema.sql"))?;
    let data: Option<String> = db
        .query_row("SELECT data FROM state WHERE id=1", [], |r| r.get(0))
        .optional()?;
    Ok(match data {
        Some(s) => serde_json::from_str(&s)?,
        None => Station::default(),
    })
}
impl Engine {
    pub fn new(
        sim: bool,
        snap: Sender<String>,
        ticks: Sender<String>,
        art: Sender<Vec<u8>>,
    ) -> Result<Self> {
        let mut db = Connection::open(if sim {
            "simulation.sqlite"
        } else {
            "aura.sqlite"
        })?;
        let mut station = load(&db)?;
        let tracks = scan(&mut db)?;
        station
            .queue
            .retain(|r| tracks.iter().any(|t| t.id == r.id));
        let previous_id = station.current.id.clone();
        let mut audio = None;
        for t in tracks
            .iter()
            .filter(|t| t.id == station.current.id)
            .chain(tracks.iter())
        {
            if !station.settings.allows(t) {
                continue;
            }
            match Audio::decode(&t.id) {
                Ok(a) => {
                    audio = Some(a);
                    if station.current.id != t.id {
                        station.current = Request {
                            id: t.id.clone(),
                            ..Default::default()
                        }
                    }
                    break;
                }
                Err(e) => eprintln!("{}: {e}", t.id),
            }
        }
        let mut position = db
            .query_row("SELECT data FROM state WHERE id=2", [], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .and_then(|s| s.parse().ok())
            .unwrap_or_default();
        if previous_id != station.current.id {
            position = 0.;
        }
        let mut e = Self {
            db,
            station,
            tracks,
            sim,
            youtube: None,
            live: Default::default(),
            resume_local: false,
            upcoming: Default::default(),
            output: None,
            audio: audio.context("No playable songs in music/")?,
            instance: String::new(),
            snap,
            ticks,
            art,
            seq: 0,
            start: Instant::now(),
            lines: vec![],
            source: String::new(),
            provider: None,
            preload: Vec::new(),
            notice: String::new(),
            notice_at: Instant::now(),
            platform: "Disconnected".into(),
            connector: None,
            system: System::new(),
            devices: devices(),
            error: String::new(),
            events: None,
            paused: std::env::args().any(|a| a == "--paused"),
            position,
            retry: Instant::now(),
            cache: Default::default(),
        };
        e.begin()?;
        Ok(e)
    }
    fn duration(&self) -> f64 {
        airtime(self.full_duration())
    }
    fn full_duration(&self) -> f64 {
        self.youtube
            .as_ref()
            .map_or_else(|| self.audio.duration(), |y| y.track.duration)
    }
    fn current(&self) -> Result<&Track> {
        if let Some(yt) = &self.youtube {
            return Ok(&yt.track);
        }
        self.tracks
            .iter()
            .find(|t| t.id == self.station.current.id)
            .context("Track removed")
    }
    fn restart(&mut self) {
        self.output = None;
        let s = &self.station.settings;
        match Output::start(
            self.audio.clone(),
            &s.device,
            self.position,
            s.volume,
            self.paused,
            s.normalize,
        ) {
            Ok(out) => {
                self.output = Some(out);
                self.error.clear()
            }
            Err(e) => {
                self.error = e.to_string();
                self.retry = Instant::now() + Duration::from_secs(5)
            }
        }
    }
    fn begin(&mut self) -> Result<()> {
        self.instance = uuid::Uuid::new_v4().to_string();
        self.station.votes.clear();
        self.notice.clear();
        self.position = self.position.min(self.duration());
        self.art
            .send_replace(Arc::new(self.audio.art.clone().unwrap_or_default()));
        self.restart();
        self.lyrics()?;
        self.log(&format!("Playing · {}", self.current()?.title))?;
        self.save()?;
        self.prefetch();
        Ok(())
    }
    fn lyrics(&mut self) -> Result<()> {
        if let Some(task) = self.provider.take() {
            task.abort()
        }
        let t = self.current()?.clone();
        let mode = &self.station.settings.provider;
        let saved: Option<String> = self
            .db
            .query_row("SELECT data FROM lyrics WHERE id=?", [&t.id], |r| r.get(0))
            .optional()?;
        let raw = saved
            .or_else(|| {
                if self.youtube.is_some() {
                    return None;
                }
                ["ttml", "lrc", "txt"].iter().find_map(|ext| {
                    std::fs::read_to_string(Path::new(&t.id).with_extension(ext)).ok()
                })
            })
            .unwrap_or_default();
        self.lines = if mode == "LRCLIB only" {
            vec![]
        } else {
            parse(&raw, self.full_duration())
        };
        self.source = if self.lines.is_empty() {
            "No match"
        } else {
            "Local"
        }
        .into();
        if mode == "Local only" || (mode == "Local first" && !self.lines.is_empty()) {
            return Ok(());
        }
        if let Some((source, lines)) = self.cache.get(&t.id) {
            if mode != "Best sync" || rank(lines) > rank(&self.lines) {
                self.lines = lines.clone();
                self.source = (*source).into()
            }
            return Ok(());
        }
        if t.artist == "Aura Ensemble" && mode == "Local first" {
            return Ok(());
        }
        let duration = self.full_duration();
        let mode = mode.clone();
        self.provider = Some(tokio::spawn(async move {
            nemofm_lyrics::lookup(&t.title, &t.artist, &t.album, duration, &t.isrc, &mode).await
        }));
        Ok(())
    }
    fn rotation(&self) -> Vec<Request> {
        let mut list = vec![];
        let n = self.tracks.len();
        let i = self
            .tracks
            .iter()
            .position(|t| t.id == self.station.current.id)
            .unwrap_or_default();
        for j in 1..=n {
            let id = &self.tracks[(i + j) % n].id;
            if self.station.settings.allows(&self.tracks[(i + j) % n])
                && !self.station.queue.iter().any(|r| r.id == *id)
            {
                list.push(Request {
                    id: id.clone(),
                    ..Default::default()
                })
            }
        }
        if self.station.settings.shuffle && list.len() > 2 {
            let len = list.len() - 1;
            let index = self
                .instance
                .bytes()
                .fold(0usize, |n, b| n.wrapping_mul(31).wrapping_add(b as usize))
                % len;
            list.swap(0, index)
        }
        list
    }
    fn prefetch(&mut self) {
        if self.youtube.is_some() {
            self.preload.clear();
            return;
        }
        let mut ids: Vec<_> = self
            .station
            .queue
            .iter()
            .take(2)
            .map(|r| r.id.clone())
            .collect();
        if ids.len() < 2 && !(ids.is_empty() && self.station.settings.repeat) {
            ids.extend(
                self.rotation()
                    .into_iter()
                    .filter(|r| r.id != self.station.current.id)
                    .take(2 - ids.len())
                    .map(|r| r.id),
            )
        }
        self.preload.retain(|(id, job)| {
            if ids.contains(id) {
                true
            } else {
                job.abort();
                false
            }
        });
        for id in ids {
            if !self.preload.iter().any(|p| p.0 == id) {
                let x = id.clone();
                self.preload
                    .push((id, tokio::task::spawn_blocking(move || Audio::decode(&x))));
            }
        }
    }
    async fn warm_queue(&mut self) {
        for item in self.upcoming.iter_mut().skip(2) {
            item.worker = None;
        }
        for item in self.upcoming.iter_mut().take(2) {
            if item.worker.is_none() && !item.failed {
                let mut config = item.song.clone();
                config["preload"] = json!(true);
                item.worker = crate::youtube::Playback::open(&config, 0).await.ok();
                item.failed = item.worker.is_none();
            }
            if let Some(p) = item.worker.as_mut()
                && !matches!(p.poll(), Ok((_, false)))
            {
                item.failed = true;
                item.worker = None;
            }
        }
    }
    async fn play_song(&mut self, song: Value) -> Result<()> {
        let volume = self.station.settings.volume;
        let entry = self
            .upcoming
            .iter()
            .position(|p| p.song["video"] == song["video"]);
        let warm = entry
            .and_then(|i| self.upcoming.get_mut(i))
            .and_then(|p| p.worker.take());
        let playback = match warm {
            Some(mut p) if p.seen.elapsed() < Duration::from_secs(15) => {
                if p.send(&json!({"op":"activate","value":volume}))
                    .await
                    .is_ok()
                {
                    p
                } else {
                    crate::youtube::Playback::open(&song, volume).await?
                }
            }
            _ => crate::youtube::Playback::open(&song, volume).await?,
        };
        self.live.current = entry.map(|i| self.upcoming[i].song.clone()).unwrap_or(song);
        if let Some(i) = entry {
            self.upcoming.remove(i);
        }
        self.paused = true;
        self.output = None;
        self.youtube = Some(playback);
        self.preload.clear();
        self.instance = uuid::Uuid::new_v4().to_string();
        self.station.votes.clear();
        self.notice.clear();
        self.error.clear();
        self.lyrics()?;
        self.snapshot()?;
        Ok(())
    }
    async fn next_song(&mut self) -> Result<()> {
        if let Some(q) = self.upcoming.front() {
            let song = q.song.clone();
            if self.play_song(song).await.is_ok() {
                return Ok(());
            }
            self.upcoming.pop_front();
        }
        self.youtube = None;
        self.live.current = Value::Null;
        if std::mem::take(&mut self.resume_local) {
            return self.advance().await;
        }
        self.begin()?;
        self.snapshot()
    }
    async fn switch(&mut self, r: Request) -> Result<()> {
        ensure!(
            self.tracks
                .iter()
                .any(|t| t.id == r.id && self.station.settings.allows(t)),
            "Track unavailable"
        );
        let id = r.id.clone();
        let next = if self.station.current.id == id {
            self.audio.clone()
        } else if let Some(i) = self.preload.iter().position(|p| p.0 == id) {
            self.preload.remove(i).1.await??
        } else {
            tokio::task::spawn_blocking(move || Audio::decode(&id)).await??
        };
        self.station.queue.retain(|q| q.id != r.id);
        self.station.change(r);
        self.audio = next;
        self.position = 0.;
        self.paused = false;
        self.begin()
    }
    async fn advance(&mut self) -> Result<()> {
        if let Some(q) = self.upcoming.front() {
            let song = q.song.clone();
            self.play_song(song).await?;
            self.resume_local = true;
            return Ok(());
        }
        let mut list = self.station.queue.clone();
        let rotation = self.rotation();
        list.extend(rotation);
        for r in list {
            if self.switch(r.clone()).await.is_ok() {
                return Ok(());
            }
            self.station.queue.retain(|q| q.id != r.id);
            self.log("Skipped unavailable song")?
        }
        self.paused = true;
        self.output = None;
        bail!("No available tracks")
    }
    fn log(&self, msg: &str) -> Result<()> {
        self.db
            .execute("INSERT INTO history(event) VALUES(?)", [msg])?;
        Ok(())
    }
    fn save(&self) -> Result<()> {
        self.db.execute(
            "REPLACE INTO state VALUES(1,?),(2,?)",
            [
                serde_json::to_string(&self.station)?,
                self.position.to_string(),
            ],
        )?;
        Ok(())
    }
    pub fn shutdown(&self) -> Result<()> {
        self.save()
    }
    fn snapshot(&mut self) -> Result<()> {
        let s = &self.station;
        let c = &s.settings;
        let mut order = s.queue.clone();
        let rotation = self.rotation();
        order.extend(rotation.into_iter().filter(|q| q.id != s.current.id));
        let next: Vec<_> = order
            .iter()
            .take(2)
            .filter_map(|r| {
                self.tracks
                    .iter()
                    .find(|t| t.id == r.id)
                    .map(|t| json!({"title":t.title,"name":r.name,"artist":t.artist}))
            })
            .collect();
        let next = if self.youtube.is_some() || !self.upcoming.is_empty() {
            self.upcoming
                .iter()
                .take(2)
                .map(|q| json!({"title":q.song["title"],"artist":q.song["artist"],"name":q.song["name"].as_str().unwrap_or_default(),"cover":q.song["cover"],"video":q.song["video"]}))
                .collect()
        } else {
            next
        };
        let t = self.current()?;
        let message = json!({"type":"station","seekable":self.youtube.as_ref().is_none_or(|yt|yt.seekable),"instance":self.instance,"track":t,"duration":self.duration(),"banner":self.live.banner,"cover":self.live.current["cover"],"name":if self.youtube.is_some(){self.live.current["name"].as_str().unwrap_or_default()}else{&s.current.name},"lines":self.lines,"source":self.source,"quality":c.quality,"scene":c.scene,"revision":c.revision,"centered":c.centered,"safe":c.safe,"offset":i64::from(c.offset)+i64::from(*c.offsets.get(&t.id).unwrap_or(&0)),"next":next,"votes":s.votes.len(),"needed":c.needed(s.viewers),"notice":self.notice,"error":self.error});
        self.snap.send_replace(Arc::new(message.to_string()));
        Ok(())
    }
    fn diagnostics(&mut self) -> Result<Value> {
        let pid = sysinfo::get_current_pid().map_err(anyhow::Error::msg)?;
        self.system
            .refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        let p = self.system.process(pid);
        let logs = self
            .db
            .prepare("SELECT time || '  ' || event FROM history ORDER BY id DESC LIMIT 25")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(
            json!({"youtubeQueue":self.upcoming.iter().map(|p|json!({"video":p.song["video"],"title":p.song["title"],"artist":p.song["artist"],"name":p.song["name"],"ready":p.worker.as_ref().is_some_and(|w|w.ready),"failed":p.failed})).collect::<Vec<_>>(),"prepared":self.preload.iter().filter(|p|p.1.is_finished()).map(|p|&p.0).collect::<Vec<_>>(),"settings":self.station.settings,"tracks":self.tracks,"queue":self.station.queue,"platform":self.platform,"sim":self.sim,"devices":self.devices,"logs":logs,"viewers":self.station.viewers,"cpu":p.map(|p|p.cpu_usage()),"memory":p.map(|p|p.memory()),"loading":self.provider.is_some()}),
        )
    }
    fn connect(&mut self, username: &str) -> Result<()> {
        self.connector = None;
        self.events = None;
        self.platform = "Disconnected".into();
        self.station.viewers = 0;
        if username.is_empty() {
            return Ok(());
        }
        ensure!(
            !self.sim
                && username.len() <= 64
                && username
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._".contains(c)),
            "Invalid live channel"
        );
        let mut child = tokio::process::Command::new("node")
            .args(["web/live.mjs", username])
            .kill_on_drop(true)
            .stdout(std::process::Stdio::piped())
            .spawn()?;
        let out = child.stdout.take().context("Connector pipe")?;
        let (tx, rx) = mpsc::channel(64);
        let state = self.snap.subscribe();
        tokio::spawn(async move {
            use tokio::io::AsyncBufReadExt;
            let mut lines = tokio::io::BufReader::new(out).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Ok(mut event) = serde_json::from_str::<Value>(&line) {
                    if event["event"] == "chat" {
                        let snap: Value =
                            serde_json::from_str(state.borrow().as_str()).unwrap_or_default();
                        event["instance"] = snap["instance"].clone();
                    }
                    if tx.send(event).await.is_err() {
                        return;
                    }
                }
            }
            let _ = tx.send(json!({"event":"Disconnected"})).await;
        });
        self.events = Some(rx);
        self.connector = Some(child);
        self.platform = "Connecting".into();
        Ok(())
    }
    async fn viewer(&mut self, v: &Value) -> Result<()> {
        let get = |k: &str| v[k].as_str().unwrap_or_default();
        match get("event") {
            "Connecting" | "Connected" | "Disconnected" | "Reconnecting" => {
                if get("event") == "Connected"
                    && !get("room").is_empty()
                    && get("room") != self.station.session.room
                {
                    self.clear_live();
                    self.station.reset_room(get("room"));
                }
                self.platform = get("event").into();
                if self.platform != "Connected" {
                    self.station.viewers = 0
                }
                self.log(&self.platform)?
            }
            "viewers" => self.station.viewers = v["count"].as_u64().unwrap_or(0) as usize,
            "ended" => {
                self.clear_live();
                self.station.reset_room("");
                self.platform = "Disconnected".into();
            }
            "gift" | "like" | "follow" | "share" => {
                self.interaction(v);
            }
            "chat" => {
                ensure!(get("instance") == self.instance, "Playback changed");
                if !self.station.event(v) {
                    return Ok(());
                }
                let msg = get("msg");
                if !msg.starts_with('!')
                    || self
                        .station
                        .settings
                        .blocked
                        .iter()
                        .any(|b| b == get("user"))
                {
                    return Ok(());
                }
                let (cmd, title) = msg.trim().split_once(' ').unwrap_or((msg.trim(), ""));
                let cmd = cmd.to_lowercase();
                let cmd = self
                    .station
                    .settings
                    .aliases
                    .get(&cmd)
                    .cloned()
                    .unwrap_or(cmd);
                let user = get("user");
                match cmd.as_str() {
                    "!play" | "!nhac" | "!request" => {
                        if let Err(e) = self.request(v, title) {
                            self.notice = format!("@{} · {e}", get("name"));
                            self.notice_at = Instant::now()
                        }
                        return Ok(());
                    }
                    "!remove" | "!huy" if self.cancel_request(user) => {
                        self.notice = "Đã hủy yêu cầu".into();
                        self.notice_at = Instant::now();
                        return Ok(());
                    }
                    "!queue" if !self.upcoming.is_empty() => {
                        self.notice = format!(
                            "Tiếp theo · {}",
                            self.upcoming[0].song["title"].as_str().unwrap_or_default()
                        );
                        self.notice_at = Instant::now();
                        return Ok(());
                    }
                    "!now" if self.youtube.is_some() => {
                        self.notice = self.current()?.title.clone();
                        self.notice_at = Instant::now();
                        return Ok(());
                    }
                    _ => {}
                }
                let result = self
                    .station
                    .command(get("user"), get("name"), msg, &self.tracks);
                let vote = result.as_deref().is_ok_and(|m| m == "Đã ghi nhận phiếu");
                self.notice = result.unwrap_or_else(|e| e.to_string());
                self.notice_at = Instant::now();
                self.log(&self.notice)?;
                if vote
                    && self.station.votes.len()
                        >= self.station.settings.needed(self.station.viewers)
                {
                    if self.youtube.is_some() {
                        self.next_song().await?
                    } else {
                        self.advance().await?
                    }
                }
            }
            _ => bail!("Invalid event"),
        }
        Ok(())
    }
    async fn action(&mut self, v: Value) -> Result<Value> {
        let get = |k: &str| v[k].as_str().unwrap_or_default();
        let id = get("id").to_string();
        if self.youtube.is_some()
            && !matches!(
                get("op"),
                "info"
                    | "ytOpen"
                    | "ytAdd"
                    | "ytNext"
                    | "ytRemove"
                    | "scene"
                    | "volume"
                    | "pause"
                    | "resume"
                    | "seek"
                    | "ytClose"
                    | "simulate"
                    | "connect"
                    | "remove"
                    | "up"
            )
        {
            bail!("Close the YouTube player before changing the local program")
        }
        match get("op") {
            "ytAdd" => {
                ensure!(
                    self.upcoming.len() < self.station.settings.capacity
                        && !self.upcoming.iter().any(|p| p.song["video"] == v["video"]),
                    "Bài đã có trong hàng đợi hoặc hàng đợi đầy"
                );
                self.upcoming.push_back(Pending {
                    song: v.clone(),
                    ..Default::default()
                });
                self.warm_queue().await;
            }
            "ytRemove" => {
                self.upcoming.retain(|q| q.song["video"] != v["video"]);
            }
            "ytNext" => {
                ensure!(
                    get("instance") == self.instance && !self.upcoming.is_empty(),
                    "Hàng đợi đã thay đổi"
                );
                self.next_song().await?;
            }
            "ytOpen" => {
                self.play_song(v.clone()).await?;
                return Ok(json!({"instance":self.instance}));
            }
            "pause" | "resume" | "seek" | "volume" | "ytClose" if self.youtube.is_some() => {
                ensure!(get("instance") == self.instance, "Playback changed");
                if get("op") == "ytClose" {
                    self.upcoming.clear();
                    self.clear_live();
                    self.live.current = Value::Null;
                    self.resume_local = false;
                    self.youtube = None;
                    self.begin()?;
                    self.snapshot()?;
                } else {
                    if get("op") == "seek" {
                        ensure!(
                            v["value"]
                                .as_f64()
                                .is_some_and(|n| (0.0..=self.duration()).contains(&n)),
                            "Tối đa 6 phút"
                        );
                        ensure!(
                            self.youtube.as_ref().is_some_and(|p| p.seekable),
                            "Bản nhạc này không hỗ trợ tua"
                        );
                    }
                    if get("op") == "volume" {
                        let volume = v["value"]
                            .as_u64()
                            .filter(|n| *n <= 100)
                            .context("Bad volume")?;
                        self.station.settings.volume = volume as usize;
                    }
                    self.youtube
                        .as_mut()
                        .context("Player closed")?
                        .send(&v)
                        .await?;
                }
                return Ok(json!(true));
            }
            "info" => return self.diagnostics(),
            "settings" | "scene" => {
                let new: Settings = if get("op") == "scene" {
                    let mut c = self.station.settings.clone();
                    c.scene = get("scene").to_string();
                    c.revision = c.revision.wrapping_add(1);
                    c
                } else {
                    serde_json::from_value(v["value"].clone())?
                };
                new.validate()?;
                ensure!(
                    self.tracks.iter().any(|t| new.allows(t)),
                    "Keep one track enabled"
                );
                ensure!(
                    !new.scene.starts_with("wallpapers/") && !new.scene.starts_with("custom.")
                        || Path::new(&new.scene).is_file(),
                    "Import your scene first"
                );
                let old = std::mem::replace(&mut self.station.settings, new);
                let s = &self.station.settings;
                self.station.queue.retain(|r| {
                    self.tracks.iter().any(|t| t.id == r.id && s.allows(t))
                        && !s.blocked.contains(&r.user)
                });
                let lyrics = old.provider != s.provider;
                if old.device != s.device || old.normalize != s.normalize {
                    self.restart()
                } else if let Some(o) = &self.output {
                    o.clock.volume.store(s.volume, Relaxed)
                }
                if lyrics {
                    self.cache.clear();
                    self.lyrics()?
                }
            }
            "pause" | "resume" | "stop" => {
                self.paused = get("op") != "resume";
                if get("op") == "stop" {
                    self.position = 0.;
                    if let Some(o) = &self.output {
                        o.seek(0.)
                    }
                }
                if let Some(o) = &self.output {
                    o.clock.paused.store(self.paused, Relaxed)
                } else {
                    self.restart()
                }
            }
            "seek" => {
                self.position = v["value"]
                    .as_f64()
                    .context("Invalid position")?
                    .clamp(0., self.duration());
                if let Some(o) = &self.output {
                    o.seek(self.position)
                }
            }
            "play" => {
                self.switch(Request {
                    id,
                    ..Default::default()
                })
                .await?
            }
            "next" => self.advance().await?,
            "add" => {
                ensure!(
                    self.tracks.iter().any(|t| t.id == id)
                        && self.station.queue.len() < self.station.settings.capacity
                        && self
                            .tracks
                            .iter()
                            .any(|t| t.id == id && self.station.settings.allows(t))
                        && !self.station.queue.iter().any(|q| q.id == id)
                        && id != self.station.current.id,
                    "Cannot queue"
                );
                self.station.queue.push(Request {
                    id,
                    ..Default::default()
                })
            }
            "remove" | "up" => {
                let i = self
                    .station
                    .queue
                    .iter()
                    .position(|r| r.id == id)
                    .context("Not queued")?;
                if get("op") == "up" {
                    ensure!(
                        self.station.queue[i].user.is_empty()
                            && self.station.queue[i.saturating_sub(1)].user.is_empty(),
                        "Viewer FIFO is locked"
                    );
                    self.station.queue.swap(i, i.saturating_sub(1))
                } else {
                    self.station.queue.remove(i);
                }
            }
            "playlist" => {
                // Resolve only already indexed files. Never open paths or URLs from the upload.
                let mut pending = self.station.queue.clone();
                let before = pending.len();
                for line in get("text")
                    .trim_start_matches('\u{feff}')
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty() && !l.starts_with('#'))
                {
                    let name = line.replace('\\', "/");
                    let name = name.trim_start_matches("./");
                    let t = self
                        .tracks
                        .iter()
                        .find(|t| {
                            let path = t.id.replace('\\', "/");
                            path == name || path.strip_prefix("music/") == Some(name)
                        })
                        .context("Playlist item not in the library")?;
                    if t.id != self.station.current.id
                        && self.station.settings.allows(t)
                        && !pending.iter().any(|r| r.id == t.id)
                    {
                        pending.push(Request {
                            id: t.id.clone(),
                            ..Default::default()
                        });
                    }
                    ensure!(
                        pending.len() <= self.station.settings.capacity,
                        "Playlist exceeds queue limit"
                    );
                }
                ensure!(pending.len() > before, "No new playable items");
                self.station.queue = pending;
            }
            "scan" => {
                let tracks = scan(&mut self.db)?;
                ensure!(
                    tracks.iter().any(|t| t.id == self.station.current.id),
                    "Current file missing. Switch songs first"
                );
                self.station
                    .queue
                    .retain(|r| tracks.iter().any(|t| t.id == r.id));
                self.preload.clear();
                self.tracks = tracks;
                self.devices = devices();
                self.cache.clear();
                self.lyrics()?
            }
            "import" => {
                ensure!(
                    id == self.station.current.id
                        && !parse(get("text"), self.audio.duration()).is_empty(),
                    "Invalid lyrics or song changed"
                );
                self.db
                    .execute("REPLACE INTO lyrics VALUES(?,?)", [&id, get("text")])?;
                self.lyrics()?
            }
            "connect" => self.connect(get("name"))?,
            "simulate" if self.sim => {
                if get("event") == "failure" {
                    self.source = "Unavailable".into();
                    self.lines.clear()
                } else {
                    self.viewer(&v).await?
                }
            }
            _ => bail!("Unknown action"),
        }
        self.prefetch();
        self.save()?;
        if !matches!(get("op"), "pause" | "stop" | "resume" | "seek") {
            self.snapshot()?;
        }
        Ok(json!(true))
    }
    async fn tick(&mut self, meter: &mut Meter) -> Result<()> {
        for _ in 0..128 {
            let Some(event) = self.events.as_mut().and_then(|rx| rx.try_recv().ok()) else {
                break;
            };
            if matches!(
                event["event"].as_str(),
                Some("like" | "follow" | "share" | "gift")
            ) {
                self.interaction(&event);
                continue;
            }
            if let Err(e) = self.viewer(&event).await {
                self.log(&e.to_string())?
            }
            self.prefetch();
            self.save()?;
            self.snapshot()?
        }
        if self.pump().await {
            self.snapshot()?;
        }
        if self.provider.as_ref().is_some_and(|p| p.is_finished())
            && let Some(task) = self.provider.take()
        {
            match task.await? {
                Ok((source, lines)) => {
                    if self.cache.len() >= 32 {
                        self.cache.clear()
                    }
                    self.cache
                        .insert(self.current()?.id.clone(), (source, lines.clone()));
                    if self.station.settings.provider != "Best sync"
                        || rank(&lines) > rank(&self.lines)
                    {
                        self.lines = lines;
                        self.source = source.into()
                    }
                }
                Err(e) => {
                    self.log(e)?;
                    if self.lines.is_empty() {
                        self.source = e.into()
                    }
                }
            }
            self.snapshot()?
        }
        if !self.notice.is_empty() && self.notice_at.elapsed().as_secs() >= 4 {
            self.notice.clear();
            self.snapshot()?
        }
        self.warm_queue().await;
        if let Some(yt) = self.youtube.as_mut() {
            let previous_duration = yt.track.duration;
            let state = yt.poll();
            match if yt.estimate() >= BROADCAST_LIMIT {
                Ok((false, true))
            } else {
                state
            } {
                Ok((_, true)) => self.next_song().await?,
                Err(e) => {
                    self.next_song().await?;
                    self.error = e.to_string();
                    self.snapshot()?;
                }
                Ok((true, false)) => {
                    if (yt.track.duration - previous_duration).abs() > 2.0 {
                        self.cache.remove(&yt.track.id);
                        self.lyrics()?;
                    }
                    self.snapshot()?;
                }
                _ => {}
            }
            if let Some(yt) = &self.youtube {
                self.seq += 1;
                self.ticks.send_replace(Arc::new(json!({"type":"clock","seq":self.seq,"instance":self.instance,"trackId":yt.track.id,"pos":yt.estimate(),"playing":yt.playing&&yt.seen.elapsed()<Duration::from_millis(350),"rate":yt.rate,"mono":self.start.elapsed().as_secs_f64(),"latency":0,"levels":[0,0,0,0]}).to_string()));
                return Ok(());
            }
        }
        if self
            .output
            .as_ref()
            .map_or(Instant::now() > self.retry, |o| {
                o.clock.failed.load(Relaxed)
            })
        {
            self.restart();
            self.snapshot()?
        }
        if let Some(o) = &self.output {
            self.position = o.position()
        }
        if self.position >= self.duration() && !self.paused {
            if self.station.settings.repeat
                && self.station.queue.is_empty()
                && self.upcoming.is_empty()
            {
                self.position = 0.;
                self.begin()?
            } else if let Err(e) = self.advance().await {
                self.error = e.to_string()
            }
            self.snapshot()?
        }
        if self.youtube.is_some() {
            return Ok(());
        }
        self.seq += 1;
        let playing = !self.paused && self.output.is_some();
        let levels = meter.read(&self.audio, self.position, playing);
        self.ticks.send_replace(Arc::new(json!({"type":"clock","seq":self.seq,"instance":self.instance,"trackId":self.station.current.id,"pos":self.position,"playing":playing,"rate":1,"mono":self.start.elapsed().as_secs_f64(),"latency":self.output.as_ref().map_or(0.,Output::latency),"levels":levels}).to_string()));
        if self.seq.is_multiple_of(125) {
            self.save()?
        }
        Ok(())
    }
    pub async fn run(&mut self, mut rx: mpsc::Receiver<(Value, Reply)>) -> Result<()> {
        self.snapshot()?;
        let mut meter = Meter::default();
        let mut interval = tokio::time::interval(Duration::from_millis(80));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
            Some((v,reply))=rx.recv()=>{let _=reply.send(self.action(v).await.map_err(|e|e.to_string()));},
            _=interval.tick()=>self.tick(&mut meter).await?,
            }
        }
    }
}
#[test]
fn migration() {
    let db = Connection::open_in_memory().unwrap();
    load(&db).unwrap();
    let mut s = Station::default();
    s.settings.threshold = 8;
    db.execute(
        "INSERT INTO state VALUES(1,?)",
        [serde_json::to_string(&s).unwrap()],
    )
    .unwrap();
    assert_eq!(load(&db).unwrap().settings.threshold, 8)
}
