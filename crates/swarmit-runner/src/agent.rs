//! Talking to an agent: what it is told, how its program is started, and what it answers.
//! The program is the vendor's own, signed in by the person. swarmit starts it and reads what
//! it prints, and never sees an account.

use crate::child::shell;
use crate::runs::Kind;
use serde_json::Value;
use std::fmt::Write as _;
use std::process::Command;
use swarmit_core::{Agent, Cli, Outcome, Package, Process, Step};

/// How much of a subscription is used, as its program tells it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Window {
    pub(crate) name: String,
    pub(crate) used: f64,
    /// When it starts again, in seconds since 1970.
    pub(crate) resets: i64,
}

/// What an agent's program said, once understood.
pub(crate) enum Heard {
    Line(Kind, String),
    /// Its whole answer.
    Answer(String),
    /// It could not work at all: not signed in, or nothing left of the subscription.
    Broken(String),
    Windows(Vec<Window>),
}

/// The program that does a step as this agent.
pub(crate) fn command(agent: &Agent, step: &Step) -> Command {
    let mut command = match (&agent.run, agent.cli) {
        (Some(run), _) => return shell(run),
        (None, Some(Cli::Claude) | None) => Command::new("claude"),
    };
    command.args(["-p", "--output-format", "stream-json", "--verbose"]);
    // The person's own connectors and permissions are theirs, not a worker's: some publish.
    command.args(["--strict-mcp-config", "--setting-sources", "project"]);
    command.args(["--permission-prompts", "none"]);
    command.args(["--permission-mode", "acceptEdits"]);
    if let Some(model) = &agent.model {
        command.args(["--model", model]);
    }
    if let Some(effort) = &agent.effort {
        command.args(["--effort", effort]);
    }
    if !agent.allow.is_empty() {
        command.arg("--allowedTools").args(&agent.allow);
    }
    if !step.changes {
        command.args(["--disallowedTools", "Edit", "Write", "NotebookEdit"]);
    }
    // Set by a Claude Code that started swarmit: a worker is not part of that session.
    command
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT");
    command
}

/// Understands a line of an agent's program.
pub(crate) fn hear(agent: &Agent, line: &str) -> Vec<Heard> {
    if agent.run.is_some() {
        // Any other program: all it prints is its answer.
        return vec![
            Heard::Line(Kind::Say, line.into()),
            Heard::Answer(line.into()),
        ];
    }
    let Ok(event) = serde_json::from_str::<Value>(line) else {
        return Vec::new();
    };
    match event["type"].as_str() {
        Some("assistant") => event["message"]["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|block| match block["type"].as_str()? {
                "text" => Some(Heard::Line(Kind::Say, block["text"].as_str()?.into())),
                "tool_use" => Some(Heard::Line(Kind::Tool, tool(block))),
                _ => None,
            })
            .collect(),
        Some("rate_limit_event") => {
            let windows = event["rate_limit_info"]["unifiedWindows"].as_object();
            let windows = windows.into_iter().flatten().filter_map(|(name, w)| {
                Some(Window {
                    name: name.replace('_', " "),
                    used: w["utilization"].as_f64()?,
                    resets: w["resetsAt"].as_i64()?,
                })
            });
            vec![Heard::Windows(windows.collect())]
        }
        Some("result") => {
            let text = event["result"].as_str().unwrap_or_default().to_owned();
            if event["is_error"].as_bool() == Some(true) || event["subtype"] != "success" {
                let subtype = event["subtype"].as_str().unwrap_or("an error");
                vec![Heard::Broken(if text.is_empty() {
                    subtype.into()
                } else {
                    text
                })]
            } else {
                vec![Heard::Answer(text)]
            }
        }
        _ => Vec::new(),
    }
}

/// A use of a tool in a few words: its name, and the thing it is about.
fn tool(block: &Value) -> String {
    let input = &block["input"];
    let about = ["file_path", "command", "pattern", "description", "path"]
        .iter()
        .find_map(|key| input[key].as_str())
        .unwrap_or_default();
    format!("{} {about}", block["name"].as_str().unwrap_or("tool"))
}

/// What an agent's answer comes to.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Verdict {
    pub(crate) result: Outcome,
    pub(crate) note: String,
    pub(crate) commit: Option<String>,
}

pub(crate) fn verdict(answer: &str) -> Verdict {
    let mut end = None;
    let mut commit = None;
    let mut note = Vec::new();
    for line in answer.lines() {
        // Some models dress the line up.
        let bare = line.trim_matches(|c: char| c.is_whitespace() || "*`_#".contains(c));
        if let Some(result) = bare.strip_prefix("RESULT:") {
            let result = result.trim_matches(|c: char| c.is_whitespace() || "*`_".contains(c));
            let result = result.to_lowercase();
            end = Some(match result.split_whitespace().next() {
                Some("passed") => Outcome::Passed,
                Some("stuck") => Outcome::Stopped,
                _ => Outcome::Failed,
            });
        } else if let Some(message) = bare.strip_prefix("COMMIT:") {
            commit = Some(message.trim().to_owned()).filter(|m| !m.is_empty());
        } else {
            note.push(line);
        }
    }
    let note = note.join("\n").trim().to_owned();
    match end {
        Some(result) => Verdict {
            result,
            note,
            commit,
        },
        None => Verdict {
            result: Outcome::Failed,
            note: format!("It ended without saying whether it passed.\n{note}"),
            commit,
        },
    }
}

