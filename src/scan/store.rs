use super::tree::{Id, Kind, Node, ROOT, Tree};
use anyhow::{Context as _, bail, ensure};
use std::collections::VecDeque;
use std::fs::File;
use std::hash::{Hash as _, Hasher as _};
use std::io::{BufReader, BufWriter, Read, Write};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAGIC: &[u8; 8] = b"LZYDSK02";
const MAX_TEXT: u32 = 64 * 1024;
const MAX_NAME: u64 = 4096;
const MAX_VARINT_BYTES: u32 = 10;
const BUFFER: usize = 1 << 20;
const EXTENSION: &str = "scan";
const MAX_SAVED: usize = 50;
const MAX_FILES: usize = 10_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub path: PathBuf,
    pub name: String,
    pub scanned_at: u64,
    pub seconds: f64,
    pub items: u64,
    pub unreadable: u64,
    pub bytes: u64,
    nodes: u64,
}

impl Meta {
    pub fn new(tree: &Tree, seconds: f64, items: u64, unreadable: u64) -> Self {
        Self { path: tree.path.clone(), name: tree.name.clone(), scanned_at: now(), seconds, items, unreadable, bytes: tree.node(ROOT).size, nodes: 0 }
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub fn dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|dir| dir.join("app.lazydisk"))
}

fn file_for(dir: &Path, path: &Path) -> PathBuf {
    let mut hasher = rustc_hash::FxHasher::default();
    path.as_os_str().as_bytes().hash(&mut hasher);
    dir.join(format!("{:016x}.{EXTENSION}", hasher.finish()))
}

pub fn save(dir: &Path, tree: &Tree, meta: &Meta) -> anyhow::Result<()> {
    std::fs::create_dir_all(dir)?;
    let target = file_for(dir, &tree.path);
    let part = target.with_extension("part");
    let mut out = BufWriter::with_capacity(BUFFER, File::create(&part)?);
    let alive = count_alive(tree);
    write_header(&mut out, &Meta { nodes: alive, ..meta.clone() })?;
    let mut body = lz4_flex::frame::FrameEncoder::new(out);
    write_nodes(&mut body, tree)?;
    body.finish()?.flush()?;
    std::fs::rename(&part, &target)?;
    Ok(())
}

pub fn forget(dir: &Path, path: &Path) {
    let _ = std::fs::remove_file(file_for(dir, path));
}

fn files(dir: &Path) -> Vec<(PathBuf, u64)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries.take(MAX_FILES).filter_map(Result::ok).filter(|e| e.path().extension().is_some_and(|ext| ext == EXTENSION)).map(|e| (e.path(), e.metadata().map_or(0, |m| m.len()))).collect()
}

pub fn usage(dir: &Path) -> (usize, u64) {
    let found = files(dir);
    (found.len(), found.iter().map(|(_, bytes)| bytes).sum())
}

pub fn clear(dir: &Path) {
    for (path, _) in files(dir) {
        let _ = std::fs::remove_file(path);
    }
}

pub fn peek(dir: &Path, path: &Path) -> Option<Meta> {
    read_header(&mut BufReader::new(File::open(file_for(dir, path)).ok()?)).ok()
}

pub fn saved(dir: &Path) -> Vec<Meta> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut metas: Vec<Meta> = entries
        .take(MAX_SAVED)
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|ext| ext == EXTENSION))
        .filter_map(|e| read_header(&mut BufReader::new(File::open(e.path()).ok()?)).ok())
        .collect();
    metas.sort_by_key(|m| std::cmp::Reverse(m.scanned_at));
    metas
}

pub fn load(dir: &Path, path: &Path) -> anyhow::Result<(Tree, Meta)> {
    let file = File::open(file_for(dir, path)).context("no saved scan")?;
    let mut input = BufReader::with_capacity(BUFFER, file);
    let meta = read_header(&mut input)?;
    ensure!(meta.path == path, "the saved scan is of another folder");
    let mut body = BufReader::with_capacity(BUFFER, lz4_flex::frame::FrameDecoder::new(input));
    let tree = read_nodes(&mut body, &meta)?;
    Ok((tree, meta))
}

