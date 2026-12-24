//! From a folder of files to a [`Factory`].

use crate::files::{AgentFile, EntryFile, FactoryFile, LineFile, PackageFile, StepFile};
use crate::model::{
    Agent, Cli, Does, Effect, Entry, Factory, Followed, Package, Problem, Process, Severity,
    Signal, Status, Step, Target,
};
use crate::{check, glob, state};
use jiff::Timestamp;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fmt, fs, io};
use toml::value::Datetime;

/// Why a folder gave no factory at all.
#[derive(Debug)]
pub enum LoadError {
    /// A file could not be read.
    Read(PathBuf, io::Error),
    /// `factory.toml` does not say what it must.
    Parse(PathBuf, String),
    /// The moment asked for is not a time.
    Moment(String),
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(path, e) if e.kind() == io::ErrorKind::NotFound => {
                write!(f, "{} does not exist", path.display())
            }
            Self::Read(path, e) => write!(f, "can't read {}: {e}", path.display()),
            Self::Parse(path, e) => write!(f, "{}: {e}", path.display()),
            Self::Moment(text) => {
                write!(f, "\"{text}\" is not a time such as 2026-12-24T09:30:00Z")
            }
        }
    }
}

impl std::error::Error for LoadError {}

/// A package read, before anything says where it stands.
pub(crate) struct Read {
    pub(crate) package: Package,
    pub(crate) paused: Option<String>,
    pub(crate) done: Option<Timestamp>,
    pub(crate) times: Vec<Timestamp>,
}

impl Factory {
    /// Reads the factory of a folder: its `factory.toml` and its packages.
    ///
    /// `moment` gives the factory as it stood then, from the packages' logs: the files are
    /// today's, only what was recorded later is left out.
    ///
    /// # Errors
    ///
    /// When `factory.toml` can't be read at all. Any other mistake is in
    /// [`Factory::problems`], beside everything that could be read.
    pub fn load(folder: &Path, moment: Option<&str>) -> Result<Self, LoadError> {
        let path = folder.join("factory.toml");
        let text = fs::read_to_string(&path).map_err(|e| LoadError::Read(path, e))?;
        Self::read(folder, &text, moment)
    }

    /// Reads the factory of a folder as [`Factory::load`] does, with another text in the
    /// place of its `factory.toml`: what it would be.
    ///
    /// # Errors
    ///
    /// As [`Factory::load`].
    pub fn read(folder: &Path, text: &str, moment: Option<&str>) -> Result<Self, LoadError> {
        let moment = moment
            .map(|text| {
                text.parse::<Timestamp>()
                    .map_err(|_| LoadError::Moment(text.into()))
            })
            .transpose()?;
        let path = folder.join("factory.toml");
        let file: FactoryFile =
            toml::from_str(text).map_err(|e| LoadError::Parse(path, e.to_string()))?;

        let mut problems = Vec::new();
        let steps: BTreeMap<String, Step> = file
            .step
            .into_iter()
            .map(|(id, s)| (id.clone(), step(id, s)))
            .collect();
        let processes: Vec<Process> = file
            .process
            .into_iter()
            .map(|(id, p)| Process {
                plans: p.plans,
                ..process(id, p.about, &p.steps, &steps, &mut problems)
            })
            .collect();
        let mut factory = Self {
            name: file.project.name,
            about: file.project.about,
            waiting_limit: file.limits.waiting,
            workers: file.limits.workers.unwrap_or(2),
            attempts: file.limits.attempts.unwrap_or(3).max(1),
            repository: file.project.repository,
            base: file.project.base,
            setup: file.project.setup,
            agents: agents(file.agent),
            processes,
            targets: file
                .target
                .into_iter()
                .map(|(id, t)| Target {
                    id,
                    about: t.about,
                    secrets: t.secrets,
                })
                .collect(),
            signals: file
                .signal
                .into_iter()
                .map(|(id, s)| Signal {
                    id,
                    about: s.about,
                    from: s.from,
                    opens: s.opens,
                })
                .collect(),
            packages: Vec::new(),
            problems,
            moments: Vec::new(),
        };
        check::factory(&mut factory, &steps, &file.default, folder);

        let read = packages(
            &folder.join(&file.project.packages),
            &file.default,
            &steps,
            &mut factory,
        )?;
        state::settle(&mut factory, read, moment);
        check::begun(&mut factory, &steps);
        Ok(factory)
    }

    /// The folder a factory's packages are in, or the usual one while its file can't be read.
    pub fn packages_folder(folder: &Path) -> PathBuf {
        let named = fs::read_to_string(folder.join("factory.toml"))
            .ok()
            .and_then(|text| toml::from_str::<FactoryFile>(&text).ok())
            .map_or_else(|| "packages".into(), |file| file.project.packages);
        folder.join(named)
    }
}

