//! What each run of a step said, kept in `.swarmit/runs`: to watch, and to understand later.

use crate::log::now;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use ts_rs::TS;

/// One thing said during a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Line {
    /// When, in UTC.
    pub at: String,
    /// What it is.
    pub kind: Kind,
    /// Its words.
    pub text: String,
}

/// What a line of a run is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Kind {
    /// The agent says something.
    Say,
    /// The agent does something.
    Tool,
    /// A command printed it.
    Output,
    /// swarmit says it.
    Note,
}

/// A run of a step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Run {
    /// Its name: a number, then the step.
    pub id: String,
    /// The step.
    pub step: String,
}

fn folder(root: &Path, package: &str) -> PathBuf {
    root.join(".swarmit/runs").join(package)
}

/// The runs of a package, oldest first.
pub(crate) fn list(root: &Path, package: &str) -> Vec<Run> {
    let mut runs: Vec<Run> = fs::read_dir(folder(root, package))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let id = entry.path().file_stem()?.to_string_lossy().into_owned();
            let step = id.split_once('-')?.1.to_owned();
            Some(Run { id, step })
        })
        .collect();
    runs.sort_by(|a, b| a.id.cmp(&b.id));
    runs
}

/// The lines of a run from the one numbered `from`.
pub(crate) fn read(root: &Path, package: &str, run: &str, from: usize) -> Option<Vec<Line>> {
    // Only a run that is listed: the name came from outside.
    let run = list(root, package).into_iter().find(|r| r.id == run)?;
    let file = File::open(folder(root, package).join(format!("{}.jsonl", run.id))).ok()?;
    let lines = BufReader::new(file).lines().map_while(Result::ok);
    // The last line may be half written: it is read next time.
    Some(
        lines
            .skip(from)
            .map_while(|line| serde_json::from_str(&line).ok())
            .collect(),
    )
}

/// Where a run is being written.
pub(crate) struct Recorder(Mutex<File>);

impl Recorder {
    pub(crate) fn new(root: &Path, package: &str, step: &str) -> io::Result<Self> {
        let folder = folder(root, package);
        fs::create_dir_all(&folder)?;
        let number = list(root, package)
            .last()
            .and_then(|r| r.id.split_once('-')?.0.parse::<u32>().ok())
            .unwrap_or(0);
        let path = folder.join(format!("{:04}-{step}.jsonl", number + 1));
        let file = OpenOptions::new()
            .create_new(true)
            .append(true)
            .open(path)?;
        Ok(Self(Mutex::new(file)))
    }

    /// Adds a line. A run is worth more than its record, so a failure to write is let go.
    pub(crate) fn add(&self, kind: Kind, text: impl Into<String>) {
        let line = Line {
            at: now(),
            kind,
            text: text.into(),
        };
        if let (Ok(mut file), Ok(text)) = (self.0.lock(), serde_json::to_string(&line)) {
            let _ = file.write_all(format!("{text}\n").as_bytes());
        }
    }
}
