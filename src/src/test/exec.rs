use super::{make_temp_dir, mock, mock_root, read_in_root, write_in_root};
use crate::internal::exec::{exec, exec_output};
use crate::internal::install::{
    chroot_install, cleanup_offline_files, defer_packages, detect_repo_name, has_local_repo,
    install, is_in_local_repo, retry, take_deferred_packages, LOCAL_REPO_DIR,
};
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

//  soft_exec_eval / files_eval 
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

// local ISO repository & online chroot install

#[test]
fn detect_repo_name_reads_db_file_and_ignores_sig() {
    let dir = make_temp_dir("detect_repo_db");
    std::fs::write(dir.join("axos-local.db.sig"), "").unwrap();
    std::fs::write(dir.join("axos-local.db"), "").unwrap();

    assert_eq!(detect_repo_name(&dir), "axos-local");
}

#[test]
fn detect_repo_name_defaults_when_no_db_file() {
    let dir = make_temp_dir("detect_repo_default");
    assert_eq!(detect_repo_name(&dir), "axos-repo");
}

#[test]
fn local_repo_auto_detects_dir_and_loads_packages_and_groups() {
    let (_mock, root) = mock_root("local_repo_dir");
    write_in_root(&root, &format!("{}/custom.db", LOCAL_REPO_DIR), "");
    mock::set_output("pacman -Slq", "base\nlinux\n");
    mock::set_output("pacman -Sgq", "kf6\n");

    assert!(has_local_repo());
    assert!(is_in_local_repo("base"));
    assert!(is_in_local_repo("kf6"));
    assert!(!is_in_local_repo("discord"));

    let conf = read_in_root(&root, "/tmp/axinstall-offline-pacman.conf");
    assert!(conf.contains("[custom]"));
    assert!(conf.contains(&format!("Server = file://{}", LOCAL_REPO_DIR)));

    cleanup_offline_files();
    assert!(!root.join("tmp/axinstall-offline-pacman.conf").exists());
    assert!(!root.join("tmp/axinstall-offline-db").exists());
}

#[test]
fn local_repo_uses_iso_offline_conf_when_present() {
    let (_mock, root) = mock_root("local_repo_iso_conf");
    write_in_root(&root, "/etc/pacman-offline.conf", "[axos-local]\n");
    mock::set_output("pacman -Slq", "base\n");

    assert!(has_local_repo());
    assert!(mock::ran("pacman -Sy --config /etc/pacman-offline.conf"));
}

#[test]
fn local_repo_falls_back_when_pacman_sync_fails() {
    let (_mock, root) = mock_root("local_repo_sync_fail");
    write_in_root(&root, &format!("{}/axos-repo.db", LOCAL_REPO_DIR), "");
    mock::fail_on("pacman -Sy");

    assert!(!has_local_repo());
    assert!(!is_in_local_repo("base"));
}

#[test]
fn install_with_local_repo_splits_local_and_deferred_packages() {
    let (_mock, root) = mock_root("install_local_split");
    write_in_root(&root, &format!("{}/axos-repo.db", LOCAL_REPO_DIR), "");
    mock::set_output("pacman -Slq", "base\nlinux\n");

    install(
        vec![
            String::from("base"),
            String::from("discord"),
            String::from("linux"),
        ],
        true,
    );

    assert!(mock::ran(
        "pacstrap -C /tmp/axinstall-offline-pacman.conf /mnt base linux"
    ));
    assert_eq!(take_deferred_packages(), vec!["discord"]);
}

#[test]
fn install_with_local_repo_soft_mode_and_all_missing() {
    let (_mock, root) = mock_root("install_local_soft");
    write_in_root(&root, &format!("{}/axos-repo.db", LOCAL_REPO_DIR), "");
    mock::set_output("pacman -Slq", "vim\n");

    // All missing -> no pacstrap call, only deferred.
    install(vec![String::from("steam")], false);
    assert!(!mock::ran("pacstrap"));
    assert_eq!(take_deferred_packages(), vec!["steam"]);

    // Soft mode with local package.
    install(vec![String::from("vim")], false);
    assert!(mock::ran(
        "pacstrap -C /tmp/axinstall-offline-pacman.conf /mnt vim"
    ));
}

#[test]
fn defer_packages_deduplicates_and_ignores_empty() {
    let (_mock, _root) = mock_root("defer_dedup");
    defer_packages(vec![
        String::from(""),
        String::from("pkg-a"),
        String::from("pkg-a"),
        String::from("pkg-b"),
    ]);

    assert_eq!(take_deferred_packages(), vec!["pkg-a", "pkg-b"]);
    assert!(take_deferred_packages().is_empty());
}

#[test]
fn chroot_install_handles_empty_success_and_failure() {
    let (_mock, _root) = mock_root("chroot_install");

    assert!(chroot_install(vec![]));
    assert!(mock::commands().is_empty());

    assert!(chroot_install(vec![String::from("htop")]));
    assert!(mock::ran("chroot pacman -S --noconfirm --needed htop"));

    mock::fail_on("chroot pacman");
    assert!(!chroot_install(vec![String::from("bad-pkg")]));
}
