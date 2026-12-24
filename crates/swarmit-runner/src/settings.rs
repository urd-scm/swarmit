//! Changing a project's processes and settings, as a person asks from the page. What would
//! break them is refused, and the comments and the order of `factory.toml` stay.

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;
use std::path::{Component, Path, PathBuf};
use std::{fs, io};
use swarmit_core::{Factory, Severity};
use toml_edit::{Array, DocumentMut, Item, Table, Value};
use ts_rs::TS;

/// A value of `factory.toml` to change.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Setting {
    /// Where it is, such as `process`, `feature`, `steps`.
    pub path: Vec<String>,
    /// Its new value: words, a number, yes or no, or a list of words. Nothing takes it out.
    #[ts(type = "string | number | boolean | string[] | null")]
    pub value: Json,
}

/// A text file to change: `factory.toml` whole, or a role.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct TextChange {
    /// Its path from the project's folder.
    pub path: String,
    /// What the person saw; nothing for a new file.
    pub was: String,
    /// What it becomes.
    pub now: String,
}

/// Changes that hold together: all are made, or none.
#[derive(Debug, Clone, Default, Deserialize, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct Settings {
    /// Values of `factory.toml`.
    pub set: Vec<Setting>,
    /// Text files.
    pub texts: Vec<TextChange>,
}

/// A text file a person can change.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct TextFile {
    /// Its path from the project's folder.
    pub path: String,
    /// What it says.
    pub text: String,
}

const MAIN: &str = "factory.toml";

/// `factory.toml` and the roles, those no step names too.
///
/// # Errors
///
/// When `factory.toml` can't be read.
pub fn texts(folder: &Path) -> Result<Vec<TextFile>, String> {
    let main = folder.join(MAIN);
    let text = fs::read_to_string(&main).map_err(|e| format!("{}: {e}", main.display()))?;
    let mut paths: Vec<String> = fs::read_dir(folder.join("roles"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| format!("roles/{}", entry.file_name().to_string_lossy()))
        .collect();
    if let Ok(factory) = Factory::read(folder, &text, None) {
        let steps = factory.processes.into_iter().flat_map(|p| p.steps);
        paths.extend(steps.filter_map(|step| step.role));
    }
    paths.retain(|path| place(folder, path).is_ok());
    paths.sort();
    paths.dedup();
    let mut found = vec![TextFile {
        path: MAIN.into(),
        text,
    }];
    found.extend(paths.into_iter().filter_map(|path| {
        let text = fs::read_to_string(folder.join(&path)).ok()?;
        Some(TextFile { path, text })
    }));
    Ok(found)
}

/// Makes changes that hold together, unless they would break the project.
///
/// # Errors
///
/// When a file changed since the person saw it, or with what the changes would break. Then
/// every file is as it was.
pub fn change(folder: &Path, settings: &Settings) -> Result<(), String> {
    let main = folder.join(MAIN);
    let before = fs::read_to_string(&main).map_err(|e| format!("{}: {e}", main.display()))?;
    let mut text = before.clone();
    let mut roles: Vec<(PathBuf, Option<String>, &str)> = Vec::new();
    for change in &settings.texts {
        let path = if change.path == MAIN {
            main.clone()
        } else {
            place(folder, &change.path)?
        };
        let there = match fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        if there.as_deref().unwrap_or_default() != change.was {
            let path = &change.path;
            return Err(format!(
                "{path} changed since you opened this page: load it again"
            ));
        }
        if change.path == MAIN {
            text.clone_from(&change.now);
        } else {
            roles.push((path, there, &change.now));
        }
    }
    if !settings.set.is_empty() {
        let mut file: DocumentMut = text.parse().map_err(|e| format!("{e}"))?;
        for setting in &settings.set {
            set(&mut file, setting)?;
        }
        text = file.to_string();
    }

    let wrong = |text: &str| -> Result<Vec<String>, String> {
        let factory = Factory::read(folder, text, None).map_err(|e| e.to_string())?;
        let errors = factory.problems.into_iter();
        Ok(errors
            .filter(|p| p.severity == Severity::Error)
            .map(|p| format!("{} {}", p.about, p.message))
            .collect())
    };
    // One already broken can be mended a mistake at a time.
    let known = wrong(&before).unwrap_or_default();
    let write = || -> Result<(), String> {
        for (path, _, now) in &roles {
            save(path, now)?;
        }
        let new: Vec<_> = wrong(&text)?
            .into_iter()
            .filter(|w| !known.contains(w))
            .collect();
        if !new.is_empty() {
            return Err(new.join("\n"));
        }
        if text == before {
            return Ok(());
        }
        save(&main, &text)
    };
    write().inspect_err(|_| {
        for (path, there, _) in &roles {
            let _ = match there {
                Some(text) => save(path, text),
                None => fs::remove_file(path).map_err(|e| e.to_string()),
            };
        }
    })
}

/// A role's place. The page may only write texts of the project, not any file of the machine.
fn place(folder: &Path, path: &str) -> Result<PathBuf, String> {
    let inside = Path::new(path).components().all(
        |part| matches!(part, Component::Normal(name) if !name.to_string_lossy().starts_with('.')),
    );
    let text = Path::new(path).extension().is_some_and(|e| e == "md");
    if inside && text {
        Ok(folder.join(path))
    } else {
        Err(format!("{path} is not a .md file of this project"))
    }
}

/// Whole or not at all.
fn save(path: &Path, text: &str) -> Result<(), String> {
    let write = || -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let beside = path.with_extension("new");
        fs::write(&beside, text)?;
        fs::rename(&beside, path)
    };
    write().map_err(|e| format!("can't write {}: {e}", path.display()))
}

fn set(file: &mut DocumentMut, setting: &Setting) -> Result<(), String> {
    let wrong = || format!("{} can't be changed so", setting.path.join("."));
    let (key, tables) = setting.path.split_last().ok_or("nothing to change")?;
    let mut at: &mut Table = file.as_table_mut();
    for (depth, name) in tables.iter().enumerate() {
        if setting.value.is_null() && !at.contains_key(name) {
            return Ok(());
        }
        let table = at.entry(name).or_insert_with(|| {
            let mut table = Table::new();
            // [step] alone, above [step.build], would be noise.
            table.set_implicit(depth + 1 < tables.len());
            Item::Table(table)
        });
        at = table.as_table_mut().ok_or_else(wrong)?;
    }
    if setting.value.is_null() {
        at.remove(key);
        return Ok(());
    }
    let mut new: Value = match &setting.value {
        Json::String(text) => text.as_str().into(),
        Json::Bool(yes) => (*yes).into(),
        Json::Number(number) => number.as_i64().ok_or_else(wrong)?.into(),
        Json::Array(words) => {
            let words: Option<Array> = words.iter().map(Json::as_str).collect();
            words.ok_or_else(wrong)?.into()
        }
        _ => return Err(wrong()),
    };
    if let Some(old) = at.get(key).and_then(Item::as_value) {
        // The comment at the end of its line.
        *new.decor_mut() = old.decor().clone();
    }
    at.insert(key, Item::Value(new));
    Ok(())
}
