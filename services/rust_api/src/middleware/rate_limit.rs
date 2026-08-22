use axum::{
    extract::{ConnectInfo, Request},
    http::{HeaderName, HeaderValue, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use serde_json::json;
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(60);
const MAX_REQUESTS: usize = 10;

struct Bucket {
    hits: Mutex<HashMap<IpAddr, Vec<Instant>>>,
}

fn bucket() -> &'static Bucket {
    static BUCKET: OnceLock<Bucket> = OnceLock::new();
    BUCKET.get_or_init(|| Bucket {
        hits: Mutex::new(HashMap::new()),
    })
}

fn allow(ip: IpAddr) -> bool {
    let mut map = bucket().hits.lock().expect("rate limit mutex poisoned");
    let now = Instant::now();
    let entry = map.entry(ip).or_default();
    entry.retain(|t| now.duration_since(*t) < WINDOW);
    if entry.len() >= MAX_REQUESTS {
        false
    } else {
        entry.push(now);
        true
    }
}

pub async fn rate_limit_auth(
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    if !allow(addr.ip()) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({
                "error": {
                    "type": "RATE_LIMITED",
                    "message": "Too many authentication attempts. Try again in a minute."
                }
            })),
        )
            .into_response();
    }
    next.run(req).await
}

pub async fn security_headers(req: Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert("X-Content-Type-Options", HeaderValue::from_static("nosniff"));
    headers.insert("X-Frame-Options", HeaderValue::from_static("DENY"));
    headers.insert("Referrer-Policy", HeaderValue::from_static("no-referrer"));
    let _ = HeaderName::from_static("x-security-applied");
    res
}
