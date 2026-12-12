// Unit tests for axinstall-cli.
//
// System commands and the /mnt, /etc and /dev paths are mocked (see mock.rs),
// so the tests never touch real disks or the real system.

pub mod mock;

mod args;
mod base;
mod cli;
mod config;
mod desktops;
mod exec;
mod files;
mod locale;
mod logging;
mod network;
mod partition;
mod users;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

// Counter used to give every temporary directory a unique name,
// because tests run in parallel.
static TEMP_DIR_COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Creates a fresh, empty temporary directory for a test.
pub fn make_temp_dir(test_name: &str) -> PathBuf {
    let id = TEMP_DIR_COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "axinstall-test-{}-{}-{}",
        std::process::id(),
        test_name,
        id
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// Converts a path to a String (the code under test takes &str).
pub fn path_str(path: &PathBuf) -> String {
    path.to_string_lossy().to_string()
}

/// Writes a file inside the fake root, creating parent directories.
/// `path` is the "system" path, e.g. "/mnt/etc/hosts".
pub fn write_in_root(root: &Path, path: &str, content: &str) {
    let full = root.join(path.trim_start_matches('/'));
    fs::create_dir_all(full.parent().unwrap()).unwrap();
    fs::write(full, content).unwrap();
}

/// Reads a file inside the fake root.
pub fn read_in_root(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path.trim_start_matches('/'))).unwrap()
}

/// Enables the mock with a fake root containing the files a typical
/// installation expects to exist (live system files and a basic /mnt).
pub fn mock_root(test_name: &str) -> (mock::MockGuard, PathBuf) {
    let root = make_temp_dir(test_name);

    // Live system
    write_in_root(&root, "/etc/pacman.conf", "[options]\nColor\n");
    // Fake block device
    write_in_root(&root, "/dev/sda", "");
    // Target system
    write_in_root(&root, "/mnt/etc/pacman.conf", "[options]\nColor\n");
    write_in_root(&root, "/mnt/etc/locale.gen", "");
    write_in_root(&root, "/mnt/etc/fstab", "");
    write_in_root(&root, "/mnt/etc/sudoers", "# %wheel ALL=(ALL:ALL) ALL\n");
    fs::create_dir_all(root.join("mnt/etc/default")).unwrap();
    fs::create_dir_all(root.join("mnt/boot/efi")).unwrap();

    let guard = mock::start(root.clone());
    (guard, root)
}
