use super::{mock, mock_root, read_in_root, write_in_root};
use crate::functions::users::*;

#[test]
fn new_user_hashes_password_with_openssl() {
    let (_mock, _root) = mock_root("user_hash");
    mock::set_output("openssl", "$6$hashed\n");

    new_user("ardox", false, "secret", true, "bash");

    assert!(mock::ran("openssl passwd -6 secret"));
    assert!(mock::ran("chroot useradd -m -s /bin/bash -p '$6$hashed' ardox"));
    assert!(!mock::ran("chroot usermod"));
}

#[test]
fn new_user_installs_and_uses_the_right_shell() {
    let cases = [
        ("bash", "bash", "/bin/bash"),
        ("csh", "tcsh", "/usr/bin/csh"),
        ("fish", "fish", "/usr/bin/fish"),
        ("tcsh", "tcsh", "/usr/bin/tcsh"),
        ("zsh", "zsh", "/usr/bin/zsh"),
        ("unknown", "bash", "/usr/bin/bash"),
    ];

    for (shell, package, shell_path) in cases {
        let (_mock, _root) = mock_root("user_shell");

        // Already hashed password (with quotes, like the config file gives it).
        new_user("bob", false, "'hash'", false, shell);

        assert_eq!(
            mock::commands(),
            vec![
                format!("pacstrap /mnt {}", package),
                format!("chroot useradd -m -s {} -p 'hash' bob", shell_path),
            ],
            "shell `{shell}`"
        );
    }
}

#[test]
fn new_user_with_root_configures_sudo_and_accounts_service() {
    let (_mock, root) = mock_root("user_root");

    new_user("ardox", true, "hash", false, "zsh");

    assert!(mock::ran("chroot usermod -aG wheel ardox"));
    let sudoers = read_in_root(&root, "/mnt/etc/sudoers");
    assert!(sudoers.starts_with("%wheel ALL=(ALL:ALL) ALL"));
    assert!(sudoers.contains("Defaults pwfeedback"));
    assert_eq!(
        read_in_root(&root, "/mnt/var/lib/AccountsService/users/ardox"),
        "\n[User]\nSystemAccount=false\n"
    );
}

#[test]
fn new_user_with_root_picks_the_installed_session() {
    let cases = [
        ("/mnt/usr/share/wayland-sessions/sleex.desktop", "Session=sleex"),
        ("/mnt/usr/share/xsessions/theom.desktop", "Session=theom"),
        ("/mnt/usr/share/wayland-sessions/plasma.desktop", "Session=plasma"),
        ("/mnt/usr/share/xsessions/plasma.desktop", "Session=plasma"),
    ];

    for (session_file, expected) in cases {
        let (_mock, root) = mock_root("user_session");
        write_in_root(&root, session_file, "");

        new_user("ardox", true, "hash", false, "bash");

        let user_file = read_in_root(&root, "/mnt/var/lib/AccountsService/users/ardox");
        assert_eq!(user_file, format!("\n[User]\n{}\nSystemAccount=false\n", expected));
    }
}

#[test]
fn hash_pass_returns_openssl_output() {
    let (_mock, _root) = mock_root("hash_pass");
    mock::set_output("openssl", "$6$abc\n");

    assert_eq!(hash_pass("pw"), "$6$abc\n");
}

#[test]
#[should_panic(expected = "Failed to hash password")]
fn hash_pass_panics_when_openssl_fails() {
    let (_mock, _root) = mock_root("hash_pass_fail");
    mock::fail_on("openssl");

    hash_pass("pw");
}

#[test]
fn root_pass_sets_password() {
    let (_mock, _root) = mock_root("root_pass");

    root_pass("'$6$roothash'");

    assert_eq!(
        mock::commands(),
        vec!["chroot usermod --password '$6$roothash' root"]
    );
}

#[test]
fn root_pass_empty_locks_root() {
    let (_mock, _root) = mock_root("root_pass_empty");

    root_pass("  ''  ");

    assert_eq!(mock::commands(), vec!["chroot passwd -l root"]);
}

#[test]
fn new_user_falls_back_to_bash_when_shell_missing_from_local_repo() {
    let (_mock, root) = mock_root("user_shell_local_fallback");
    write_in_root(
        &root,
        &format!("{}/axos-repo.db", crate::internal::install::LOCAL_REPO_DIR),
        "",
    );
    mock::set_output("pacman -Slq", "base\nbash\n");

    new_user("bob", false, "'hash'", false, "fish");

    assert!(mock::ran("chroot useradd -m -s /bin/bash -p 'hash' bob"));
    assert_eq!(crate::internal::install::take_deferred_packages(), vec!["fish"]);
}
