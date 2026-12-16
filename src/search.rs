use serde_json::Value;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .nfkd()
        .filter(|c| !is_combining_mark(*c))
        .map(|c| match c {
            'đ' => 'd',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn score(q: &str, row: &Value) -> Option<i32> {
    let title = fold(row["title"].as_str()?);
    let artist = fold(row["artist"].as_str()?);
    let both = format!("{title} {artist}");
    let compact = |s: &str| s.replace(' ', "");
    let query = compact(q);
    if query.is_empty() || title.is_empty() {
        return None;
    }
    if query == compact(&title) {
        return Some(1200);
    }
    if query == compact(&both) || query == compact(&format!("{artist} {title}")) {
        return Some(1150);
    }
    if query == compact(&artist) {
        return Some(1000);
    }
    if compact(&title).starts_with(&query) {
        return Some(950);
    }
    if compact(&both).contains(&query) {
        return Some(900);
    }
    let terms: Vec<_> = q.split_whitespace().collect();
    let hits = terms
        .iter()
        .filter(|t| both.split_whitespace().any(|w| w == **t))
        .count();
    if hits * 4 < terms.len() * 3 {
        return None;
    }
    let title_hits = terms
        .iter()
        .filter(|t| title.split_whitespace().any(|w| w == **t))
        .count();
    Some((hits * 100 + title_hits * 8) as i32 - title.len().min(60) as i32)
}

pub fn rank(query: &str, rows: &mut Vec<Value>) {
    let q = fold(query);
    let mut matches: Vec<_> = rows
        .drain(..)
        .filter_map(|r| Some((score(&q, &r)?, r)))
        .collect();
    matches.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    // When the complete title was found, partial word overlaps are noise.
    if matches.first().is_some_and(|(score, _)| *score == 1200) {
        matches.retain(|(score, _)| *score >= 900);
    }
    let mut seen = std::collections::HashSet::new();
    for (_, r) in matches {
        let key = (
            fold(r["title"].as_str().unwrap_or_default()),
            fold(r["artist"].as_str().unwrap_or_default()),
        );
        if seen.insert(key) {
            rows.push(r);
        }
    }
}
#[test]
fn vietnamese() {
    use serde_json::json;
    let song = json!({"title":"Dạo Bước HongKong 1999","artist":"RPT MCK"});
    let mut songs = vec![
        json!({"title":"Bước","artist":"MCK"}),
        song.clone(),
        song.clone(),
    ];
    rank("dao buoc hong kong 1999", &mut songs);
    assert_eq!(songs.len(), 1);
    assert!(score("mck dao buoc", &song).is_some());
    assert!(score("dao cua anh vua", &song).is_none());
    assert_eq!(fold("ĐỪNG – đợi"), "dung doi");
}
