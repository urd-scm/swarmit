//! Factories written to a folder and read back.

#![allow(clippy::unwrap_used)] // Helpers of tests, outside a test function.

use std::fs;
use swarmit_core::{Factory, LoadError, Package, Severity, Status, templates::TEMPLATES};
use tempfile::TempDir;

const BASE: &str = r#"
[project]
name = "Test"
[process.short]
steps = ["build", "check", "approve"]
[step.build]
does = "agent"
role = "role.md"
gives = "built"
[step.check]
does = "command"
run = "true"
gives = "checked"
[step.approve]
does = "human"
gives = "approved"
back = "build"
"#;

fn load(toml: &str, packages: &[(&str, &str)]) -> (TempDir, Factory) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("factory.toml"), toml).unwrap();
    fs::write(dir.path().join("role.md"), "Do it.").unwrap();
    fs::create_dir(dir.path().join("packages")).unwrap();
    for (name, head) in packages {
        let text = format!("+++\ntitle = \"{name}\"\n{head}\n+++\n\nThe plan.\n");
        fs::write(dir.path().join(format!("packages/{name}.md")), text).unwrap();
    }
    let factory = Factory::load(dir.path(), None).unwrap();
    (dir, factory)
}

fn clean(packages: &[(&str, &str)]) -> Factory {
    let (_dir, factory) = load(BASE, packages);
    assert_eq!(factory.problems, []);
    factory
}

fn get<'a>(factory: &'a Factory, id: &str) -> &'a Package {
    factory.packages.iter().find(|p| p.id == id).unwrap()
}

fn log(entries: &[(&str, &str)]) -> String {
    let mut day = 0;
    let entries: Vec<String> = entries
        .iter()
        .map(|(step, result)| {
            day += 1;
            format!("{{ at = 2026-01-0{day}, step = \"{step}\", result = \"{result}\" }}")
        })
        .collect();
    format!("log = [{}]", entries.join(","))
}

/// The messages of a factory whose text has `from` replaced by `to`.
fn refused(from: &str, to: &str) -> String {
    assert!(BASE.contains(from), "{from}");
    let (_dir, factory) = load(&BASE.replace(from, to), &[]);
    assert!(factory.is_broken(), "{to} was accepted");
    let lines: Vec<String> = factory
        .problems
        .iter()
        .map(|p| format!("{}: {}", p.about, p.message))
        .collect();
    lines.join(
        "
",
    )
}

#[test]
fn a_log_moves_a_package_through_its_process() {
    for (entries, step, status) in [
        (&[][..], 0, Status::Ready),
        (&[("build", "started")], 0, Status::Running),
        (
            &[("build", "started"), ("build", "passed")],
            1,
            Status::Ready,
        ),
        (
            &[("build", "passed"), ("check", "passed")],
            2,
            Status::Waiting,
        ),
        (
            &[
                ("build", "passed"),
                ("check", "passed"),
                ("approve", "passed"),
            ],
            3,
            Status::Done,
        ),
        // An approval refused goes back where the step says; a check, one step back.
        (
            &[
                ("build", "passed"),
                ("check", "passed"),
                ("approve", "failed"),
            ],
            0,
            Status::Ready,
        ),
        (
            &[("build", "passed"), ("check", "failed")],
            0,
            Status::Ready,
        ),
        (
            &[("build", "failed"), ("build", "started")],
            0,
            Status::Running,
        ),
    ] {
        let factory = clean(&[("a", &log(entries))]);
        let package = get(&factory, "a");
        assert_eq!(
            (package.step, package.status),
            (step, status),
            "{entries:?}"
        );
    }
}

#[test]
fn a_moment_shows_the_factory_as_it_was() {
    let entries = [
        ("build", "started"),
        ("build", "passed"),
        ("check", "passed"),
    ];
    let (dir, now) = load(BASE, &[("a", &log(&entries)), ("old", "done = 2026-01-02")]);
    assert_eq!(now.moments.len(), 3, "a shared moment is one");
    let at = |moment| {
        let then = Factory::load(dir.path(), Some(moment)).unwrap();
        assert_eq!(
            then.moments, now.moments,
            "the moments don't depend on the one shown"
        );
        (get(&then, "a").status, get(&then, "old").status)
    };
    assert_eq!(at("2025-12-31T00:00:00Z"), (Status::Ready, Status::Ready));
    assert_eq!(at("2026-01-01T00:00:00Z"), (Status::Running, Status::Ready));
    assert_eq!(at("2026-01-02T00:00:00Z"), (Status::Ready, Status::Done));
    assert_eq!(at("2026-01-09T00:00:00Z"), (Status::Waiting, Status::Done));
    assert!(matches!(
        Factory::load(dir.path(), Some("noon")),
        Err(LoadError::Moment(_))
    ));
}