fn agents(files: BTreeMap<String, AgentFile>) -> Vec<Agent> {
    if files.is_empty() {
        return vec![Agent {
            id: "claude".into(),
            cli: Some(Cli::Claude),
            run: None,
            model: None,
            effort: None,
            allow: Vec::new(),
        }];
    }
    files
        .into_iter()
        .map(|(id, a)| Agent {
            id,
            cli: a.cli,
            run: a.run,
            model: a.model,
            effort: a.effort,
            allow: a.allow,
        })
        .collect()
}

fn step(id: String, file: StepFile) -> Step {
    Step {
        title: file.title.unwrap_or_else(|| words(&id)),
        about: file.about,
        does: file.does,
        role: file.role,
        agent: file.agent,
        changes: file.changes.unwrap_or(true),
        minutes: file.minutes.unwrap_or(60),
        run: file.run,
        gives: file.gives.list(),
        needs: file.needs.list(),
        // Settled when the step takes its place in a process.
        back: file.back.unwrap_or_default(),
        effect: file.effect,
        target: file.target,
        rollback: file.rollback,
        budget: file.budget,
        unattended: file.unattended,
        id,
    }
}

/// `three-systems` for people: `Three systems`.
fn words(id: &str) -> String {
    let spaced = id.replace(['-', '_'], " ");
    let mut chars = spaced.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn process(
    id: String,
    about: String,
    names: &[String],
    steps: &BTreeMap<String, Step>,
    problems: &mut Vec<Problem>,
) -> Process {
    let steps = place(names, steps, |name| {
        problems.push(Problem::error(
            format!("process {id}"),
            if steps.contains_key(name) {
                format!(
                    "names the step \"{name}\" twice; a package at that step could be at either"
                )
            } else {
                format!("names the step \"{name}\", which has no [step.{name}]")
            },
        ));
        None
    });
    Process {
        plans: false,
        id,
        about,
        steps,
    }
}

/// Steps in their places. What can't be placed is told to `missing`, which can give another.
fn place(
    names: &[String],
    steps: &BTreeMap<String, Step>,
    mut missing: impl FnMut(&str) -> Option<Step>,
) -> Vec<Step> {
    let mut placed: Vec<Step> = Vec::new();
    for name in names {
        let twice = placed.iter().any(|s| s.id == *name);
        let step = steps.get(name).filter(|_| !twice).cloned();
        let Some(mut step) = step.or_else(|| missing(name)) else {
            continue;
        };
        if step.back.is_empty() {
            // What a check or a review refuses was made by the step before it. An agent
            // tries again.
            step.back = match (step.does, placed.last()) {
                (Does::Agent, _) | (_, None) => step.id.clone(),
                (_, Some(before)) => before.id.clone(),
            };
        }
        placed.push(step);
    }
    placed
}

/// The process a package began, when it is not today's any more. A step whose definition is
/// gone keeps its place: it may have passed long ago.
fn began(
    followed: Followed,
    processes: &[Process],
    steps: &BTreeMap<String, Step>,
) -> Option<Process> {
    let today = processes.iter().find(|p| p.id == followed.id);
    if today.is_some_and(|p| Followed::from(p) == followed) {
        return None;
    }
    let placed = place(&followed.steps, steps, |name| {
        Some(Step {
            id: name.into(),
            title: words(name),
            about: String::new(),
            does: Does::Human,
            role: None,
            agent: None,
            changes: false,
            minutes: 0,
            run: None,
            gives: Vec::new(),
            needs: Vec::new(),
            back: name.into(),
            effect: Effect::None,
            target: None,
            rollback: None,
            budget: None,
            unattended: None,
        })
    });
    Some(Process {
        about: today.map_or_else(String::new, |p| p.about.clone()),
        plans: followed.plans,
        id: followed.id,
        steps: placed,
    })
}

fn packages(
    folder: &Path,
    rules: &BTreeMap<String, String>,
    steps: &BTreeMap<String, Step>,
    factory: &mut Factory,
) -> Result<Vec<Read>, LoadError> {
    let mut paths = Vec::new();
    match fs::read_dir(folder) {
        Ok(entries) => {
            for entry in entries {
                let path = entry.map_err(|e| LoadError::Read(folder.into(), e))?.path();
                if path.extension().is_some_and(|e| e == "md") {
                    paths.push(path);
                }
            }
        }
        // A factory may start with its processes and no work yet.
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(LoadError::Read(folder.into(), e)),
    }
    paths.sort();

    let mut read = Vec::new();
    for path in paths {
        let id = path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        // A file can go between the listing and the read: an editor saves by renaming.
        let result = fs::read_to_string(&path)
            .map_err(|e| format!("can't be read: {e}"))
            .and_then(|text| {
                let beside = match fs::read_to_string(path.with_extension("jsonl")) {
                    Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
                    other => other.map_err(|e| format!("its log can't be read: {e}"))?,
                };
                package(id.clone(), &text, &beside, rules, steps, &factory.processes)
            });
        match result {
            Ok(one) => read.push(one),
            Err(message) => {
                factory
                    .problems
                    .push(Problem::error(format!("package {id}"), message));
            }
        }
    }
    Ok(read)
}

fn package(
    id: String,
    text: &str,
    beside: &str,
    rules: &BTreeMap<String, String>,
    steps: &BTreeMap<String, Step>,
    processes: &[Process],
) -> Result<Read, String> {
    let text = text.replace("\r\n", "\n");
    let (head, body) = text
        .strip_prefix("+++\n")
        .and_then(|rest| rest.split_once("\n+++"))
        .ok_or("must begin with its settings, between two lines of +++")?;
    let file: PackageFile = toml::from_str(head).map_err(|e| e.to_string())?;
    let chosen = choose(&file, rules, processes);

    let done = file.done.as_ref().map(time).transpose()?;
    // What people wrote in the file comes first, then what swarmit added beside it.
    let mut entries = Vec::new();
    let mut followed = None;
    for EntryFile {
        at,
        step,
        result,
        by,
        note,
    } in file.log
    {
        entries.push((time(&at)?, step, result, by, note));
    }
    for (number, line) in beside.lines().enumerate().filter(|(_, l)| !l.is_empty()) {
        let wrong = |e: String| format!("line {} of its log: {e}", number + 1);
        let line: LineFile = serde_json::from_str(line).map_err(|e| wrong(e.to_string()))?;
        let at = line
            .at
            .parse()
            .map_err(|_| wrong(format!("{} is not a time", line.at)))?;
        followed = followed.or(line.process);
        entries.push((at, line.step, line.result, line.by, line.note));
    }

    let (process, process_reason) = match &followed {
        Some(f) => (f.id.clone(), "it began with it".into()),
        None => chosen?,
    };
    let began = followed.and_then(|f| began(f, processes, steps));

    let mut times = Vec::new();
    let mut log = Vec::new();
    for (at, step, result, by, note) in entries {
        if times.last().is_some_and(|before| *before > at) {
            return Err(format!("its log goes back in time at {at}"));
        }
        times.push(at);
        log.push(Entry {
            at: at.to_string(),
            step,
            result,
            by,
            note,
        });
    }
    Ok(Read {
        package: Package {
            id,
            title: file.title,
            body: body.trim().into(),
            needs: file.needs,
            touches: file.touches,
            process,
            process_reason,
            began,
            log,
            status: Status::Ready,
            step: 0,
            blockers: Vec::new(),
            longest: false,
            explain: Vec::new(),
        },
        paused: file.paused,
        done,
        times,
    })
}

/// The process a package follows, and why.
fn choose(
    file: &PackageFile,
    rules: &BTreeMap<String, String>,
    processes: &[Process],
) -> Result<(String, String), String> {
    let known = |name: &str| processes.iter().any(|p| p.id == name);
    if let Some(name) = &file.process {
        return if known(name) {
            Ok((name.clone(), "its file names it".into()))
        } else {
            Err(format!(
                "follows the process \"{name}\", which has no [process.{name}]"
            ))
        };
    }
    // The most precise rule that any of its paths can meet: a package that touches one
    // sensitive file follows that file's process.
    let rule = rules
        .iter()
        .filter(|(pattern, _)| {
            *pattern == "*" || file.touches.iter().any(|path| glob::overlap(pattern, path))
        })
        .max_by_key(|(pattern, _)| glob::precision(pattern));
    match (rule, processes) {
        (Some((pattern, name)), _) if known(name) => Ok((
            name.clone(),
            if pattern == "*" {
                "it is the project's usual process".into()
            } else {
                format!("it touches {pattern}")
            },
        )),
        (Some((_, name)), _) => Err(format!(
            "would follow \"{name}\", which has no [process.{name}]"
        )),
        (None, [only]) => Ok((only.id.clone(), "it is the project's only process".into())),
        (None, _) => Err("follows no process: name one, or add a rule \"*\" to [default]".into()),
    }
}

/// A date is its first instant, in UTC. A time without an offset could be anywhere.
fn time(value: &Datetime) -> Result<Timestamp, String> {
    let text = match (value.date, value.time, value.offset) {
        (Some(date), None, _) => format!("{date}T00:00:00Z"),
        (Some(_), Some(_), Some(_)) => value.to_string(),
        _ => {
            return Err(format!(
                "the time {value} needs a date and an offset, such as 2026-12-24T09:30:00Z"
            ));
        }
    };
    text.parse().map_err(|_| format!("{value} is not a time"))
}

impl Problem {
    pub(crate) fn error(about: String, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Error,
            about,
            message: message.into(),
        }
    }

    pub(crate) fn warning(about: String, message: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            about,
            message: message.into(),
        }
    }
}
