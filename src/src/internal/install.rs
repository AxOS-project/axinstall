use crate::internal::exec::exec;
use crate::internal::*;
use std::collections::HashSet;
use std::path::Path;
use std::process::Command;
use std::sync::{Mutex, OnceLock};

pub const LOCAL_REPO_DIR: &str = "/run/archiso/bootmnt/axos-repo";
const ISO_OFFLINE_CONF: &str = "/etc/pacman-offline.conf";
const TEMP_OFFLINE_CONF: &str = "/tmp/axinstall-offline-pacman.conf";
const TEMP_OFFLINE_DB: &str = "/tmp/axinstall-offline-db";

struct LocalRepo {
    pacman_conf: String,
    packages: HashSet<String>,
}

static LOCAL_REPO: OnceLock<Option<LocalRepo>> = OnceLock::new();
static DEFERRED_PKGS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

fn deferred_store() -> &'static Mutex<Vec<String>> {
    DEFERRED_PKGS.get_or_init(|| Mutex::new(Vec::new()))
}

/// Detects the pacman repository name from the `.db` file inside `repo_dir`.
fn detect_repo_name(repo_dir: &Path) -> String {
    if let Ok(entries) = std::fs::read_dir(repo_dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".db") && !name.ends_with(".db.sig") {
                return name.trim_end_matches(".db").to_string();
            }
        }
    }
    String::from("axos-repo")
}

/// Initializes the local ISO repository configuration and caches its available package/group names.
fn init_local_repo() -> Option<LocalRepo> {
    let pacman_conf = if Path::new(ISO_OFFLINE_CONF).exists() {
        ISO_OFFLINE_CONF.to_string()
    } else if Path::new(LOCAL_REPO_DIR).is_dir() {
        let repo_name = detect_repo_name(Path::new(LOCAL_REPO_DIR));
        let conf_content = format!(
            "[options]\n\
             HoldPkg = pacman glibc\n\
             Architecture = auto\n\
             SigLevel = Optional TrustAll\n\
             LocalFileSigLevel = Optional\n\
             \n\
             [{repo_name}]\n\
             Server = file://{LOCAL_REPO_DIR}\n"
        );
        if let Err(e) = std::fs::write(TEMP_OFFLINE_CONF, conf_content) {
            log::warn!("Failed to write {}: {}", TEMP_OFFLINE_CONF, e);
            return None;
        }
        log::info!(
            "Using local ISO repository [{}] at {}",
            repo_name,
            LOCAL_REPO_DIR
        );
        TEMP_OFFLINE_CONF.to_string()
    } else {
        log::warn!(
            "Local ISO repository not found at {}; falling back to online pacstrap",
            LOCAL_REPO_DIR
        );
        return None;
    };

    // Sync the local file:// database into a temporary dbpath so we don't touch the live system's DB.
    let _ = std::fs::create_dir_all(TEMP_OFFLINE_DB);
    let sync_status = Command::new("pacman")
        .args(["-Sy", "--config", &pacman_conf, "--dbpath", TEMP_OFFLINE_DB])
        .status();
    if !matches!(sync_status, Ok(s) if s.success()) {
        log::warn!("Failed to sync local ISO repository database; falling back to online pacstrap");
        return None;
    }

    let mut packages = HashSet::new();
    // Collect both package names (-Slq) and package group names (-Sgq) from the local repo.
    for flag in ["-Slq", "-Sgq"] {
        if let Ok(output) = Command::new("pacman")
            .args([flag, "--config", &pacman_conf, "--dbpath", TEMP_OFFLINE_DB])
            .output()
        {
            if output.status.success() {
                for line in String::from_utf8_lossy(&output.stdout).lines() {
                    let pkg = line.trim();
                    if !pkg.is_empty() {
                        packages.insert(pkg.to_string());
                    }
                }
            }
        }
    }

    log::info!(
        "Loaded {} packages/groups from local ISO repository",
        packages.len()
    );
    Some(LocalRepo {
        pacman_conf,
        packages,
    })
}

fn get_local_repo() -> Option<&'static LocalRepo> {
    LOCAL_REPO.get_or_init(init_local_repo).as_ref()
}

/// Returns `true` if a local ISO package repository is available.
pub fn has_local_repo() -> bool {
    get_local_repo().is_some()
}

/// Returns `true` if the given package or group exists in the local ISO repository.
pub fn is_in_local_repo(pkg: &str) -> bool {
    get_local_repo()
        .map(|repo| repo.packages.contains(pkg))
        .unwrap_or(false)
}

/// Queues packages to be installed during the online phase (if network is available).
pub fn defer_packages(pkgs: Vec<String>) {
    let mut store = deferred_store().lock().unwrap();
    for pkg in pkgs {
        if !pkg.is_empty() && !store.contains(&pkg) {
            store.push(pkg);
        }
    }
}

