//! The repository, through the `git` command. Everything swarmit asks of version control is
//! here, so that Urd can take its place.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use ts_rs::TS;

/// Runs git in a folder and gives what it printed, or what it complained of.
pub(crate) fn git(folder: &Path, arguments: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(arguments)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("can't run git: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).trim_end().to_owned();
    if output.status.success() {
        Ok(text(&output.stdout))
    } else {
        let (out, err) = (text(&output.stdout), text(&output.stderr));
        Err(if err.is_empty() { out } else { err })
    }
}

fn names(folder: &Path, arguments: &[&str]) -> Result<Vec<String>, String> {
    let text = git(folder, arguments)?;
    Ok(text
        .split('\0')
        .filter(|n| !n.is_empty())
        .map(Into::into)
        .collect())
}

/// How a file changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct FileChange {
    /// Its path.
    pub path: String,
    /// The lines added; none for a file that is not text.
    pub added: Option<u32>,
    /// The lines removed.
    pub removed: Option<u32>,
}

/// A package's own copy of the repository.
pub(crate) struct Copy {
    /// Its top folder.
    pub(crate) top: PathBuf,
    /// The project's folder in it.
    pub(crate) folder: PathBuf,
    pub(crate) branch: String,
    pub(crate) base: String,
    /// The project's folder from the top, empty or ending in a slash.
    prefix: String,
}

/// The branch checked out in a folder.
pub(crate) fn current_branch(folder: &Path) -> Result<String, String> {
    git(folder, &["symbolic-ref", "--short", "HEAD"]).map_err(|_| {
        "no branch is checked out: check one out, or name `base` in factory.toml".into()
    })
}

impl Copy {
    pub(crate) fn describe(root: &Path, base: Option<&str>, package: &str) -> Result<Self, String> {
        let prefix = git(root, &["rev-parse", "--show-prefix"])
            .map_err(|_| format!("{} is not in a git repository", root.display()))?;
        let base = base.map_or_else(|| current_branch(root), |b| Ok(b.to_owned()))?;
        let top = root.join(".swarmit/work").join(package);
        Ok(Self {
            folder: top.join(&prefix),
            top,
            branch: format!("swarmit/{package}"),
            base,
            prefix,
        })
    }

    pub(crate) fn exists(&self) -> bool {
        self.top.join(".git").exists()
    }

    /// Makes the copy from the base, or finds it as it was left. Says whether it is new.
    pub(crate) fn make(&self, root: &Path) -> Result<bool, String> {
        if self.exists() {
            return Ok(false);
        }
        git(root, &["worktree", "prune"])?;
        let top = self.top.to_string_lossy();
        let known = git(root, &["rev-parse", "--verify", "-q", &self.reference()]).is_ok();
        if known {
            git(root, &["worktree", "add", "-q", &top, &self.branch])?;
        } else {
            let base = format!("refs/heads/{}", self.base);
            git(
                root,
                &[
                    "worktree",
                    "add",
                    "-q",
                    "--no-track",
                    "-b",
                    &self.branch,
                    &top,
                    &base,
                ],
            )?;
        }
        Ok(true)
    }

    fn reference(&self) -> String {
        format!("refs/heads/{}", self.branch)
    }

    pub(crate) fn head(&self) -> Result<String, String> {
        git(&self.top, &["rev-parse", "HEAD"])
    }

    /// Back to a commit, without anything left beside it but what the project ignores.
    pub(crate) fn reset(&self, commit: &str) -> Result<(), String> {
        git(&self.top, &["reset", "-q", "--hard", commit])?;
        git(&self.top, &["clean", "-fdq"]).map(drop)
    }

    /// Brings in what landed since. The files in conflict are left with their marks, for the
    /// agent to settle.
    pub(crate) fn follow_base(&self) -> Result<Vec<String>, String> {
        if self.is_level()? {
            return Ok(Vec::new());
        }
        let merged = git(&self.top, &["merge", "-q", "--no-edit", &self.base]);
        let conflicts = names(&self.top, &["diff", "--name-only", "--diff-filter=U", "-z"])?;
        match merged {
            Err(e) if conflicts.is_empty() => Err(e),
            _ => Ok(conflicts),
        }
    }

