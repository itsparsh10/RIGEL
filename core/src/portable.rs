use std::net::TcpListener;

/// Find an available TCP port starting at `start`, trying up to 20 ports.
pub fn find_available_port(start: u16) -> u16 {
    for port in start..start.saturating_add(20) {
        if TcpListener::bind(("127.0.0.1", port)).is_ok() {
            return port;
        }
    }
    start
}

/// Configure portable runtime: all caches and data stay on the stick.
pub fn configure_portable_env(cache_dir: &std::path::Path, models_dir: &std::path::Path) {
    if let Some(p) = cache_dir.to_str() {
        std::env::set_var("FASTEMBED_CACHE_DIR", p);
    }
    if let Some(p) = models_dir.to_str() {
        std::env::set_var("RIGEL_MODELS_DIR", p);
    }
}

/// Get disk space info (total, available, name, mount_point) for a given path.
pub fn get_disk_space(path: &std::path::Path) -> Option<(u64, u64, String, String)> {
    let disks = sysinfo::Disks::new_with_refreshed_list();
    let mut best_match: Option<&sysinfo::Disk> = None;
    let mut best_match_len = 0;
    
    for disk in &disks {
        let mount_str = disk.mount_point().to_string_lossy();
        let path_str = path.to_string_lossy();
        if path_str.starts_with(mount_str.as_ref()) {
            if mount_str.len() > best_match_len {
                best_match_len = mount_str.len();
                best_match = Some(disk);
            }
        }
    }
    
    best_match.map(|disk| {
        let total = disk.total_space();
        let available = disk.available_space();
        let name = disk.name().to_string_lossy().to_string();
        let mount = disk.mount_point().to_string_lossy().to_string();
        (total, available, name, mount)
    })
}