#[test]
fn a_log_that_skips_a_step_is_refused() {
    let (_dir, factory) = load(BASE, &[("a", &log(&[("approve", "passed")]))]);
    assert!(
        factory.problems[0].message.contains("it was at \"build\""),
        "{:?}",
        factory.problems
    );
    let back = "log = [{ at = 2026-01-02, step = \"build\", result = \"started\" }, \
                { at = 2026-01-01, step = \"build\", result = \"passed\" }]";
    let (_dir, factory) = load(BASE, &[("a", back)]);
    assert!(
        factory.problems[0].message.contains("back in time"),
        "{:?}",
        factory.problems
    );
}

#[test]
fn what_keeps_a_package_from_starting() {
    let running = log(&[("build", "started")]) + "\ntouches = [\"src/**\"]";
    let factory = clean(&[
        ("running", &running),
        ("needs-it", "needs = [\"running\"]"),
        ("same-files", "touches = [\"src/main.rs\"]"),
        ("apart", "touches = [\"docs/**\"]"),
        ("stopped", "paused = \"too early\""),
        (
            "ahead",
            &format!(
                "needs = [\"running\"]\ntouches = [\"lib/**\"]\n{}",
                log(&[("build", "passed")])
            ),
        ),
        ("beside-ahead", "touches = [\"lib/**\"]"),
    ]);
    let status = |id| {
        (
            get(&factory, id).status,
            get(&factory, id).blockers.join(","),
        )
    };
    assert_eq!(status("needs-it"), (Status::Blocked, "running".into()));
    assert_eq!(status("same-files"), (Status::Held, "running".into()));
    assert_eq!(status("apart"), (Status::Ready, String::new()));
    assert_eq!(
        status("ahead"),
        (Status::Blocked, "running".into()),
        "begun, and still waits"
    );
    assert_eq!(
        status("beside-ahead"),
        (Status::Ready, String::new()),
        "it keeps no path"
    );
    assert_eq!(status("stopped"), (Status::Paused, String::new()));
    let words = get(&factory, "same-files").explain.join(" ");
    assert!(words.contains("same files as running"), "{words}");
    assert!(
        get(&factory, "stopped")
            .explain
            .join(" ")
            .contains("too early")
    );
}

#[test]
fn nothing_new_starts_when_too_much_waits_for_a_person() {
    let toml = format!("{BASE}\n[limits]\nwaiting = 1");
    let waiting = log(&[("build", "passed"), ("check", "passed")]);
    let (_dir, factory) = load(&toml, &[("a", &waiting), ("b", "")]);
    assert_eq!(get(&factory, "b").status, Status::Held);
    assert!(
        get(&factory, "b")
            .explain
            .join(" ")
            .contains("enough waits for a person")
    );
    // One already begun goes on.
    let (_dir, factory) = load(
        &toml,
        &[("a", &waiting), ("b", &log(&[("build", "passed")]))],
    );
    assert_eq!(get(&factory, "b").status, Status::Ready);
}

#[test]
fn the_longest_chain_counts_the_steps_left() {
    let nearly = log(&[("build", "passed"), ("check", "passed")]);
    let factory = clean(&[
        ("a", "done = 2026-01-01"),
        ("b", &format!("needs = [\"a\"]\n{nearly}")),
        ("c", "needs = [\"a\"]"),
        ("d", "needs = [\"b\", \"c\"]"),
        ("e", ""),
    ]);
    let on: Vec<_> = factory
        .packages
        .iter()
        .filter(|p| p.longest)
        .map(|p| &*p.id)
        .collect();
    assert_eq!(on, ["c", "d"]);
}

#[test]
fn needs_that_lead_nowhere_are_refused() {
    let (_dir, factory) = load(
        BASE,
        &[
            ("a", "needs = [\"b\"]"),
            ("b", "needs = [\"a\"]"),
            ("c", "needs = [\"z\", \"a\"]"),
        ],
    );
    let text: String = factory
        .problems
        .iter()
        .map(|p| p.message.clone() + "\n")
        .collect();
    assert!(text.contains("a needs b needs a"), "{text}");
    assert!(text.contains("needs \"z\""), "{text}");
    assert_eq!(
        factory.packages.len(),
        3,
        "what could be read is still shown"
    );
}

