//! The files as people write them. An unknown key is an error: a typing mistake in a rule
//! must never read as the rule's absence.

use crate::model::{Cli, Does, Effect, Followed, Outcome};
use serde::Deserialize;
use std::collections::BTreeMap;
use toml::value::Datetime;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct FactoryFile {
    pub(crate) project: ProjectFile,
    #[serde(default)]
    pub(crate) limits: LimitsFile,
    #[serde(default)]
    pub(crate) agent: BTreeMap<String, AgentFile>,
    #[serde(default)]
    pub(crate) step: BTreeMap<String, StepFile>,
    #[serde(default)]
    pub(crate) process: BTreeMap<String, ProcessFile>,
    #[serde(default)]
    pub(crate) target: BTreeMap<String, TargetFile>,
    #[serde(default)]
    pub(crate) signal: BTreeMap<String, SignalFile>,
    #[serde(default)]
    pub(crate) default: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProjectFile {
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) about: String,
    /// The folder of the packages, from the folder of `factory.toml`.
    #[serde(default = "packages")]
    pub(crate) packages: String,
    /// The folder of the code, from the folder of `factory.toml`, when it is another.
    pub(crate) repository: Option<String>,
    /// The branch work starts from and lands on; the one checked out, if not said.
    pub(crate) base: Option<String>,
    /// Run once in the fresh copy of the repository each package gets.
    pub(crate) setup: Option<String>,
}

fn packages() -> String {
    "packages".into()
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct LimitsFile {
    /// How many packages may wait for a person before nothing new starts.
    pub(crate) waiting: Option<u32>,
    /// How many steps may run at once.
    pub(crate) workers: Option<u32>,
    /// How many failures in a row before a person is asked.
    pub(crate) attempts: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AgentFile {
    pub(crate) cli: Option<Cli>,
    pub(crate) run: Option<String>,
    pub(crate) model: Option<String>,
    pub(crate) effort: Option<String>,
    #[serde(default)]
    pub(crate) allow: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StepFile {
    pub(crate) title: Option<String>,
    #[serde(default)]
    pub(crate) about: String,
    pub(crate) does: Does,
    pub(crate) role: Option<String>,
    pub(crate) agent: Option<String>,
    pub(crate) changes: Option<bool>,
    pub(crate) minutes: Option<u32>,
    pub(crate) run: Option<String>,
    #[serde(default)]
    pub(crate) gives: OneOrMany,
    #[serde(default)]
    pub(crate) needs: OneOrMany,
    pub(crate) back: Option<String>,
    #[serde(default)]
    pub(crate) effect: Effect,
    pub(crate) target: Option<String>,
    pub(crate) rollback: Option<String>,
    pub(crate) budget: Option<String>,
    pub(crate) unattended: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(untagged)]
pub(crate) enum OneOrMany {
    #[default]
    None,
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub(crate) fn list(self) -> Vec<String> {
        match self {
            Self::None => Vec::new(),
            Self::One(one) => vec![one],
            Self::Many(many) => many,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProcessFile {
    #[serde(default)]
    pub(crate) about: String,
    pub(crate) steps: Vec<String>,
    /// Whether it changes the packages themselves rather than the code.
    #[serde(default)]
    pub(crate) plans: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TargetFile {
    #[serde(default)]
    pub(crate) about: String,
    /// The environment variables only the commands that act on it are given.
    #[serde(default)]
    pub(crate) secrets: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignalFile {
    #[serde(default)]
    pub(crate) about: String,
    pub(crate) from: Option<String>,
    pub(crate) opens: String,
}

/// The head of a package's file, between two lines of `+++`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PackageFile {
    pub(crate) title: String,
    #[serde(default)]
    pub(crate) needs: Vec<String>,
    #[serde(default)]
    pub(crate) touches: Vec<String>,
    pub(crate) process: Option<String>,
    pub(crate) paused: Option<String>,
    /// Finished then, for work done before anything kept a log.
    pub(crate) done: Option<Datetime>,
    #[serde(default)]
    pub(crate) log: Vec<EntryFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EntryFile {
    pub(crate) at: Datetime,
    pub(crate) step: String,
    pub(crate) result: Outcome,
    pub(crate) by: Option<String>,
    pub(crate) note: Option<String>,
}

/// A line of the log beside a package's file, in JSON.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LineFile {
    pub(crate) at: String,
    pub(crate) step: String,
    pub(crate) result: Outcome,
    pub(crate) by: Option<String>,
    pub(crate) note: Option<String>,
    /// The process it follows from here on, whatever becomes of factory.toml.
    pub(crate) process: Option<Followed>,
}
