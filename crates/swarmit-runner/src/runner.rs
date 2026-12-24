//! Which step starts next, what running one means, and what a person can say.

use crate::agent::{self, Heard, Window};
use crate::child::{self, Ending, shell};
use crate::git::{Copy, FileChange, git};
use crate::runs::{self, Kind, Line, Recorder, Run};
use crate::{ASK, log, write};
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File, TryLockError};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;
use swarmit_core::{Does, Effect, Factory, Outcome, Package, Process, Status, Step, allows};
use ts_rs::TS;

/// Past this share of a subscription, no agent starts: one cut in the middle wastes its work.
const ENOUGH: f64 = 0.95;
const LOOK: Duration = Duration::from_millis(500);

/// The worker of one factory. Only one can hold a folder.
pub struct Runner {
    folder: PathBuf,
    changed: Box<dyn Fn() + Send + Sync>,
    state: Mutex<State>,
    /// Held for as long as this runner lives.
    _lock: File,
}

#[derive(Default)]
struct State {
    working: bool,
    closing: bool,
    message: Option<String>,
    going: BTreeMap<String, Arc<AtomicBool>>,
    quota: BTreeMap<String, Window>,
}

/// How the work stands.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Standing {
    /// Whether steps are started as they become ready.
    pub working: bool,
    /// How many may run at once.
    pub workers: u32,
    /// The packages whose step runs now.
    pub going: Vec<String>,
    /// Why the work stopped by itself.
    pub message: Option<String>,
    /// How much of the subscriptions is used.
    pub quota: Vec<Quota>,
}

/// How much of a subscription is used.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Quota {
    /// Whose, and over which time.
    pub name: String,
    /// From 0 to 1.
    pub used: f64,
    /// When it starts again, in UTC.
    pub resets: String,
}

/// What a package changes.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, TS)]
#[ts(export)]
pub struct Change {
    /// The files.
    pub files: Vec<FileChange>,
    /// The whole change, as git shows it.
    pub patch: String,
}

/// What a person says of a package.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(tag = "do", rename_all = "lowercase", deny_unknown_fields)]
#[ts(export)]
pub enum Act {
    /// Its step, which is a person's, is good.
    Approve {
        /// What they want remembered.
        note: Option<String>,
    },
    /// It is not, or it is stuck: the work goes back.
    Back {
        /// What must be put right.
        note: String,
    },
    /// Try the step that got stuck again.
    Retry {
        /// What to do differently.
        note: Option<String>,
    },
    /// The step that can't be undone did happen: go on after it.
    Happened,
    /// Start nothing more on it.
    Pause {
        /// Why.
        note: Option<String>,
    },
    /// Go on with it.
    Resume,
    /// End the step that runs now.
    Stop,
}

/// How a step ended.
struct End {
    result: Outcome,
    note: Option<String>,
    /// No agent can work, for a reason that isn't this package's.
    broken: bool,
}

impl End {
    fn new(result: Outcome, note: impl Into<String>) -> Self {
        Self {
            result,
            note: Some(note.into()),
            broken: false,
        }
    }
}