#[test]
fn the_most_precise_rule_chooses_the_process() {
    let toml = format!(
        "{BASE}\n[process.long]\nsteps = [\"build\", \"approve\"]\n\
         [default]\n\"*\" = \"short\"\n\"src/core/**\" = \"long\""
    );
    let (_dir, factory) = load(
        &toml,
        &[
            ("core", "touches = [\"docs/a.md\", \"src/core/x.rs\"]"),
            (
                "named",
                "touches = [\"src/core/x.rs\"]\nprocess = \"short\"",
            ),
            ("docs", "touches = [\"docs/**\"]"),
            ("bare", ""),
            ("lost", "process = \"none\""),
        ],
    );
    let process = |id| &*get(&factory, id).process;
    assert_eq!(
        [
            process("core"),
            process("named"),
            process("docs"),
            process("bare")
        ],
        ["long", "short", "short", "short"]
    );
    assert_eq!(
        get(&factory, "core").process_reason,
        "it touches src/core/**"
    );
    assert_eq!(factory.problems.len(), 1);
    assert_eq!(factory.problems[0].about, "package lost");
}

#[test]
fn a_process_nobody_could_follow_is_refused() {
    for (from, to, words) in [
        ("gives = \"built\"\n", "", "step build: ends on nothing"),
        ("run = \"true\"\n", "", "no `run`"),
        ("role = \"role.md\"\n", "", "no `role`"),
        ("role.md", "gone.md", "a file that does not exist"),
        ("\"check\", ", "\"chekc\", ", "no [step.chekc]"),
        ("\"check\", ", "\"check\", \"check\", ", "twice"),
        ("back = \"build\"", "back = \"later\"", "not before it"),
        (
            "gives = \"checked\"",
            "gives = \"checked\"\nneeds = \"approved\"",
            "needs approved",
        ),
        (
            "[project]",
            "[signal.x]\nopens = \"y\"\nfrom = \"z\"\n[project]",
            "no [target.z]",
        ),
        (
            "[project]",
            "[default]\n\"*\" = \"y\"\n[project]",
            "\"y\", which does not exist",
        ),
    ] {
        let messages = refused(from, to);
        assert!(messages.contains(words), "{to}: {messages}");
    }
}

#[test]
fn nothing_acts_on_the_world_without_a_word() {
    let targets = "[target.shop]\n[project]";
    let base = BASE.replace("[project]", targets);
    let with = |effect: &str| {
        let check = format!("run = \"true\"\ntarget = \"shop\"\neffect = {effect}");
        let (_dir, factory) = load(&base.replace("run = \"true\"", &check), &[]);
        factory
            .problems
            .iter()
            .map(|p| p.message.clone())
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(with("\"permanent\"").contains("no person before it"));
    assert!(with("\"money\"\nbudget = \"20 EUR\"").contains("no person before it"));
    assert!(with("\"money\"\nunattended = \"small\"").contains("how much at most"));
    assert!(with("\"reversible\"").contains("how to undo it"));
    assert_eq!(with("\"permanent\"\nunattended = \"a test account\""), "");
    assert_eq!(with("\"reversible\"\nrollback = \"undo\""), "");
    assert!(
        refused("run = \"true\"", "run = \"true\"\neffect = \"permanent\"").contains("say where")
    );
}

#[test]
fn a_failure_never_repeats_what_cannot_be_undone() {
    let with = |steps: &str, back: &str| {
        let toml = format!(
            "{BASE}\n[target.shop]\n[process.sell]\nsteps = [{steps}]\n\
             [step.pay]\ndoes = \"command\"\nrun = \"true\"\ngives = \"paid\"\n\
             effect = \"money\"\nbudget = \"5 EUR\"\ntarget = \"shop\"\n\
             [step.tell]\ndoes = \"command\"\nrun = \"true\"\ngives = \"told\"\n{back}"
        );
        let (_dir, factory) = load(&toml, &[]);
        factory
            .problems
            .iter()
            .map(|p| p.message.clone())
            .collect::<Vec<_>>()
            .join("\n")
    };
    let steps = "\"build\", \"approve\", \"pay\", \"tell\"";
    assert!(
        with(steps, "").contains("\"pay\" a second time"),
        "the step before, by default"
    );
    assert_eq!(with(steps, "back = \"tell\""), "", "it is only tried again");
    assert_eq!(
        with(steps, "back = \"approve\""),
        "",
        "a person is asked again"
    );
    assert_eq!(with(steps, "back = \"build\""), "", "and here too");
}

#[test]
fn a_typing_mistake_is_an_error_and_not_a_missing_rule() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("factory.toml"),
        BASE.replace("gives = \"checked\"", "givs = \"x\""),
    )
    .unwrap();
    let error = Factory::load(dir.path(), None).unwrap_err().to_string();
    assert!(error.contains("givs"), "{error}");
    let (_dir, factory) = load(BASE, &[("a", "need = [\"b\"]")]);
    assert!(factory.problems[0].message.contains("need"));
}