/// Everything an agent is told: its role, the package, what happened before, and how to end.
pub(crate) fn task(
    role: &str,
    package: &Package,
    process: &Process,
    step: &Step,
    base: &str,
    conflicts: &[String],
) -> String {
    let mut text = format!(
        "{}\n\n# The package: {}\n\n{}\n",
        role.trim(),
        package.title,
        package.body
    );
    let _ = write!(
        text,
        "\n# Where you are\n\nYou do the step \"{}\" of this package{}. The current folder is a copy of \
         the repository on the package's own branch. `git diff {base}...HEAD` shows what the \
         package changed so far.\n",
        step.title,
        if step.about.is_empty() {
            String::new()
        } else {
            format!(": {}", step.about.trim_end_matches('.'))
        },
    );
    if step.changes {
        if !package.touches.is_empty() {
            let _ = writeln!(
                text,
                "You may change only these paths; anything else is thrown away: {}.",
                package.touches.join(", ")
            );
        }
        text.push_str("Don't commit: what you leave in the files is committed for you.\n");
    } else {
        text.push_str("You read and judge. You change no file.\n");
    }
    if !conflicts.is_empty() {
        let _ = write!(
            text,
            "\n{base} moved, and these files hold conflicts, marked by git, to settle first: {}.\n",
            conflicts.join(", ")
        );
    }
    let notes: Vec<_> = package
        .log
        .iter()
        .filter(|e| e.note.is_some() && !matches!(e.result, Outcome::Paused | Outcome::Resumed))
        .collect();
    if !notes.is_empty() {
        text.push_str("\n# What happened before, oldest first\n");
        for entry in notes.iter().skip(notes.len().saturating_sub(8)) {
            let title = process.steps.iter().find(|s| s.id == entry.step);
            let result = match entry.result {
                Outcome::Passed => "passed",
                Outcome::Failed => "failed: put this right",
                _ => "was started again",
            };
            let _ = write!(
                text,
                "\n## {} {result}\n\n{}\n",
                title.map_or(entry.step.as_str(), |s| s.title.as_str()),
                entry.note.as_deref().unwrap_or_default()
            );
        }
    }
    text.push_str(
        "\n# How to end\n\nNobody can answer a question while you work. End with a few plain \
         sentences for the person who reads this package",
    );
    if step.changes {
        text.push_str(
            ", then a line `COMMIT: ` followed by a one-line commit message in this \
             repository's own style",
        );
    }
    let _ = writeln!(
        text,
        ", then a last line that is exactly one of:\n\n\
         - `RESULT: passed` if the step is done ({}).\n\
         - `RESULT: failed` if it is not, and another try at this package can put it right.\n\
         - `RESULT: stuck` if no work inside this package can: it needs another path, a \
           decision, or something of the project itself is broken. A person is asked.\n",
        step.gives.join(", ")
    );
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_passes_only_when_it_says_so() {
        for (answer, result, note, commit) in [
            (
                "Made it.\nCOMMIT: Add a page\nRESULT: passed",
                Outcome::Passed,
                "Made it.",
                Some("Add a page"),
            ),
            (
                "Fine.\n\n**RESULT: passed**\n",
                Outcome::Passed,
                "Fine.",
                None,
            ),
            (
                "No test.\nRESULT: failed",
                Outcome::Failed,
                "No test.",
                None,
            ),
            (
                "Done!",
                Outcome::Failed,
                "It ended without saying whether it passed.\nDone!",
                None,
            ),
            (
                "RESULT: passed\nWait.\nRESULT: failed",
                Outcome::Failed,
                "Wait.",
                None,
            ),
            (
                "Wrong Makefile.\nRESULT: stuck",
                Outcome::Stopped,
                "Wrong Makefile.",
                None,
            ),
        ] {
            let expected = Verdict {
                result,
                note: note.into(),
                commit: commit.map(Into::into),
            };
            assert_eq!(verdict(answer), expected, "{answer}");
        }
    }

    #[test]
    fn claude_is_understood() {
        let agent = Agent {
            id: "claude".into(),
            cli: Some(Cli::Claude),
            run: None,
            model: None,
            effort: None,
            allow: Vec::new(),
        };
        let words = |line: &str| -> Vec<String> {
            hear(&agent, line)
                .into_iter()
                .map(|heard| match heard {
                    Heard::Line(kind, text) => format!("{kind:?} {text}"),
                    Heard::Answer(text) => format!("answer {text}"),
                    Heard::Broken(text) => format!("broken {text}"),
                    Heard::Windows(w) => format!("{} {}", w[0].name, w[0].used),
                })
                .collect()
        };
        assert_eq!(
            words(
                r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":""},{"type":"text","text":"Hi"},{"type":"tool_use","name":"Read","input":{"file_path":"a.txt"}}]}}"#
            ),
            ["Say Hi", "Tool Read a.txt"]
        );
        assert_eq!(
            words(
                r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed","unifiedWindows":{"five_hour":{"utilization":0.05,"resetsAt":1798101600}}}}"#
            ),
            ["five hour 0.05"]
        );
        assert_eq!(
            words(r#"{"type":"result","subtype":"success","is_error":false,"result":"Ok"}"#),
            ["answer Ok"]
        );
        assert_eq!(
            words(
                r#"{"type":"result","subtype":"success","is_error":true,"result":"Limit reached"}"#
            ),
            ["broken Limit reached"]
        );
        assert_eq!(words("not json"), [] as [String; 0]);
    }
}
