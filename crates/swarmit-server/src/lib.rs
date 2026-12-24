//! The server of the map: factories as JSON, a stream that says when one changed, and the
//! interface. It only reads. The files are the only state, so it can stop at any time.

mod interface;
mod watch;

use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::convert::Infallible;
use std::path::PathBuf;
use std::sync::Arc;
use swarmit_core::{Factory, LoadError};
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

/// A factory's folder, and its name in addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Served {
    /// Its name in addresses.
    pub id: String,
    /// Where its files are.
    pub folder: PathBuf,
}

struct Shared {
    factories: Vec<Served>,
    changes: broadcast::Sender<String>,
}

/// The names in addresses of some folders: each folder's own name, numbered if taken.
pub fn name_folders(folders: Vec<PathBuf>) -> Vec<Served> {
    let mut served: Vec<Served> = Vec::new();
    for folder in folders {
        let full = folder.canonicalize().unwrap_or_else(|_| folder.clone());
        let name = full
            .file_name()
            .map_or("factory".into(), |n| n.to_string_lossy().into_owned());
        let mut id = name.clone();
        let mut number = 1;
        while served.iter().any(|s| s.id == id) {
            number += 1;
            id = format!("{name}-{number}");
        }
        served.push(Served { id, folder });
    }
    served
}

/// Serves factories until the future is dropped.
///
/// # Errors
///
/// When the system stops the listener.
pub async fn serve(listener: TcpListener, factories: Vec<Served>) -> std::io::Result<()> {
    let (changes, _) = broadcast::channel(64);
    tokio::spawn(watch::watch(factories.clone(), changes.clone()));
    axum::serve(listener, router(factories, changes)).await
}

fn router(factories: Vec<Served>, changes: broadcast::Sender<String>) -> Router {
    Router::new()
        .route("/api/factories", get(list))
        .route("/api/factories/{id}", get(one))
        .route("/api/changes", get(stream))
        .fallback(interface::serve)
        .layer(middleware::from_fn(local_only))
        .with_state(Arc::new(Shared { factories, changes }))
}

/// Refuses a request that names another host. The server has no password and listens on this
/// machine alone, but a page of any site could point its own name at this machine and read
/// the plans from the browser.
async fn local_only(request: Request, next: Next) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|host| host.to_str().ok())
        .or_else(|| request.uri().host())
        .unwrap_or_default();
    let name = host
        .rsplit_once(':')
        .filter(|(_, port)| port.parse::<u16>().is_ok());
    let name = name.map_or(host, |(name, _)| name);
    if matches!(name, "localhost" | "127.0.0.1" | "[::1]") {
        next.run(request).await
    } else {
        (StatusCode::FORBIDDEN, "open swarmit at http://localhost\n").into_response()
    }
}

async fn list(State(shared): State<Arc<Shared>>) -> Response {
    let listed = shared.factories.iter().map(|served| {
        // One whose file is broken is still listed, so that its page can say what is wrong.
        let (name, about) = Factory::load(&served.folder, None).map_or_else(
            |_| (served.id.clone(), String::new()),
            |f| (f.name, f.about),
        );
        json!({ "id": served.id, "name": name, "about": about })
    });
    Json(listed.collect::<Vec<_>>()).into_response()
}

#[derive(Deserialize)]
struct Moment {
    at: Option<String>,
}

async fn one(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    Query(moment): Query<Moment>,
) -> Response {
    let Some(served) = shared.factories.iter().find(|served| served.id == id) else {
        let message = format!("no factory is named \"{id}\" here");
        return (StatusCode::NOT_FOUND, Json(json!({ "error": message }))).into_response();
    };
    match Factory::load(&served.folder, moment.at.as_deref()) {
        Ok(factory) => Json(factory).into_response(),
        Err(error) => {
            let status = match error {
                LoadError::Moment(_) => StatusCode::BAD_REQUEST,
                _ => StatusCode::UNPROCESSABLE_ENTITY,
            };
            (status, Json(json!({ "error": error.to_string() }))).into_response()
        }
    }
}

