// Test-only mock for system commands and the filesystem root.
//
// When a test calls `mock::start()`:
// - `exec`, `exec_output` and `exec_chroot` no longer run real programs.
//   They record the command line and return a fake result.
// - `files::root_path` rewrites absolute paths (like `/mnt/etc/hosts`)
//   into a temporary directory, so tests never touch the real system.
//
// The state is stored per thread, so tests running in parallel do not
// interfere with each other. It is reset when the returned guard is dropped.

use std::cell::RefCell;
use std::io;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::ExitStatus;

#[derive(Default)]
struct MockState {
    enabled: bool,
    root: PathBuf,
    // Every command that was "run", e.g. "parted -s /dev/sda mklabel gpt".
    commands: Vec<String>,
    // Commands starting with one of these prefixes will fail.
    failing: Vec<String>,
    // (prefix, stdout) pairs used by `exec_output`.
    outputs: Vec<(String, String)>,
}

thread_local! {
    static STATE: RefCell<MockState> = RefCell::new(MockState::default());
}

/// Resets the mock when dropped (also when a test panics).
pub struct MockGuard;

impl Drop for MockGuard {
    fn drop(&mut self) {
        STATE.with(|s| *s.borrow_mut() = MockState::default());
        crate::internal::install::reset_test_state();
    }
}

/// Enables the mock, using `root` as the fake filesystem root.
pub fn start(root: PathBuf) -> MockGuard {
    crate::internal::install::reset_test_state();
    STATE.with(|s| {
        let mut state = s.borrow_mut();
        *state = MockState::default();
        state.enabled = true;
        state.root = root;
    });
    MockGuard
}

pub fn is_enabled() -> bool {
    STATE.with(|s| s.borrow().enabled)
}

/// Makes every command starting with `prefix` fail.
pub fn fail_on(prefix: &str) {
    STATE.with(|s| s.borrow_mut().failing.push(prefix.to_string()));
}

/// Sets the stdout returned by `exec_output` for commands starting with `prefix`.
pub fn set_output(prefix: &str, stdout: &str) {
    STATE.with(|s| {
        s.borrow_mut()
            .outputs
            .push((prefix.to_string(), stdout.to_string()))
    });
}

/// Returns all recorded command lines.
pub fn commands() -> Vec<String> {
    STATE.with(|s| s.borrow().commands.clone())
}

/// Returns true if a recorded command line starts with `prefix`.
pub fn ran(prefix: &str) -> bool {
    commands().iter().any(|c| c.starts_with(prefix))
}

fn record(command: &str, args: &[String]) -> String {
    let line = if args.is_empty() {
        command.to_string()
    } else {
        format!("{} {}", command, args.join(" "))
    };
    STATE.with(|s| s.borrow_mut().commands.push(line.clone()));
    line
}

fn should_fail(line: &str) -> bool {
    STATE.with(|s| s.borrow().failing.iter().any(|p| line.starts_with(p.as_str())))
}

/// Fake version of `exec`: exit code 0, or 1 if the command should fail.
pub fn run(command: &str, args: &[String]) -> io::Result<ExitStatus> {
    let line = record(command, args);
    if should_fail(&line) {
        // The raw value is a wait status: exit code 1 is stored as 1 << 8.
        Ok(ExitStatus::from_raw(1 << 8))
    } else {
        Ok(ExitStatus::from_raw(0))
    }
}

/// Fake version of `exec_output`: returns the configured stdout (or "").
pub fn run_output(command: &str, args: &[String]) -> io::Result<String> {
    let line = record(command, args);
    if should_fail(&line) {
        return Err(io::Error::new(io::ErrorKind::NotFound, "mocked failure"));
    }
    let output = STATE.with(|s| {
        s.borrow()
            .outputs
            .iter()
            .find(|(prefix, _)| line.starts_with(prefix.as_str()))
            .map(|(_, stdout)| stdout.clone())
    });
    Ok(output.unwrap_or_default())
}

/// Rewrites an absolute path into the fake root, if the mock is enabled.
pub fn rewrite_path(path: &str) -> Option<String> {
    STATE.with(|s| {
        let state = s.borrow();
        if state.enabled && path.starts_with('/') {
            let inside = state.root.join(path.trim_start_matches('/'));
            Some(inside.to_string_lossy().to_string())
        } else {
            None
        }
    })
}