/// Takes and clears all packages queued for the online phase.
pub fn take_deferred_packages() -> Vec<String> {
    let mut store = deferred_store().lock().unwrap();
    std::mem::take(&mut *store)
}

/// Removes temporary offline pacman config and database files from `/tmp`.
pub fn cleanup_offline_files() {
    let _ = std::fs::remove_file(TEMP_OFFLINE_CONF);
    let _ = std::fs::remove_dir_all(TEMP_OFFLINE_DB);
}

/// Installs a list of packages into `/mnt` using `pacstrap`.
///
/// - When the local ISO repository is available, packages present in it are installed
///   offline via `pacstrap -C <offline_conf> /mnt ...`, and any packages not in the
///   local repo are deferred to the online phase.
/// - If no local ISO repository is found, falls back to standard online `pacstrap`.
pub fn install(pkgs: Vec<String>, attempt_retries: bool) {
    if pkgs.is_empty() {
        return;
    }
    if let Some(repo) = get_local_repo() {
        let mut local_pkgs = Vec::new();
        let mut missing_pkgs = Vec::new();
        for pkg in pkgs {
            if repo.packages.contains(&pkg) {
                local_pkgs.push(pkg);
            } else {
                missing_pkgs.push(pkg);
            }
        }

        if !missing_pkgs.is_empty() {
            log::info!(
                "Packages not in local ISO repo (deferred to online phase): {}",
                missing_pkgs.join(", ")
            );
            defer_packages(missing_pkgs);
        }

        if local_pkgs.is_empty() {
            return;
        }

        let mut local_args = vec![
            String::from("-C"),
            repo.pacman_conf.clone(),
            String::from("/mnt"),
        ];
        local_args.extend(local_pkgs.iter().cloned());

        if attempt_retries {
            let result = retry(3, || exec("pacstrap", local_args.clone()));
            exec_eval(
                result,
                &format!("Install local packages {}", local_pkgs.join(", ")),
            );
        } else {
            soft_exec_eval(
                exec("pacstrap", local_args),
                &format!("Install local packages {}", local_pkgs.join(", ")),
            );
        }
        return;
    }

    let mut pacstrap_args = vec![String::from("/mnt")];
    pacstrap_args.extend(pkgs.iter().cloned());
    if attempt_retries {
        let result = retry(3, || exec("pacstrap", pacstrap_args.clone()));
        exec_eval(result, &format!("Install packages {}", pkgs.join(", ")));
    } else {
        soft_exec_eval(
            exec("pacstrap", pacstrap_args),
            format!("Install packages {}", pkgs.join(", ")).as_str(),
        );
    }
}

/// Installs packages inside `/mnt` using `pacman` during the online phase.
/// Non-fatal: logs a warning on failure and returns `true` only if `pacman` succeeded.
pub fn chroot_install(pkgs: Vec<String>) -> bool {
    if pkgs.is_empty() {
        return true;
    }
    let mut args = vec![
        String::from("-S"),
        String::from("--noconfirm"),
        String::from("--needed"),
    ];
    args.extend(pkgs.iter().cloned());

    let result = exec::exec_chroot("pacman", args);
    match &result {
        Ok(status) if status.success() => {
            log::info!("Installed online packages: {}", pkgs.join(", "));
            true
        }
        _ => {
            soft_exec_eval(
                result,
                &format!("Install online packages {}", pkgs.join(", ")),
            );
            false
        }
    }
}

/// Retries a fallible operation a fixed number of times with exponential backoff.
///
/// - Starts with a 1 second delay, then doubles (1s, 2s, 4s, ...).
/// - Logs a warning on each failed attempt (including non-zero exit status).
/// - Returns the first successful result, or the final status/error if all attempts fail.
pub(crate) fn retry<F>(mut attempts: u32, mut f: F) -> std::io::Result<std::process::ExitStatus>
where
    F: FnMut() -> std::io::Result<std::process::ExitStatus>,
{
    let mut delay = 1;
    loop {
        match f() {
            Ok(status) if status.success() => return Ok(status),
            Ok(status) if attempts > 1 => {
                log::warn!(
                    "Command exited with code {}. Retrying in {}s...",
                    status.code().unwrap_or(-1),
                    delay
                );
                std::thread::sleep(std::time::Duration::from_secs(delay));
                attempts -= 1;
                delay *= 2;
            }
            Ok(status) => return Ok(status),
            Err(e) if attempts > 1 => {
                log::warn!("Operation failed: {}. Retrying in {}s...", e, delay);
                std::thread::sleep(std::time::Duration::from_secs(delay));
                attempts -= 1;
                delay *= 2;
            }
            Err(e) => return Err(e),
        }
    }
}
