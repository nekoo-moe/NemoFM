use super::*;
use std::collections::{HashMap, VecDeque};
type Search = tokio::task::JoinHandle<Result<Value>>;
struct Query {
    user: String,
    name: String,
    title: String,
    work: Option<Search>,
    started: Instant,
}
#[derive(Default)]
pub(super) struct Live {
    dirty: bool,
    searches: VecDeque<Query>,
    accepted: HashMap<String, Instant>,
    pub current: Value,
    pub banner: Value,
    banners: VecDeque<Value>,
    shown: Option<Instant>,
}
impl Drop for Query {
    fn drop(&mut self) {
        if let Some(task) = &self.work {
            task.abort()
        }
    }
}
impl Live {
    fn announce(&mut self, event: Value) {
        if self.banners.len() < 24 {
            self.banners.push_back(event)
        }
    }
    fn activity(&mut self, event: Value) {
        if event["kind"] == "like" {
            if let Some(p) = self
                .banners
                .iter_mut()
                .find(|p| p["kind"] == "like" && p["name"] == event["name"])
            {
                *p = event;
                return;
            }
            if self.banners.len() >= 3 {
                return;
            }
        }
        if self.banners.len() < 10 {
            self.announce(event)
        }
    }
    fn advance(&mut self) -> bool {
        if let Some(t) = self.shown {
            let ms = match self.banner["kind"].as_str() {
                Some("song") => 3700,
                Some("search") => 1500,
                _ => 2000,
            };
            if t.elapsed().as_millis() < ms {
                return false;
            }
        } else if self.banners.is_empty() {
            return false;
        }
        self.banner = self.banners.pop_front().unwrap_or_default();
        self.shown = (!self.banner.is_null()).then(Instant::now);
        true
    }
}
fn display(v: &Value) -> String {
    v["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("viewer")
        .chars()
        .filter(|c| !c.is_control())
        .take(30)
        .collect()
}
fn promote(queue: &mut VecDeque<Pending>, user: &str, credit: &mut Credit) -> Option<usize> {
    let i = queue.iter().position(|p| p.song["user"] == user)?;
    let song = &mut queue[i].song;
    let to = if credit.coins >= 10 && i > 1 && song["express"] != true {
        credit.coins -= 10;
        song["express"] = json!(true);
        1
    } else if i > 0 && credit.follow && credit.share && credit.likes >= 200 && !credit.used {
        credit.used = true;
        i - 1
    } else {
        return None;
    };
    let item = queue.remove(i)?;
    queue.insert(to, item);
    Some(to + 1)
}
impl Engine {
    pub(super) fn clear_live(&mut self) {
        self.live.searches.clear();
        self.live.accepted.clear();
        self.live.banners.clear();
        self.live.shown = None;
        self.live.banner = Value::Null;
        self.upcoming.retain(|p| p.song["user"].is_null());
    }
    pub(super) fn interaction(&mut self, v: &Value) {
        let user = v["user"].as_str().unwrap_or_default();
        if self.station.settings.blocked.iter().any(|id| id == user) || !self.station.event(v) {
            return;
        }
        let c = self.station.session.users.get_mut(user).unwrap();
        let position = promote(&mut self.upcoming, user, c);
        let text = match v["event"].as_str() {
            Some("like") => format!("đã thả {} tim", c.likes),
            Some("follow") => "đã theo dõi".into(),
            Some("share") => "đã chia sẻ LIVE".into(),
            Some("gift") => format!("đã tặng {} xu", v["coins"]),
            _ => return,
        };
        let item = json!({"kind":v["event"],"name":display(v),"text":text,"position":position,"likes":c.likes.min(200),"coins":c.coins,"share":c.share,"follow":c.follow});
        if position.is_some() {
            self.live.dirty = true;
            for p in self.upcoming.iter_mut().skip(2) {
                p.worker = None
            }
            self.live.announce(item)
        } else {
            self.live.activity(item)
        }
    }
    pub(super) fn request(&mut self, v: &Value, title: &str) -> Result<()> {
        let user = v["user"].as_str().context("Thiếu người yêu cầu")?;
        let s = &self.station.settings;
        ensure!(
            !user.is_empty() && user.len() <= 128 && !s.blocked.iter().any(|id| id == user),
            "Tài khoản bị hạn chế"
        );
        ensure!(
            !title.trim().is_empty() && title.len() <= 300 && !title.chars().any(char::is_control),
            "Nhập tên bài hát"
        );
        ensure!(!crate::originals::alternate(title), "Chỉ nhận bản gốc");
        ensure!(
            self.upcoming.len() + self.live.searches.len() < s.capacity,
            "Hàng chờ đã đầy"
        );
        ensure!(
            !self.upcoming.iter().any(|p| p.song["user"] == user)
                && !self.live.searches.iter().any(|q| q.user == user),
            "Bạn đã có bài đang chờ"
        );
        self.live
            .accepted
            .retain(|_, t| t.elapsed().as_secs() < s.cooldown as u64);
        ensure!(
            !self.live.accepted.contains_key(user),
            "Vui lòng đợi trước khi yêu cầu tiếp"
        );
        self.live.searches.push_back(Query {
            user: user.into(),
            name: display(v),
            title: title.trim().into(),
            work: None,
            started: Instant::now(),
        });
        Ok(())
    }
    pub(super) fn cancel_request(&mut self, user: &str) -> bool {
        if let Some(i) = self.live.searches.iter().position(|p| p.user == user) {
            self.live.searches.remove(i);
            return true;
        }
        if let Some(i) = self.upcoming.iter().position(|p| p.song["user"] == user) {
            self.upcoming.remove(i);
            return true;
        }
        false
    }
    fn accept(&mut self, q: &Query, mut song: Value) -> Result<()> {
        let track = crate::youtube::Playback::start(&song)?.track;
        let s = &self.station.settings;
        ensure!(
            s.allows(&track) && !s.blocked.contains(&q.user),
            "Bài hoặc tài khoản bị chặn"
        );
        ensure!(
            self.current()?.id != track.id
                && !self
                    .upcoming
                    .iter()
                    .any(|p| p.song["video"] == song["video"]),
            "Bài đang phát hoặc đã có trong hàng chờ"
        );
        ensure!(self.upcoming.len() < s.capacity, "Hàng chờ đã đầy");
        song["user"] = json!(q.user);
        song["name"] = json!(q.name);
        self.upcoming.push_back(Pending {
            song: song.clone(),
            ..Default::default()
        });
        let credit = self
            .station
            .session
            .users
            .entry(q.user.clone())
            .or_default();
        let position = promote(&mut self.upcoming, &q.user, credit).unwrap_or(self.upcoming.len());
        self.live.accepted.insert(q.user.clone(), Instant::now());
        self.live.announce(json!({"kind":"song","name":q.name,"title":song["title"],"artist":song["artist"],"cover":song["cover"],"video":song["video"],"position":position}));
        Ok(())
    }
    pub(super) async fn pump(&mut self) -> bool {
        let mut changed = std::mem::take(&mut self.live.dirty);
        if let Some(q) = self.live.searches.front_mut() {
            if q.work.is_none() && self.live.banners.len() < 16 {
                let title = q.title.clone();
                q.started = Instant::now();
                q.work = Some(tokio::spawn(async move {
                    let result =
                        crate::youtube::catalog(json!({"action":"search","query":title})).await?;
                    let song = result["songs"].get(0).context("Không tìm thấy bản gốc")?;
                    let query = crate::search::fold(&title);
                    let both =
                        crate::search::fold(&format!("{} {}", song["title"], song["artist"]));
                    ensure!(
                        !query.is_empty()
                            && query
                                .split_whitespace()
                                .all(|word| both.split_whitespace().any(|s| s == word)),
                        "Không tìm thấy bản gốc phù hợp"
                    );
                    Ok(song.clone())
                }));
                let banner = json!({"kind":"search","name":q.name,"title":q.title});
                self.live.announce(banner);
            } else if q.work.as_ref().is_some_and(|w| w.is_finished())
                && q.started.elapsed() >= Duration::from_millis(500)
            {
                let mut q = self.live.searches.pop_front().unwrap();
                let result = q
                    .work
                    .take()
                    .unwrap()
                    .await
                    .unwrap_or_else(|_| Err(anyhow::anyhow!("Lỗi tìm kiếm")));
                if let Err(e) = result.and_then(|song| self.accept(&q, song)) {
                    self.live
                        .announce(json!({"kind":"miss","name":q.name,"text":e.to_string()}));
                }
                changed = true;
            }
        }
        self.live.advance() || changed
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boosts() {
        let mut q: VecDeque<_> = (1..=5)
            .map(|n| Pending {
                song: json!({"user":n.to_string()}),
                ..Default::default()
            })
            .collect();
        let mut c = Credit {
            likes: 199,
            share: true,
            follow: true,
            coins: 9,
            ..Default::default()
        };
        assert_eq!(promote(&mut q, "5", &mut c), None);
        c.likes += 1;
        assert_eq!(promote(&mut q, "5", &mut c), Some(4));
        assert_eq!(promote(&mut q, "5", &mut c), None);
        c.coins += 1;
        assert_eq!(promote(&mut q, "5", &mut c), Some(2));
        assert_eq!(c.coins, 0);
        assert_eq!(q[0].song["user"], "1");
    }
}