impl Runner {
    /// Takes a factory's folder to work in. Nothing starts before [`Runner::set_working`].
    /// `changed` is called when the work changed in a way no file shows.
    ///
    /// # Errors
    ///
    /// When the folder is not in a git repository with a commit, or something works there.
    pub fn open(folder: &Path, changed: Box<dyn Fn() + Send + Sync>) -> Result<Arc<Self>, String> {
        let folder = folder
            .canonicalize()
            .map_err(|e| format!("{}: {e}", folder.display()))?;
        git(&folder, &["rev-parse", "--verify", "-q", "HEAD"]).map_err(|_| {
            format!(
                "{} is not in a git repository with a commit: each package needs a copy of it",
                folder.display()
            )
        })?;
        if let Ok(factory) = Factory::load(&folder, None)
            && let Some(code) = &factory.repository
        {
            let code = folder.join(code);
            git(&code, &["rev-parse", "--verify", "-q", "HEAD"]).map_err(|_| {
                format!(
                    "`repository` names {}, which is not a git repository with a commit",
                    code.display()
                )
            })?;
        }
        let own = folder.join(".swarmit");
        let make = || -> std::io::Result<File> {
            fs::create_dir_all(own.join("running"))?;
            // Everything in it is only of use here.
            fs::write(own.join(".gitignore"), "*\n")?;
            File::create(own.join("lock"))
        };
        let lock = make().map_err(|e| format!("can't write in {}: {e}", own.display()))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(format!("another swarmit works in {}", folder.display()));
            }
            Err(TryLockError::Error(e)) => return Err(format!("{}: {e}", own.display())),
        }
        let runner = Arc::new(Self {
            folder,
            changed,
            state: Mutex::default(),
            _lock: lock,
        });
        runner.recover()?;
        let weak = Arc::downgrade(&runner);
        thread::spawn(move || {
            while let Some(runner) = weak.upgrade() {
                runner.start_what_can();
                drop(runner);
                thread::sleep(LOOK);
            }
        });
        Ok(runner)
    }

    /// Where its files are.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    fn state(&self) -> MutexGuard<'_, State> {
        // Each change of the state is whole, so a panic elsewhere doesn't spoil it.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn load(&self) -> Result<Factory, String> {
        Factory::load(&self.folder, None).map_err(|e| e.to_string())
    }

    fn mark(&self, package: &str) -> PathBuf {
        self.folder.join(".swarmit/running").join(package)
    }

    /// Settles what a swarmit that ended suddenly left: a step with no end in its log.
    fn recover(&self) -> Result<(), String> {
        let marks =
            fs::read_dir(self.folder.join(".swarmit/running")).map_err(|e| e.to_string())?;
        let marks: Vec<PathBuf> = marks.flatten().map(|entry| entry.path()).collect();
        if marks.is_empty() {
            return Ok(());
        }
        let factory = self.load()?;
        for mark in marks {
            let id = mark.file_name().unwrap_or_default().to_string_lossy();
            let package = factory.packages.iter().find(|p| p.id == *id);
            let step = package
                .filter(|p| p.status == Status::Running)
                .and_then(|p| factory.step_of(p));
            let still = child::left_behind(&mark, step.is_some_and(Step::is_final));
            if let Some(step) = step {
                let (result, note) = if step.is_final() {
                    let state = if still {
                        "it still goes on"
                    } else {
                        "nobody saw how it ended"
                    };
                    (
                        Outcome::Stopped,
                        format!(
                            "swarmit ended during \"{}\", which can't be undone, and {state}",
                            step.title
                        ),
                    )
                } else {
                    (Outcome::Retried, "swarmit ended during it".into())
                };
                log::add(
                    &self.folder,
                    &id,
                    &step.id,
                    result,
                    Some("swarmit"),
                    Some(&note),
                )?;
            }
            fs::remove_file(&mark).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Starts working, or starts nothing more. What runs goes on to the end of its step.
    pub fn set_working(self: &Arc<Self>, working: bool) {
        {
            let mut state = self.state();
            state.working = working;
            state.message = None;
        }
        (self.changed)();
    }

    /// How the work stands.
    pub fn standing(&self) -> Standing {
        let workers = self.load().map_or(0, |f| f.workers);
        let state = self.state();
        Standing {
            working: state.working,
            workers,
            going: state.going.keys().cloned().collect(),
            message: state.message.clone(),
            quota: state
                .quota
                .iter()
                .map(|(name, w)| Quota {
                    name: name.clone(),
                    used: w.used,
                    resets: Timestamp::from_second(w.resets)
                        .unwrap_or_default()
                        .to_string(),
                })
                .collect(),
        }
    }

    /// Ends everything, and returns once it has. A step that can't be undone is let finish.
    pub fn close(&self) {
        {
            let mut state = self.state();
            state.closing = true;
            let factory = self.load().ok();
            for (id, stop) in &state.going {
                let step = factory.as_ref().and_then(|f| {
                    let package = f.packages.iter().find(|p| p.id == *id)?;
                    f.step_of(package)
                });
                if !step.is_some_and(Step::is_final) {
                    stop.store(true, Ordering::Relaxed);
                }
            }
        }
        while !self.state().going.is_empty() {
            thread::sleep(Duration::from_millis(50));
        }
    }

    fn start_what_can(self: &Arc<Self>) {
        // One at a time, reading the files again between two: each that starts can hold
        // another back.
        while self.start_one() {
            (self.changed)();
        }
    }

    fn start_one(self: &Arc<Self>) -> bool {
        let mut state = self.state();
        if !state.working || state.closing {
            return false;
        }
        let Some(factory) = self.load().ok().filter(|f| !f.is_broken()) else {
            return false;
        };
        if state.going.len() >= factory.workers as usize {
            return false;
        }
        let now = Timestamp::now().as_second();
        let spent = |agent: &str| {
            let of = format!("{agent}, ");
            state
                .quota
                .iter()
                .any(|(name, w)| name.starts_with(&of) && w.used >= ENOUGH && w.resets > now)
        };
        let next = factory
            .packages
            .iter()
            .filter(|p| p.status == Status::Ready && !state.going.contains_key(&p.id))
            .filter_map(|p| Some((p, factory.step_of(p)?)))
            .filter(|(_, step)| {
                step.does != Does::Agent || factory.agent_of(step).is_some_and(|a| !spent(&a.id))
            })
            // What is begun first, then what most waits for.
            .max_by_key(|(p, _)| (p.step, p.longest, Reverse(p.id.clone())));
        let Some((package, step)) = next else {
            return false;
        };
        let by = match step.does {
            Does::Agent => factory.agent_of(step).map(|a| a.id.clone()),
            _ => None,
        };
        // In this order: a mark with no line is nothing, a line with no mark would be
        // someone else's work.
        let begin = fs::write(self.mark(&package.id), "")
            .map_err(|e| e.to_string())
            .and_then(|()| {
                log::add(
                    &self.folder,
                    &package.id,
                    &step.id,
                    Outcome::Started,
                    by.as_deref(),
                    None,
                )
            });
        if let Err(e) = begin {
            state.working = false;
            state.message = Some(e);
            return true;
        }
        let stop = Arc::new(AtomicBool::new(false));
        state.going.insert(package.id.clone(), stop.clone());
        let (id, step) = (package.id.clone(), step.clone());
        let runner = self.clone();
        drop(state);
        thread::spawn(move || runner.perform(&factory, &id, &step, by.as_deref(), &stop));
        true
    }

    fn perform(
        &self,
        factory: &Factory,
        id: &str,
        step: &Step,
        by: Option<&str>,
        stop: &AtomicBool,
    ) {
        let work = catch_unwind(AssertUnwindSafe(|| self.step(factory, id, step, stop)));
        let mut end = work
            .unwrap_or_else(|_| Err("swarmit itself failed here".into()))
            .unwrap_or_else(|e| End::new(Outcome::Stopped, e));
        let mut state = self.state();
        if state.closing && end.result == Outcome::Stopped && !step.is_final() {
            end = End::new(Outcome::Retried, "swarmit was stopped during it");
        }
        let written = log::add(
            &self.folder,
            id,
            &step.id,
            end.result,
            by,
            end.note.as_deref(),
        );
        if written.is_ok() {
            let _ = fs::remove_file(self.mark(id));
        }
        if let Err(e) = written {
            state.working = false;
            state.message = Some(e);
        } else if end.broken {
            state.working = false;
            state.message = end
                .note
                .map(|note| format!("{} can't work: {note}", by.unwrap_or("The agent")));
        }
        drop(state);
        self.tidy(id);
        self.state().going.remove(id);
        (self.changed)();
    }

    /// The copy a package is worked in: of the code, or of the factory's own files when its
    /// process changes the packages and those are kept apart.
    fn copy(&self, factory: &Factory, id: &str) -> Result<Copy, String> {
        match &factory.repository {
            Some(code) if !plans(factory, id) => {
                let code = self.folder.join(code);
                Copy::describe(&self.folder, &code, factory.base.as_deref(), id)
            }
            // `base` is a branch of the code, which may have no namesake here.
            Some(_) => Copy::describe(&self.folder, &self.folder, None, id),
            None => Copy::describe(&self.folder, &self.folder, factory.base.as_deref(), id),
        }
    }

    /// Takes a finished package's copy away.
    fn tidy(&self, id: &str) {
        let Ok(factory) = self.load() else { return };
        let done = factory
            .packages
            .iter()
            .any(|p| p.id == id && p.status == Status::Done);
        if done && let Ok(copy) = self.copy(&factory, id) {
            copy.remove();
            let _ = fs::remove_file(self.prepared(id));
        }
    }

    fn prepared(&self, id: &str) -> PathBuf {
        self.folder
            .join(".swarmit/work")
            .join(format!("{id}.prepared"))
    }

    fn step(
        &self,
        factory: &Factory,
        id: &str,
        step: &Step,
        stop: &AtomicBool,
    ) -> Result<End, String> {
        let package = factory
            .packages
            .iter()
            .find(|p| p.id == id)
            .ok_or("the package is gone")?;
        let process = factory
            .processes
            .iter()
            .find(|p| p.id == package.process)
            .ok_or("its process is gone")?;
        let recorder = Recorder::new(&self.folder, id, &step.id)
            .map_err(|e| format!("can't keep a record: {e}"))?;
        let copy = self.copy(factory, id)?;
        let work = Work {
            runner: self,
            factory,
            package,
            step,
            copy: &copy,
            recorder: &recorder,
            stop,
        };

        if copy.make()? {
            let _ = fs::remove_file(self.prepared(id));
        }
        // What prepares the code has nothing to prepare among plans.
        let apart = factory.repository.is_some() && process.plans;
        if let Some(setup) = factory.setup.as_ref().filter(|_| !apart)
            && !self.prepared(id).exists()
        {
            recorder.add(Kind::Note, format!("Preparing the copy: {setup}"));
            let (ending, tail) = work.shell(setup, None)?;
            if !matches!(ending, Ending::Code(0)) {
                let how = describe(&ending, step, &tail);
                return Ok(End::new(
                    Outcome::Stopped,
                    format!("`{setup}` could not prepare the copy. {how}"),
                ));
            }
            fs::write(self.prepared(id), "").map_err(|e| e.to_string())?;
        }
        let end = match step.does {
            Does::Agent => work.agent(process),
            Does::Command => work.command(),
            Does::Human => Err("a person does this step".into()),
        }?;
        if let Some(note) = &end.note {
            recorder.add(Kind::Note, note.lines().next().unwrap_or_default());
        }
        Ok(end)
    }

    /// Does what a person says of a package.
    ///
    /// # Errors
    ///
    /// When the package is not where that makes sense, which can be because it moved since
    /// the person looked.
    pub fn act(&self, id: &str, act: Act) -> Result<(), String> {
        let state = self.state();
        let factory = self.load()?;
        let package = factory
            .packages
            .iter()
            .find(|p| p.id == id)
            .ok_or_else(|| format!("no package is named \"{id}\""))?;
        let step = factory.step_of(package).ok_or("it is done")?;
        let when = |status: Status, words: &str| {
            if package.status == status {
                Ok(())
            } else {
                Err(format!("it {words}"))
            }
        };
        let (result, note) = match act {
            Act::Approve { note } => {
                when(Status::Waiting, "waits for no approval now")?;
                (Outcome::Passed, note)
            }
            Act::Back { note } => {
                if !matches!(package.status, Status::Waiting | Status::Stuck) {
                    return Err("it waits for no answer now".into());
                }
                if note.trim().is_empty() {
                    return Err("say what must be put right".into());
                }
                (Outcome::Failed, Some(note))
            }
            Act::Retry { note } => {
                when(Status::Stuck, "is not stuck")?;
                (Outcome::Retried, note)
            }
            Act::Happened => {
                when(Status::Stuck, "is not stuck")?;
                if !step.is_final() {
                    return Err("this step can simply be tried again".into());
                }
                (
                    Outcome::Passed,
                    Some("checked by hand: it did happen".into()),
                )
            }
            Act::Pause { note } => {
                if package.status == Status::Paused {
                    return Err("it is paused already".into());
                }
                (Outcome::Paused, note)
            }
            Act::Resume => {
                when(Status::Paused, "is not paused")?;
                let last = package
                    .log
                    .iter()
                    .rev()
                    .find(|e| matches!(e.result, Outcome::Paused | Outcome::Resumed));
                // Its own file can say `paused` too.
                write::unpause(&self.folder, id)?;
                if last.is_none_or(|e| e.result == Outcome::Resumed) {
                    drop(state);
                    (self.changed)();
                    return Ok(());
                }
                (Outcome::Resumed, None)
            }
            Act::Stop => {
                let stop = state.going.get(id).ok_or("nothing runs on it now")?;
                stop.store(true, Ordering::Relaxed);
                return Ok(());
            }
        };
        let by = git(&self.folder, &["config", "user.name"]).unwrap_or_else(|_| "you".into());
        log::add(
            &self.folder,
            id,
            &step.id,
            result,
            Some(&by),
            note.as_deref(),
        )?;
        drop(state);
        self.tidy(id);
        (self.changed)();
        Ok(())
    }

    /// What a package changes, or what it changed when it landed.
    ///
    /// # Errors
    ///
    /// When git can't say.
    pub fn change(&self, id: &str) -> Result<Change, String> {
        let factory = self.load()?;
        if !factory.packages.iter().any(|p| p.id == id) {
            return Err(format!("no package is named \"{id}\""));
        }
        let copy = self.copy(&factory, id)?;
        copy.change(id)
            .map(|(patch, files)| Change { files, patch })
    }

    /// The runs of a package, oldest first.
    pub fn runs(&self, package: &str) -> Vec<Run> {
        // A name from outside: only one that a package has.
        let known = self
            .load()
            .is_ok_and(|f| f.packages.iter().any(|p| p.id == package));
        if known {
            runs::list(&self.folder, package)
        } else {
            Vec::new()
        }
    }

    /// The lines of a run, from the one numbered `from`.
    pub fn lines(&self, package: &str, run: &str, from: usize) -> Option<Vec<Line>> {
        self.runs(package)
            .iter()
            .any(|r| r.id == run)
            .then(|| runs::read(&self.folder, package, run, from))?
    }
}

/// A step under way.
struct Work<'a> {
    runner: &'a Runner,
    factory: &'a Factory,
    package: &'a Package,
    step: &'a Step,
    copy: &'a Copy,
    recorder: &'a Recorder,
    stop: &'a AtomicBool,
}

