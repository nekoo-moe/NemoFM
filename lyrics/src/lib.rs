use serde::{Deserialize, Serialize};
use serde_json::Value;
mod providers;
pub use providers::{Answer, lookup};
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub start: f64,
    pub end: f64,
    pub text: String,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Line {
    pub start: f64,
    pub end: f64,
    pub text: String,
    pub parts: Vec<Part>,
    pub agent: String,
    pub bg: bool,
    pub translation: String,
    pub roman: String,
}
fn time(s: &str) -> Option<f64> {
    let n = if let Some(ms) = s.strip_suffix("ms") {
        ms.parse::<f64>().ok()? / 1000.
    } else {
        s.trim_end_matches('s')
            .split(':')
            .try_fold(0., |a, b| Some(a * 60. + b.parse::<f64>().ok()?))?
    };
    ((0.0..86400.0).contains(&n)).then_some(n)
}
fn xml(raw: &str) -> Vec<Line> {
    let Ok(doc) = roxmltree::Document::parse(raw) else {
        return vec![];
    };
    let mut lines = vec![];
    for p in doc.descendants().filter(|p| p.has_tag_name("p")) {
        let mut line = Line {
            start: p.attribute("begin").and_then(time).unwrap_or(-1.),
            end: p.attribute("end").and_then(time).unwrap_or_default(),
            agent: p
                .attributes()
                .find(|a| a.name() == "agent")
                .map_or("", |a| a.value())
                .into(),
            ..Default::default()
        };
        let mut bg = Line {
            bg: true,
            ..line.clone()
        };
        for node in p.descendants().filter(|n| n.is_text()) {
            let s = node.text().unwrap_or_default();
            let roles = |role: &str| {
                node.ancestors().any(|a| {
                    a.attributes()
                        .any(|r| r.name() == "role" && r.value().contains(role))
                })
            };
            let l = if roles("bg") { &mut bg } else { &mut line };
            if roles("translation") {
                l.translation += s;
                continue;
            }
            if roles("roman") {
                l.roman += s;
                continue;
            }
            l.text += s;
            if let Some(span) = node
                .ancestors()
                .find(|a| a.has_tag_name("span") && a.has_attribute("begin"))
            {
                if let Some(start) = span.attribute("begin").and_then(time) {
                    l.parts.push(Part {
                        start,
                        end: span.attribute("end").and_then(time).unwrap_or_default(),
                        text: s.into(),
                    })
                }
            } else if let Some(last) = l.parts.last_mut() {
                last.text += s
            }
        }
        for mut l in [line, bg] {
            if !l.text.trim().is_empty() {
                if (l.bg || l.start < 0.) && !l.parts.is_empty() {
                    l.start = l.parts[0].start
                }
                lines.push(l)
            }
        }
    }
    lines
}
fn lrc(raw: &str) -> Vec<Line> {
    let mut lines = vec![];
    let mut offset = 0.;
    for row in raw
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if let Some(ms) = row
            .strip_prefix("[offset:")
            .and_then(|s| s.strip_suffix(']'))
            .and_then(|s| s.parse::<i32>().ok())
        {
            offset = ms as f64 / 1000.;
            continue;
        }
        let mut body = row;
        let mut stamps = vec![];
        while let Some((tag, rest)) = body.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(t) = time(tag) {
                stamps.push(t)
            }
            body = rest
        }
        if stamps.is_empty() && !body.is_empty() {
            stamps.push(-1.)
        }
        for start in stamps {
            let mut l = Line {
                start,
                ..Default::default()
            };
            for seg in body.trim().split('<') {
                if let Some((stamp, s)) = seg.split_once('>')
                    && let Some(t) = time(stamp)
                {
                    if s.is_empty() {
                        l.end = t
                    } else {
                        l.parts.push(Part {
                            start: t,
                            end: 0.,
                            text: s.into(),
                        });
                        l.text += s
                    }
                } else {
                    l.text += seg
                }
            }
            lines.push(l)
        }
    }
    for l in &mut lines {
        if l.start >= 0. {
            l.start = (l.start - offset).max(0.);
            if l.end > 0. {
                l.end -= offset
            }
            for w in &mut l.parts {
                w.start = (w.start - offset).max(0.)
            }
        }
    }
    lines
}
pub fn parse(raw: &str, duration: f64) -> Vec<Line> {
    let mut lines = if raw.contains("<tt") || raw.contains("<p ") {
        xml(raw)
    } else {
        lrc(raw)
    };
    if lines.iter().any(|l| l.start >= 0.) {
        lines.retain(|l| l.start >= 0.)
    }
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut next = duration;
    for l in lines.iter_mut().rev() {
        if l.end <= l.start {
            l.end = next
        }
        if !l.bg {
            next = l.start
        }
        let mut end = l.end;
        for p in l.parts.iter_mut().rev() {
            if p.end <= p.start {
                p.end = end
            }
            end = p.start
        }
    }
    lines
}
fn norm(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}
fn matches(v: &Value, title: &str, artist: &str, album: &str, duration: f64, isrc: &str) -> bool {
    let get = |key: &str| v[key].as_str().unwrap_or_default();
    norm(get("trackName")) == norm(title)
        && norm(get("artistName")) == norm(artist)
        && (album.is_empty() || norm(album) == norm(get("albumName")))
        && (isrc.is_empty() || get("isrc").is_empty() || norm(isrc) == norm(get("isrc")))
        && v["duration"]
            .as_f64()
            .is_some_and(|d| (d - duration).abs() <= 2.)
}
pub async fn search(
    title: &str,
    artist: &str,
    album: &str,
    duration: f64,
    isrc: &str,
) -> Result<Vec<Line>, &'static str> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static NEXT: Mutex<Option<Instant>> = Mutex::new(None);
    {
        let mut next = NEXT.lock().map_err(|_| "Unavailable")?;
        if next.is_some_and(|n| n > Instant::now()) {
            return Err("Rate limited");
        }
        *next = Some(Instant::now() + Duration::from_secs(1));
    }
    let res = reqwest::Client::new()
        .get("https://lrclib.net/api/search")
        .header("User-Agent", "NemoFM/0.1 (local music broadcaster)")
        .query(&[("track_name", title), ("artist_name", artist)])
        .timeout(std::time::Duration::from_secs(9))
        .send()
        .await
        .map_err(|_| "Unavailable")?;
    match res.status().as_u16() {
        429 => {
            let wait = res
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(60)
                .clamp(1, 86400);
            *NEXT.lock().map_err(|_| "Unavailable")? =
                Some(Instant::now() + Duration::from_secs(wait));
            return Err("Rate limited");
        }
        401 | 403 => return Err("Authentication required"),
        200 => (),
        _ => return Err("Unavailable"),
    }
    let candidates: Vec<Value> = res.json().await.map_err(|_| "Unavailable")?;
    let mut best = vec![];
    for v in candidates
        .iter()
        .filter(|v| matches(v, title, artist, album, duration, isrc))
    {
        for key in ["syncedLyrics", "plainLyrics"] {
            if let Some(raw) = v[key].as_str() {
                let lines = parse(raw, duration);
                if rank(&lines) > rank(&best) {
                    best = lines
                }
            }
        }
    }
    if best.is_empty() {
        Err("No match")
    } else {
        Ok(best)
    }
}
pub fn rank(lines: &[Line]) -> u8 {
    if lines.iter().any(|l| !l.parts.is_empty()) {
        3
    } else if lines.iter().any(|l| l.start >= 0.) {
        2
    } else if lines.is_empty() {
        0
    } else {
        1
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rich() {
        let l = parse(
            "[offset:100]\n[00:01.00]<00:01.00>Mưa <00:02.00>rơi\n[00:05.0]Đêm",
            8.,
        );
        assert_eq!(l[0].parts[0].end, 1.9);
        assert_eq!(l[0].end, 4.9);
        assert_eq!(l[0].text, "Mưa rơi");
        assert!(rank(&l) > rank(&parse("plain", 9.)))
    }
    #[test]
    fn duet() {
        let l = parse(
            r#"<tt><p begin="1s" end="6s"><span begin="2s" end="3s">月</span><span role="x-bg">oh</span></p></tt>"#,
            8.,
        );
        assert!(l[1].bg);
        assert_eq!(l[0].parts[0].end, 3.)
    }
    #[test]
    fn version() {
        let v = serde_json::json!({"trackName":"Night (Live)","artistName":"A","duration":100});
        assert!(!matches(&v, "Night", "A", "", 100., ""));
        assert!(matches(&v, "Night live", "A", "", 101., ""))
    }
}
