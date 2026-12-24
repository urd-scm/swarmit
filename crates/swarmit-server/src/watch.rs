//! Notices when a factory's files change, by looking. A few hundred small files twice a
//! second cost nothing, and looking works the same on every system and every disk.

use crate::Served;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use swarmit_core::Factory;
use tokio::sync::broadcast;

const EVERY: Duration = Duration::from_millis(500);

type Seen = BTreeMap<PathBuf, (Option<SystemTime>, u64)>;

pub(crate) async fn watch(factories: Vec<Served>, changes: broadcast::Sender<String>) {
    let look = move |factories: Vec<Served>| {
        tokio::task::spawn_blocking(move || {
            let seen: Vec<Seen> = factories.iter().map(|s| files(&s.folder)).collect();
            (factories, seen)
        })
    };
    let Ok((mut factories, mut before)) = look(factories).await else {
        return;
    };
    loop {
        tokio::time::sleep(EVERY).await;
        let Ok((same, now)) = look(factories).await else {
            return;
        };
        factories = same;
        for ((served, before), now) in factories.iter().zip(&before).zip(&now) {
            if before != now {
                // Nobody listening is no failure.
                let _ = changes.send(served.id.clone());
            }
        }
        before = now;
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
