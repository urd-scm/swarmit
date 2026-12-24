//! Landing: a package's change becomes one commit on the base branch. It is a command like
//! any other, `swarmit land`, so a project that lands by pull request writes its own instead.

use crate::child::shell;
use crate::git::{Copy, git};
use std::path::{Path, PathBuf};

/// How a landing ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Landing {
    /// The change is this commit of the base.
    Landed(String),
    /// Nothing had changed.
    Nothing,
    /// The change must be put right first.
    Refused(String),
    /// Something only a person can clear is in the way.
    Blocked(String),
}

/// Lands a package's branch, from its own copy of the repository. When the base moved, `check`
/// is run on the two together before anything lands: each was fine alone, which proves
/// nothing of both.
///
/// # Errors
///
/// When git can't do something it should.
pub fn land(
    folder: &Path,
    repository: &Path,
    base: Option<&str>,
    package: &str,
    title: &str,
    check: Option<&str>,
) -> Result<Landing, String> {
    let copy = Copy::describe(folder, repository, base, package)?;
    if !copy.exists() {
        return Err(format!(
            "{package} has no copy of the repository to land from"
        ));
    }
    // The base can move again while the check runs.
    for _ in 0..5 {
        let old = git(&copy.top, &["rev-parse", &copy.base])?;
        copy.reset("HEAD")?;
        if !copy.is_level()? {
            let before = copy.head()?;
            let conflicts = copy.follow_base()?;
            if !conflicts.is_empty() {
                copy.reset(&before)?;
                return Ok(Landing::Refused(format!(
                    "{} moved, and both changed {}",
                    copy.base,
                    conflicts.join(", ")
                )));
            }
            if let Some(check) = check {
                println!("{} moved: checking the two together", copy.base);
                let status = shell(check).current_dir(&copy.folder).status();
                if !status.map_err(|e| e.to_string())?.success() {
                    return Ok(Landing::Refused(format!(
                        "with what landed on {} since, `{check}` fails",
                        copy.base
                    )));
                }
                copy.reset("HEAD")?;
            }
        }
        if git(&copy.top, &["diff", "--quiet", &old, "HEAD"]).is_ok() {
            return Ok(Landing::Nothing);
        }
        // The first message of the branch says what was made; the later ones, what was fixed.
        let first = git(
            &copy.top,
            &[
                "log",
                "--reverse",
                "--no-merges",
                "--format=%s",
                &format!("{old}..HEAD"),
            ],
        )?;
        let subject = first.lines().next().unwrap_or(title);
        let message = format!("{subject}\n\nPackage: {package}");
        let commit = git(
            &copy.top,
            &["commit-tree", "HEAD^{tree}", "-p", &old, "-m", &message],
        )?;
        if let Err(e) = advance(repository, &copy.base, &old, &commit) {
            if git(repository, &["rev-parse", &copy.base])? != old {
                continue;
            }
            return Ok(Landing::Blocked(format!(
                "{} can't take the change: {e}",
                copy.base
            )));
        }
        copy.reset(&commit)?;
        return Ok(Landing::Landed(commit));
    }
    Ok(Landing::Blocked(format!(
        "{} moves faster than the check runs",
        copy.base
    )))
}

/// Moves the base to a commit. Where it is checked out its files move with it, and git
/// refuses if that would overwrite something a person has not committed.
fn advance(root: &Path, base: &str, old: &str, commit: &str) -> Result<(), String> {
    let list = git(root, &["worktree", "list", "--porcelain"])?;
    let branch = format!("branch refs/heads/{base}");
    let mut folder = None;
    for line in list.lines() {
        if let Some(path) = line.strip_prefix("worktree ") {
            folder = Some(PathBuf::from(path));
        } else if line == branch
            && let Some(folder) = &folder
        {
            return git(folder, &["merge", "-q", "--ff-only", commit]).map(drop);
        }
    }
    git(
        root,
        &["update-ref", &format!("refs/heads/{base}"), commit, old],
    )
    .map(drop)
}
