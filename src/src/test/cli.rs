use super::{mock, mock_root, read_in_root, write_in_root};
use crate::args::Opt;
use crate::run;
use clap::Parser;

#[test]
fn run_dispatches_partition_and_install_base_and_keyring() {
    let (_mock, _root) = mock_root("cli_part_base_keyring");

    run(Opt::try_parse_from(["axinstall-cli", "partition", "auto", "/dev/sda", "--efi"]).unwrap());
    assert!(mock::ran("parted -s /dev/sda mklabel gpt"));

    run(Opt::try_parse_from(["axinstall-cli", "install-base", "--kernel", "linux"]).unwrap());
    assert!(mock::ran("pacstrap /mnt base linux linux-headers"));

    run(Opt::try_parse_from(["axinstall-cli", "setup-keyring"]).unwrap());
    assert!(mock::ran("chroot pacman-key --init"));
}

#[test]
fn run_dispatches_genfstab_and_bootloaders() {
    let (_mock, _root) = mock_root("cli_fstab_boot");

    run(Opt::try_parse_from(["axinstall-cli", "genfstab"]).unwrap());
    assert!(mock::ran("bash -c genfstab -U /mnt >> /mnt/etc/fstab"));

    run(Opt::try_parse_from(["axinstall-cli", "bootloader", "grub-efi", "/boot/efi"]).unwrap());
    assert!(mock::ran("chroot grub-install --target=x86_64-efi"));

    run(Opt::try_parse_from(["axinstall-cli", "bootloader", "grub-legacy", "/dev/sda"]).unwrap());
    assert!(mock::ran("chroot grub-install --target=i386-pc /dev/sda"));
}

#[test]
fn run_dispatches_locale_and_networking() {
    let (_mock, root) = mock_root("cli_locale_net");

    run(Opt::try_parse_from([
        "axinstall-cli",
        "locale",
        "us",
        "UTC",
        "en_US.UTF-8",
        "UTF-8",
    ])
    .unwrap());
    assert!(mock::ran("chroot locale-gen"));
    assert_eq!(read_in_root(&root, "/mnt/etc/vconsole.conf"), "\nKEYMAP=us\n");

    run(Opt::try_parse_from(["axinstall-cli", "networking", "myhost", "--ipv6"]).unwrap());
    assert!(read_in_root(&root, "/mnt/etc/hosts").contains("::1 localhost"));
    assert_eq!(read_in_root(&root, "/mnt/etc/hostname"), "\nmyhost\n");

    run(Opt::try_parse_from(["axinstall-cli", "networking", "myhost2"]).unwrap());
    assert_eq!(read_in_root(&root, "/mnt/etc/hostname"), "\nmyhost2\n");
}

#[test]
fn run_dispatches_swap_copy_live_nvidia_flatpak_desktops() {
    let (_mock, _root) = mock_root("cli_misc");

    run(Opt::try_parse_from(["axinstall-cli", "swap", "512"]).unwrap());
    assert!(mock::ran("fallocate -l 512M /mnt/swapfile"));

    run(Opt::try_parse_from(["axinstall-cli", "copy-live-config"]).unwrap());

    run(Opt::try_parse_from(["axinstall-cli", "nvidia"]).unwrap());
    assert!(mock::ran("chroot mkinitcpio -P"));

    run(Opt::try_parse_from(["axinstall-cli", "install-flatpak"]).unwrap());
    assert!(mock::ran("pacstrap /mnt flatpak"));

    run(Opt::try_parse_from(["axinstall-cli", "desktops", "None/DIY"]).unwrap());
    assert!(mock::ran("pacstrap /mnt networkmanager"));
}

#[test]
fn run_dispatches_users_and_config() {
    let (_mock, root) = mock_root("cli_users_config");
    mock::set_output("openssl", "$6$hash\n");

    run(Opt::try_parse_from([
        "axinstall-cli",
        "users",
        "new-user",
        "alice",
        "pw",
        "bash",
    ])
    .unwrap());
    assert!(mock::ran("chroot useradd -m -s /bin/bash -p '$6$hash' alice"));

    run(Opt::try_parse_from(["axinstall-cli", "users", "root-password", "pw"]).unwrap());
    assert!(mock::ran("chroot usermod --password 'pw' root"));

    let config_path = root.join("config.json");
    write_in_root(
        &root,
        "/config.json",
        r#"{
          "partition": { "device": "sda", "mode": "Auto", "efi": true, "partitions": [] },
          "bootloader": { "type": "grub-efi", "location": "/boot/efi" },
          "locale": { "locale": ["en_US.UTF-8 UTF-8"], "keymap": "us", "timezone": "UTC" },
          "networking": { "hostname": "axos", "ipv6": false },
          "users": [],
          "rootpass": "",
          "desktop": "none",
          "swap": 0,
          "nvidia": false,
          "extra_packages": [],
          "kernel": "linux",
          "flatpak": false
        }"#,
    );
    run(Opt::try_parse_from(["axinstall-cli", "config", config_path.to_str().unwrap()]).unwrap());
    assert!(mock::ran("chroot passwd -l root"));
}
