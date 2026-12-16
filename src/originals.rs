use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

fn words(text: &str) -> String {
    text.nfkd()
        .filter(|c| !is_combining_mark(*c))
        .flat_map(char::to_lowercase)
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn alternate(text: &str) -> bool {
    let normalized = words(text);
    let compact = normalized.replace(' ', "");
    [
        "remix",
        "rmx",
        "vinahouse",
        "nightcore",
        "mashup",
        "spedup",
        "speedup",
        "slowed",
        "lofi",
        "bassboosted",
        "nonstop",
        "phoilai",
    ]
    .iter()
    .any(|s| compact.contains(s))
        || normalized.split_whitespace().any(|w| {
            matches!(
                w,
                "cover"
                    | "karaoke"
                    | "bootleg"
                    | "rework"
                    | "flip"
                    | "remake"
                    | "r3mix"
                    | "mix"
                    | "reverb"
                    | "edit"
                    | "vipmix"
            )
        })
}

pub fn allowed(title: &str, artist: &str, album: &str, video: Option<&str>) -> bool {
    if title.trim().is_empty() || [title, artist, album].iter().any(|s| alternate(s)) {
        return false;
    }
    let name = words(title);
    if video.is_some()
        && [
            " live from ",
            " live at ",
            " storm version",
            "instrumental version",
            "acoustic version",
        ]
        .iter()
        .any(|tag| name.contains(tag))
    {
        return false;
    }
    // Only accept the artist's catalog recording for this frequently mislabelled song.
    if words(title).contains("noi nay co anh") {
        return match video {
            Some(id) => matches!(id, "qHpE45b4INk" | "FN7ALfpGxiI"),
            None => {
                words(artist).replace(' ', "") == "sontungmtp" && words(title) == "noi nay co anh"
            }
        };
    }
    true
}

#[test]
fn versions() {
    for label in [
        "ReMiX 2022",
        "Ｒｅｍｉｘ",
        "R.E.M.I.X",
        "DJ RMX",
        "Vinahouse",
        "phối lại",
        "sped-up",
        "lo-fi",
        "slowed + reverb",
        "Mash Up",
        "Club Mix",
        "Radio Edit",
        "nightcore",
        "Cover",
    ] {
        assert!(alternate(label), "{label}");
        assert!(!allowed("Hello", "Artist", label, None));
    }
    assert!(allowed(
        "Nơi Này Có Anh",
        "Sơn Tùng M-TP",
        "",
        Some("qHpE45b4INk")
    ));
    assert!(allowed("Noi Nay Co Anh", "Son Tung MTP", "", None));
    assert!(!allowed(
        "Nơi này có anh (D<3)",
        "Dũng Neither",
        "",
        Some("niUlUguhDNw")
    ));
    assert!(!allowed(
        "Noi Nay Co Anh",
        "Son Tung M-TP",
        "",
        Some("niUlUguhDNw")
    ));
    assert!(allowed("Discovery", "Little Mixers", "", None));
}
