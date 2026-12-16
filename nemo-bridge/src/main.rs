//! NemoFM's NemoMusic front end. The account service owns all authentication.
//! Only explicitly selected catalog metadata crosses the application boundary.
mod play;
use nemo_core::{
    account::{AccountService, AccountState},
    catalog::{BrowseId, Catalog, SearchKind, TopResult},
    track::Track,
};
use nemo_ytm::{
    account::{AccountCatalog, AccountConfig, GoogleAccount, SessionSlot},
    catalog::YtmCatalog,
    session::YtmSessionBackend,
};
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc, time::Duration};

type Answer = Result<Value, &'static str>;

fn songs(tracks: Vec<Track>) -> Value {
    let mut seen = std::collections::HashSet::new();
    let rows = tracks
        .into_iter()
        .filter_map(|t| {
            let video = t.video_id?;
            if !seen.insert(video.clone()) {
                return None;
            }
            let cover = match &t.artwork {
                nemo_core::track::Artwork::Remote(list) => {
                    nemo_core::track::pick_thumbnail(list, 320).map(|t| &t.url)
                }
                _ => None,
            };
            Some(json!({
                "cover":cover,
                "video":video.as_str(),
                "title":t.title,
                "artist":t.artists.join(", "),
                "album":t.album.unwrap_or_default(),
                "duration":t.duration.map_or(0.,|d|d.as_secs_f64())
            }))
        })
        .take(500)
        .collect::<Vec<_>>();
    json!({"songs":rows})
}

async fn request(input: Value) -> Answer {
    let action = input["action"].as_str().ok_or("No action")?;
    let query = input["query"].as_str().unwrap_or("").trim();
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("No Windows profile")?)
        .join("NemoMusic");
    let handle = tokio::runtime::Handle::current();
    let slot = SessionSlot::default();
    let config = AccountConfig {
        helper: std::env::current_exe().map_err(|_| "No executable")?,
        helper_args: vec![nemo_signin::SIGNIN_ARG.into()],
        webview_dir: root.join("webview"),
        cache_file: root.join("account/account.json"),
    };
    let store = nemo_secrets::open_platform_store()
        .map_err(|_| "Windows credential storage unavailable")?;
    let account = GoogleAccount::new(
        config,
        store,
        Arc::new(YtmSessionBackend::new(handle.clone())),
        slot.clone(),
        handle.clone(),
    );
    let catalog = AccountCatalog::new(Arc::new(YtmCatalog::new(handle)), slot);
    if action == "login" {
        std::fs::create_dir_all(root.join("account"))
            .map_err(|_| "Cannot create NemoMusic account folder")?;
        account.sign_in().await.map_err(|e| match e {
            nemo_core::account::AccountError::Cancelled => "Sign-in cancelled",
            nemo_core::account::AccountError::Blocked => {
                "Google declined this sign-in window. Open NemoMusic to sign in."
            }
            _ => "NemoMusic sign-in failed. Check WebView2 and network access.",
        })?;
    }
    for _ in 0..100 {
        if !matches!(account.state(), AccountState::SigningIn) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let connected = matches!(account.state(), AccountState::SignedIn(_));
    let unavailable =
        "NemoMusic could not load this collection. Check the connection or sign in again.";
    match action {
        "status" | "login" => Ok(json!({"connected":connected})),
        "search" if !query.is_empty() => {
            let (all, filtered) = tokio::join!(
                catalog.search(query),
                catalog.search_kind(query, SearchKind::Songs)
            );
            if all.is_err() && filtered.is_err() {
                return Err("Không thể kết nối YouTube Music");
            }
            let mut tracks = Vec::new();
            if let Ok(mut result) = all {
                if let Some(TopResult::Song(track)) = result.top {
                    tracks.push(track);
                }
                if let Ok(results) = filtered {
                    tracks.extend(results.songs);
                }
                tracks.append(&mut result.songs);
            } else if let Ok(results) = filtered {
                tracks.extend(results.songs);
            }
            Ok(songs(tracks))
        }
        _ if !connected => Err("Sign in to NemoMusic first"),
        "liked" => catalog
            .liked_songs()
            .await
            .map(songs)
            .map_err(|_| unavailable),
        "playlists" => {
            let rows = catalog
                .library_playlists()
                .await
                .map_err(|_| unavailable)?
                .into_iter()
                .map(|p| json!({"id":p.id.0,"title":p.title}))
                .collect::<Vec<_>>();
            Ok(json!({"playlists":rows}))
        }
        "playlist" if !query.is_empty() => catalog
            .playlist(&BrowseId(query.into()))
            .await
            .map(|p| songs(p.tracks))
            .map_err(|_| unavailable),
        _ => Err("Invalid request"),
    }
}
fn main() {
    if std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--play")) {
        return play::run();
    }
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new(nemo_signin::SIGNIN_ARG)) {
        std::process::exit(nemo_signin::run(args));
    }
    let answer = match (
        serde_json::from_reader(std::io::stdin()),
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build(),
    ) {
        (Ok(input), Ok(runtime)) => runtime.block_on(request(input)),
        _ => Err("Could not start NemoMusic"),
    };
    println!("{}", answer.unwrap_or_else(|error| json!({"error":error})));
}
