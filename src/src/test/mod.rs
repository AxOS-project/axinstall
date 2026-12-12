// Unit tests for axinstall-cli.
// Only code that is safe to run on a developer machine is tested here:
// nothing touches /mnt, real disks, or runs pacstrap / parted / mount.

mod args;
mod base;
mod exec;
mod files;
mod partition;

use std::path::PathBuf;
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
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Converts a path to a &str-friendly String (the code under test takes &str).
pub fn path_str(path: &PathBuf) -> String {
    path.to_string_lossy().to_string()
}
