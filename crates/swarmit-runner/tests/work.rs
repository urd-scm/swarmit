//! Whole factories at work, in real repositories, with scripts in the place of agents.

#![allow(clippy::unwrap_used, clippy::panic)] // Helpers of tests, outside a test function.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use swarmit_core::{Factory, Outcome, Package, Status};
use swarmit_runner::{
    Act, Draft, Landing, Runner, Setting, Settings, TextChange, change, create, edit, land, signal,
    texts,
};
use tempfile::TempDir;

/// The agent is a script of the test: it finds in its task which step it does.
const BASE: &str = r#"
[project]
name = "Test"
[agent.script]
run = "sh $SWARMIT_ROOT/agent.sh"
[process.main]
steps = ["build", "check", "approve"]
[step.build]
does = "agent"
role = "role.md"
gives = "built"
[step.check]
does = "command"
run = "test -f made.txt"
gives = "checked"
[step.approve]
does = "human"
gives = "approved"
back = "build"
"#;

const GOOD: &str =
    "echo made > made.txt; echo 'Made it.'; echo 'COMMIT: Make it'; echo 'RESULT: passed'";

fn git(folder: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(arguments)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().into()
}

fn project(toml: &str, agent: &str, packages: &[(&str, &str)]) -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path();
    fs::write(at.join("factory.toml"), toml).unwrap();
    fs::write(at.join("role.md"), "ROLE").unwrap();
    fs::write(at.join("agent.sh"), agent).unwrap();
    fs::create_dir(at.join("packages")).unwrap();
    for (name, head) in packages {
        fs::write(
            at.join(format!("packages/{name}.md")),
            format!("+++\ntitle = \"{name}\"\n{head}\n+++\nPLAN\n"),
        )
        .unwrap();
    }
    git(at, &["init", "-q", "-b", "main"]);
    git(at, &["config", "user.name", "Ada"]);
    git(at, &["config", "user.email", "ada@example.com"]);
    git(at, &["config", "commit.gpgsign", "false"]);
    git(at, &["add", "-A"]);
    git(at, &["commit", "-q", "-m", "Start"]);
    dir
}

fn open(dir: &TempDir) -> Arc<Runner> {
    let runner = Runner::open(dir.path(), Box::new(|| {})).unwrap();
    runner.set_working(true);
    runner
}

fn get(dir: &TempDir, id: &str) -> Package {
    let factory = Factory::load(dir.path(), None).unwrap();
    assert_eq!(factory.problems, []);
    factory.packages.into_iter().find(|p| p.id == id).unwrap()
}

