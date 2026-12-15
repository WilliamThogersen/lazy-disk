use crate::chart::motion::{Motion, Span};
use crate::chart::{Layout, Piece, Segment, layout};
use crate::scan::{Id, Kind, ROOT, Tree, store};
use crate::volumes::Volume;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use crate::ui::chart::Chart;

#[derive(Clone)]
pub struct Target {
    pub path: PathBuf,
    pub name: String,
    pub volume: Option<Volume>,
}

pub struct Stats {
    pub scanned_at: u64,
    pub seconds: f64,
    pub items: u64,
    pub unreadable: u64,
}

pub struct Explore {
    pub tree: Arc<Tree>,
    pub target: Target,
    pub root: Id,
    back: Vec<Id>,
    forward: Vec<Id>,
    pub chart: Rc<Chart>,
    pub hover: Option<Segment>,
    pub previous: Option<Segment>,
    pub hover_at: Instant,
    pub highlight: Option<Id>,
    pub collected: Vec<Id>,
    pub stats: Stats,
    pub trashing: bool,
}

impl Explore {
    pub fn new(tree: Tree, target: Target, stats: Stats) -> Self {
        let chart = Rc::new(Chart::new(layout(&tree, ROOT), Motion::Reveal));
        Self {
            tree: Arc::new(tree),
            target,
            root: ROOT,
            back: Vec::new(),
            forward: Vec::new(),
            chart,
            hover: None,
            previous: None,
            hover_at: Instant::now(),
            highlight: None,
            collected: Vec::new(),
            stats,
            trashing: false,
        }
    }

    pub fn meta(&self) -> store::Meta {
        let mut meta = store::Meta::new(&self.tree, self.stats.seconds, self.stats.items, self.stats.unreadable);
        meta.scanned_at = self.stats.scanned_at;
        meta
    }

    pub fn layout(&self) -> &Layout {
        &self.chart.layout
    }

    pub fn can_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    pub fn open(&mut self, id: Id) {
        if id == self.root || !self.tree.node(id).is_dir() || !self.alive(id) {
            return;
        }
        self.back.push(self.root);
        self.forward.clear();
        self.go(id);
    }

    pub fn up(&mut self) {
        if self.root != ROOT {
            self.open(self.tree.node(self.root).parent);
        }
    }

    pub fn back(&mut self) {
        if let Some(id) = self.back.pop() {
            self.forward.push(self.root);
            self.go(id);
        }
    }

    pub fn forward(&mut self) {
        if let Some(id) = self.forward.pop() {
            self.back.push(self.root);
            self.go(id);
        }
    }

    pub fn set_hover(&mut self, hover: Option<Segment>) -> bool {
        if hover == self.hover {
            return false;
        }
        self.previous = self.hover;
        self.hover = hover;
        self.hover_at = Instant::now();
        true
    }

    fn go(&mut self, id: Id) {
        let next = layout(&self.tree, id);
        let motion = self.motion_to(&next, id);
        self.root = id;
        self.hover = None;
        self.previous = None;
        self.highlight = None;
        self.chart = Rc::new(Chart::new(next, motion));
    }

    fn motion_to(&self, next: &Layout, id: Id) -> Motion {
        let old = self.root;
        if id == old {
            return Motion::Still;
        }
        if let Some(segment) = self.layout().find(id) {
            return Motion::ZoomIn(Span::of(&segment));
        }
        if self.tree.contains(id, old) {
            let shown = self.tree.lineage(old).into_iter().rev().take_while(|&step| step != id).find_map(|step| next.find(step));
            return shown.map_or(Motion::Reveal, |segment| Motion::ZoomOut(Span::of(&segment)));
        }
        if let Some(segment) = self.tree.lineage(id).into_iter().rev().find_map(|step| (step != old).then(|| self.layout().find(step)).flatten()) {
            return Motion::ZoomIn(Span::of(&segment));
        }
        Motion::Reveal
    }

    pub fn focus(&self) -> Id {
        match self.hover {
            Some(segment) if segment.piece == Piece::Item => segment.id,
            _ => self.root,
        }
    }

    pub fn alive(&self, id: Id) -> bool {
        self.tree.lineage(id).iter().all(|&step| self.tree.node(step).kind != Kind::Gone)
    }

