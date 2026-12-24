//! The server of the map: factories as JSON, a stream that says when one changed, and the
//! interface. The files are the only state, so it can stop at any time.
//!
//! It only reads, unless it is given the workers of the factories. Then a person can also
//! act, with the key that is in the address swarmit prints: the agents run on this same
//! machine, and one that could reach the server must not be able to approve its own work.

mod interface;
mod projects;
mod watch;

pub use projects::{Folder, Listed, Projects};

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;
use std::convert::Infallible;
use std::sync::Arc;
use swarmit_core::templates::TEMPLATES;
use swarmit_core::{Factory, LoadError};
use swarmit_runner::{Act, Draft, NewProject, Runner, Settings};
use tokio::net::TcpListener;
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::{Stream, StreamExt};

type Shared = Projects;

/// Serves projects until the future is dropped.
///
/// # Errors
///
/// When the system stops the listener.
pub async fn serve(listener: TcpListener, projects: Arc<Projects>) -> std::io::Result<()> {
    tokio::spawn(watch::watch(projects.clone()));
    axum::serve(listener, router(projects)).await
}

fn router(shared: Arc<Projects>) -> Router {
    // Everything that acts is here, behind the key.
    let acts = Router::new()
        .route("/api/factories/{id}/work", post(set_work))
        .route("/api/factories/{id}/packages", post(create))
        .route("/api/factories/{id}/packages/{package}", post(act))
        .route("/api/factories/{id}/packages/{package}/edit", post(edit))
        .route("/api/factories/{id}/close", post(close))
        .route("/api/factories/{id}/texts", get(texts))
        .route("/api/factories/{id}/settings", post(settings))
        .route("/api/projects", post(start))
        .route("/api/projects/open", post(open))
        .route("/api/folders", get(folders))
        .layer(middleware::from_fn_with_state(shared.clone(), key_only));
    Router::new()
        .route("/api/factories", get(list))
        .route("/api/start", get(before_start))
        .route("/api/factories/{id}", get(one))
        .route("/api/factories/{id}/work", get(work_of))
        .route("/api/factories/{id}/packages/{package}/change", get(change))
        .route("/api/factories/{id}/packages/{package}/runs", get(runs))
        .route(
            "/api/factories/{id}/packages/{package}/runs/{run}",
            get(lines),
        )
        .route("/api/changes", get(stream))
        .route("/key/{key}", get(take_key))
        .merge(acts)
        .fallback(interface::serve)
        .layer(middleware::from_fn(local_only))
        .with_state(shared)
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

/// The name of the cookie that holds the key. Cookies don't tell ports apart, so it does.
fn cookie(request: &Request) -> String {
    let host = request.headers().get(header::HOST);
    let port = host
        .and_then(|h| h.to_str().ok()?.rsplit_once(':'))
        .map_or("80", |(_, port)| port);
    format!("swarmit-{port}")
}

fn has_key(shared: &Shared, request: &Request) -> bool {
    let name = cookie(request);
    let given = request
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|c| c.to_str().ok())
        .flat_map(|c| c.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .any(|(n, value)| n == name && value == shared.key);
    given && !shared.key.is_empty()
}

/// Lets through who has the key. The cookie is never sent for another site's page, so such a
/// page can't act in the person's name either.
async fn key_only(State(shared): State<Arc<Shared>>, request: Request, next: Next) -> Response {
    if has_key(&shared, &request) {
        next.run(request).await
    } else {
        let message = "open the address that swarmit printed: it holds the key to act";
        refuse(StatusCode::FORBIDDEN, message)
    }
}

/// The address swarmit prints: puts the key in the browser and goes to the map.
async fn take_key(
    State(shared): State<Arc<Shared>>,
    Path(key): Path<String>,
    request: Request,
) -> Response {
    if shared.key.is_empty() || key != shared.key {
        return refuse(
            StatusCode::FORBIDDEN,
            "this key is of an earlier start of swarmit",
        );
    }
    let cookie = format!(
        "{}={key}; Path=/; HttpOnly; SameSite=Strict; Max-Age=31536000",
        cookie(&request)
    );
    let to = [
        (header::SET_COOKIE, cookie.as_str()),
        (header::LOCATION, "/"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (StatusCode::SEE_OTHER, to).into_response()
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

/// Asks a factory's worker, off the threads that answer: it reads files and runs git.
async fn ask<T: Send + 'static>(
    shared: &Shared,
    id: &str,
    question: impl FnOnce(&Arc<Runner>) -> Result<T, String> + Send + 'static,
) -> Result<T, Response> {
    let Some(runner) = shared.get(id).and_then(|p| p.runner) else {
        let message = "swarmit only shows this factory: start it with `swarmit work`";
        return Err(refuse(StatusCode::CONFLICT, message));
    };
    aside(move || question(&runner)).await
}

fn answer<T: serde::Serialize>(result: Result<T, Response>) -> Response {
    result.map_or_else(|refusal| refusal, |value| Json(value).into_response())
}

/// How the work stands, and whether this browser may act; null when nothing works here.
async fn work_of(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    request: Request,
) -> Response {
    if shared.get(&id).is_none_or(|p| p.runner.is_none()) {
        return Json(serde_json::Value::Null).into_response();
    }
    let may_act = has_key(&shared, &request);
    let standing = ask(&shared, &id, |r| Ok(r.standing())).await;
    answer(standing.map(|standing| json!({ "may_act": may_act, "standing": standing })))
}

#[derive(Deserialize)]
struct SetWork {
    working: bool,
}

type Body<T> = Result<Json<T>, JsonRejection>;

fn body<T>(body: Body<T>) -> Result<T, Response> {
    body.map(|Json(value)| value)
        .map_err(|e| refuse(StatusCode::BAD_REQUEST, &e.body_text()))
}

async fn set_work(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    set: Body<SetWork>,
) -> Response {
    let set = match body(set) {
        Ok(set) => set,
        Err(refusal) => return refusal,
    };
    answer(
        ask(&shared, &id, move |r| {
            r.set_working(set.working);
            Ok(())
        })
        .await,
    )
}

async fn create(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    draft: Body<Draft>,
) -> Response {
    let draft = match body(draft) {
        Ok(draft) => draft,
        Err(refusal) => return refusal,
    };
    let made = ask(&shared, &id, move |r| {
        swarmit_runner::create(r.folder(), &draft)
    })
    .await;
    answer(made.map(|id| json!({ "id": id })))
}

async fn act(
    State(shared): State<Arc<Shared>>,
    Path((id, package)): Path<(String, String)>,
    act: Body<Act>,
) -> Response {
    let act = match body(act) {
        Ok(act) => act,
        Err(refusal) => return refusal,
    };
    answer(ask(&shared, &id, move |r| r.act(&package, act)).await)
}

async fn change(
    State(shared): State<Arc<Shared>>,
    Path((id, package)): Path<(String, String)>,
) -> Response {
    answer(ask(&shared, &id, move |r| r.change(&package)).await)
}

async fn runs(
    State(shared): State<Arc<Shared>>,
    Path((id, package)): Path<(String, String)>,
) -> Response {
    answer(ask(&shared, &id, move |r| Ok(r.runs(&package))).await)
}

#[derive(Deserialize)]
struct From {
    #[serde(default)]
    from: usize,
}

async fn lines(
    State(shared): State<Arc<Shared>>,
    Path((id, package, run)): Path<(String, String, String)>,
    Query(from): Query<From>,
) -> Response {
    let lines = move |r: &Arc<Runner>| {
        r.lines(&package, &run, from.from)
            .ok_or_else(|| "there is no such run".to_owned())
    };
    answer(ask(&shared, &id, lines).await)
}

async fn texts(State(shared): State<Arc<Shared>>, Path(id): Path<String>) -> Response {
    answer(ask(&shared, &id, |r| swarmit_runner::texts(r.folder())).await)
}

async fn settings(
    State(shared): State<Arc<Shared>>,
    Path(id): Path<String>,
    wanted: Body<Settings>,
) -> Response {
    let wanted = match body(wanted) {
        Ok(wanted) => wanted,
        Err(refusal) => return refusal,
    };
    answer(
        ask(&shared, &id, move |r| {
            swarmit_runner::change(r.folder(), &wanted)
        })
        .await,
    )
}

async fn list(State(shared): State<Arc<Shared>>) -> Response {
    answer(aside(move || Ok(shared.list())).await)
}

/// Runs something that reads files or runs git, off the threads that answer.
async fn aside<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, Response> {
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(message)) => Err(refuse(StatusCode::CONFLICT, &message)),
        Err(e) => Err(refuse(StatusCode::INTERNAL_SERVER_ERROR, &e.to_string())),
    }
}

/// What a person can start from, and whether this browser may.
async fn before_start(State(shared): State<Arc<Shared>>, request: Request) -> Response {
    let templates: Vec<_> = TEMPLATES
        .iter()
        .map(|t| json!({ "name": t.name, "about": t.about }))
        .collect();
    let (works, may_act) = (!shared.key.is_empty(), has_key(&shared, &request));
    Json(json!({ "works": works, "may_act": may_act, "templates": templates })).into_response()
}

async fn start(State(shared): State<Arc<Shared>>, new: Body<NewProject>) -> Response {
    let new = match body(new) {
        Ok(new) => new,
        Err(refusal) => return refusal,
    };
    let made = aside(move || shared.start(new)).await;
    answer(made.map(|id| json!({ "id": id })))
}

#[derive(Deserialize)]
struct Open {
    folder: String,
}

async fn open(State(shared): State<Arc<Shared>>, wanted: Body<Open>) -> Response {
    let wanted = match body(wanted) {
        Ok(wanted) => wanted,
        Err(refusal) => return refusal,
    };
    let opened = aside(move || shared.open(&projects::whole(&wanted.folder)?)).await;
    answer(opened.map(|id| json!({ "id": id })))
}

async fn close(State(shared): State<Arc<Shared>>, Path(id): Path<String>) -> Response {
    answer(aside(move || shared.close(&id)).await)
}

#[derive(Deserialize)]
struct Begins {
    #[serde(default)]
    path: String,
}

async fn folders(Query(begins): Query<Begins>) -> Response {
    answer(aside(move || Ok(projects::folders(&begins.path))).await)
}

#[derive(Deserialize)]
struct Edit {
    was: Draft,
    now: Draft,
}

async fn edit(
    State(shared): State<Arc<Shared>>,
    Path((id, package)): Path<(String, String)>,
    edit: Body<Edit>,
) -> Response {
    let edit = match body(edit) {
        Ok(edit) => edit,
        Err(refusal) => return refusal,
    };
    let edited =
        move |r: &Arc<Runner>| swarmit_runner::edit(r.folder(), &package, &edit.was, &edit.now);
    answer(ask(&shared, &id, edited).await)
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
    let Some(served) = shared.get(&id) else {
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
    use http_body_util::BodyExt;
    use std::fs;
    use std::time::Duration;
    use tower::ServiceExt;

    const TOML: &str = "[project]\nname = \"Test\"\n[process.p]\nsteps = [\"s\"]\n\
                        [step.s]\ndoes = \"human\"\ngives = \"ok\"\n";

    /// A folder named "test", for as long as this lives.
    struct Dir(tempfile::TempDir);

    impl Dir {
        fn path(&self) -> std::path::PathBuf {
            self.0.path().join("test")
        }
    }

    fn folder() -> Dir {
        let dir = Dir(tempfile::tempdir().unwrap());
        fs::create_dir(dir.path()).unwrap();
        fs::write(dir.path().join("factory.toml"), TOML).unwrap();
        dir
    }

    /// One folder, only shown.
    fn shown(folder: &std::path::Path) -> Arc<Projects> {
        let projects = Projects::new(String::new(), None);
        projects.open(folder).unwrap();
        Arc::new(projects)
    }

    async fn get_page(folder: &std::path::Path, host: &str, path: &str) -> (StatusCode, String) {
        let projects = shown(folder);
        let request = Request::builder()
            .uri(path)
            .header("host", host)
            .body(axum::body::Body::empty())
            .unwrap();
        let answer = router(projects).oneshot(request).await.unwrap();
        let status = answer.status();
        let body = answer.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8_lossy(&body).into_owned())
    }

    #[tokio::test]
    async fn a_factory_is_served_and_its_failures_say_why() {
        let dir = folder();
        let at = dir.path();
        let get = |path| get_page(&at, "localhost:4600", path);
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
        let router = router(Arc::new(Projects::new(String::new(), None)));
        let answer = router
            .oneshot(request.body(axum::body::Body::empty()).unwrap())
            .await
            .unwrap();
        let mut body = answer.into_body();
        let first = tokio::time::timeout(Duration::from_secs(5), body.frame());
        assert!(first.await.unwrap().is_some());
    }

    #[tokio::test]
    #[allow(clippy::too_many_lines)] // One story.
    async fn only_who_has_the_key_acts() {
        let dir = folder();
        fs::create_dir(dir.path().join("packages")).unwrap();
        fs::write(
            dir.path().join("packages/a.md"),
            "+++\ntitle = \"A\"\n+++\n",
        )
        .unwrap();
        for arguments in [
            vec!["init", "-q"],
            vec!["add", "-A"],
            vec![
                "-c",
                "user.name=A",
                "-c",
                "user.email=a@example.com",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "-qm",
                "x",
            ],
        ] {
            let git = std::process::Command::new("git")
                .arg("-C")
                .arg(dir.path())
                .args(arguments)
                .status();
            assert!(git.unwrap().success());
        }
        let projects = Projects::new("k3y".into(), None);
        projects.open(&dir.path()).unwrap();
        let router = router(Arc::new(projects));
        let send = async |method: &str, path: &str, cookie: &str, body: &str| {
            let request = Request::builder()
                .method(method)
                .uri(path)
                .header("host", "localhost:4600")
                .header("cookie", cookie)
                .header("content-type", "application/json")
                .body(axum::body::Body::from(body.to_owned()));
            let answer = router.clone().oneshot(request.unwrap()).await.unwrap();
            let set = answer
                .headers()
                .get(header::SET_COOKIE)
                .map(|c| c.to_str().unwrap().to_owned());
            let status = answer.status();
            let body = answer.into_body().collect().await.unwrap().to_bytes();
            (status, String::from_utf8_lossy(&body).into_owned(), set)
        };
        let path = "/api/factories/test/packages/a";
        let approve = "{\"do\":\"approve\"}";
        for cookie in ["", "swarmit-4600=", "swarmit-4600=other", "swarmit-1=k3y"] {
            assert_eq!(
                send("POST", path, cookie, approve).await.0,
                StatusCode::FORBIDDEN,
                "{cookie}"
            );
        }
        assert_eq!(
            send("GET", "/key/other", "", "").await.0,
            StatusCode::FORBIDDEN
        );
        let (status, _, set) = send("GET", "/key/k3y", "", "").await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        let set = set.unwrap();
        assert!(set.contains("HttpOnly; SameSite=Strict"));
        let cookie = set.split(';').next().unwrap();
        assert!(
            send("GET", "/api/factories/test/work", cookie, "")
                .await
                .1
                .contains("\"may_act\":true")
        );
        assert!(
            send("GET", "/api/factories/test/work", "", "")
                .await
                .1
                .contains("\"may_act\":false")
        );
        assert_eq!(
            send("POST", path, cookie, "{\"do\":\"dance\"}").await.0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(send("POST", path, cookie, approve).await.0, StatusCode::OK);
        assert_eq!(
            send("POST", path, cookie, approve).await.0,
            StatusCode::CONFLICT,
            "it is done"
        );
        let made = send(
            "POST",
            "/api/factories/test/packages",
            cookie,
            "{\"title\":\"B c\",\"body\":\"\",\"needs\":[],\"touches\":[]}",
        )
        .await;
        assert_eq!(made.1, "{\"id\":\"b-c\"}");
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
                get_page(&dir.path(), host, "/api/factories").await.0,
                expected,
                "{host}"
            );
        }
    }

    #[tokio::test]
    async fn a_change_to_any_file_is_told() {
        let dir = folder();
        let projects = shown(&dir.path());
        let mut changes = projects.changes.subscribe();
        tokio::spawn(watch::watch(projects));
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
    fn projects_are_started_remembered_and_closed() {
        let dir = tempfile::tempdir().unwrap();
        let at = |name: &str| dir.path().join(name);
        let open = || Projects::new("k3y".into(), Some(at("state/projects")));
        let new = |folder: &str, template: &str| NewProject {
            folder: at(folder).to_string_lossy().into_owned(),
            name: "The \"app\"".into(),
            template: template.into(),
            repository: None,
        };
        let projects = open();
        assert!(projects.start(new("x/app", "huge")).is_err());
        // Without an identity git refuses to commit, so these folders have one.
        for folder in ["x/app", "y/app"] {
            fs::create_dir_all(at(folder)).unwrap();
            for words in [
                &["init", "-q", "-b", "main"][..],
                &["config", "user.name", "Ada"],
                &["config", "user.email", "ada@example.com"],
                &["config", "commit.gpgsign", "false"],
            ] {
                let git = std::process::Command::new("git")
                    .arg("-C")
                    .arg(at(folder))
                    .args(words)
                    .status();
                assert!(git.unwrap().success());
            }
        }
        fs::write(at("x/app/mine.txt"), "").unwrap();
        assert_eq!(projects.start(new("x/app", "software")).unwrap(), "app");
        assert_eq!(projects.start(new("y/app", "quick")).unwrap(), "app-2");
        assert!(projects.start(new("x/app", "quick")).is_err(), "taken");
        let app = &projects.list()[0];
        assert_eq!((app.name.as_str(), app.packages.len()), ("The \"app\"", 1));
        let status = std::process::Command::new("git")
            .arg("-C")
            .arg(at("x/app"))
            .args(["status", "--short"])
            .output();
        let status = String::from_utf8(status.unwrap().stdout).unwrap();
        assert_eq!(status, "?? mine.txt\n", "only its own files are committed");

        projects.close("app").unwrap();
        assert!(at("x/app/factory.toml").exists());
        assert_eq!(open().remembered(), [at("y/app").canonicalize().unwrap()]);
        // Closed, another can work in it.
        assert_eq!(projects.open(&at("x/app")).unwrap(), "app");
        assert!(projects.open(&at("x")).is_err());
    }

    #[test]
    fn folders_are_found_from_how_their_path_begins() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["Code", "cairn", "other", ".hidden"] {
            fs::create_dir(dir.path().join(name)).unwrap();
        }
        fs::write(dir.path().join("cairn/factory.toml"), "").unwrap();
        let found = |begins: &str| -> Vec<(String, bool)> {
            projects::folders(&format!("{}/{begins}", dir.path().display()))
                .into_iter()
                .map(|f| (f.path.rsplit('/').next().unwrap().into(), f.factory))
                .collect()
        };
        assert_eq!(found("c"), [("Code".into(), false), ("cairn".into(), true)]);
        assert_eq!(found("").len(), 3);
        assert_eq!(found(".h").len(), 1);
        assert_eq!(projects::folders("not/whole"), []);
    }
}
