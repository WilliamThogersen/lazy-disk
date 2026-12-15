use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Volume {
    pub name: String,
    pub mount: PathBuf,
    pub total: u64,
    pub free: u64,
    pub startup: bool,
    pub removable: bool,
}

impl Volume {
    pub fn used(&self) -> u64 {
        self.total.saturating_sub(self.free)
    }
}

pub fn list() -> Vec<Volume> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut volumes: Vec<Volume> = Vec::new();
    for disk in disks.list() {
        let mount = disk.mount_point().to_path_buf();
        let startup = mount.as_os_str() == "/";
        if !startup && !mount.starts_with("/Volumes") {
            continue;
        }
        if volumes.iter().any(|v| v.mount == mount) || disk.total_space() == 0 {
            continue;
        }
        let name = disk.name().to_string_lossy().into_owned();
        let name = if name.is_empty() { crate::scan::display_name(&mount) } else { name };
        volumes.push(Volume { name, mount, total: disk.total_space(), free: disk.available_space(), startup, removable: disk.is_removable() });
    }
    volumes.sort_by_key(|v| (!v.startup, v.name.to_lowercase()));
    volumes
}