fn count_alive(tree: &Tree) -> u64 {
    let mut count = 1u64;
    let mut queue = VecDeque::from([ROOT]);
    while let Some(id) = queue.pop_front() {
        for &child in tree.children(id) {
            if tree.node(child).kind != Kind::Gone {
                count += 1;
                queue.push_back(child);
            }
        }
    }
    count
}

fn write_header(out: &mut impl Write, meta: &Meta) -> anyhow::Result<()> {
    out.write_all(MAGIC)?;
    for value in [meta.scanned_at, meta.seconds.to_bits(), meta.items, meta.unreadable, meta.bytes, meta.nodes] {
        out.write_all(&value.to_le_bytes())?;
    }
    write_text(out, meta.path.as_os_str().as_bytes())?;
    write_text(out, meta.name.as_bytes())
}

fn write_text(out: &mut impl Write, bytes: &[u8]) -> anyhow::Result<()> {
    let len = u32::try_from(bytes.len())?;
    ensure!(len <= MAX_TEXT, "text too long to save");
    out.write_all(&len.to_le_bytes())?;
    out.write_all(bytes)?;
    Ok(())
}

fn read_header(input: &mut impl Read) -> anyhow::Result<Meta> {
    let mut magic = [0u8; 8];
    input.read_exact(&mut magic)?;
    ensure!(&magic == MAGIC, "not a saved scan of this version");
    let mut numbers = [0u64; 6];
    for number in &mut numbers {
        let mut bytes = [0u8; 8];
        input.read_exact(&mut bytes)?;
        *number = u64::from_le_bytes(bytes);
    }
    let [scanned_at, seconds, items, unreadable, bytes, nodes] = numbers;
    let path = PathBuf::from(std::ffi::OsStr::from_bytes(&read_text(input)?));
    let name = String::from_utf8_lossy(&read_text(input)?).into_owned();
    Ok(Meta { path, name, scanned_at, seconds: f64::from_bits(seconds), items, unreadable, bytes, nodes })
}

fn read_text(input: &mut impl Read) -> anyhow::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len);
    ensure!(len <= MAX_TEXT, "a saved text is too long");
    let mut bytes = vec![0u8; len as usize];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn kind_byte(kind: Kind) -> u8 {
    match kind {
        Kind::Dir => 0,
        Kind::File => 1,
        Kind::Link => 2,
        Kind::Gone => 3,
    }
}

fn byte_kind(byte: u8) -> anyhow::Result<Kind> {
    Ok(match byte {
        0 => Kind::Dir,
        1 => Kind::File,
        2 => Kind::Link,
        _ => bail!("a saved scan has an unknown kind"),
    })
}

fn write_varint(out: &mut impl Write, mut value: u64) -> std::io::Result<()> {
    let mut bytes = [0u8; 10];
    let mut len = 0;
    for slot in &mut bytes {
        let low = u8::try_from(value & 0x7F).unwrap_or(0);
        value >>= 7;
        len += 1;
        if value == 0 {
            *slot = low;
            break;
        }
        *slot = low | 0x80;
    }
    out.write_all(bytes.get(..len).unwrap_or_default())
}

fn read_varint(input: &mut impl Read) -> anyhow::Result<u64> {
    let mut value = 0u64;
    for shift in 0..MAX_VARINT_BYTES {
        let mut byte = [0u8; 1];
        input.read_exact(&mut byte)?;
        let [byte] = byte;
        value |= u64::from(byte & 0x7F) << (7 * shift);
        if byte & 0x80 == 0 {
            return Ok(value);
        }
    }
    bail!("a saved number is too long")
}

fn write_record(out: &mut impl Write, tree: &Tree, id: Id) -> anyhow::Result<()> {
    let node = tree.node(id);
    let alive = tree.children(id).iter().filter(|&&c| tree.node(c).kind != Kind::Gone).count();
    let name = if id == ROOT { &[][..] } else { tree.raw_name(id).as_bytes() };
    out.write_all(&[kind_byte(node.kind)])?;
    write_varint(out, node.size)?;
    write_varint(out, alive as u64)?;
    write_varint(out, name.len() as u64)?;
    out.write_all(name)?;
    Ok(())
}

