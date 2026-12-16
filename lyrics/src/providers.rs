use super::{Line, Part, norm, parse, rank};
use serde_json::Value;
use std::time::Duration;

pub type Answer = (&'static str, Vec<Line>);

fn qrc(text: &str) -> Vec<Line> {
    // QRC uses absolute millisecond starts and relative lengths after each word.
    let raw = text
        .replace("&#10;", "\n")
        .replace("&amp;", "&")
        .replace("&apos;", "'")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    fn timing(pair: &str) -> Option<(f64, f64)> {
        let (a, b) = pair.split_once(',')?;
        let start = a.parse::<u32>().ok()? as f64 / 1000.;
        Some((start, start + b.parse::<u32>().ok()? as f64 / 1000.))
    }
    raw.split('[')
        .filter_map(|row| {
            let (tag, mut body) = row.split_once(']')?;
            let (start, end) = timing(tag)?;
            let mut l = Line {
                start,
                end,
                ..Default::default()
            };
            while let Some((token, rest)) = body.split_once(')') {
                body = rest;
                if let Some((word, pair)) = token.rsplit_once('(')
                    && let Some((start, end)) = timing(pair)
                {
                    l.text += word;
                    l.parts.push(Part {
                        start,
                        end,
                        text: word.into(),
                    });
                }
            }
            (!l.parts.is_empty()).then_some(l)
        })
        .collect()
}
async fn better(
    client: &reqwest::Client,
    kind: &'static str,
    title: &str,
    artist: &str,
    album: &str,
    duration: f64,
) -> Option<Answer> {
    let path = if kind == "TTML" {
        "getLyrics".to_string()
    } else {
        format!("{kind}/getLyrics")
    };
    let mut req = client
        .get(format!("https://api.betterlyrics.org/{path}"))
        .query(&[
            ("s", title),
            ("a", artist),
            ("al", album),
            ("d", &duration.round().to_string()),
        ]);
    if let Ok(key) = std::env::var("BETTER_LYRICS_API_KEY") {
        req = req.header("X-API-Key", key)
    }
    let response = req.send().await.ok()?.error_for_status().ok()?;
    let v: Value = response.json().await.ok()?;
    let text = v["ttml"].as_str().or_else(|| v["lyrics"].as_str())?;
    let lines = if kind == "qq" && text.contains("Qrc") {
        qrc(text)
    } else {
        parse(text, duration)
    };
    if rank(&lines) < 2 || lines.last()?.start > duration + 3. {
        return None;
    }
    Some((
        match kind {
            "TTML" => "Better Lyrics · TTML",
            "qq" => "Better Lyrics · QQ",
            _ => "Better Lyrics · Kugou",
        },
        lines,
    ))
}
async fn amll(
    client: &reqwest::Client,
    title: &str,
    artist: &str,
    duration: f64,
) -> Option<Answer> {
    const ROOT: &str = "https://raw.githubusercontent.com/amll-dev/amll-ttml-db/main";
    static INDEX: tokio::sync::OnceCell<Vec<(String, String, String)>> =
        tokio::sync::OnceCell::const_new();
    let index = INDEX
        .get_or_try_init(|| async {
            let raw = client
                .get(format!("{ROOT}/metadata/raw-lyrics-index.jsonl"))
                .send()
                .await?
                .error_for_status()?
                .text()
                .await?;
            Ok::<_, reqwest::Error>(
                raw.lines()
                    .filter_map(|row| {
                        let v: Value = serde_json::from_str(row).ok()?;
                        let metadata = v["metadata"].as_array()?;
                        let field = |name: &str| {
                            metadata.iter().find(|x| x[0] == name)?[1][0]
                                .as_str()
                                .map(norm)
                        };
                        let file = v["rawLyricFile"].as_str()?;
                        if !file.ends_with(".ttml") || file.contains(['/', '\\']) {
                            return None;
                        }
                        Some((field("musicName")?, field("artists")?, file.to_owned()))
                    })
                    .collect(),
            )
        })
        .await
        .ok()?;
    let (t, a) = (norm(title), norm(artist.split(',').next()?));
    let (_, _, file) = index.iter().find(|(name, by, _)| *name == t && *by == a)?;
    let raw = client
        .get(format!("{ROOT}/raw-lyrics/{file}"))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .text()
        .await
        .ok()?;
    let lines = parse(&raw, duration);
    (rank(&lines) == 3 && lines.last()?.start <= duration + 3.).then_some(("AMLL · TTML", lines))
}

pub async fn lookup(
    title: &str,
    artist: &str,
    album: &str,
    duration: f64,
    isrc: &str,
    mode: &str,
) -> Result<Answer, &'static str> {
    let lrclib = || async {
        super::search(title, artist, album, duration, isrc)
            .await
            .map(|l| ("LRCLIB", l))
    };
    if mode == "LRCLIB only" {
        return lrclib().await;
    }
    let client = reqwest::Client::builder()
        .user_agent("NemoFM/0.1")
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|_| "Unavailable")?;
    let direct = better(&client, "TTML", title, artist, album, duration);
    let fallbacks = async {
        let (db, lr) = tokio::join!(amll(&client, title, artist, duration), lrclib());
        if mode == "LRCLIB first" && lr.is_ok() {
            return lr;
        }
        if let Some(answer) = db {
            return Ok(answer);
        }
        let (qq, kugou) = tokio::join!(
            better(&client, "qq", title, artist, album, duration),
            better(&client, "kugou", title, artist, album, duration)
        );
        [qq, kugou, lr.ok()]
            .into_iter()
            .flatten()
            .max_by_key(|(_, lines)| rank(lines))
            .ok_or("No match")
    };
    if mode == "LRCLIB first" {
        return match fallbacks.await {
            Ok(a) => Ok(a),
            Err(_) => direct.await.ok_or("No match"),
        };
    }
    tokio::pin!(direct, fallbacks);
    tokio::select! {
    answer=&mut direct => match answer {Some(a) if rank(&a.1)==3=>Ok(a),other=>match fallbacks.await{Ok(a)=>Ok(a),Err(_)=>other.ok_or("No match")}},
    answer=&mut fallbacks => match answer {Ok(a) if rank(&a.1)==3=>Ok(a),other=>direct.await.map_or(other,Ok)}
    }
}
#[test]
fn word_time() {
    let lines = qrc("<QrcInfos>[1200,600]Xin (1200,200)chào(1400,400)</QrcInfos>");
    assert_eq!(lines[0].text, "Xin chào");
    assert_eq!(lines[0].parts[1].start, 1.4);
}
