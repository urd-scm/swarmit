//! A factory as everything that reads it sees it: the command, the server, the map.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A project's processes and packages, at one moment.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Factory {
    /// The project's name.
    pub name: String,
    /// What the project is.
    pub about: String,
    /// How many packages may wait for a person before nothing new starts.
    pub waiting_limit: Option<u32>,
    /// How many steps may run at once.
    pub workers: u32,
    /// How many failures in a row before a person is asked.
    pub attempts: u32,
    /// The folder of the code, from the factory's own, when it is another.
    pub repository: Option<String>,
    /// The branch work starts from and lands on; the one checked out, if none.
    pub base: Option<String>,
    /// What prepares a fresh copy of the repository.
    pub setup: Option<String>,
    /// The agents a step can name. There is always one.
    pub agents: Vec<Agent>,
    /// The processes the project defines.
    pub processes: Vec<Process>,
    /// The places outside the repository that steps act on.
    pub targets: Vec<Target>,
    /// What comes back from the world and opens new work.
    pub signals: Vec<Signal>,
    /// The packages, in the order of their names.
    pub packages: Vec<Package>,
    /// What is wrong with the files.
    pub problems: Vec<Problem>,
    /// Every moment something was recorded, oldest first.
    pub moments: Vec<String>,
}

impl Factory {
    /// Whether the files hold a mistake that must be fixed.
    pub fn is_broken(&self) -> bool {
        self.problems.iter().any(|p| p.severity == Severity::Error)
    }

    /// The process a package follows: the one it began, or today's.
    pub fn process_of<'a>(&'a self, package: &'a Package) -> Option<&'a Process> {
        let today = || self.processes.iter().find(|p| p.id == package.process);
        package.began.as_ref().or_else(today)
    }

    /// The step a package is at, unless it is done.
    pub fn step_of<'a>(&'a self, package: &'a Package) -> Option<&'a Step> {
        self.process_of(package)?.steps.get(package.step)
    }

    /// The agent that does a step: the one it names, else "default", else the only one.
    pub fn agent_of(&self, step: &Step) -> Option<&Agent> {
        let named = |name: &str| self.agents.iter().find(|a| a.id == name);
        match (&step.agent, self.agents.as_slice()) {
            (Some(name), _) => named(name),
            (None, [only]) => Some(only),
            (None, _) => named("default"),
        }
    }
}

/// A command-line agent, signed in by its own means: swarmit never sees an account.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Agent {
    /// Its name.
    pub id: String,
    /// The program, when swarmit knows how to talk to it.
    pub cli: Option<Cli>,
    /// Any other program: a command that reads its task and writes its answer.
    pub run: Option<String>,
    /// The model to ask for.
    pub model: Option<String>,
    /// How hard the model should think.
    pub effort: Option<String>,
    /// What it may do beyond reading and changing files, in the program's own words.
    pub allow: Vec<String>,
}

/// A program swarmit knows how to talk to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Cli {
    /// Claude Code.
    Claude,
}

/// An ordered list of steps.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Process {
    /// Its name.
    pub id: String,
    /// When to use it.
    pub about: String,
    /// Its steps, first to last.
    pub steps: Vec<Step>,
    /// Whether it changes the packages themselves rather than the code.
    pub plans: bool,
}

/// One thing to do, by someone, that ends on evidence.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Step {
    /// Its name.
    pub id: String,
    /// Its name for people.
    pub title: String,
    /// What it is for.
    pub about: String,
    /// Who does it.
    pub does: Does,
    /// The file of an agent's instructions.
    pub role: Option<String>,
    /// The agent that does it, when it names one.
    pub agent: Option<String>,
    /// Whether an agent may change files here. A reviewer may not.
    pub changes: bool,
    /// How long it may take.
    pub minutes: u32,
    /// The command to run.
    pub run: Option<String>,
    /// The evidence that ends it.
    pub gives: Vec<String>,
    /// The evidence it can't start without.
    pub needs: Vec<String>,
    /// The step to return to when it fails.
    pub back: String,
    /// What it changes outside the repository.
    pub effect: Effect,
    /// Where it acts.
    pub target: Option<String>,
    /// How to undo it.
    pub rollback: Option<String>,
    /// The most it may spend.
    pub budget: Option<String>,
    /// Why it may act with no person approving.
    pub unattended: Option<String>,
}