fn write_nodes(out: &mut impl Write, tree: &Tree) -> anyhow::Result<()> {
    write_record(out, tree, ROOT)?;
    let mut queue = VecDeque::from([ROOT]);
    while let Some(id) = queue.pop_front() {
        for &child in tree.children(id) {
            if tree.node(child).kind != Kind::Gone {
                write_record(out, tree, child)?;
                queue.push_back(child);
            }
        }
    }
    Ok(())
}

fn read_record(input: &mut impl Read, names: &mut Vec<u8>, parent: Id) -> anyhow::Result<Node> {
    let mut kind = [0u8; 1];
    input.read_exact(&mut kind)?;
    let [kind] = kind;
    let size = read_varint(input)?;
    let child_count = u32::try_from(read_varint(input)?)?;
    let name_len = read_varint(input)?;
    ensure!(name_len <= MAX_NAME, "a saved name is too long");
    let name_start = u32::try_from(names.len())?;
    let start = names.len();
    names.resize(start + usize::try_from(name_len)?, 0);
    input.read_exact(names.get_mut(start..).unwrap_or_default())?;
    Ok(Node { size, parent, first_child: 0, child_count, name_start, name_len: u16::try_from(name_len)?, kind: byte_kind(kind)? })
}

fn read_nodes(input: &mut impl Read, meta: &Meta) -> anyhow::Result<Tree> {
    let total = usize::try_from(meta.nodes)?;
    ensure!(total >= 1 && u32::try_from(meta.nodes).is_ok(), "a saved scan has a bad size");
    let mut nodes = Vec::with_capacity(total);
    let mut names = Vec::new();
    nodes.push(read_record(input, &mut names, ROOT)?);
    let mut next = 1u64;
    for cursor in 0..total {
        let Some(node) = nodes.get_mut(cursor) else { bail!("a saved scan is cut short") };
        node.first_child = Id::try_from(next)?;
        let count = node.child_count;
        next += u64::from(count);
        ensure!(next <= meta.nodes, "a saved scan holds more items than it says");
        let parent = Id::try_from(cursor)?;
        for _ in 0..count {
            nodes.push(read_record(input, &mut names, parent)?);
        }
    }
    let order = (0..total).filter_map(|index| Id::try_from(index).ok()).collect();
    Ok(Tree { nodes, order, names, path: meta.path.clone(), name: meta.name.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scan::{Progress, scan};
    use std::sync::Arc;

    #[test]
    fn a_saved_scan_loads_back_the_same() {
        let root = std::env::temp_dir().join(format!("lazy-disk-store-{}", std::process::id()));
        let cache = root.join("cache");
        let data = root.join("data");
        std::fs::create_dir_all(data.join("a/b")).unwrap();
        std::fs::write(data.join("a/b/one.bin"), vec![1u8; 70_000]).unwrap();
        std::fs::write(data.join("a/two.bin"), vec![1u8; 10_000]).unwrap();
        std::fs::write(data.join("three.bin"), vec![1u8; 30_000]).unwrap();
        let mut tree = scan(&data, "Data".into(), 2, &Arc::new(Progress::default())).unwrap();
        let two = *tree.children(tree.children(ROOT)[0]).iter().find(|&&id| tree.name(id) == "two.bin").unwrap();
        tree.remove(&[two]);
        let meta = Meta::new(&tree, 1.5, 6, 0);
        save(&cache, &tree, &meta).unwrap();
        assert_eq!(peek(&cache, &data).unwrap().items, 6);
        assert_eq!(saved(&cache).len(), 1);
        let (loaded, back) = load(&cache, &data).unwrap();
        assert_eq!(back.name, "Data");
        assert_eq!(loaded.len(), tree.len() - 1);
        assert_eq!(loaded.node(ROOT).size, tree.node(ROOT).size);
        let names = |t: &Tree, id: Id| t.children(id).iter().map(|&c| (t.name(c).into_owned(), t.node(c).size)).collect::<Vec<_>>();
        assert_eq!(names(&loaded, ROOT), names(&tree, ROOT));
        let a = loaded.children(ROOT)[0];
        assert_eq!(names(&loaded, a), vec![("b".to_string(), loaded.node(loaded.children(a)[0]).size)]);
        assert_eq!(loaded.path(loaded.children(loaded.children(a)[0])[0]), data.join("a/b/one.bin"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
