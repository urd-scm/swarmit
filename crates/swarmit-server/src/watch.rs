//! Notices when a factory's files change, by looking. A few hundred small files twice a
//! second cost nothing, and looking works the same on every system and every disk.

use crate::Projects;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};
use swarmit_core::Factory;

const EVERY: Duration = Duration::from_millis(500);

type Seen = BTreeMap<PathBuf, (Option<SystemTime>, u64)>;

pub(crate) async fn watch(projects: Arc<Projects>) {
    let mut before: BTreeMap<PathBuf, Seen> = BTreeMap::new();
    loop {
        let looking = projects.clone();
        let look = move || {
            let all = looking.all().into_iter();
            all.map(|p| (p.id, files(&p.folder), p.folder)).collect()
        };
        let Ok(now): Result<Vec<_>, _> = tokio::task::spawn_blocking(look).await else {
            return;
        };
        for (id, seen, folder) in &now {
            // One just opened was told of already.
            if before.get(folder).is_some_and(|before| before != seen) {
                // Nobody listening is no failure.
                let _ = projects.changes.send(id.clone());
            }
        }
        before = now
            .into_iter()
            .map(|(_, seen, folder)| (folder, seen))
            .collect();
        tokio::time::sleep(EVERY).await;
    }
}

/// The files a factory is read from, each with its time and size.
fn files(folder: &Path) -> Seen {
    let mut seen = Seen::new();
    let packages = Factory::packages_folder(folder);
    for folder in [folder.to_path_buf(), folder.join("roles"), packages] {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            if let Ok(data) = entry.metadata()
                && data.is_file()
            {
                seen.insert(entry.path(), (data.modified().ok(), data.len()));
            }
        }
    }
    seen
}
