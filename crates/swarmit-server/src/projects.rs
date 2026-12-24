//! The projects served. They can be opened, started and closed while the server runs.

use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use swarmit_core::{Factory, Status};
use swarmit_runner::{NewProject, Runner};
use tokio::sync::broadcast;
use ts_rs::TS;

/// A project served.
#[derive(Clone)]
pub(crate) struct Project {
    /// Its name in addresses.
    pub(crate) id: String,
    /// Where its files are.
    pub(crate) folder: PathBuf,
    /// Its worker, unless swarmit only shows.
    pub(crate) runner: Option<Arc<Runner>>,
}

/// A project, as the list of them shows it.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct Listed {
    /// Its name in addresses.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is.
    pub about: String,
    /// Where its files are.
    pub folder: String,
    /// Where each of its packages stands.
    pub packages: Vec<Status>,
    /// Whether steps are started as they become ready.
    pub working: bool,
    /// Why its file can't be read.
    pub error: Option<String>,
}

/// A folder a person could choose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Folder {
    /// Its whole path.
    pub path: String,
    /// Whether it has a `factory.toml`.
    pub factory: bool,
}

/// The projects served, the key a person needs to act, and who hears of changes.
pub struct Projects {
    all: RwLock<Vec<Project>>,
    /// What the address swarmit prints holds; empty when it only shows.
    pub(crate) key: String,
    /// The name of a project that changed, or nothing when the list did.
    pub(crate) changes: broadcast::Sender<String>,
    /// The file that remembers which projects are open.
    memory: Option<PathBuf>,
}

impl Projects {
    /// No project yet. With an empty `key` they are only shown. `memory` is the file that
    /// remembers which are open.
    pub fn new(key: String, memory: Option<PathBuf>) -> Self {
        Self {
            all: RwLock::default(),
            key,
            changes: broadcast::channel(64).0,
            memory,
        }
    }

    /// The folders open the last time.
    pub fn remembered(&self) -> Vec<PathBuf> {
        let text = self
            .memory
            .as_ref()
            .and_then(|m| fs::read_to_string(m).ok());
        text.iter()
            .flat_map(|t| t.lines())
            .map(PathBuf::from)
            .collect()
    }

    fn remember(&self) {
        let Some(memory) = &self.memory else { return };
        let mut text = String::new();
        for project in self.all() {
            text.push_str(&project.folder.to_string_lossy());
            text.push('\n');
        }
        // A list that can't be kept is a convenience lost, not a failure of the project.
        if let Some(folder) = memory.parent() {
            let _ = fs::create_dir_all(folder);
        }
        let _ = fs::write(memory, text);
    }

    pub(crate) fn all(&self) -> Vec<Project> {
        let all = self.all.read().unwrap_or_else(PoisonError::into_inner);
        all.clone()
    }

    pub(crate) fn get(&self, id: &str) -> Option<Project> {
        self.all().into_iter().find(|p| p.id == id)
    }

    /// Opens a project's folder and gives its name in addresses: the folder's own, numbered
    /// if taken.
    ///
    /// # Errors
    ///
    /// When it has no `factory.toml`, or can't be worked in.
    pub fn open(&self, folder: &Path) -> Result<String, String> {
        if !folder.join("factory.toml").is_file() {
            return Err(format!(
                "{} has no factory.toml: start a project there first",
                folder.display()
            ));
        }
        let folder = folder
            .canonicalize()
            .map_err(|e| format!("{}: {e}", folder.display()))?;
        let mut all = self.all.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(open) = all.iter().find(|p| p.folder == folder) {
            return Ok(open.id.clone());
        }
        let name = folder
            .file_name()
            .map_or("factory".into(), |n| n.to_string_lossy().into_owned());
        let mut id = name.clone();
        let mut number = 1;
        while all.iter().any(|p| p.id == id) {
            number += 1;
            id = format!("{name}-{number}");
        }
        let runner = if self.key.is_empty() {
            None
        } else {
            let (changes, told) = (self.changes.clone(), id.clone());
            let tell = Box::new(move || {
                // Nobody listening is no failure.
                let _ = changes.send(told.clone());
            });
            Some(Runner::open(&folder, tell)?)
        };
        all.push(Project {
            id: id.clone(),
            folder,
            runner,
        });
        drop(all);
        self.remember();
        let _ = self.changes.send(String::new());
        Ok(id)
    }