impl Work<'_> {
    /// Runs a program in the package's copy. Only the target a command acts on, if any,
    /// gives it secrets.
    fn run(
        &self,
        mut command: Command,
        input: &str,
        target: Option<&str>,
        hear: &(dyn Fn(bool, &str) + Sync),
    ) -> Result<Ending, String> {
        for other in &self.factory.targets {
            if target != Some(other.id.as_str()) {
                for secret in &other.secrets {
                    let shared = self
                        .factory
                        .targets
                        .iter()
                        .any(|t| target == Some(t.id.as_str()) && t.secrets.contains(secret));
                    if !shared {
                        command.env_remove(secret);
                    }
                }
            }
        }
        // `swarmit land` in a process means this very program.
        let own = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf));
        let path = std::env::var_os("PATH").unwrap_or_default();
        if let Ok(path) = std::env::join_paths(own.into_iter().chain(std::env::split_paths(&path)))
        {
            command.env("PATH", path);
        }
        command
            .current_dir(&self.copy.folder)
            .env("SWARMIT_ROOT", &self.runner.folder)
            .env("SWARMIT_REPOSITORY", &self.copy.repository)
            .env("SWARMIT_PACKAGE", &self.package.id)
            .env("SWARMIT_TITLE", &self.package.title)
            .env("SWARMIT_BASE", &self.copy.base)
            .env("CI", "true")
            .env("NO_COLOR", "1");
        let limit = Duration::from_secs(u64::from(self.step.minutes) * 60);
        child::run(
            command,
            input,
            limit,
            self.stop,
            &self.runner.mark(&self.package.id),
            hear,
        )
    }

    /// Runs a command line, keeping what it prints. Gives the last lines too.
    fn shell(&self, line: &str, target: Option<&str>) -> Result<(Ending, Vec<String>), String> {
        let tail = Mutex::new(VecDeque::new());
        let ending = self.run(shell(line), "", target, &|_, text| {
            let text = plain(text);
            if let Ok(mut tail) = tail.lock() {
                tail.push_back(text.clone());
                if tail.len() > 40 {
                    tail.pop_front();
                }
            }
            self.recorder.add(Kind::Output, text);
        })?;
        let tail = tail.into_inner().unwrap_or_else(PoisonError::into_inner);
        Ok((
            ending,
            tail.into_iter().filter(|l| !l.trim().is_empty()).collect(),
        ))
    }

    fn command(&self) -> Result<End, String> {
        let line = self.step.run.as_deref().ok_or("the step has no command")?;
        self.recorder.add(Kind::Note, line);
        let target = self.step.target.as_deref();
        let (ending, tail) = self.shell(line, target)?;
        let mut note = match ending {
            Ending::Code(0) => {
                let last = tail.last().filter(|l| l.chars().count() <= 200).cloned();
                return Ok(End {
                    result: Outcome::Passed,
                    note: last,
                    broken: false,
                });
            }
            Ending::Stopped => return Ok(End::new(Outcome::Stopped, "a person stopped it")),
            Ending::Code(ASK) => return Ok(End::new(Outcome::Stopped, tail.join("\n"))),
            _ => describe(&ending, self.step, &tail),
        };
        if self.step.effect == Effect::Reversible
            && let Some(rollback) = &self.step.rollback
        {
            self.recorder
                .add(Kind::Note, format!("Undoing it: {rollback}"));
            let (undone, tail) = self.shell(rollback, target)?;
            if !matches!(undone, Ending::Code(0)) {
                // The world is in neither state: no agent should go on from there.
                let how = describe(&undone, self.step, &tail);
                return Ok(End::new(
                    Outcome::Stopped,
                    format!(
                        "it failed, and `{rollback}` could not undo it. {how}\n\nThe failure itself: {note}"
                    ),
                ));
            }
            note.push_str("\n\nIt was undone.");
        }
        Ok(End::new(Outcome::Failed, note))
    }

    fn agent(&self, process: &Process) -> Result<End, String> {
        let (step, package, copy) = (self.step, self.package, self.copy);
        let agent = self
            .factory
            .agent_of(step)
            .ok_or("no agent does this step")?;
        let role = step.role.as_deref().ok_or("the step has no role")?;
        let role = fs::read_to_string(self.runner.folder.join(role))
            .map_err(|e| format!("can't read {role}: {e}"))?;

        copy.reset("HEAD")?;
        let before = copy.head()?;
        let conflicts = if step.changes {
            copy.follow_base()?
        } else {
            Vec::new()
        };
        let task = agent::task(&role, package, process, step, &copy.base, &conflicts);

        let answer = Mutex::new(String::new());
        let broken = Mutex::new(None);
        let ending = self.run(agent::command(agent, step), &task, None, &|out, line| {
            if !out {
                self.recorder.add(Kind::Output, plain(line));
                return;
            }
            for heard in agent::hear(agent, line) {
                match heard {
                    Heard::Line(Kind::Tool, text) => {
                        // Every path would begin with the same long folder.
                        let top = format!("{}/", copy.top.display());
                        self.recorder.add(Kind::Tool, text.replace(&top, ""));
                    }
                    Heard::Line(kind, text) => self.recorder.add(kind, text),
                    Heard::Answer(text) => {
                        if let Ok(mut answer) = answer.lock() {
                            answer.push_str(&text);
                            answer.push('\n');
                        }
                    }
                    Heard::Broken(text) => {
                        if let Ok(mut broken) = broken.lock() {
                            *broken = Some(text);
                        }
                    }
                    Heard::Windows(windows) => self.runner.used(&agent.id, windows),
                }
            }
        })?;
        let answer = answer.into_inner().unwrap_or_else(PoisonError::into_inner);
        let broken = broken.into_inner().unwrap_or_else(PoisonError::into_inner);
        match ending {
            Ending::Stopped => {
                copy.reset(&before)?;
                return Ok(End::new(Outcome::Stopped, "a person stopped it"));
            }
            Ending::TooLong => {
                copy.reset(&before)?;
                return Ok(End::new(Outcome::Failed, describe(&ending, step, &[])));
            }
            Ending::Code(code) if broken.is_some() || code != 0 => {
                copy.reset(&before)?;
                let why = broken.unwrap_or_else(|| format!("its program ended with code {code}"));
                return Ok(End {
                    broken: true,
                    ..End::new(Outcome::Stopped, why)
                });
            }
            Ending::Code(_) => {}
        }

        let verdict = agent::verdict(&answer);
        if !step.changes {
            copy.reset(&before)?;
        } else if let Some(wrong) = self.keep(&before, &conflicts, verdict.commit.as_deref())? {
            return Ok(End::new(Outcome::Failed, wrong));
        }
        Ok(End::new(verdict.result, verdict.note))
    }

    /// Commits what the agent made, or throws it away and says why.
    fn keep(
        &self,
        before: &str,
        conflicts: &[String],
        message: Option<&str>,
    ) -> Result<Option<String>, String> {
        let changed = self.copy.gather()?;
        let outside: Vec<_> = changed
            .into_iter()
            .filter(|f| !allows(&self.package.touches, f))
            .collect();
        let wrong = if outside.is_empty() {
            let left = self.copy.unsettled(conflicts);
            (!left.is_empty()).then(|| format!("It left conflicts in {}", left.join(", ")))
        } else {
            Some(format!(
                "It changed what this package may not, so all of it was thrown away: {}",
                outside.join(", ")
            ))
        };
        if wrong.is_some() {
            self.copy.reset(before)?;
            return Ok(wrong);
        }
        // The project's own hooks can refuse a commit, and the agent can put that right.
        Ok(self
            .copy
            .commit(message.unwrap_or(&self.package.title))
            .err()
            .map(|e| format!("The commit was refused: {e}")))
    }
}

