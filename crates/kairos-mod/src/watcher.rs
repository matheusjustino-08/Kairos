use std::path::Path;
use std::sync::mpsc::{self, Receiver};

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};

///Kind of file change observed in `/mods/` (used by hot-reload).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ModReloadKind {
    Toml,
    Glb,
}

/// Watches `/mods/` recursively via `notify` for `.toml` and `.glb` edits,
/// ignoring generated `.bin` artifacts to avoid self-triggering bake loops.
pub struct ModWatcher {
    _watcher: RecommendedWatcher,
    rx: Receiver<ModReloadKind>,
}

impl ModWatcher {
    pub fn new(mods_root: &Path) -> Result<Self, notify::Error> {
        let (tx, rx) = mpsc::channel();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else {
                return;
            };
            if matches!(
                event.kind,
                EventKind::Access(_) | EventKind::Other
            ) {
                return;
            }
            for path in &event.paths {
                let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                    continue;
                };
                if ext.eq_ignore_ascii_case("toml") {
                    let _ = tx.send(ModReloadKind::Toml);
                } else if ext.eq_ignore_ascii_case("glb") {
                    let _ = tx.send(ModReloadKind::Glb);
                }
            }
        })?;

        watcher.watch(mods_root, RecursiveMode::Recursive)?;
        Ok(Self {
            _watcher: watcher,
            rx,
        })
    }

    /// Drains pending reload notifications into a combined `(toml_changed, glb_changed)` flag pair.
    pub fn poll_changes(&self) -> (bool, bool) {
        let mut toml_changed = false;
        let mut glb_changed = false;
        while let Ok(kind) = self.rx.try_recv() {
            match kind {
                ModReloadKind::Toml => toml_changed = true,
                ModReloadKind::Glb => glb_changed = true,
            }
        }
        (toml_changed, glb_changed)
    }
}