    pub(crate) fn start(&self, mut new: NewProject) -> Result<String, String> {
        let folder = whole(&new.folder)?;
        new.repository = match new.repository.filter(|r| !r.trim().is_empty()) {
            Some(code) => Some(whole(&code)?.to_string_lossy().into_owned()),
            None => None,
        };
        swarmit_runner::start(&folder, &new)?;
        self.open(&folder)
    }

    /// Takes a project off the list. Its files stay as they are.
    pub(crate) fn close(&self, id: &str) -> Result<(), String> {
        let project = self.get(id).ok_or("it is not open")?;
        if let Some(runner) = &project.runner {
            runner.set_working(false);
            if !runner.standing().going.is_empty() {
                return Err(
                    "a step still runs. Nothing new starts: close it once that ends".into(),
                );
            }
            runner.close();
        }
        let mut all = self.all.write().unwrap_or_else(PoisonError::into_inner);
        all.retain(|p| p.id != id);
        drop(all);
        self.remember();
        let _ = self.changes.send(String::new());
        Ok(())
    }

    /// Starts the work of every project.
    pub fn work(&self) {
        for project in self.all() {
            if let Some(runner) = project.runner {
                runner.set_working(true);
            }
        }
    }

    /// Ends what runs in every project, and returns once it has.
    pub fn end(&self) {
        let runners: Vec<_> = self.all().into_iter().filter_map(|p| p.runner).collect();
        std::thread::scope(|scope| {
            for runner in &runners {
                scope.spawn(|| runner.close());
            }
        });
    }

    pub(crate) fn list(&self) -> Vec<Listed> {
        let listed = self.all().into_iter().map(|project| {
            // One whose file is broken is still listed, so that its page can say why.
            let (factory, error) = match Factory::load(&project.folder, None) {
                Ok(factory) => (Some(factory), None),
                Err(e) => (None, Some(e.to_string())),
            };
            Listed {
                name: factory
                    .as_ref()
                    .map_or_else(|| project.id.clone(), |f| f.name.clone()),
                about: factory
                    .as_ref()
                    .map_or_else(String::new, |f| f.about.clone()),
                packages: factory
                    .iter()
                    .flat_map(|f| f.packages.iter().map(|p| p.status))
                    .collect(),
                folder: project.folder.to_string_lossy().into_owned(),
                working: project.runner.is_some_and(|r| r.standing().working),
                id: project.id,
                error,
            }
        });
        listed.collect()
    }
}

/// The whole path a person means: `~` is their own folder, and nothing is relative to where
/// swarmit happened to start.
pub(crate) fn whole(path: &str) -> Result<PathBuf, String> {
    let path = path.trim();
    let whole = match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            let home = std::env::var_os("HOME").ok_or("there is no home folder")?;
            PathBuf::from(home).join(rest.trim_start_matches('/'))
        }
        _ => PathBuf::from(path),
    };
    if whole.is_absolute() {
        Ok(whole)
    } else {
        Err("give the whole path of the folder, from / or from ~".into())
    }
}

/// The folders whose path begins so.
pub(crate) fn folders(begins: &str) -> Vec<Folder> {
    let slash = if begins.trim().is_empty() {
        "~/"
    } else {
        begins
    };
    let Ok(path) = whole(slash) else {
        return Vec::new();
    };
    let (parent, start) = if slash.ends_with('/') || slash == "~" {
        (path.as_path(), String::new())
    } else {
        let start = path.file_name().unwrap_or_default().to_string_lossy();
        (path.parent().unwrap_or(&path), start.to_lowercase())
    };
    let mut found: Vec<Folder> = fs::read_dir(parent)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().is_dir())
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            name.starts_with(&start) && (start.starts_with('.') || !name.starts_with('.'))
        })
        .map(|entry| Folder {
            factory: entry.path().join("factory.toml").is_file(),
            path: entry.path().to_string_lossy().into_owned(),
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found.truncate(100);
    found
}
