mod app;
mod chart;
mod format;
mod platform;
mod scan;
mod ui;
mod volumes;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("scan") {
        let path = args.get(1).map_or_else(|| PathBuf::from("/"), PathBuf::from);
        return bench(&path, args.get(2).and_then(|n| n.parse().ok()).unwrap_or_else(scan::threads));
    }
    app::run(args.first().map(PathBuf::from).filter(|path| path.is_dir()));
    ExitCode::SUCCESS
}

fn bench(path: &Path, threads: usize) -> ExitCode {
    let progress = Arc::new(scan::Progress::default());
    let started = Instant::now();
    match scan::scan(path, scan::display_name(path), threads, &progress) {
        Ok(tree) => {
            let seconds = started.elapsed().as_secs_f64();
            let cache = cache_timing(&tree, seconds, &progress);
            let report = serde_json::json!({
                "cache": cache,
                "path": path,
                "threads": threads,
                "seconds": seconds,
                "nodes": tree.len(),
                "bytes": tree.node(scan::ROOT).size,
                "unreadable": progress.unreadable.load(std::sync::atomic::Ordering::Relaxed),
            });
            write_stdout(&report.to_string());
            ExitCode::SUCCESS
        }
        Err(e) => {
            write_stdout(&serde_json::json!({ "error": format!("{e:#}") }).to_string());
            ExitCode::FAILURE
        }
    }
}

fn cache_timing(tree: &scan::Tree, seconds: f64, progress: &scan::Progress) -> serde_json::Value {
    let Some(dir) = scan::store::dir() else { return serde_json::Value::Null };
    let meta = scan::store::Meta::new(tree, seconds, progress.files.load(std::sync::atomic::Ordering::Relaxed), progress.unreadable.load(std::sync::atomic::Ordering::Relaxed));
    let saving = Instant::now();
    if let Err(e) = scan::store::save(&dir, tree, &meta) {
        return serde_json::json!({ "error": format!("{e:#}") });
    }
    let save_seconds = saving.elapsed().as_secs_f64();
    let loading = Instant::now();
    let loaded = scan::store::load(&dir, tree.root_path()).map(|(t, _)| t.len());
    serde_json::json!({ "save_seconds": save_seconds, "load_seconds": loading.elapsed().as_secs_f64(), "loaded_nodes": loaded.ok() })
}

#[expect(clippy::print_stdout, reason = "the scan command prints its report as JSON on stdout")]
fn write_stdout(text: &str) {
    println!("{text}");
}
