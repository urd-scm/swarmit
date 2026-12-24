//! Starting a project: a template's files, in a git repository.

use crate::git::git;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::{fmt::Write as _, fs, io};
use swarmit_core::templates::TEMPLATES;
use toml_edit::{DocumentMut, value};
use ts_rs::TS;

/// A project to start.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NewProject {
    /// The folder of its plans, made if it doesn't exist.
    pub folder: String,
    /// Its name.
    pub name: String,
    /// The template it starts from.
    pub template: String,
    /// The folder of its code, when that is another.
    pub repository: Option<String>,
}

/// Starts a project: writes its files, makes a git repository of its folder unless it is in
/// one, and commits these files alone.
///
/// # Errors
///
/// When a file is already there, or git refuses.
pub fn start(folder: &Path, new: &NewProject) -> Result<(), String> {
    let name = new.name.trim();
    if name.is_empty() {
        return Err("give it a name".into());
    }
    if let Some(code) = &new.repository {
        let code = Path::new(code);
        git(code, &["rev-parse", "--verify", "-q", "HEAD"]).map_err(|_| {
            let code = code.display();
            format!("{code} is not a git repository with a commit")
        })?;
    }
    let files = init(folder, &new.template, |text| {
        let mut file: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
        file["project"]["name"] = value(name);
        if let Some(code) = &new.repository {
            file["project"]["repository"] = value(code);
        }
        Ok(file.to_string())
    })?;
    let commit = || -> Result<(), String> {
        // A repository that ignores this folder would never keep its plans.
        let ignored = git(folder, &["check-ignore", "-q", "."]).is_ok();
        if ignored || git(folder, &["rev-parse", "--git-dir"]).is_err() {
            git(folder, &["init", "-q", "-b", "main"])?;
        }
        let files: Vec<_> = files.iter().map(|f| f.to_string_lossy()).collect();
        let with = |words: &[&str]| {
            let mut all = words.to_vec();
            all.extend(files.iter().map(AsRef::<str>::as_ref));
            git(folder, &all).map(drop)
        };
        with(&["add", "--"])?;
        // Only these: what the person had prepared for a commit of theirs stays so.
        with(&["commit", "-q", "-m", "Add a factory", "--"])
    };
    commit().map_err(|e| {
        format!("its files are written, but git could not keep them: {e}. Commit them, then open the folder")
    })
}

/// Writes a template's files in a folder, and gives their paths from it. `change` has a last
/// word on `factory.toml`.
///
/// # Errors
///
/// When there is no such template, or one of its files is already there.
pub fn init(
    folder: &Path,
    name: &str,
    change: impl Fn(&str) -> Result<String, String>,
) -> Result<Vec<PathBuf>, String> {
    let template = TEMPLATES.iter().find(|t| t.name == name).ok_or_else(|| {
        TEMPLATES.iter().fold(
            format!("no template is named \"{name}\". There are:"),
            |mut text, t| {
                let _ = write!(text, "\n  {:<10}{}", t.name, t.about);
                text
            },
        )
    })?;
    // Look at every file before writing one: a project is never left half made.
    let taken = template.files.iter().map(|(path, _)| folder.join(path));
    if let Some(path) = taken.into_iter().find(|path| path.exists()) {
        return Err(format!(
            "{} already exists; nothing was written",
            path.display()
        ));
    }
    let mut written = Vec::new();
    for (path, text) in template.files {
        let text = if *path == "factory.toml" {
            change(text)?
        } else {
            (*text).to_owned()
        };
        let whole = folder.join(path);
        let write = || -> io::Result<()> {
            fs::create_dir_all(whole.parent().unwrap_or(folder))?;
            fs::write(&whole, text)
        };
        write().map_err(|e| format!("can't write {}: {e}", whole.display()))?;
        written.push(PathBuf::from(path));
    }
    Ok(written)
}
