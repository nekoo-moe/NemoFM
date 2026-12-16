mod audio;
mod engine;
mod originals;
mod queue;
mod search;
mod youtube;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State, WebSocketUpgrade, ws::Message},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
};
use serde_json::{Value, json};
use std::sync::Arc;
use tokio::sync::{mpsc, oneshot, watch};
use tower_http::services::{ServeDir, ServeFile};
type Reply = oneshot::Sender<Result<Value, String>>;
#[derive(Clone)]
struct Bus {
    token: Arc<String>,
    tx: mpsc::Sender<(Value, Reply)>,
    state: watch::Receiver<Arc<String>>,
    tick: watch::Receiver<Arc<String>>,
    art: watch::Receiver<Arc<Vec<u8>>>,
    window: watch::Sender<Option<(std::time::Instant, axum::body::Bytes)>>,
}
fn auth(h: &HeaderMap, token: &str) -> bool {
    !token.is_empty() && h.get("x-aura").and_then(|v| v.to_str().ok()) == Some(token)
}
async fn admin(State(b): State<Bus>, h: HeaderMap, Json(mut v): Json<Value>) -> impl IntoResponse {
    if !auth(&h, &b.token) {
        return (StatusCode::UNAUTHORIZED, Json(json!("Invalid station key")));
    }
    if v["op"] == "nemo" {
        return match youtube::catalog(v).await {
            Ok(data) => (StatusCode::OK, Json(data)),
            Err(e) => (StatusCode::BAD_REQUEST, Json(json!(e.to_string()))),
        };
    }
    if v["op"] == "ytOpen" || v["op"] == "ytAdd" {
        let op = v["op"].clone();
        let Some(song) = youtube::approved(&v) else {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!("Choose an original recording from NemoMusic")),
            );
        };
        v = song;
        v["op"] = op;
    }
    if v["op"] == "simulate" && v["event"] == "chat" && v["instance"].is_null() {
        let snap: Value = serde_json::from_str(b.state.borrow().as_str()).unwrap_or_default();
        v["instance"] = snap["instance"].clone();
    }
    let (tx, rx) = oneshot::channel();
    if b.tx.try_send((v, tx)).is_err() {
        return (StatusCode::TOO_MANY_REQUESTS, Json(json!("Station busy")));
    }
    match rx.await {
        Ok(Ok(v)) => (StatusCode::OK, Json(v)),
        Ok(Err(e)) => (StatusCode::BAD_REQUEST, Json(json!(e))),
        _ => (StatusCode::SERVICE_UNAVAILABLE, Json(json!("Offline"))),
    }
}
async fn ws(State(mut b): State<Bus>, upgrade: WebSocketUpgrade) -> impl IntoResponse {
    upgrade.max_message_size(512).on_upgrade(move |mut socket| async move {
        let first=b.state.borrow_and_update().to_string();
        if socket.send(Message::Text(first.into())).await.is_err(){return}
        loop {
            // A slow OBS client takes only the latest snapshot, never a backlog.
            let text=tokio::select! {
                r=b.state.changed()=>{if r.is_err(){break} b.state.borrow_and_update().to_string()},
                r=b.tick.changed()=>{if r.is_err(){break} b.tick.borrow_and_update().to_string()},
                m=socket.recv()=>match m{
                    Some(Ok(Message::Text(s))) if s.starts_with("ping")=>s.replacen("ping","pong",1),
                    Some(Ok(Message::Close(_)))|None|Some(Err(_))=>break,
                    _=>continue
                }
            };
            if !matches!(tokio::time::timeout(std::time::Duration::from_secs(3),socket.send(Message::Text(text.into()))).await,Ok(Ok(()))){break}
        }
    })
}
async fn upload(
    State(b): State<Bus>,
    h: HeaderMap,
    body: axum::body::Bytes,
) -> Result<String, StatusCode> {
    if !auth(&h, &b.token) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if h.contains_key("x-sucrose") {
        let ext = if body.get(4..8) == Some(b"ftyp") {
            "mp4"
        } else if body.starts_with(b"GIF89a") || body.starts_with(b"GIF87a") {
            "gif"
        } else if body.starts_with(&[26, 69, 223, 163]) {
            "webm"
        } else if body.len() < 8192
            && serde_json::from_slice::<Value>(&body).is_ok_and(|v| {
                matches!(
                    v["kind"].as_str(),
                    Some("web" | "url" | "youtube" | "application")
                ) && v["src"].is_string()
            })
        {
            "json"
        } else {
            return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
        };
        tokio::fs::create_dir_all("wallpapers")
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        let name = format!("wallpapers/{}.{ext}", uuid::Uuid::new_v4());
        tokio::fs::write(&name, body)
            .await
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        return Ok(name);
    }
    let name = if body.starts_with(&[255, 216, 255]) {
        "custom.jpg"
    } else if body.get(4..8) == Some(b"ftyp") {
        "custom.mp4"
    } else {
        return Err(StatusCode::UNSUPPORTED_MEDIA_TYPE);
    };
    tokio::fs::write(name, body)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(name.into())
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let sim = std::env::args().any(|a| a == "--simulate");
    let port = if sim { 3792 } else { 3791 };
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let token = if !sim && std::env::args().any(|a| a == "--reuse-key") {
        uuid::Uuid::parse_str(std::fs::read_to_string("station.token")?.trim())?.to_string()
    } else {
        uuid::Uuid::new_v4().to_string()
    };
    let (tx, rx) = mpsc::channel(64);
    let (snap, state) = watch::channel(Arc::new(String::new()));
    let (ticks, tick) = watch::channel(Arc::new(String::new()));
    let (arts, art) = watch::channel(Arc::new(vec![]));
    let bus = Bus {
        token: Arc::new(token.clone()),
        tx,
        state,
        tick,
        art,
        window: watch::channel(None).0,
    };
    let app = Router::new()
        .route("/ws", get(ws))
        .route("/admin", post(admin))
        .route(
            "/upload",
            post(upload).layer(DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route("/health", get(|| async { "ok" }))
        .route(
            "/window",
            post(
                |State(b): State<Bus>, h: HeaderMap, body: axum::body::Bytes| async move {
                    if !auth(&h, &b.token) {
                        return StatusCode::UNAUTHORIZED;
                    }
                    if !body.is_empty() && !body.starts_with(&[255, 216, 255]) {
                        return StatusCode::UNSUPPORTED_MEDIA_TYPE;
                    }
                    b.window.send_replace(
                        (!body.is_empty()).then(|| (std::time::Instant::now(), body)),
                    );
                    StatusCode::NO_CONTENT
                },
            )
            .get(|State(b): State<Bus>| async move {
                let frame = b.window.borrow().clone();
                if let Some((at, bytes)) = frame
                    && at.elapsed().as_secs() < 2
                {
                    return (
                        [
                            ("Content-Type", "image/jpeg"),
                            ("Cache-Control", "no-store"),
                            ("Cross-Origin-Resource-Policy", "same-origin"),
                        ],
                        bytes,
                    )
                        .into_response();
                }
                StatusCode::NO_CONTENT.into_response()
            }),
        )
        .route(
            "/art",
            get(|State(b): State<Bus>| async move {
                let data = b.art.borrow().as_ref().clone();
                let kind = if data.starts_with(b"\x89PNG") {
                    "image/png"
                } else {
                    "image/jpeg"
                };
                (
                    [
                        ("Content-Type", kind),
                        ("X-Content-Type-Options", "nosniff"),
                        ("Cache-Control", "no-store"),
                    ],
                    data,
                )
            }),
        )
        .route_service("/custom.jpg", ServeFile::new("custom.jpg"))
        .route_service("/custom.mp4", ServeFile::new("custom.mp4"))
        .nest_service("/wallpapers", ServeDir::new("wallpapers"))
        .fallback_service(ServeDir::new("web/dist").fallback(ServeFile::new("web/dist/index.html")))
        .with_state(bus);
    let mut engine = engine::Engine::new(sim, snap, ticks, arts)?;
    std::fs::write(
        if sim {
            "simulation.token"
        } else {
            "station.token"
        },
        &token,
    )?;
    println!("http://127.0.0.1:{port}/dashboard#{token}");
    tokio::select! {r=axum::serve(listener,app).into_future()=>r?,r=engine.run(rx)=>r?,_=tokio::signal::ctrl_c()=>{}}
    engine.shutdown()?;
    Ok(())
}
#[test]
fn authentication() {
    let mut h = HeaderMap::new();
    assert!(!auth(&h, "secret"));
    h.insert("x-aura", "wrong".parse().unwrap());
    assert!(!auth(&h, "secret"));
    assert!(auth(&h, "wrong"))
}
