//! Writing new packages.

use crate::log;
use serde::Deserialize;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::Path;
use swarmit_core::{Factory, Outcome};
use ts_rs::TS;

/// A package to write.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Draft {
    /// Its title.
    pub title: String,
    /// The plan.
    pub body: String,
    /// The packages it can't start without.
    pub needs: Vec<String>,
    /// The paths it may change.
    pub touches: Vec<String>,
    /// The process it follows; the project's rules choose, if none.
    pub process: Option<String>,
}

/// Writes a package's file and gives its name.
///
/// # Errors
///
/// When the package names something that doesn't exist, or can't be written.
pub fn create(folder: &Path, draft: &Draft) -> Result<String, String> {
    let factory = Factory::load(folder, None).map_err(|e| e.to_string())?;
    let title = draft.title.trim();
    let slug = slug(title);
    if slug.is_empty() {
        return Err("give it a title".into());
    }
    if let Some(need) = draft
        .needs
        .iter()
        .find(|need| !factory.packages.iter().any(|p| p.id == **need))
    {
        return Err(format!("no package is named \"{need}\""));
    }
    if let Some(process) = draft
        .process
        .as_ref()
        .filter(|name| !factory.processes.iter().any(|p| p.id == **name))
    {
        return Err(format!("no process is named \"{process}\""));
    }
    let text = |value: &str| toml::Value::from(value).to_string();
    let list = |values: &[String]| toml::Value::from(values.to_vec()).to_string();
    let mut file = format!("+++\ntitle = {}\n", text(title));
    if let Some(process) = &draft.process {
        let _ = writeln!(file, "process = {}", text(process));
    }
    let _ = write!(
        file,
        "needs = {}\ntouches = {}\n+++\n\n{}\n",
        list(&draft.needs),
        list(&draft.touches),
        draft.body.trim()
    );

    let packages = Factory::packages_folder(folder);
    fs::create_dir_all(&packages).map_err(|e| e.to_string())?;
    let mut id = slug.clone();
    let mut number = 1;
    loop {
        let path = packages.join(format!("{id}.md"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut out) => {
                out.write_all(file.as_bytes()).map_err(|e| e.to_string())?;
                return Ok(id);
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                number += 1;
                id = format!("{slug}-{number}");
            }
            Err(e) => return Err(format!("can't write {}: {e}", path.display())),
        }
    }
}

/// Proposes the package a signal opens. It waits for a person to accept it: the world may
/// not put agents to work.
///
/// # Errors
///
/// When there is no such signal, or the package can't be written.
pub fn signal(folder: &Path, name: &str, title: &str, body: &str) -> Result<String, String> {
    let factory = Factory::load(folder, None).map_err(|e| e.to_string())?;
    let signal = factory
        .signals
        .iter()
        .find(|s| s.id == name)
        .ok_or_else(|| format!("factory.toml has no [signal.{name}]"))?;
    let process = factory.processes.iter().find(|p| p.id == signal.opens);
    let first = process
        .and_then(|p| p.steps.first())
        .ok_or("its process has no step")?;
    let id = create(
        folder,
        &Draft {
            title: title.into(),
            body: body.into(),
            process: Some(signal.opens.clone()),
            ..Draft::default()
        },
    )?;
    let note = format!("proposed by the signal \"{name}\"");
    log::add(
        folder,
        &id,
        &first.id,
        Outcome::Paused,
        Some(name),
        Some(&note),
    )?;
    Ok(id)
}

fn slug(title: &str) -> String {
    let mut slug = String::new();
    for c in title.to_lowercase().chars() {
        if c.is_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
        if slug.len() >= 48 {
            break;
        }
    }
    slug.trim_end_matches('-').into()
}