impl Step {
    /// Whether nothing undoes it.
    pub fn is_final(&self) -> bool {
        matches!(self.effect, Effect::Permanent | Effect::Money)
    }
}

/// Who does a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Does {
    /// An agent, with a role.
    Agent,
    /// A command.
    Command,
    /// A person.
    Human,
}

/// What a step changes outside the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Effect {
    /// Nothing.
    #[default]
    None,
    /// Something a rollback undoes.
    Reversible,
    /// Something nothing undoes.
    Permanent,
    /// It spends or moves money.
    Money,
}

/// A place outside the repository.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Target {
    /// Its name.
    pub id: String,
    /// What it is.
    pub about: String,
    /// The environment variables only the commands that act on it are given.
    pub secrets: Vec<String>,
}

/// Something the world sends back.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Signal {
    /// Its name.
    pub id: String,
    /// What it means.
    pub about: String,
    /// The target it comes from, when it comes from one.
    pub from: Option<String>,
    /// The process of the package it proposes.
    pub opens: String,
}

/// The process a package began, as its log keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Followed {
    /// The process's name.
    pub id: String,
    /// The names of its steps, in order.
    pub steps: Vec<String>,
    /// Whether it changes the packages themselves rather than the code.
    #[serde(default)]
    pub plans: bool,
}

impl From<&Process> for Followed {
    fn from(process: &Process) -> Self {
        Self {
            id: process.id.clone(),
            steps: process.steps.iter().map(|s| s.id.clone()).collect(),
            plans: process.plans,
        }
    }
}

/// A unit of work.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Package {
    /// The name of its file.
    pub id: String,
    /// Its title.
    pub title: String,
    /// The plan itself, in Markdown.
    pub body: String,
    /// The packages it can't start without.
    pub needs: Vec<String>,
    /// The paths it may change.
    pub touches: Vec<String>,
    /// The process it follows.
    pub process: String,
    /// Why it follows that one.
    pub process_reason: String,
    /// The process as it was when the package began, if the project's has changed since.
    pub began: Option<Process>,
    /// What happened to it, oldest first.
    pub log: Vec<Entry>,
    /// Where it stands.
    pub status: Status,
    /// The index of its current step; the number of steps once done.
    pub step: usize,
    /// The packages that keep it from starting.
    pub blockers: Vec<String>,
    /// Whether it is on the longest chain of work left.
    pub longest: bool,
    /// Where it is and what it waits for, in words.
    pub explain: Vec<String>,
}

/// Where a package stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Status {
    /// Every step passed.
    Done,
    /// Someone is on its current step.
    Running,
    /// Its current step can start now.
    Ready,
    /// Its current step is a person's.
    Waiting,
    /// A package it needs isn't done.
    Blocked,
    /// It could start, but not beside what is in progress.
    Held,
    /// Its work can't go on by itself: a person must look.
    Stuck,
    /// Someone stopped it.
    Paused,
}

/// Something that happened to a package.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Entry {
    /// When, in UTC.
    pub at: String,
    /// On which step.
    pub step: String,
    /// What happened.
    pub result: Outcome,
    /// Who did it.
    pub by: Option<String>,
    /// What they said of it.
    pub note: Option<String>,
}

/// What happened on a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Outcome {
    /// Someone took it.
    Started,
    /// It gave its evidence.
    Passed,
    /// It did not.
    Failed,
    /// It ended with no answer, and nobody knows whether trying again is right.
    Stopped,
    /// A person asks for it again.
    Retried,
    /// The package waits, whatever its step.
    Paused,
    /// It no longer does.
    Resumed,
}

/// Something wrong with the files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Problem {
    /// How bad it is.
    pub severity: Severity,
    /// What it is about, such as `step deploy` or `package login`.
    pub about: String,
    /// What is wrong, and how to put it right.
    pub message: String,
}

/// How bad a problem is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Severity {
    /// It must be fixed.
    Error,
    /// It is probably not meant.
    Warning,
}
