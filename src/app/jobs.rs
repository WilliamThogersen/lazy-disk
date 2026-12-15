use super::{Explore, LazyDisk, Screen, Stats, Target};
use crate::scan::{self, Id, Progress, Tree, store};
use gpui_kit::{Context, PathPromptOptions, PromptLevel, Window};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const MAX_LISTED: usize = 12;
pub const KEPT: usize = 3;
const SHOWN_EVERY: Duration = Duration::from_millis(500);
const TICK: Duration = Duration::from_millis(50);

type Outcome = anyhow::Result<(Tree, Stats)>;
type Slot = Arc<Mutex<Option<Outcome>>>;

pub struct Scanning {
    pub target: Target,
    pub progress: Arc<Progress>,
    pub started: Instant,
    pub opening: bool,
    pub shown: Cell<Shown>,
    slot: Slot,
}

#[derive(Clone, Copy)]
pub struct Shown {
    pub at: Instant,
    pub bytes: u64,
    pub files: u64,
    pub dirs: u64,
}

impl Scanning {
    pub fn shown(&self) -> Shown {
        let last = self.shown.get();
        if last.at.elapsed() < SHOWN_EVERY && last.files > 0 {
            return last;
        }
        let progress = &self.progress;
        let next = Shown { at: Instant::now(), bytes: progress.bytes.load(Ordering::Relaxed), files: progress.files.load(Ordering::Relaxed), dirs: progress.dirs.load(Ordering::Relaxed) };
        self.shown.set(next);
        next
    }
}

impl LazyDisk {
    fn target_for(&self, path: &Path) -> Target {
        self.places.iter().find(|place| place.target.path == path).map_or_else(|| Target { path: path.to_path_buf(), name: scan::display_name(path), volume: None }, |place| place.target.clone())
    }

    pub fn scan_or_view(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.kept.iter().position(|e| e.target.path == path) {
            let explore = self.kept.remove(index);
            self.park();
            self.screen = Screen::Explore(Box::new(explore));
            cx.notify();
            return;
        }
        let target = self.target_for(path);
        let saved = self.store.as_deref().and_then(|dir| store::peek(dir, path)).is_some();
        if saved { self.open_saved(target, window, cx) } else { self.scan_target(target, window, cx) }
    }

