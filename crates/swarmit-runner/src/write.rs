//! Writing new packages.

use crate::log;
use serde::Deserialize;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Write as _};
use std::path::Path;
use swarmit_core::{Factory, Outcome, Status};
use toml_edit::{Array, DocumentMut, value};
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
    known(&factory, draft)?;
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

/// Refuses a package that names what doesn't exist.
fn known(factory: &Factory, draft: &Draft) -> Result<(), String> {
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
    Ok(())
}

/// Changes a package's file as a person asked, and leaves the rest of it as it is. `was` is
/// what they saw: the file may have changed since in their editor.
///
/// # Errors
///
/// When it changed since, when it is too late to, or when it names something that doesn't
/// exist.
pub fn edit(folder: &Path, id: &str, was: &Draft, draft: &Draft) -> Result<(), String> {
    let factory = Factory::load(folder, None).map_err(|e| e.to_string())?;
    let package = factory
        .packages
        .iter()
        .find(|p| p.id == id)
        .ok_or_else(|| format!("no package is named \"{id}\""))?;
    match package.status {
        Status::Done => return Err("it is done: write a new package instead".into()),
        Status::Running => return Err("a step of it runs now: stop it first".into()),
        _ => {}
    }
    if package.title != was.title
        || package.body.trim() != was.body.trim()
        || package.needs != was.needs
        || package.touches != was.touches
    {
        return Err("its file changed since you opened this page: load it again".into());
    }
    if draft.title.trim().is_empty() {
        return Err("give it a title".into());
    }
    if draft.needs.iter().any(|need| need == id) {
        return Err("it can't need itself".into());
    }
    known(&factory, draft)?;
    let process = draft.process.as_ref().filter(|p| **p != package.process);
    if process.is_some() && !package.log.is_empty() {
        return Err("it has begun its process: it can't take another".into());
    }
    rewrite(folder, id, |head| {
        head["title"] = value(draft.title.trim());
        if draft.needs != was.needs {
            head["needs"] = value(draft.needs.iter().collect::<Array>());
        }
        if draft.touches != was.touches {
            head["touches"] = value(draft.touches.iter().collect::<Array>());
        }
        if let Some(process) = process {
            head["process"] = value(process);
        }
        (draft.body.trim() != was.body.trim()).then(|| draft.body.trim().to_owned())
    })
}

/// Takes `paused` out of a package's file.
pub(crate) fn unpause(folder: &Path, id: &str) -> Result<(), String> {
    rewrite(folder, id, |head| {
        head.remove("paused");
        None
    })
}

/// Changes the head of a package's file, and its text if a new one is given. The order and
/// the comments of the head stay.
fn rewrite(
    folder: &Path,
    id: &str,
    change: impl FnOnce(&mut DocumentMut) -> Option<String>,
) -> Result<(), String> {
    let path = Factory::packages_folder(folder).join(format!("{id}.md"));
    let fail = |e: io::Error| format!("can't change {}: {e}", path.display());
    let file = fs::read_to_string(&path).map_err(fail)?;
    let (head, body) = file
        .strip_prefix("+++")
        .and_then(|rest| rest.split_once("\n+++"))
        .ok_or("its file has no head between two lines of +++")?;
    let mut head: DocumentMut = format!("{}\n", head.trim_start())
        .parse()
        .map_err(|e| format!("{e}"))?;
    let new = change(&mut head).map(|text| format!("\n\n{text}\n"));
    let text = format!("+++\n{head}+++{}", new.as_deref().unwrap_or(body));
    if text == file {
        return Ok(());
    }
    // Whole or not at all: a file cut short would lose the person's plan.
    let beside = path.with_extension("md.new");
    fs::write(&beside, text).map_err(fail)?;
    fs::rename(&beside, &path).map_err(fail)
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