    pub fn is_collected(&self, id: Id) -> bool {
        self.collected.iter().any(|&c| self.tree.contains(c, id))
    }

    pub fn collect(&mut self, id: Id) {
        if id == ROOT || self.is_collected(id) || !self.alive(id) {
            return;
        }
        let tree = &self.tree;
        self.collected.retain(|&c| !tree.contains(id, c));
        self.collected.push(id);
    }

    pub fn uncollect(&mut self, id: Id) {
        self.collected.retain(|&c| c != id);
    }

    pub fn collected_size(&self) -> u64 {
        self.collected.iter().map(|&id| self.tree.node(id).size).sum()
    }

    pub fn removed(&mut self, ids: &[Id]) {
        Arc::make_mut(&mut self.tree).remove(ids);
        self.collected.retain(|id| !ids.contains(id));
        let mut root = self.root;
        for _ in 0..self.tree.len() {
            if self.alive(root) {
                break;
            }
            root = self.tree.node(root).parent;
        }
        let alive: Vec<bool> = self.back.iter().chain(&self.forward).map(|&id| self.alive(id)).collect();
        let mut keep = alive.into_iter();
        self.back.retain(|_| keep.next().unwrap_or(false));
        self.forward.retain(|_| keep.next().unwrap_or(false));
        self.go(root);
    }

    pub fn hidden(&self) -> Option<u64> {
        let volume = self.target.volume.as_ref()?;
        (self.root == ROOT).then(|| volume.used().saturating_sub(self.tree.node(ROOT).size)).filter(|&hidden| hidden > 0)
    }

    pub fn free(&self) -> Option<u64> {
        self.target.volume.as_ref().filter(|_| self.root == ROOT).map(|volume| volume.free)
    }

    pub fn crumbs(&self) -> Vec<Id> {
        self.tree.lineage(self.root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::scan;
    use std::sync::Arc;

    fn sample(test: &str) -> Explore {
        let dir = std::env::temp_dir().join(format!("lazy-disk-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("a/deep")).unwrap();
        std::fs::create_dir_all(dir.join("b")).unwrap();
        std::fs::write(dir.join("a/deep/big.bin"), vec![1u8; 200_000]).unwrap();
        std::fs::write(dir.join("b/small.bin"), vec![1u8; 50_000]).unwrap();
        let progress = Arc::new(crate::scan::Progress::default());
        let tree = scan(&dir, "T".into(), 4, &progress).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        Explore::new(tree, Target { path: dir, name: "T".into(), volume: None }, Stats { scanned_at: 0, seconds: 0.0, items: 0, unreadable: 0 })
    }

    fn child(explore: &Explore, parent: Id, name: &str) -> Id {
        *explore.tree.children(parent).iter().find(|&&id| explore.tree.name(id) == name).unwrap()
    }

    #[test]
    fn navigation_keeps_history() {
        let mut explore = sample("navigation_keeps_history");
        let a = child(&explore, ROOT, "a");
        explore.open(a);
        assert_eq!(explore.root, a);
        explore.up();
        assert_eq!(explore.root, ROOT);
        explore.back();
        assert_eq!(explore.root, a);
        explore.forward();
        assert_eq!(explore.root, ROOT);
    }

    #[test]
    fn collecting_a_folder_replaces_what_it_holds() {
        let mut explore = sample("collecting_a_folder_replaces_what_it_holds");
        let a = child(&explore, ROOT, "a");
        let deep = child(&explore, a, "deep");
        explore.collect(deep);
        explore.collect(a);
        assert_eq!(explore.collected, [a]);
        explore.collect(deep);
        assert_eq!(explore.collected, [a]);
    }

    #[test]
    fn removing_the_viewed_folder_moves_up() {
        let mut explore = sample("removing_the_viewed_folder_moves_up");
        let a = child(&explore, ROOT, "a");
        let deep = child(&explore, a, "deep");
        explore.open(a);
        explore.open(deep);
        let before = explore.tree.node(ROOT).size;
        explore.removed(&[a]);
        assert_eq!(explore.root, ROOT);
        assert!(explore.tree.node(ROOT).size < before);
        assert_eq!(explore.back, [ROOT]);
    }
}
