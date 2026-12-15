use super::tree::{Batch, Builder, Entry, Id, Kind, ROOT, Tree};
use crossbeam_channel::{Receiver, RecvTimeoutError, Sender};
use rustc_hash::FxHashSet;
use rustix::fs::{AtFlags, Dir, FileType, Mode, OFlags};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const IDLE: Duration = Duration::from_millis(2);
const MAX_THREADS: usize = 64;

#[derive(Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub dirs: AtomicU64,
    pub bytes: AtomicU64,
    pub unreadable: AtomicU64,
    cancel: AtomicBool,
}

impl Progress {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

struct Job {
    id: Id,
    path: PathBuf,
}

struct Rules {
    devices: FxHashSet<u64>,
    skip: FxHashSet<PathBuf>,
}

impl Rules {
    fn for_root(root: &Path) -> anyhow::Result<Self> {
        let mut devices = FxHashSet::default();
        devices.insert(device_of(root)?);
        let mut skip = FxHashSet::default();
        if root == Path::new("/") {
            if let Ok(data) = device_of(Path::new("/System/Volumes/Data")) {
                devices.insert(data);
            }
            for path in ["/System/Volumes", "/Volumes", "/dev", "/cores"] {
                skip.insert(PathBuf::from(path));
            }
        }
        Ok(Self { devices, skip })
    }
}

fn device_of(path: &Path) -> anyhow::Result<u64> {
    let stat = rustix::fs::stat(path)?;
    Ok(u64::from(stat.st_dev.cast_unsigned()))
}

struct Shared {
    builder: Mutex<Builder>,
    jobs: Sender<Job>,
    queue: Receiver<Job>,
    pending: AtomicUsize,
    progress: Arc<Progress>,
    rules: Rules,
}

pub fn threads() -> usize {
    std::thread::available_parallelism().map_or(8, |n| n.get() * 4 / 3).clamp(4, MAX_THREADS)
}

pub fn scan(root: &Path, name: String, threads: usize, progress: &Arc<Progress>) -> anyhow::Result<Tree> {
    let (jobs, queue) = crossbeam_channel::unbounded();
    let shared = Shared { builder: Mutex::new(Builder::new()), jobs, queue, pending: AtomicUsize::new(1), progress: Arc::clone(progress), rules: Rules::for_root(root)? };
    shared.jobs.send(Job { id: ROOT, path: root.to_path_buf() })?;
    std::thread::scope(|scope| {
        for _ in 0..threads.clamp(1, MAX_THREADS) {
            scope.spawn(|| shared.work());
        }
    });
    anyhow::ensure!(!progress.cancelled(), "The scan was cancelled");
    let builder = shared.builder.into_inner().map_err(|_| anyhow::anyhow!("a scan thread failed"))?;
    Ok(builder.finish(root.to_path_buf(), name))
}

impl Shared {
    fn work(&self) {
        loop {
            if self.progress.cancelled() {
                break;
            }
            match self.queue.recv_timeout(IDLE) {
                Ok(job) => {
                    self.run(&job);
                    self.pending.fetch_sub(1, Ordering::AcqRel);
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.pending.load(Ordering::Acquire) == 0 {
                        break;
                    }
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    }

    fn run(&self, job: &Job) {
        let Ok(batch) = read(&job.path, &self.rules) else {
            self.progress.unreadable.fetch_add(1, Ordering::Relaxed);
            return;
        };
        let bytes: u64 = batch.entries.iter().map(|e| e.size).sum();
        self.progress.files.fetch_add(batch.entries.len() as u64, Ordering::Relaxed);
        self.progress.dirs.fetch_add(1, Ordering::Relaxed);
        self.progress.bytes.fetch_add(bytes, Ordering::Relaxed);
        let first = match self.builder.lock() {
            Ok(mut builder) => builder.add_children(job.id, &batch),
            Err(_) => return,
        };
        let Ok(first) = first else {
            self.progress.cancel();
            return;
        };
        for ((entry, name), id) in batch.named().zip(first..) {
            if !entry.descend {
                continue;
            }
            let path = job.path.join(name);
            if self.rules.skip.contains(&path) {
                continue;
            }
            self.pending.fetch_add(1, Ordering::AcqRel);
            if self.jobs.send(Job { id, path }).is_err() {
                self.pending.fetch_sub(1, Ordering::AcqRel);
            }
        }
    }
}

fn read(path: &Path, rules: &Rules) -> rustix::io::Result<Batch> {
    let fd = rustix::fs::open(path, OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC, Mode::empty())?;
    let own = rustix::fs::fstat(&fd)?;
    let mut batch = Batch::default();
    if !rules.devices.contains(&u64::from(own.st_dev.cast_unsigned())) {
        return Ok(batch);
    }
    let mut dir = Dir::new(fd)?;
    while let Some(entry) = dir.read() {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name().to_bytes();
        if name == b"." || name == b".." {
            continue;
        }
        let Ok(name_len) = u16::try_from(name.len()) else { continue };
        let item = if entry.file_type() == FileType::Directory { Entry { name_len, kind: Kind::Dir, size: 0, link: None, descend: true } } else { describe(&dir, entry.file_name(), name_len) };
        batch.names.extend_from_slice(name);
        batch.entries.push(item);
    }
    Ok(batch)
}

fn describe(dir: &Dir, name: &std::ffi::CStr, name_len: u16) -> Entry {
    let stat = dir.fd().and_then(|fd| rustix::fs::statat(fd, name, AtFlags::SYMLINK_NOFOLLOW));
    let Ok(stat) = stat else { return Entry { name_len, kind: Kind::File, size: 0, link: None, descend: false } };
    let kind = match FileType::from_raw_mode(stat.st_mode) {
        FileType::Directory => Kind::Dir,
        FileType::Symlink => Kind::Link,
        _ => Kind::File,
    };
    let size = u64::try_from(stat.st_blocks).unwrap_or(0).saturating_mul(512);
    let link = (kind != Kind::Dir && stat.st_nlink > 1).then(|| (u64::from(stat.st_dev.cast_unsigned()), stat.st_ino));
    Entry { name_len, kind, size, link, descend: kind == Kind::Dir }
}

pub fn display_name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}
