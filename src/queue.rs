use super::audio::Track;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub scene: String,
    pub revision: u64,
    pub quality: String,
    pub volume: usize,
    pub device: String,
    pub repeat: bool,
    pub shuffle: bool,
    pub normalize: bool,
    pub offset: i32,
    pub offsets: HashMap<String, i32>,
    pub threshold: usize,
    pub percent: usize,
    pub capacity: usize,
    pub max_seconds: usize,
    pub cooldown: usize,
    pub blocked: Vec<String>,
    pub banned: Vec<String>,
    pub artists: Vec<String>,
    pub moderators: Vec<String>,
    pub provider: String,
    pub aliases: HashMap<String, String>,
    pub centered: bool,
    pub safe: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            scene: "rain".into(),
            revision: 0,
            quality: "Balanced".into(),
            volume: 25,
            device: String::new(),
            repeat: false,
            shuffle: false,
            normalize: true,
            offset: 0,
            offsets: HashMap::new(),
            threshold: 30,
            percent: 0,
            capacity: 25,
            max_seconds: 360,
            cooldown: 15,
            blocked: vec![],
            banned: vec![],
            artists: vec![],
            moderators: vec![],
            provider: "Local first".into(),
            aliases: HashMap::new(),
            centered: false,
            safe: 6,
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.volume <= 100
                && (1..=5000).contains(&self.threshold)
                && self.percent <= 100
                && (1..=500).contains(&self.capacity)
                && self.max_seconds <= 3600
                && self.cooldown <= 86400
                && (4..=10).contains(&self.safe),
            "Invalid limits"
        );
        ensure!(
            (matches!(
                self.scene.as_str(),
                "rain" | "amber" | "transit" | "dream" | "custom.jpg" | "custom.mp4"
            ) || self
                .scene
                .strip_prefix("wallpapers/")
                .and_then(|p| p.rsplit_once('.'))
                .filter(|(_, ext)| matches!(*ext, "mp4" | "gif" | "webm" | "json"))
                .map(|(id, _)| id)
                .is_some_and(|id| uuid::Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id)))
                && matches!(self.quality.as_str(), "Low" | "Balanced" | "High")
                && matches!(
                    self.provider.as_str(),
                    "Local first" | "Local only" | "LRCLIB first" | "LRCLIB only" | "Best sync"
                ),
            "Invalid settings"
        );
        Ok(())
    }
    pub fn needed(&self, viewers: usize) -> usize {
        self.threshold
            .max(viewers.saturating_mul(self.percent).div_ceil(100))
    }
}
#[derive(Default, Clone, Serialize, Deserialize, Debug)]
pub struct Request {
    pub id: String,
    pub user: String,
    pub name: String,
    #[serde(default)]
    pub priority: u8,
    #[serde(default)]
    pub accepted: u64,
}
#[derive(Default, Serialize, Deserialize)]
pub struct Station {
    #[serde(skip)]
    pub session: Session,
    pub settings: Settings,
    pub current: Request,
    pub queue: Vec<Request>,
    pub recent: Vec<String>,
    #[serde(skip)]
    pub votes: usize,
    #[serde(skip)]
    pub viewers: usize,
    #[serde(skip)]
    last: HashMap<String, std::time::Instant>,
}
#[derive(Default)]
pub struct Session {
    pub room: String,
    pub seen: HashSet<String>,
    pub users: HashMap<String, Credit>,
}
#[derive(Default)]
pub struct Credit {
    pub coins: u64,
    pub likes: u64,
    pub follow: bool,
    pub share: bool,
    pub used: bool,
}
impl Station {
    pub fn reset_room(&mut self, room: &str) {
        self.session = Session {
            room: room.into(),
            ..Default::default()
        };
        self.last.clear();
        self.votes = 0;
        self.viewers = 0;
        self.queue.retain(|q| q.user.is_empty());
    }
    pub fn event(&mut self, v: &serde_json::Value) -> bool {
        let get = |k: &str| v[k].as_str().unwrap_or_default();
        let user = get("user");
        if user.is_empty() {
            return false;
        }
        if !get("id").is_empty()
            && !self
                .session
                .seen
                .insert(format!("{}:{}", get("event"), get("id")))
        {
            return false;
        }
        if !get("streak").is_empty()
            && !self
                .session
                .seen
                .insert(format!("streak:{}", get("streak")))
        {
            return false;
        }
        let c = self.session.users.entry(user.into()).or_default();
        c.follow |= v["following"] == true || get("event") == "follow";
        match get("event") {
            "like" => c.likes = c.likes.saturating_add(v["count"].as_u64().unwrap_or(0)),
            "gift" => c.coins = c.coins.saturating_add(v["coins"].as_u64().unwrap_or(0)),
            "share" => c.share = true,
            _ => {}
        }
        true
    }
}
impl Settings {
    pub fn allows(&self, t: &Track) -> bool {
        !self.banned.contains(&t.id)
            && !self
                .artists
                .iter()
                .any(|a| !a.trim().is_empty() && clean(&t.artist).contains(&clean(a)))
    }
}
fn clean(s: &str) -> String {
    use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
    s.to_lowercase()
        .replace('đ', "d")
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .filter(|c| c.is_alphanumeric())
        .collect()
}
impl Station {
    pub fn command(
        &mut self,
        user: &str,
        name: &str,
        msg: &str,
        tracks: &[Track],
    ) -> Result<String> {
        let s = &self.settings;
        ensure!(
            !user.is_empty()
                && user.len() <= 128
                && msg.len() <= 400
                && !msg.chars().any(char::is_control),
            "Invalid command"
        );
        ensure!(!s.blocked.iter().any(|b| b == user), "Tài khoản bị hạn chế");
        let (cmd, args) = msg.trim().split_once(' ').unwrap_or((msg.trim(), ""));
        let cmd = cmd.to_lowercase();
        let title = |id: &str| {
            tracks
                .iter()
                .find(|t| t.id == id)
                .map_or("—", |t| t.title.as_str())
        };
        match s.aliases.get(&cmd).unwrap_or(&cmd).as_str() {
            "!skip" | "!boqua" => {
                // event() already rejects redelivery of the same TikTok message.
                self.votes = self.votes.saturating_add(1);
                Ok("Đã ghi nhận phiếu".into())
            }
            "!remove" | "!huy" => {
                let i = self
                    .queue
                    .iter()
                    .position(|r| r.user == user)
                    .context("Bạn chưa có yêu cầu")?;
                self.queue.remove(i);
                Ok("Đã hủy yêu cầu".into())
            }
            "!now" => Ok(title(&self.current.id).into()),
            "!queue" => Ok(self.queue.first().map_or("Hàng chờ trống".to_owned(), |q| {
                format!("Tiếp theo · {}", title(&q.id))
            })),
            "!help" => Ok("!play · !skip · !now · !queue · !remove".into()),
            "!play" | "!request" | "!nhac" => {
                ensure!(self.queue.len() < s.capacity, "Hàng chờ đã đầy");
                ensure!(
                    !self.queue.iter().any(|r| r.user == user),
                    "Bạn đã có bài trong hàng chờ"
                );
                self.last
                    .retain(|_, t| t.elapsed().as_secs() < s.cooldown as u64);
                ensure!(
                    !self.last.contains_key(user),
                    "Vui lòng đợi trước khi yêu cầu tiếp"
                );
                ensure!(!crate::originals::alternate(args), "Chỉ nhận bản gốc");
                let (song, artist) = args.split_once(" - ").unwrap_or((args, ""));
                let q = clean(song);
                let artist = clean(artist);
                ensure!(!q.is_empty(), "Nhập tên bài hát");
                let t = tracks
                    .iter()
                    .filter(|t| clean(&t.title).contains(&q) && clean(&t.artist).contains(&artist))
                    .min_by_key(|t| clean(&t.title).len())
                    .context("Không tìm thấy bài hát")?;
                ensure!(
                    t.duration > 0. && t.duration <= s.max_seconds as f64 && s.allows(t),
                    "Bài bị chặn hoặc quá dài"
                );
                ensure!(
                    self.current.id != t.id && !self.queue.iter().any(|r| r.id == t.id),
                    "Bài đang phát hoặc đã có trong hàng chờ"
                );
                ensure!(!self.recent.contains(&t.id), "Bài vừa phát");
                if !cfg!(test) {
                    ensure!(
                        std::fs::File::open(&t.id).is_ok(),
                        "Tệp nhạc không khả dụng"
                    );
                }
                let credit = self.session.users.entry(user.into()).or_default();
                let (priority, cost) = if credit.coins >= 5 {
                    (2, 5)
                } else if credit.coins >= 2 {
                    (1, 2)
                } else if s.moderators.iter().any(|m| m == user) {
                    (0, 0)
                } else {
                    ensure!(!credit.used, "Bạn đã dùng lượt thường trong LIVE này");
                    ensure!(
                        credit.follow && credit.share && credit.likes >= 200,
                        "Theo dõi, chia sẻ và thả 200 tim để yêu cầu nhạc"
                    );
                    (0, 0)
                };
                let accepted = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_millis() as u64;
                let accepted = accepted.max(
                    self.queue
                        .iter()
                        .map(|r| r.accepted)
                        .max()
                        .unwrap_or_default(),
                );
                self.queue.push(Request {
                    priority,
                    accepted,
                    id: t.id.clone(),
                    user: user.into(),
                    name: name.chars().filter(|c| !c.is_control()).take(26).collect(),
                });
                self.queue.sort_by_key(|r| {
                    (r.user.is_empty(), std::cmp::Reverse(r.priority), r.accepted)
                });
                credit.coins -= cost;
                if cost == 0 {
                    credit.used = true
                }
                self.last.insert(user.into(), std::time::Instant::now());
                Ok(format!("Đã thêm · {}", t.title))
            }
            _ => bail!("Lệnh không hợp lệ"),
        }
    }
    pub fn change(&mut self, r: Request) {
        self.votes = 0;
        if !self.current.id.is_empty() {
            self.recent.insert(0, self.current.id.clone());
            self.recent.truncate(2)
        }
        self.current = r
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ownership() {
        let mut s = Station::default();
        s.settings.moderators.push("1".into());
        let tracks = [Track {
            id: "a".into(),
            title: "Mưa".into(),
            duration: 50.,
            ..Default::default()
        }];
        assert!(s.command("1", "Anna", "!nhac Mưa", &tracks).is_ok());
        assert!(s.command("2", "A", "!play Mưa", &tracks).is_err());
        assert!(s.command("2", "A", "!huy", &tracks).is_err());
        assert!(s.command("1", "A", "!huy", &tracks).is_ok())
    }
    #[test]
    fn requests() {
        use serde_json::json;
        let mut s = Station::default();
        s.settings.cooldown = 0;
        let tracks: Vec<_> = (1..=8)
            .map(|i| Track {
                id: i.to_string(),
                title: format!("song{i}"),
                artist: format!("artist{i}"),
                duration: if i == 8 { 361. } else { 360. },
                ..Default::default()
            })
            .collect();
        let play = |s: &mut Station, u: &str, i: u8| {
            s.command(u, u, &format!("!request song{i}"), &tracks)
        };
        assert!(play(&mut s, "a", 1).is_err());
        for event in ["follow", "share", "like"] {
            s.event(&json!({"event":event,"user":"a","count":199}));
        }
        assert!(play(&mut s, "a", 1).is_err());
        s.event(&json!({"event":"like","user":"a","count":1}));
        play(&mut s, "a", 1).unwrap();
        for (user, coins) in [("b", 2), ("c", 7), ("d", 5), ("e", 3)] {
            let gift = json!({"event":"gift","user":user,"id":user,"coins":coins,"streak":user});
            assert!(s.event(&gift));
            assert!(!s.event(&gift));
            assert!(!s.event(&json!({"event":"gift","user":user,"id":format!("again{user}"),"coins":coins,"streak":user})));
        }
        for i in [1, 8, 9] {
            assert!(play(&mut s, "c", i).is_err());
        }
        s.settings.artists.push("artist7".into());
        assert!(play(&mut s, "c", 7).is_err());
        assert_eq!(s.session.users["c"].coins, 7);
        for (u, i) in [("b", 2), ("c", 3), ("d", 4), ("e", 5)] {
            play(&mut s, u, i).unwrap();
        }
        assert_eq!(
            s.queue.iter().map(|r| r.user.as_str()).collect::<Vec<_>>(),
            ["c", "d", "b", "e", "a"]
        );
        assert!(play(&mut s, "c", 6).is_err());
        assert_eq!(s.session.users["c"].coins, 2);
        let first = s.queue.remove(0);
        s.change(first);
        play(&mut s, "c", 6).unwrap();
        assert_eq!(s.queue[3].priority, 1);
        assert_eq!(s.session.users["c"].coins, 0);
        s.command("a", "", "!remove", &tracks).unwrap();
        assert!(play(&mut s, "a", 1).is_err());
        s.reset_room("next");
        assert!(s.queue.is_empty() && s.session.users.is_empty());
    }
    #[test]
    fn votes() {
        let mut s = Station::default();
        for id in 1..=30 {
            let message = serde_json::json!({"event":"chat","user":"1","id":id.to_string()});
            assert!(s.event(&message));
            assert!(!s.event(&message));
            s.command("1", "", if id == 30 { "!boqua" } else { "!skip" }, &[])
                .unwrap();
            assert_eq!(s.votes >= s.settings.needed(0), id == 30);
        }
        s.change(Request::default());
        assert_eq!(s.votes, 0)
    }
}