fn until(dir: &TempDir, id: &str, status: Status) -> Package {
    let start = Instant::now();
    loop {
        let package = get(dir, id);
        if package.status == status {
            return package;
        }
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "still {:?}: {:#?}",
            package.status,
            package.log
        );
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn results(package: &Package) -> Vec<(&str, Outcome)> {
    package
        .log
        .iter()
        .map(|e| (e.step.as_str(), e.result))
        .filter(|(_, r)| *r != Outcome::Started)
        .collect()
}

#[test]
fn a_package_goes_from_its_plan_to_a_person() {
    let agent = format!("cat > $SWARMIT_ROOT/task.txt; {GOOD}");
    let dir = project(BASE, &agent, &[("one", ""), ("two", "needs = [\"one\"]")]);
    let runner = open(&dir);
    let one = until(&dir, "one", Status::Waiting);
    assert_eq!(
        results(&one),
        [("build", Outcome::Passed), ("check", Outcome::Passed)]
    );
    assert_eq!(one.log[1].note.as_deref(), Some("Made it."));

    let task = fs::read_to_string(dir.path().join("task.txt")).unwrap();
    assert!(
        task.contains("ROLE") && task.contains("PLAN") && task.contains("RESULT: passed"),
        "{task}"
    );
    assert!(
        !dir.path().join("made.txt").exists(),
        "the person's own files don't move"
    );
    let change = runner.change("one").unwrap();
    assert_eq!(change.files[0].path, "made.txt");
    assert!(change.patch.contains("+made"));
    assert_eq!(
        git(dir.path(), &["log", "-1", "--format=%s", "swarmit/one"]),
        "Make it"
    );
    let runs = runner.runs("one");
    assert_eq!(
        runs.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        ["0001-build", "0002-check"]
    );
    assert!(
        runner
            .lines("one", "0001-build", 0)
            .unwrap()
            .iter()
            .any(|l| l.text == "Made it.")
    );
    assert!(runner.lines("one", "../../../factory", 0).is_none());

    // The process changes under it, and it goes on with the one it began.
    let log = fs::read_to_string(dir.path().join("packages/one.jsonl")).unwrap();
    assert_eq!(
        log.matches("\"steps\":[\"build\",\"check\",\"approve\"]")
            .count(),
        1
    );
    let shorter = BASE.replace("\"build\", \"check\", ", "\"build\", ");
    fs::write(dir.path().join("factory.toml"), shorter).unwrap();
    assert!(!Factory::load(dir.path(), None).unwrap().is_broken());
    assert_eq!(
        Factory::load(dir.path(), None).unwrap().packages[0].status,
        Status::Waiting
    );
    fs::write(dir.path().join("factory.toml"), BASE).unwrap();

    // Sent back, the agent is told why.
    assert!(runner.act("one", Act::Back { note: " ".into() }).is_err());
    runner
        .act(
            "one",
            Act::Back {
                note: "Make it BLUE".into(),
            },
        )
        .unwrap();
    until(&dir, "one", Status::Waiting);
    assert!(
        fs::read_to_string(dir.path().join("task.txt"))
            .unwrap()
            .contains("Make it BLUE")
    );
    assert_eq!(get(&dir, "two").status, Status::Blocked);
    assert!(runner.act("two", Act::Approve { note: None }).is_err());
    runner.act("one", Act::Approve { note: None }).unwrap();
    assert_eq!(
        until(&dir, "one", Status::Done)
            .log
            .last()
            .unwrap()
            .by
            .as_deref(),
        Some("Ada")
    );
    until(&dir, "two", Status::Waiting);
    assert!(
        !dir.path().join(".swarmit/work/one").exists(),
        "its copy is taken away"
    );
    assert_eq!(
        git(dir.path(), &["branch", "--list", "swarmit/one"]).trim(),
        "swarmit/one",
        "what did not land stays"
    );
}

#[test]
fn what_an_agent_may_not_change_is_thrown_away() {
    let agent = format!("echo no > other.txt; {GOOD}");
    let dir = project(BASE, &agent, &[("one", "touches = [\"made.txt\"]")]);
    let runner = open(&dir);
    let one = until(&dir, "one", Status::Stuck);
    assert!(
        one.log
            .last()
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .contains("other.txt")
    );
    assert_eq!(
        results(&one).len(),
        3,
        "and after three times a person is asked"
    );
    assert_eq!(runner.change("one").unwrap().files, []);
    assert!(
        one.explain.iter().any(|l| l.contains("3 times in a row")),
        "{:?}",
        one.explain
    );
}

#[test]
fn a_reader_changes_nothing() {
    let toml = BASE
        .replace("gives = \"built\"", "gives = \"built\"\nchanges = false")
        .replace("test -f made.txt", "test ! -f made.txt");
    let dir = project(&toml, GOOD, &[("one", "")]);
    let runner = open(&dir);
    until(&dir, "one", Status::Waiting);
    assert_eq!(runner.change("one").unwrap().files, []);
}

#[test]
fn an_agent_that_cannot_work_stops_the_factory() {
    let dir = project(
        BASE,
        "echo 'No quota left' >&2; exit 1",
        &[("one", ""), ("two", "")],
    );
    let toml = BASE.replace("[agent.script]", "[limits]\nworkers = 1\n[agent.script]");
    fs::write(dir.path().join("factory.toml"), toml).unwrap();
    let runner = open(&dir);
    until(&dir, "one", Status::Stuck);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(get(&dir, "two").log, [], "the next would only fail too");
    let standing = runner.standing();
    assert!(!standing.working && standing.message.unwrap().contains("script can't work"));
}

const SELL: &str = r#"
[target.shop]
secrets = ["SHOP_KEY_FOR_TEST"]
[default]
"*" = "main"
[process.sell]
steps = ["ok", "sell", "tell"]
[step.ok]
does = "human"
gives = "ok"
[step.sell]
does = "command"
gives = "sold"
effect = "permanent"
target = "shop"
run = "echo x >> $SWARMIT_ROOT/sold.txt; test -f $SWARMIT_ROOT/open"
[step.tell]
does = "command"
gives = "told"
effect = "reversible"
back = "tell"
target = "shop"
run = "echo told >> $SWARMIT_ROOT/told.txt; exit 1"
rollback = "echo undone >> $SWARMIT_ROOT/told.txt"
"#;

#[test]
fn what_cannot_be_undone_is_done_once() {
    let toml = format!("{BASE}{SELL}");
    let dir = project(&toml, GOOD, &[("one", "process = \"sell\"")]);
    let runner = open(&dir);
    std::thread::sleep(Duration::from_millis(700));
    assert!(!dir.path().join("sold.txt").exists(), "nobody approved it");
    runner.act("one", Act::Approve { note: None }).unwrap();
    until(&dir, "one", Status::Stuck);
    std::thread::sleep(Duration::from_millis(1200));
    let sold = || fs::read_to_string(dir.path().join("sold.txt")).unwrap();
    assert_eq!(sold(), "x\n", "it failed, and is not tried again");
    runner.act("one", Act::Happened).unwrap();
    // The next one fails and can be undone: it is, each time.
    until(&dir, "one", Status::Stuck);
    let told = fs::read_to_string(dir.path().join("told.txt")).unwrap();
    assert_eq!(told, "told\nundone\n".repeat(3));
    assert_eq!(sold(), "x\n");
    // Sent back from where it is stuck, it goes on from the step the process says.
    runner
        .act(
            "one",
            Act::Back {
                note: "say it better".into(),
            },
        )
        .unwrap();
    until(&dir, "one", Status::Stuck);
    assert_eq!(results(&get(&dir, "one")).len(), 3 + 3 + 1 + 3);
}

#[test]
fn a_swarmit_that_died_is_followed_by_one_that_asks() {
    let toml = format!("{BASE}{SELL}");
    let dir = project(&toml, GOOD, &[("one", "process = \"sell\""), ("two", "")]);
    // The files as a sudden end leaves them: a mark, and a step with no end.
    fs::create_dir_all(dir.path().join(".swarmit/running")).unwrap();
    for (id, log) in [
        (
            "one",
            "{\"at\":\"2026-01-01T00:00:00Z\",\"step\":\"ok\",\"result\":\"passed\"}\n{\"at\":\"2026-01-01T00:00:01Z\",\"step\":\"sell\",\"result\":\"started\"}\n",
        ),
        (
            "two",
            "{\"at\":\"2026-01-01T00:00:00Z\",\"step\":\"build\",\"result\":\"started\"}\n",
        ),
    ] {
        fs::write(dir.path().join(format!("packages/{id}.jsonl")), log).unwrap();
        fs::write(dir.path().join(format!(".swarmit/running/{id}")), "").unwrap();
    }
    let _runner = open(&dir);
    assert_eq!(
        get(&dir, "one").status,
        Status::Stuck,
        "it may have been sold"
    );
    until(&dir, "two", Status::Waiting);
    assert!(!dir.path().join("sold.txt").exists());
}

#[test]
fn closing_ends_what_runs_and_opening_goes_on() {
    let agent = "if [ -f $SWARMIT_ROOT/open ]; then echo m > made.txt; echo 'RESULT: passed'; else sleep 30 & wait; fi";
    let dir = project(BASE, agent, &[("one", "")]);
    let runner = open(&dir);
    until(&dir, "one", Status::Running);
    assert!(
        Runner::open(dir.path(), Box::new(|| {})).is_err(),
        "one at a time"
    );
    std::thread::sleep(Duration::from_millis(300));
    let start = Instant::now();
    runner.close();
    assert!(start.elapsed() < Duration::from_secs(10));
    assert_eq!(get(&dir, "one").status, Status::Ready);
    drop(runner);
    std::thread::sleep(Duration::from_millis(700));
    fs::write(dir.path().join("open"), "").unwrap();
    let _runner = open(&dir);
    until(&dir, "one", Status::Waiting);
}

#[test]
fn a_person_can_stop_and_pause() {
    let dir = project(
        BASE,
        "sleep 30",
        &[("one", ""), ("two", "paused = \"not now\"")],
    );
    let runner = open(&dir);
    until(&dir, "one", Status::Running);
    std::thread::sleep(Duration::from_millis(200));
    runner.act("one", Act::Stop).unwrap();
    until(&dir, "one", Status::Stuck);
    runner
        .act(
            "one",
            Act::Pause {
                note: Some("later".into()),
            },
        )
        .unwrap();
    assert_eq!(get(&dir, "one").status, Status::Paused);
    runner.act("one", Act::Resume).unwrap();
    assert_eq!(get(&dir, "one").status, Status::Stuck);
    // Paused by its own file, which then loses that line.
    runner.act("two", Act::Resume).unwrap();
    assert_ne!(get(&dir, "two").status, Status::Paused);
    assert!(runner.act("two", Act::Resume).is_err());
}

#[test]
fn secrets_go_only_where_they_are_used() {
    // The variable is one every test process has: nothing sets the environment here.
    let toml = format!("{BASE}{SELL}")
        .replace("SHOP_KEY_FOR_TEST", "CARGO_PKG_NAME")
        .replace("test -f made.txt", "test -z $CARGO_PKG_NAME")
        .replace("test -f $SWARMIT_ROOT/open", "test -n $CARGO_PKG_NAME");
    let agent = format!("test -z \"$CARGO_PKG_NAME\" || exit 1; {GOOD}");
    let dir = project(&toml, &agent, &[("one", ""), ("two", "process = \"sell\"")]);
    let runner = open(&dir);
    until(&dir, "one", Status::Waiting);
    runner.act("two", Act::Approve { note: None }).unwrap();
    until(&dir, "two", Status::Stuck);
    assert!(results(&get(&dir, "two")).contains(&("sell", Outcome::Passed)));
}

/// A project whose package `one` has changed `made.txt` on its branch.
fn ready_to_land() -> (TempDir, Arc<Runner>) {
    let dir = project(BASE, GOOD, &[("one", "")]);
    let runner = open(&dir);
    until(&dir, "one", Status::Waiting);
    (dir, runner)
}

fn commit(dir: &TempDir, file: &str, text: &str) {
    fs::write(dir.path().join(file), text).unwrap();
    git(dir.path(), &["add", file]);
    git(dir.path(), &["commit", "-q", "-m", file]);
}

#[test]
fn landing_makes_one_commit_and_moves_the_files() {
    let (dir, runner) = ready_to_land();
    commit(&dir, "other.txt", "other");
    let land = |check| land(dir.path(), dir.path(), None, "one", "One", check).unwrap();
    assert!(
        matches!(land(Some("false")), Landing::Refused(_)),
        "the two together don't pass"
    );
    assert!(!dir.path().join("made.txt").exists());

    // Something of the person's is in the way, and is not overwritten.
    fs::write(dir.path().join("made.txt"), "mine").unwrap();
    assert!(matches!(land(None), Landing::Blocked(_)));
    assert_eq!(
        fs::read_to_string(dir.path().join("made.txt")).unwrap(),
        "mine"
    );
    fs::remove_file(dir.path().join("made.txt")).unwrap();

    assert!(matches!(
        land(Some("test -f other.txt && test -f made.txt")),
        Landing::Landed(_)
    ));
    assert_eq!(
        fs::read_to_string(dir.path().join("made.txt")).unwrap(),
        "made\n"
    );
    assert_eq!(
        git(dir.path(), &["log", "-2", "--format=%s %p"])
            .lines()
            .next()
            .unwrap()
            .split(' ')
            .count(),
        3,
        "one parent"
    );
    assert_eq!(land(None), Landing::Nothing);
    runner.act("one", Act::Approve { note: None }).unwrap();
    until(&dir, "one", Status::Done);
    assert_eq!(
        git(dir.path(), &["branch", "--list", "swarmit/one"]),
        "",
        "landed, its branch goes"
    );
    assert_eq!(
        runner.change("one").unwrap().files[0].path,
        "made.txt",
        "and its change can still be read"
    );
}

#[test]
fn a_conflict_goes_back_to_the_agent_with_its_marks() {
    let (dir, runner) = ready_to_land();
    commit(&dir, "made.txt", "theirs");
    match land(dir.path(), dir.path(), None, "one", "One", None).unwrap() {
        Landing::Refused(why) => assert!(why.contains("made.txt"), "{why}"),
        other => panic!("{other:?}"),
    }
    // An agent that leaves the marks is refused; one that settles them goes on.
    fs::write(dir.path().join("agent.sh"), "echo 'RESULT: passed'").unwrap();
    runner
        .act(
            "one",
            Act::Back {
                note: "conflict".into(),
            },
        )
        .unwrap();
    let one = until(&dir, "one", Status::Stuck);
    assert!(
        one.log
            .last()
            .unwrap()
            .note
            .as_ref()
            .unwrap()
            .contains("left conflicts in made.txt")
    );
    fs::write(
        dir.path().join("agent.sh"),
        "cat > $SWARMIT_ROOT/task.txt; echo both > made.txt; echo 'RESULT: passed'",
    )
    .unwrap();
    runner.act("one", Act::Retry { note: None }).unwrap();
    until(&dir, "one", Status::Waiting);
    assert!(
        fs::read_to_string(dir.path().join("task.txt"))
            .unwrap()
            .contains("conflicts, marked by git")
    );
    assert!(matches!(
        land(dir.path(), dir.path(), None, "one", "One", None).unwrap(),
        Landing::Landed(_)
    ));
    assert_eq!(
        fs::read_to_string(dir.path().join("made.txt")).unwrap(),
        "both\n"
    );
}

#[test]
fn a_package_is_written_and_a_signal_only_proposes() {
    let toml = format!("{BASE}\n[signal.alert]\nopens = \"main\"\n");
    let dir = project(&toml, GOOD, &[]);
    let draft = Draft {
        title: "Say \"hello\" é!".into(),
        body: "Now.".into(),
        touches: vec!["a/**".into()],
        ..Draft::default()
    };
    assert_eq!(create(dir.path(), &draft).unwrap(), "say-hello-é");
    assert_eq!(create(dir.path(), &draft).unwrap(), "say-hello-é-2");
    let made = get(&dir, "say-hello-é");
    assert_eq!(
        (made.title.as_str(), made.body.as_str()),
        ("Say \"hello\" é!", "Now.")
    );
    for wrong in [
        Draft {
            title: "../..".into(),
            ..Draft::default()
        },
        Draft {
            title: "x".into(),
            needs: vec!["none".into()],
            ..Draft::default()
        },
        Draft {
            title: "x".into(),
            process: Some("none".into()),
            ..Draft::default()
        },
    ] {
        assert!(create(dir.path(), &wrong).is_err(), "{wrong:?}");
    }
    let id = signal(dir.path(), "alert", "It is down", "since noon").unwrap();
    assert_eq!(get(&dir, &id).status, Status::Paused);
    let runner = open(&dir);
    std::thread::sleep(Duration::from_millis(700));
    assert_eq!(
        get(&dir, &id).status,
        Status::Paused,
        "the world puts no agent to work"
    );
    runner.act(&id, Act::Resume).unwrap();
    until(&dir, &id, Status::Waiting);
    assert!(signal(dir.path(), "none", "x", "").is_err());
}

#[test]
fn plans_can_be_kept_apart_from_the_code() {
    let code = project(BASE, "", &[]);
    let toml = format!(
        "{}\n[process.idea]\nplans = true\nsteps = [\"build\", \"approve\"]\n[default]\n\"*\" = \"main\"\n",
        BASE.replace(
            "name = \"Test\"",
            &format!(
                "name = \"Test\"\nbase = \"main\"\nsetup = \"touch prepared\"\nrepository = {:?}",
                code.path()
            )
        )
    );
    let dir = project(&toml, GOOD, &[("one", ""), ("split", "process = \"idea\"")]);
    git(dir.path(), &["branch", "-m", "plans"]);
    let runner = open(&dir);
    until(&dir, "one", Status::Waiting);
    until(&dir, "split", Status::Waiting);
    let branch = ["rev-parse", "--verify", "-q", "swarmit/one"];
    assert_ne!(git(code.path(), &branch), "");
    assert_eq!(git(dir.path(), &["branch", "--list", "swarmit/one"]), "");
    let split = git(dir.path(), &["rev-parse", "--verify", "swarmit/split"]);
    assert_ne!(split, "");
    assert_eq!(git(code.path(), &["branch", "--list", "swarmit/split"]), "");
    assert!(dir.path().join(".swarmit/work/one.prepared").exists());
    assert!(!dir.path().join(".swarmit/work/split.prepared").exists());
    assert_eq!(runner.change("split").unwrap().files[0].path, "made.txt");

    let landed = land(dir.path(), code.path(), Some("main"), "one", "One", None).unwrap();
    assert!(matches!(landed, Landing::Landed(_)));
    assert!(code.path().join("made.txt").exists());
    assert_eq!(git(code.path(), &["status", "--short"]), "");
}

#[test]
fn a_person_changes_a_plan_and_the_rest_of_its_file_stays() {
    let head = "paused = \"think first\" # why\nneeds = []\ntouches = [\"a/**\"] # mine";
    let dir = project(BASE, GOOD, &[("one", head), ("two", "")]);
    let path = dir.path().join("packages/one.md");
    let was = || {
        let p = get(&dir, "one");
        Draft {
            title: p.title,
            body: p.body,
            needs: p.needs,
            touches: p.touches,
            process: None,
        }
    };
    let now = Draft {
        title: "A \"new\" name".into(),
        body: "Another plan.\n+++\nstill the plan".into(),
        needs: vec!["two".into()],
        ..was()
    };
    edit(dir.path(), "one", &was(), &now).unwrap();
    let file = fs::read_to_string(&path).unwrap();
    assert!(file.contains("touches = [\"a/**\"] # mine"), "{file}");
    let one = get(&dir, "one");
    assert_eq!(
        (one.title.as_str(), one.body.trim()),
        (now.title.as_str(), now.body.as_str())
    );
    assert_eq!(one.needs, ["two"]);

    let seen = Draft {
        title: "Old".into(),
        ..was()
    };
    assert!(
        edit(dir.path(), "one", &seen, &now).is_err(),
        "it changed since"
    );
    let itself = Draft {
        needs: vec!["one".into()],
        ..was()
    };
    assert!(edit(dir.path(), "one", &was(), &itself).is_err());
    assert_eq!(fs::read_to_string(&path).unwrap(), file);

    let runner = Runner::open(dir.path(), Box::new(|| {})).unwrap();
    assert_eq!(get(&dir, "one").status, Status::Paused);
    runner.act("one", Act::Resume).unwrap();
    assert_eq!(get(&dir, "one").status, Status::Blocked);
    assert_eq!(get(&dir, "one").body.trim(), now.body);
}

#[test]
fn a_person_changes_the_processes_and_nothing_can_break_them() {
    let toml = format!(
        "# Ours.\n{}",
        BASE.replace("name = \"Test\"", "name = \"Test\" # why")
    );
    let dir = project(&toml, GOOD, &[]);
    let path = dir.path().join("factory.toml");
    let set = |path: &[&str], value: serde_json::Value| Setting {
        path: path.iter().map(|p| (*p).into()).collect(),
        value,
    };
    let text = |path: &str, was: &str, now: &str| TextChange {
        path: path.into(),
        was: was.into(),
        now: now.into(),
    };
    let make =
        |set: Vec<Setting>, texts: Vec<TextChange>| change(dir.path(), &Settings { set, texts });

    // A new step with its role, put in the process at once.
    make(
        vec![
            set(&["project", "name"], "New".into()),
            set(&["step", "review", "does"], "agent".into()),
            set(&["step", "review", "role"], "roles/review.md".into()),
            set(&["step", "review", "gives"], vec!["reviewed"].into()),
            set(&["step", "review", "minutes"], 5.into()),
            set(&["step", "check", "back"], serde_json::Value::Null),
            set(
                &["process", "main", "steps"],
                vec!["build", "check", "review", "approve"].into(),
            ),
        ],
        vec![text("roles/review.md", "", "Look well.")],
    )
    .unwrap();
    let now = fs::read_to_string(&path).unwrap();
    assert!(
        now.starts_with("# Ours.") && now.contains("name = \"New\" # why"),
        "{now}"
    );
    assert!(
        now.contains("\n[step.review]\n") && !now.contains("[step]"),
        "{now}"
    );
    let factory = Factory::load(dir.path(), None).unwrap();
    assert_eq!(factory.problems, []);
    assert_eq!(factory.processes[0].steps[2].minutes, 5);
    let found: Vec<_> = texts(dir.path())
        .unwrap()
        .into_iter()
        .map(|t| t.path)
        .collect();
    assert_eq!(found, ["factory.toml", "role.md", "roles/review.md"]);

    // Refused whole: the role that came with it is not left behind.
    let refused = [
        make(
            vec![
                set(&["step", "x", "does"], "agent".into()),
                set(&["step", "x", "role"], "roles/x.md".into()),
            ],
            vec![text("roles/x.md", "", "X")],
        ),
        make(
            vec![set(&["process", "main"], serde_json::Value::Null)],
            vec![],
        ),
        make(vec![], vec![text("factory.toml", &now, "[project")]),
        make(vec![], vec![text("factory.toml", "older", &now)]),
        make(vec![], vec![text("../out.md", "", "x")]),
        make(vec![], vec![text(".git/x.md", "", "x")]),
        make(vec![], vec![text("agent.sh", GOOD, "x")]),
    ];
    for (index, one) in refused.iter().enumerate() {
        assert!(one.is_err(), "{index}");
    }
    assert!(refused[0].as_ref().unwrap_err().contains("ends on nothing"));
    assert_eq!(fs::read_to_string(&path).unwrap(), now);
    assert!(!dir.path().join("roles/x.md").exists());
}