impl Runner {
    fn used(&self, agent: &str, windows: Vec<Window>) {
        let mut state = self.state();
        for window in windows {
            state
                .quota
                .insert(format!("{agent}, {}", window.name), window);
        }
    }
}

/// Whether a package's process changes the packages themselves.
fn plans(factory: &Factory, id: &str) -> bool {
    let package = factory.packages.iter().find(|p| p.id == id);
    package.is_some_and(|package| {
        let mut processes = factory.processes.iter();
        processes.any(|p| p.id == package.process && p.plans)
    })
}

/// How a command ended, in words, with the last it printed.
fn describe(ending: &Ending, step: &Step, tail: &[String]) -> String {
    let how = match ending {
        Ending::TooLong => format!("It took more than {} minutes and was ended", step.minutes),
        Ending::Stopped => "A person stopped it".into(),
        // A few words from the program say more than its code.
        Ending::Code(_) if !tail.is_empty() && tail.len() <= 3 => return tail.join("\n"),
        Ending::Code(code) => format!("It ended with code {code}"),
    };
    if tail.is_empty() {
        how
    } else {
        format!("{how}:\n{}", tail.join("\n"))
    }
}

/// A line without the codes that colour a terminal.
fn plain(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
        } else if chars.next() == Some('[') {
            chars.by_ref().find(char::is_ascii_alphabetic);
        }
    }
    out
}
