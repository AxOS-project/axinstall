use crate::internal::exec::{exec, exec_output};
use crate::internal::install::{install, retry};
use crate::internal::{files_eval, soft_exec_eval};
use std::io;
use std::process::Command;

// exec / exec_output

#[test]
fn exec_returns_success_status() {
    let status = exec("true", vec![]).unwrap();
    assert!(status.success());
}

#[test]
fn exec_returns_failure_status() {
    let status = exec("false", vec![]).unwrap();
    assert!(!status.success());
}

#[test]
fn exec_passes_arguments() {
    let status = exec("test", vec![String::from("1"), String::from("-eq"), String::from("1")]).unwrap();
    assert!(status.success());
}

#[test]
fn exec_fails_for_unknown_command() {
    let result = exec("axinstall-command-that-does-not-exist", vec![]);
    assert!(result.is_err());
}

#[test]
fn exec_output_captures_stdout() {
    let output = exec_output("echo", vec![String::from("hello"), String::from("world")]).unwrap();
    assert_eq!(output, "hello world\n");
}

#[test]
fn exec_output_fails_for_unknown_command() {
    let result = exec_output("axinstall-command-that-does-not-exist", vec![]);
    assert!(result.is_err());
}

// ---------- soft_exec_eval / files_eval ----------
// soft_exec_eval never exits the program, so every branch can be tested.

#[test]
fn soft_exec_eval_handles_success() {
    soft_exec_eval(Command::new("true").status(), "success case");
}

#[test]
fn soft_exec_eval_handles_failure_status() {
    soft_exec_eval(Command::new("false").status(), "failure case");
}

#[test]
fn soft_exec_eval_handles_io_error() {
    soft_exec_eval(Err(io::Error::from_raw_os_error(2)), "error case");
}

#[test]
fn files_eval_handles_success() {
    // Only the Ok branch is tested: the Err branch calls crash() which exits.
    files_eval(Ok(()), "file operation succeeded");
}

// install / retry

#[test]
fn install_with_no_packages_does_nothing() {
    // Returns early before running pacstrap.
    install(vec![], true);
    install(vec![], false);
}

#[test]
fn retry_returns_on_first_success() {
    let mut calls = 0;
    let result = retry(3, || {
        calls += 1;
        Command::new("true").status()
    });
    assert!(result.unwrap().success());
    assert_eq!(calls, 1);
}

#[test]
fn retry_returns_last_failure_when_out_of_attempts() {
    let mut calls = 0;
    let result = retry(1, || {
        calls += 1;
        Command::new("false").status()
    });
    assert!(!result.unwrap().success());
    assert_eq!(calls, 1);
}

#[test]
fn retry_returns_error_when_out_of_attempts() {
    let mut calls = 0;
    let result = retry(1, || {
        calls += 1;
        Err(io::Error::from_raw_os_error(2))
    });
    assert!(result.is_err());
    assert_eq!(calls, 1);
}

#[test]
fn retry_tries_again_after_a_failure() {
    // First call fails, second succeeds (waits 1 second in between).
    let mut calls = 0;
    let result = retry(3, || {
        calls += 1;
        if calls == 1 {
            Command::new("false").status()
        } else {
            Command::new("true").status()
        }
    });
    assert!(result.unwrap().success());
    assert_eq!(calls, 2);
}

#[test]
fn retry_tries_again_after_an_error() {
    // First call returns an error, second succeeds (waits 1 second in between).
    let mut calls = 0;
    let result = retry(3, || {
        calls += 1;
        if calls == 1 {
            Err(io::Error::from_raw_os_error(2))
        } else {
            Command::new("true").status()
        }
    });
    assert!(result.unwrap().success());
    assert_eq!(calls, 2);
}
