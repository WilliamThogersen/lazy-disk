pub mod assets;
pub mod native_window;

use std::path::Path;
use std::process::Command;

const PROTECTED: &str = "/Library/Application Support/com.apple.TCC/TCC.db";
const FULL_DISK_ACCESS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";

pub fn reveal(path: &Path) {
    let _ = Command::new("/usr/bin/open").arg("-R").arg(path).spawn().and_then(|mut child| child.wait());
}

pub fn open_full_disk_access() {
    let _ = Command::new("/usr/bin/open").arg(FULL_DISK_ACCESS).spawn().and_then(|mut child| child.wait());
}

pub fn has_full_disk_access() -> bool {
    std::fs::File::open(PROTECTED).is_ok()
}