    /// Whether the branch holds everything the base has.
    pub(crate) fn is_level(&self) -> Result<bool, String> {
        let base = git(&self.top, &["rev-parse", &self.base])?;
        Ok(git(&self.top, &["merge-base", "HEAD", &self.base])? == base)
    }

    /// Prepares everything for a commit, and names the files the package changes in all, from
    /// the project's folder. One outside it keeps a leading `../`, which no pattern meets.
    pub(crate) fn gather(&self) -> Result<Vec<String>, String> {
        git(&self.top, &["add", "-A"])?;
        let from = git(&self.top, &["merge-base", "HEAD", &self.base])?;
        // During a merge the base is not an ancestor yet, but is what the files stand on.
        let merging = git(&self.top, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]);
        let from = merging.unwrap_or(from);
        let changed = names(
            &self.top,
            &[
                "diff",
                "--cached",
                "--name-only",
                "--no-renames",
                "-z",
                &from,
            ],
        )?;
        Ok(changed
            .into_iter()
            .map(|path| {
                path.strip_prefix(&self.prefix)
                    .map_or_else(|| format!("../{path}"), Into::into)
            })
            .collect())
    }

    /// The gathered files that still hold the marks of a conflict.
    pub(crate) fn unsettled(&self, conflicts: &[String]) -> Vec<String> {
        conflicts
            .iter()
            .filter(|path| {
                std::fs::read(self.top.join(path)).is_ok_and(|bytes| {
                    bytes
                        .split(|b| *b == b'\n')
                        .any(|l| l.starts_with(b"<<<<<<< "))
                })
            })
            .cloned()
            .collect()
    }

    /// Commits what is gathered. Nothing gathered is no failure.
    pub(crate) fn commit(&self, message: &str) -> Result<(), String> {
        let merging = git(&self.top, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_ok();
        if !merging && git(&self.top, &["diff", "--cached", "--quiet"]).is_ok() {
            return Ok(());
        }
        git(&self.top, &["commit", "-q", "-m", message]).map(drop)
    }

    /// The whole change, as a patch and as a list of files: of the branch while there is
    /// one, then of the commit that landed.
    pub(crate) fn change(
        &self,
        root: &Path,
        package: &str,
    ) -> Result<(String, Vec<FileChange>), String> {
        let range = if git(root, &["rev-parse", "-q", "--verify", &self.reference()]).is_ok() {
            format!("{}...{}", self.base, self.branch)
        } else {
            let grep = format!("--grep=^Package: {package}$");
            let commit = git(root, &["log", "-1", "--format=%H", &grep, &self.base])?;
            if commit.is_empty() {
                return Ok((String::new(), Vec::new()));
            }
            format!("{commit}^!")
        };
        let patch = git(
            root,
            &[
                "diff",
                "--no-ext-diff",
                "--no-color",
                "--no-renames",
                &range,
            ],
        )?;
        let counts = names(root, &["diff", "--numstat", "--no-renames", "-z", &range])?;
        let files = counts
            .iter()
            .filter_map(|line| {
                let mut parts = line.splitn(3, '\t');
                Some(FileChange {
                    added: parts.next()?.parse().ok(),
                    removed: parts.next()?.parse().ok(),
                    path: parts.next()?.into(),
                })
            })
            .collect();
        Ok((patch, files))
    }

    /// Takes the copy away once its work is done. The branch goes only if it landed.
    pub(crate) fn remove(&self, root: &Path) {
        if self.exists() {
            // Git refuses when something is not committed: then it all stays.
            let removed = git(root, &["worktree", "remove", &self.top.to_string_lossy()]);
            let landed = git(
                root,
                &["merge-base", "--is-ancestor", &self.branch, &self.base],
            );
            if removed.is_ok() && landed.is_ok() {
                let _ = git(root, &["branch", "-q", "-D", &self.branch]);
            }
        }
    }
}