async fn stream(
    State(shared): State<Arc<Shared>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // A reader too slow to hear every change hears of the next one, and reads it whole.
    let changes = BroadcastStream::new(shared.changes.subscribe())
        .filter_map(|change| change.ok().map(|id| Ok(Event::default().data(id))));
    // Firefox calls a stream open once something came through it: greet at once.
    let greeting = tokio_stream::once(Ok(Event::default().comment("open")));
    Sse::new(greeting.chain(changes)).keep_alive(KeepAlive::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use http_body_util::BodyExt;
    use std::fs;
    use std::time::Duration;
    use tower::ServiceExt;

    const TOML: &str = "[project]\nname = \"Test\"\n[process.p]\nsteps = [\"s\"]\n\
                        [step.s]\ndoes = \"human\"\ngives = \"ok\"\n";

    fn folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("factory.toml"), TOML).unwrap();
        dir
    }

    async fn ask(folder: &std::path::Path, host: &str, path: &str) -> (StatusCode, String) {
        let served = vec![Served {
            id: "test".into(),
            folder: folder.into(),
        }];
        let request = Request::builder()
            .uri(path)
            .header("host", host)
            .body(Body::empty())
            .unwrap();
        let answer = router(served, broadcast::channel(4).0)
            .oneshot(request)
            .await
            .unwrap();
        let status = answer.status();
        let body = answer.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    #[tokio::test]
    async fn a_factory_is_served_and_its_failures_say_why() {
        let dir = folder();
        let get = |path| ask(dir.path(), "localhost:4600", path);
        assert!(get("/api/factories").await.1.contains("\"name\":\"Test\""));
        assert!(
            get("/api/factories/test")
                .await
                .1
                .contains("\"processes\":[{")
        );
        assert_eq!(
            get("/api/factories/test?at=2026-01-01T00:00:00Z").await.0,
            StatusCode::OK
        );
        assert_eq!(
            get("/api/factories/test?at=noon").await.0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(get("/api/factories/other").await.0, StatusCode::NOT_FOUND);
        assert_eq!(get("/api/nothing").await.0, StatusCode::NOT_FOUND);
        assert_eq!(
            get("/test/map").await.0,
            StatusCode::OK,
            "a page of the interface"
        );
        fs::write(dir.path().join("factory.toml"), "[project").unwrap();
        let (status, body) = get("/api/factories/test").await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(body.contains("factory.toml"), "{body}");
        assert!(
            get("/api/factories").await.1.contains("\"id\":\"test\""),
            "still listed"
        );
    }

    #[tokio::test]
    async fn the_stream_says_something_at_once() {
        let request = Request::builder()
            .uri("/api/changes")
            .header("host", "localhost");
        let router = router(Vec::new(), broadcast::channel(4).0);
        let answer = router
            .oneshot(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        let mut body = answer.into_body();
        let first = tokio::time::timeout(Duration::from_secs(5), body.frame());
        assert!(first.await.unwrap().is_some());
    }

    #[tokio::test]
    async fn another_name_for_this_machine_is_refused() {
        let dir = folder();
        for (host, expected) in [
            ("localhost", StatusCode::OK),
            ("127.0.0.1:4600", StatusCode::OK),
            ("[::1]:4600", StatusCode::OK),
            ("evil.example", StatusCode::FORBIDDEN),
            ("localhost.evil.example:4600", StatusCode::FORBIDDEN),
        ] {
            assert_eq!(
                ask(dir.path(), host, "/api/factories").await.0,
                expected,
                "{host}"
            );
        }
    }

    #[tokio::test]
    async fn a_change_to_any_file_is_told() {
        let dir = folder();
        let (sender, mut changes) = broadcast::channel(4);
        let served = vec![Served {
            id: "test".into(),
            folder: dir.path().into(),
        }];
        tokio::spawn(watch::watch(served, sender));
        tokio::time::sleep(Duration::from_millis(100)).await;
        fs::create_dir(dir.path().join("packages")).unwrap();
        fs::write(
            dir.path().join("packages/a.md"),
            "+++\ntitle = \"A\"\n+++\n",
        )
        .unwrap();
        let change = tokio::time::timeout(Duration::from_secs(10), changes.recv()).await;
        assert_eq!(change.unwrap().unwrap(), "test");
    }

    #[test]
    fn two_folders_of_one_name_have_two_addresses() {
        let names = name_folders(vec!["/x/app".into(), "/y/app".into(), "/y/web".into()]);
        let ids: Vec<_> = names.into_iter().map(|s| s.id).collect();
        assert_eq!(ids, ["app", "app-2", "web"]);
    }
}
