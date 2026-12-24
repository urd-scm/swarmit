//! The files of the interface, from inside the binary.

use axum::http::{StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Response};

include!(concat!(env!("OUT_DIR"), "/interface.rs"));

pub(crate) async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let find = |name: &str| FILES.iter().find(|(file, _)| *file == name);
    if let Some((name, bytes)) = find(path) {
        // Files under `immutable` carry the hash of their content in their name.
        let keep = if name.contains("/immutable/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        return (
            [
                (header::CONTENT_TYPE, kind(name)),
                (header::CACHE_CONTROL, keep),
            ],
            *bytes,
        )
            .into_response();
    }
    if path.starts_with("api/") || path.contains("/immutable/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    // Every other address is a page, and the interface finds which.
    match find("index.html") {
        Some((_, bytes)) => {
            ([(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CACHE_CONTROL, "no-cache")], *bytes)
                .into_response()
        }
        None => Html(
            "<!doctype html><title>swarmit</title><p>This binary was built without its interface. \
             Run <code>npm ci &amp;&amp; npm run build</code> in <code>web/</code>, then build it again.",
        )
        .into_response(),
    }
}

fn kind(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        Some("woff2") => "font/woff2",
        _ => "application/octet-stream",
    }
}
