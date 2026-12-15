use super::{make_temp_dir, mock, mock_root, read_in_root, write_in_root};
use crate::internal::config::read_config;

#[test]
#[should_panic(expected = "Read config file")]
fn read_config_crashes_when_file_is_missing() {
    let (_mock, _root) = mock_root("config_missing");
    let dir = make_temp_dir("config_missing_path");
    read_config(dir.join("does-not-exist.json"));
}

#[test]
#[should_panic(expected = "Parse config file")]
fn read_config_crashes_on_invalid_json() {
    let (_mock, root) = mock_root("config_invalid");
    let path = root.join("bad.json");
    std::fs::write(&path, "{ not valid json").unwrap();
    read_config(path);
}

#[test]
fn read_config_full_auto_efi_installation() {
    let (_mock, root) = mock_root("config_auto_efi");
    write_in_root(&root, "/mnt/etc/pacman.d/chaotic-mirrorlist", "");
    let path = root.join("config.json");
    std::fs::write(
        &path,
        r#"{
          "partition": {
            "device": "sda",
            "mode": "Auto",
            "efi": true,
            "partitions": [":/dev/sda1:fat32", "none:/dev/sda2:ext4"]
          },
          "bootloader": { "type": "grub-efi", "location": "/boot/efi" },
          "locale": { "locale": ["en_US.UTF-8 UTF-8"], "keymap": "us", "timezone": "Europe/Berlin" },
          "networking": { "hostname": "axos-box", "ipv6": true },
          "users": [
            { "name": "ardox", "password": "hashed", "hasroot": true, "shell": "zsh" }
          ],
          "rootpass": "roothash",
          "desktop": "kde",
          "swap": 1024,
          "nvidia": true,
          "extra_packages": ["htop"],
          "kernel": "linux-zen",
          "flatpak": true,
          "secure_boot": true,
          "chaotic_aur": true
        }"#,
    )
    .unwrap();

    read_config(path);

    assert!(mock::ran("parted -s /dev/sda mklabel gpt"));
    assert!(mock::ran("pacstrap /mnt base axos-linux-zen-signed linux-zen-headers"));
    assert!(mock::ran("pacstrap /mnt flatpak"));
    assert!(mock::ran("chroot grub-install --target=x86_64-efi"));
    assert!(mock::ran("chroot ln -sf /usr/share/zoneinfo/Europe/Berlin /etc/localtime"));
    assert!(read_in_root(&root, "/mnt/etc/hosts").contains("::1 localhost"));
    assert!(mock::ran("pacstrap /mnt plasma-meta"));
    assert!(mock::ran("chroot useradd -m -s /usr/bin/zsh -p 'hashed' ardox"));
    assert!(mock::ran("chroot usermod --password 'roothash' root"));
    assert!(mock::ran("pacstrap /mnt dkms nvidia-dkms"));
    assert!(mock::ran("fallocate -l 1024M /mnt/swapfile"));
    assert!(mock::ran("pacstrap /mnt htop"));
}

#[test]
fn read_config_manual_legacy_with_partition_fallback() {
    let (_mock, root) = mock_root("config_manual_legacy");
    let path = root.join("config.json");
    std::fs::write(
        &path,
        r#"{
          "partition": {
            "device": "",
            "mode": "Manual",
            "efi": false,
            "partitions": ["/:/dev/sda2:ext4", "/boot:/dev/sda1:ext4"]
          },
          "bootloader": { "type": "grub-legacy", "location": "/boot/efi" },
          "locale": { "locale": ["fr_FR.UTF-8 UTF-8"], "keymap": "fr", "timezone": "Europe/Paris" },
          "networking": { "hostname": "legacy", "ipv6": false },
          "users": [],
          "rootpass": "",
          "desktop": "sleex",
          "swap": 0,
          "nvidia": false,
          "extra_packages": [],
          "kernel": "linux",
          "flatpak": false
        }"#,
    )
    .unwrap();

    read_config(path);

    assert!(mock::ran("mkfs.ext4 -F /dev/sda2"));
    assert!(mock::ran("chroot grub-install --target=i386-pc /dev/sda"));
    assert!(mock::ran("pacstrap /mnt sleex"));
    assert!(mock::ran("chroot passwd -l root"));
}

