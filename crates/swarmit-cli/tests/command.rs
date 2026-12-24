//! The command, run as a person runs it.

#![allow(clippy::unwrap_used)] // Helpers of tests, outside a test function.

use std::fs;
use std::path::Path;
use std::process::Command;

fn swarmit(folder: &Path, arguments: &[&str]) -> (i32, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_swarmit"))
        .args(arguments)
        .current_dir(folder)
        .output()
        .unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (
        output.status.code().unwrap(),
        text(output.stdout),
        text(output.stderr),
    )
}

#[test]
fn from_nothing_to_an_explained_package() {
    let dir = tempfile::tempdir().unwrap();
    let run = |arguments: &[&str]| swarmit(dir.path(), arguments);
    assert_eq!(run(&["check"]).0, 1, "nothing here yet");
    assert_eq!(run(&["init", "product"]).0, 0);
    assert!(run(&["check"]).1.contains("nothing wrong"));
    let (code, out, _) = run(&["explain", "first-change"]);
    assert_eq!(code, 0);
    assert!(out.contains("It is paused: write its plan first"), "{out}");
    let (code, _, err) = run(&["init", "product"]);
    assert!(code == 1 && err.contains("nothing was written"), "{err}");
    assert!(run(&["explain", "gone"]).2.contains("no package is named"));
    assert!(
        run(&["init", "huge"]).2.contains("software"),
        "the names there are"
    );
}

#[test]
fn a_broken_factory_is_refused_in_words_and_in_json() {
    let dir = tempfile::tempdir().unwrap();
    swarmit(dir.path(), &["init"]);
    let path = dir.path().join("factory.toml");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, text.replace("run = \"make test\"\n", "")).unwrap();
    let (code, out, _) = swarmit(dir.path(), &["check"]);
    assert!(code == 3 && out.contains("error: step check"), "{out}");
    let (code, out, _) = swarmit(dir.path(), &["check", "--json"]);
    let problems: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!((code, problems[0]["severity"].as_str()), (3, Some("error")));
}
