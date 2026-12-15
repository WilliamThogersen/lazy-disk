use rustc_hash::FxHashSet;
use std::borrow::Cow;
use std::ffi::OsStr;
use std::ops::Range;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

pub type Id = u32;
pub const ROOT: Id = 0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Dir,
    File,
    Link,
    Gone,
}

#[derive(Clone, Copy, Debug)]
pub struct Node {
    pub size: u64,
    pub parent: Id,
    pub(super) first_child: Id,
    pub child_count: u32,
    pub(super) name_start: u32,
    pub(super) name_len: u16,
    pub kind: Kind,
}

const EMPTY: Node = Node { size: 0, parent: ROOT, first_child: 0, child_count: 0, name_start: 0, name_len: 0, kind: Kind::Gone };

impl Node {
    fn span(&self) -> Range<usize> {
        let start = self.first_child as usize;
        start..start + self.child_count as usize
    }

    pub fn is_dir(&self) -> bool {
        self.kind == Kind::Dir
    }
}

pub struct Entry {
    pub name_len: u16,
    pub kind: Kind,
    pub size: u64,
    pub link: Option<(u64, u64)>,
    pub descend: bool,
}

#[derive(Default)]
pub struct Batch {
    pub entries: Vec<Entry>,
    pub names: Vec<u8>,
}

impl Batch {
    pub fn named(&self) -> impl Iterator<Item = (&Entry, &OsStr)> {
        let mut start = 0usize;
        self.entries.iter().map(move |entry| {
            let end = start + usize::from(entry.name_len);
            let name = self.names.get(start..end).unwrap_or_default();
            start = end;
            (entry, OsStr::from_bytes(name))
        })
    }
}

pub struct Builder {
    nodes: Vec<Node>,
    names: Vec<u8>,
    links: FxHashSet<(u64, u64)>,
}

impl Builder {
    pub fn new() -> Self {
        let root = Node { kind: Kind::Dir, ..EMPTY };
        Self { nodes: vec![root], names: Vec::new(), links: FxHashSet::default() }
    }

    pub fn add_children(&mut self, parent: Id, batch: &Batch) -> anyhow::Result<Id> {
        let first = Id::try_from(self.nodes.len())?;
        let count = u32::try_from(batch.entries.len())?;
        anyhow::ensure!(first.checked_add(count).is_some(), "too many files to hold in one scan");
        let mut name_start = u32::try_from(self.names.len())?;
        self.names.extend_from_slice(&batch.names);
        self.nodes.reserve(batch.entries.len());
        for entry in &batch.entries {
            let counted = entry.link.is_none_or(|key| self.links.insert(key));
            let size = if counted { entry.size } else { 0 };
            self.nodes.push(Node { size, parent, first_child: 0, child_count: 0, name_start, name_len: entry.name_len, kind: entry.kind });
            name_start = name_start.saturating_add(u32::from(entry.name_len));
        }
        if let Some(node) = self.nodes.get_mut(parent as usize) {
            node.first_child = first;
            node.child_count = count;
        }
        Ok(first)
    }

    pub fn finish(mut self, path: PathBuf, name: String) -> Tree {
        for index in (1..self.nodes.len()).rev() {
            let Some(&node) = self.nodes.get(index) else { continue };
            if let Some(parent) = self.nodes.get_mut(node.parent as usize) {
                parent.size = parent.size.saturating_add(node.size);
            }
        }
        let order = (0..self.nodes.len()).filter_map(|index| Id::try_from(index).ok()).collect();
        let mut tree = Tree { nodes: self.nodes, order, names: self.names, path, name };
        for index in 0..tree.nodes.len() {
            if let Ok(id) = Id::try_from(index) {
                tree.sort_children(id);
            }
        }
        tree
    }
}

#[derive(Clone)]
pub struct Tree {
    pub(super) nodes: Vec<Node>,
    pub(super) order: Vec<Id>,
    pub(super) names: Vec<u8>,
    pub(super) path: PathBuf,
    pub(super) name: String,
}

impl Tree {
    pub fn node(&self, id: Id) -> &Node {
        self.nodes.get(id as usize).unwrap_or(&EMPTY)
    }

    pub fn children(&self, id: Id) -> &[Id] {
        self.order.get(self.node(id).span()).unwrap_or_default()
    }