#[test]
fn read_config_legacy_explicit_location_and_desktop_variants() {
    for (desktop, expected_cmd) in [
        ("plasma", "pacstrap /mnt plasma-meta"),
        ("theom", "pacstrap /mnt theom"),
        ("none/diy", "pacstrap /mnt networkmanager"),
    ] {
        let (_mock, root) = mock_root("config_variants");
        let path = root.join("config.json");
        std::fs::write(
            &path,
            format!(
                r#"{{
                  "partition": {{ "device": "/dev/sda", "mode": "Auto", "efi": false, "partitions": [] }},
                  "bootloader": {{ "type": "grub-legacy", "location": "/dev/sda" }},
                  "locale": {{ "locale": ["en_US.UTF-8 UTF-8"], "keymap": "us", "timezone": "UTC" }},
                  "networking": {{ "hostname": "box", "ipv6": false }},
                  "users": [],
                  "rootpass": "",
                  "desktop": "{desktop}",
                  "swap": 0,
                  "nvidia": false,
                  "extra_packages": [],
                  "kernel": "linux",
                  "flatpak": false
                }}"#
            ),
        )
        .unwrap();

        read_config(path);

        assert!(mock::ran("chroot grub-install --target=i386-pc /dev/sda"));
        assert!(mock::ran(expected_cmd), "missing `{expected_cmd}` for {desktop}");
    }
}

#[test]
fn read_config_local_repo_online_runs_phase2_update_deferred_and_clean() {
    let (_mock, root) = mock_root("config_local_online");
    write_in_root(
        &root,
        &format!("{}/axos-repo.db", crate::internal::install::LOCAL_REPO_DIR),
        "",
    );
    mock::set_output(
        "pacman -Slq",
        "base\nlinux\nlinux-headers\ngrub\nefibootmgr\nos-prober\nnetworkmanager\nbash\n",
    );
    let path = root.join("config.json");
    std::fs::write(
        &path,
        r#"{
          "partition": { "device": "sda", "mode": "Auto", "efi": true, "partitions": [] },
          "bootloader": { "type": "grub-efi", "location": "/boot/efi" },
          "locale": { "locale": ["en_US.UTF-8 UTF-8"], "keymap": "us", "timezone": "UTC" },
          "networking": { "hostname": "box", "ipv6": false },
          "users": [],
          "rootpass": "",
          "desktop": "none/diy",
          "swap": 0,
          "nvidia": true,
          "extra_packages": ["discord"],
          "kernel": "linux",
          "flatpak": true
        }"#,
    )
    .unwrap();

    read_config(path);

    // Phase 1 installed locally with -C
    assert!(mock::ran("pacstrap -C /tmp/axinstall-offline-pacman.conf /mnt"));
    // Phase 2 updated, installed deferred packages + nvidia + flathub, regenerated boot & cleaned
    assert!(mock::ran("chroot pacman -Syu --noconfirm"));
    assert!(mock::ran("chroot pacman -S --noconfirm --needed"));
    assert!(mock::ran("chroot flatpak remote-add --if-not-exists flathub"));
    assert!(mock::ran("chroot mkinitcpio -P"));
    assert!(mock::ran("chroot pacman -Scc --noconfirm"));
}

#[test]
fn read_config_local_repo_offline_skips_online_phase_and_cleans() {
    let (_mock, root) = mock_root("config_local_offline");
    write_in_root(
        &root,
        &format!("{}/axos-repo.db", crate::internal::install::LOCAL_REPO_DIR),
        "",
    );
    mock::set_output(
        "pacman -Slq",
        "base\nlinux\nlinux-headers\ngrub\nefibootmgr\nos-prober\nnetworkmanager\n",
    );
    mock::fail_on("curl");

    let path = root.join("config.json");
    std::fs::write(
        &path,
        r#"{
          "partition": { "device": "sda", "mode": "Auto", "efi": true, "partitions": [] },
          "bootloader": { "type": "grub-efi", "location": "/boot/efi" },
          "locale": { "locale": ["en_US.UTF-8 UTF-8"], "keymap": "us", "timezone": "UTC" },
          "networking": { "hostname": "box", "ipv6": false },
          "users": [],
          "rootpass": "",
          "desktop": "none/diy",
          "swap": 0,
          "nvidia": false,
          "extra_packages": ["discord"],
          "kernel": "linux",
          "flatpak": false
        }"#,
    )
    .unwrap();

    read_config(path);

    assert!(mock::ran("pacstrap -C /tmp/axinstall-offline-pacman.conf /mnt"));
    assert!(!mock::ran("chroot pacman -Syu"));
    assert!(mock::ran("chroot pacman -Scc --noconfirm"));
}