#[test]
fn every_template_is_a_factory_without_a_problem() {
    for template in TEMPLATES {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in template.files {
            let path = dir.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        let factory = Factory::load(dir.path(), None).unwrap();
        assert_eq!(factory.problems, [], "{}", template.name);
    }
}

#[test]
fn every_example_is_a_factory_without_an_error() {
    let examples = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples");
    let mut seen = 0;
    for entry in fs::read_dir(examples).unwrap() {
        let path = entry.unwrap().path();
        let factory = Factory::load(&path, None).unwrap();
        let errors: Vec<_> = factory
            .problems
            .iter()
            .filter(|p| p.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{}: {errors:#?}", path.display());
        seen += 1;
    }
    assert_eq!(seen, 3);
}

#[test]
fn a_package_goes_on_with_the_process_it_began() {
    let (dir, _) = load(BASE, &[("old", ""), ("ended", ""), ("new", "")]);
    let kept = r#""process":{"id":"short","steps":["build","check","approve"]}"#;
    let line = |step: &str, more: &str| {
        format!(
            "{{\"at\":\"2026-01-01T00:00:00Z\",\"step\":\"{step}\",\"result\":\"passed\"{more}}}\n"
        )
    };
    let begun = line("build", &format!(",{kept}"));
    let write = |name: &str, text: &str| fs::write(dir.path().join(name), text).unwrap();
    write("packages/old.jsonl", &begun);
    let ended = begun + &line("check", "") + &line("approve", "");
    write("packages/ended.jsonl", &ended);
    let read = |toml: &str| {
        write("factory.toml", toml);
        Factory::load(dir.path(), None).unwrap()
    };
    assert_eq!(get(&read(BASE), "old").began, None, "nothing changed yet");

    // A step more, first and last.
    let more = "[step.ship]\ndoes = \"human\"\ngives = \"shipped\"\n[step.plan]\ndoes = \"human\"\ngives = \"planned\"\n";
    let longer = BASE.replace(
        "[\"build\", \"check\", \"approve\"]",
        "[\"plan\", \"build\", \"check\", \"approve\", \"ship\"]",
    ) + more;
    let factory = read(&longer);
    assert_eq!(factory.problems, []);
    let step = |id: &str| factory.step_of(get(&factory, id)).map(|s| s.id.clone());
    assert_eq!(step("old").as_deref(), Some("check"));
    assert_eq!(step("new").as_deref(), Some("plan"));
    assert_eq!(get(&factory, "ended").status, Status::Done);

    // The process is gone: who began it goes on, and who ended it stays done.
    let renamed = BASE.replace("process.short", "process.other");
    let factory = read(&renamed);
    assert_eq!(factory.problems, []);
    assert_eq!(get(&factory, "old").process, "short");

    // A step it still needs is gone, but not for the one that is done.
    let without = BASE
        .replace("\"check\", ", "")
        .split("[step.check]")
        .map(|part| {
            part.split_once("[step.approve]")
                .map_or(part.into(), |(_, p)| format!("[step.approve]{p}"))
        })
        .collect::<String>();
    let factory = read(&without);
    let about: Vec<_> = factory.problems.iter().map(|p| p.about.as_str()).collect();
    assert_eq!(about, ["package old"]);
}

#[test]
fn an_older_process_still_asks_a_person_first() {
    let sell = "[step.sell]\ndoes = \"command\"\nrun = \"true\"\ngives = \"sold\"\n[target.shop]\n";
    let toml = BASE.replace(
        "\"check\", \"approve\"]",
        "\"check\", \"approve\", \"sell\"]",
    ) + sell;
    let toml = toml.replace(
        "gives = \"sold\"",
        "gives = \"sold\"\neffect = \"permanent\"\ntarget = \"shop\"",
    );
    let (dir, factory) = load(&toml, &[("old", "")]);
    assert_eq!(factory.problems, []);
    let line = "{\"at\":\"2026-01-01T00:00:00Z\",\"step\":\"build\",\"result\":\"passed\",\"process\":{\"id\":\"short\",\"steps\":[\"build\",\"sell\"]}}";
    fs::write(dir.path().join("packages/old.jsonl"), line).unwrap();
    let factory = Factory::load(dir.path(), None).unwrap();
    assert!(factory.is_broken());
    assert!(factory.problems[0].message.contains("no person before it"));
}