    pub fn scan_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.target_for(path);
        self.scan_target(target, window, cx);
    }

    pub fn rescan(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(explore) = self.explore() {
            let target = explore.target.clone();
            self.scan_target(target, window, cx);
        }
    }

    pub fn pick_folder(window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Scan".into()) });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = picked.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let _ = this.update_in(cx, |app, window, cx| app.scan_or_view(&path, window, cx));
        })
        .detach();
    }

    fn scan_target(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        let (path, name) = (target.path.clone(), target.name.clone());
        self.begin(target, false, window, cx, move |progress| {
            let started = Instant::now();
            let tree = scan::scan(&path, name, scan::threads(), progress)?;
            let stats =
                Stats { scanned_at: store::now(), seconds: started.elapsed().as_secs_f64(), items: progress.files.load(Ordering::Relaxed), unreadable: progress.unreadable.load(Ordering::Relaxed) };
            Ok((tree, stats))
        });
    }

    fn open_saved(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dir) = self.store.clone() else { return };
        let path = target.path.clone();
        self.begin(target, true, window, cx, move |_| {
            let (tree, meta) = store::load(&dir, &path)?;
            Ok((tree, Stats { scanned_at: meta.scanned_at, seconds: meta.seconds, items: meta.items, unreadable: meta.unreadable }))
        });
    }

    fn begin(&mut self, target: Target, opening: bool, window: &mut Window, cx: &mut Context<Self>, work: impl FnOnce(&Arc<Progress>) -> Outcome + Send + 'static) {
        if let Screen::Scanning(old) = &self.screen {
            old.progress.cancel();
        }
        self.park();
        self.kept.retain(|e| e.target.path != target.path);
        self.notice = None;
        let progress = Arc::new(Progress::default());
        let slot: Slot = Arc::new(Mutex::new(None));
        let (worker_progress, worker_slot) = (Arc::clone(&progress), Arc::clone(&slot));
        let spawned = std::thread::Builder::new().name("scan".into()).spawn(move || {
            let outcome = work(&worker_progress);
            if let Ok(mut slot) = worker_slot.lock() {
                *slot = Some(outcome);
            }
        });
        if let Err(e) = spawned {
            self.notice = Some(format!("Could not start: {e}"));
            cx.notify();
            return;
        }
        self.screen = Screen::Scanning(Scanning { target, progress, started: Instant::now(), opening, shown: Cell::new(Shown { at: Instant::now(), bytes: 0, files: 0, dirs: 0 }), slot });
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                match this.update(cx, Self::poll_job) {
                    Ok(true) => {}
                    _ => break,
                }
            }
        })
        .detach();
    }

    fn poll_job(&mut self, cx: &mut Context<Self>) -> bool {
        let Screen::Scanning(scanning) = &self.screen else { return false };
        cx.notify();
        let finished = scanning.slot.lock().ok().and_then(|mut slot| slot.take());
        let Some(outcome) = finished else { return true };
        let (target, opening) = (scanning.target.clone(), scanning.opening);
        match outcome {
            Ok((tree, stats)) => {
                self.screen = Screen::Explore(Box::new(Explore::new(tree, target, stats)));
                if !opening {
                    self.save(cx);
                }
            }
            Err(e) => {
                self.notice = Some(format!("{e:#}"));
                self.screen = Screen::Home;
                self.refresh_places();
            }
        }
        false
    }

    fn save(&self, cx: &mut Context<Self>) {
        let (Some(dir), Some(explore)) = (self.store.clone(), self.explore()) else { return };
        let (tree, meta) = (Arc::clone(&explore.tree), explore.meta());
        cx.background_executor()
            .spawn(async move {
                let _ = store::save(&dir, &tree, &meta);
            })
            .detach();
    }

    pub fn cancel_scan(&mut self, cx: &mut Context<Self>) {
        if let Screen::Scanning(scanning) = &self.screen {
            scanning.progress.cancel();
        }
        self.screen = Screen::Home;
        self.refresh_places();
        cx.notify();
    }

    pub fn forget(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(dir) = self.store.as_deref() {
            store::forget(dir, path);
        }
        self.kept.retain(|e| e.target.path != path);
        self.refresh_places();
        cx.notify();
    }

    pub fn trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(explore) = self.explore() else { return };
        if explore.trashing || explore.collected.is_empty() {
            return;
        }
        let ids = explore.collected.clone();
        let paths: Vec<PathBuf> = ids.iter().map(|&id| explore.tree.path(id)).collect();
        let message = format!("Remove {}?", crate::format::size(explore.collected_size()));
        let mut detail = paths.iter().take(MAX_LISTED).map(|p| p.display().to_string()).collect::<Vec<_>>().join("\n");
        detail.push_str("\n\nMove to Trash can be undone. Delete Permanently frees the space at once and cannot be undone.");
        let answer = window.prompt(PromptLevel::Warning, &message, Some(&detail), &["Move to Trash", "Delete Permanently", "Cancel"], cx);
        cx.spawn_in(window, async move |this, cx| {
            let permanent = match answer.await {
                Ok(0) => false,
                Ok(1) => true,
                _ => return,
            };
            let _ = this.update(cx, |app, cx| app.with_explore(cx, |e| e.trashing = true));
            let moving = paths.clone();
            let result = cx.background_executor().spawn(async move { if permanent { delete_all(&moving) } else { trash::delete_all(&moving).map_err(|e| e.to_string()) } }).await;
            let _ = this.update(cx, |app, cx| app.trashed(&ids, &paths, result.err(), cx));
        })
        .detach();
    }

    fn trashed(&mut self, ids: &[Id], paths: &[PathBuf], error: Option<String>, cx: &mut Context<Self>) {
        let gone: Vec<Id> = ids.iter().zip(paths).filter(|(_, path)| std::fs::symlink_metadata(path).is_err()).map(|(&id, _)| id).collect();
        self.notice = error.map(|e| format!("Some items could not be removed: {e}"));
        self.with_explore(cx, |explore| {
            explore.trashing = false;
            explore.removed(&gone);
        });
        self.save(cx);
    }
}

fn delete_all(paths: &[PathBuf]) -> Result<(), String> {
    let mut first = None;
    for path in paths {
        let is_dir = std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
        let removed = if is_dir { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) };
        if let Err(error) = removed {
            first.get_or_insert_with(|| format!("{}: {error}", path.display()));
        }
    }
    first.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::delete_all;
    use std::path::PathBuf;

    #[test]
    fn deletes_folders_without_following_links() {
        let base = std::env::temp_dir().join(format!("lazy-disk-delete-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (doomed, kept) = (base.join("doomed"), base.join("kept"));
        std::fs::create_dir_all(doomed.join("inner")).unwrap();
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(doomed.join("inner/file"), b"x").unwrap();
        std::fs::write(kept.join("precious"), b"x").unwrap();
        std::os::unix::fs::symlink(&kept, doomed.join("link")).unwrap();
        let lone = base.join("lone");
        std::fs::write(&lone, b"x").unwrap();
        assert!(delete_all(&[doomed.clone(), lone.clone(), PathBuf::from("/nonexistent/lazy-disk")]).is_err());
        assert!(!doomed.exists() && !lone.exists());
        assert!(kept.join("precious").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