    pub fn root_path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn name(&self, id: Id) -> Cow<'_, str> {
        if id == ROOT {
            return Cow::Borrowed(&self.name);
        }
        let node = self.node(id);
        let start = node.name_start as usize;
        let bytes = self.names.get(start..start + usize::from(node.name_len)).unwrap_or_default();
        String::from_utf8_lossy(bytes)
    }

    pub(super) fn raw_name(&self, id: Id) -> &OsStr {
        let node = self.node(id);
        let start = node.name_start as usize;
        OsStr::from_bytes(self.names.get(start..start + usize::from(node.name_len)).unwrap_or_default())
    }

    pub fn lineage(&self, id: Id) -> Vec<Id> {
        let mut line = vec![id];
        let mut at = id;
        for _ in 0..self.nodes.len() {
            if at == ROOT {
                break;
            }
            at = self.node(at).parent;
            line.push(at);
        }
        line.reverse();
        line
    }

    pub fn path(&self, id: Id) -> PathBuf {
        let mut path = self.path.clone();
        for step in self.lineage(id).into_iter().skip(1) {
            path.push(self.raw_name(step));
        }
        path
    }

    pub fn contains(&self, ancestor: Id, id: Id) -> bool {
        self.lineage(id).contains(&ancestor)
    }

    pub fn remove(&mut self, ids: &[Id]) {
        let mut touched = FxHashSet::default();
        for &id in ids {
            if id == ROOT || self.node(id).kind == Kind::Gone {
                continue;
            }
            let size = self.node(id).size;
            if let Some(node) = self.nodes.get_mut(id as usize) {
                node.kind = Kind::Gone;
                node.size = 0;
            }
            for step in self.lineage(id).into_iter().rev().skip(1) {
                if let Some(node) = self.nodes.get_mut(step as usize) {
                    node.size = node.size.saturating_sub(size);
                }
                touched.insert(step);
            }
        }
        for id in touched {
            self.sort_children(id);
        }
    }

    fn sort_children(&mut self, id: Id) {
        let span = self.node(id).span();
        let Some(slice) = self.order.get_mut(span) else { return };
        let nodes = &self.nodes;
        let size = |child: &Id| nodes.get(*child as usize).map_or(0, |node| node.size);
        slice.sort_unstable_by_key(|child| std::cmp::Reverse(size(child)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(items: &[(&str, Kind, u64)]) -> Batch {
        let mut batch = Batch::default();
        for (name, kind, size) in items {
            batch.names.extend_from_slice(name.as_bytes());
            batch.entries.push(Entry { name_len: u16::try_from(name.len()).unwrap(), kind: *kind, size: *size, link: None, descend: *kind == Kind::Dir });
        }
        batch
    }

    fn sample() -> Tree {
        let mut builder = Builder::new();
        let first = builder.add_children(ROOT, &batch(&[("small", Kind::Dir, 0), ("big", Kind::Dir, 0), ("file", Kind::File, 5)])).unwrap();
        builder.add_children(first, &batch(&[("a", Kind::File, 1), ("b", Kind::File, 2)])).unwrap();
        builder.add_children(first + 1, &batch(&[("c", Kind::File, 100)])).unwrap();
        builder.finish(PathBuf::from("/x"), "X".into())
    }

    #[test]
    fn sizes_add_up_and_children_sort_by_size() {
        let tree = sample();
        assert_eq!(tree.node(ROOT).size, 108);
        let names: Vec<String> = tree.children(ROOT).iter().map(|&id| tree.name(id).into_owned()).collect();
        assert_eq!(names, ["big", "file", "small"]);
        let small = *tree.children(ROOT).iter().find(|&&id| tree.name(id) == "small").unwrap();
        let inner: Vec<String> = tree.children(small).iter().map(|&id| tree.name(id).into_owned()).collect();
        assert_eq!(inner, ["b", "a"]);
        for &id in tree.children(small) {
            assert_eq!(tree.node(id).parent, small);
        }
        assert_eq!(tree.path(tree.children(small)[0]), PathBuf::from("/x/small/b"));
    }

    #[test]
    fn removing_subtracts_from_every_ancestor() {
        let mut tree = sample();
        let big = tree.children(ROOT)[0];
        let c = tree.children(big)[0];
        tree.remove(&[c, c]);
        assert_eq!(tree.node(ROOT).size, 8);
        assert_eq!(tree.node(big).size, 0);
        assert_eq!(tree.name(tree.children(ROOT)[0]), "file");
        assert_eq!(tree.name(big), "big");
    }

    #[test]
    fn hard_links_count_once() {
        let mut builder = Builder::new();
        let mut twice = batch(&[("one", Kind::File, 10), ("two", Kind::File, 10)]);
        for entry in &mut twice.entries {
            entry.link = Some((1, 42));
        }
        builder.add_children(ROOT, &twice).unwrap();
        let tree = builder.finish(PathBuf::from("/"), "R".into());
        assert_eq!(tree.node(ROOT).size, 10);
    }
}
