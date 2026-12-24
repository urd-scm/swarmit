//! The log beside a package's file: one line of JSON for each thing that happened, only ever
//! added to. The file itself stays the person's.

use jiff::Timestamp;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use swarmit_core::{Factory, Outcome};

#[derive(Serialize)]
struct Line<'a> {
    at: String,
    step: &'a str,
    result: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    by: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'a str>,
}

/// Adds a line, and returns once it is on the disk: what follows may not be undone.
pub(crate) fn add(
    folder: &Path,
    package: &str,
    step: &str,
    result: Outcome,
    by: Option<&str>,
    note: Option<&str>,
) -> Result<(), String> {
    let path = Factory::packages_folder(folder).join(format!("{package}.jsonl"));
    let line = Line {
        at: now(),
        step,
        result,
        by,
        note: note.map(str::trim).filter(|n| !n.is_empty()),
    };
    let write = || -> io::Result<()> {
        let mut text = serde_json::to_string(&line)?;
        // A line cut short by a full disk must not swallow this one.
        if fs::read(&path).is_ok_and(|bytes| bytes.last().is_some_and(|b| *b != b'\n')) {
            text.insert(0, '\n');
        }
        text.push('\n');
        let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    };
    write().map_err(|e| format!("can't write {}: {e}", path.display()))
}

pub(crate) fn now() -> String {
    // To the second is enough to read, but two entries in one second need their order.
    let now = Timestamp::now();
    now.round(jiff::Unit::Millisecond)
        .unwrap_or(now)
        .to_string()
}
