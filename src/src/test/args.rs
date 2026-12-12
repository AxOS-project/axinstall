use crate::args::*;
use clap::Parser;
use std::path::PathBuf;

// Partition / parse_partitions

#[test]
fn partition_new_stores_fields() {
    let p = Partition::new(
        String::from("/mnt"),
        String::from("/dev/sda2"),
        String::from("ext4"),
    );
    assert_eq!(p.mountpoint, "/mnt");
    assert_eq!(p.blockdevice, "/dev/sda2");
    assert_eq!(p.filesystem, "ext4");
}

#[test]
fn parse_partitions_splits_on_colons() {
    let p = parse_partitions("/mnt/boot/efi:/dev/sda1:fat32").unwrap();
    assert_eq!(p.mountpoint, "/mnt/boot/efi");
    assert_eq!(p.blockdevice, "/dev/sda1");
    assert_eq!(p.filesystem, "fat32");
}

// Command line parsing

#[test]
fn parse_partition_auto_with_efi() {
    let opt = Opt::try_parse_from(["axinstall-cli", "partition", "auto", "/dev/sda", "--efi"]).unwrap();
    match opt.command {
        Command::Partition(args) => {
            assert_eq!(args.mode, PartitionMode::Auto);
            assert_eq!(args.device, PathBuf::from("/dev/sda"));
            assert!(args.efi);
            assert!(args.partitions.is_empty());
        }
        _ => panic!("expected the partition command"),
    }
}

#[test]
fn parse_partition_manual_with_partitions() {
    let opt = Opt::try_parse_from([
        "axinstall-cli",
        "partition",
        "manual",
        "/dev/sda",
        "/mnt:/dev/sda2:ext4",
        "/mnt/boot/efi:/dev/sda1:fat32",
    ])
    .unwrap();
    match opt.command {
        Command::Partition(args) => {
            assert_eq!(args.mode, PartitionMode::Manual);
            assert!(!args.efi);
            assert_eq!(args.partitions.len(), 2);
            assert_eq!(args.partitions[1].blockdevice, "/dev/sda1");
        }
        _ => panic!("expected the partition command"),
    }
}

#[test]
fn parse_install_base() {
    let opt = Opt::try_parse_from([
        "axinstall-cli",
        "install-base",
        "--kernel",
        "linux-zen",
        "--secure-boot",
    ])
    .unwrap();
    match opt.command {
        Command::InstallBase(args) => {
            assert_eq!(args.kernel, "linux-zen");
            assert!(args.secure_boot);
        }
        _ => panic!("expected the install-base command"),
    }
}

#[test]
fn parse_bootloader_grub_efi() {
    let opt = Opt::try_parse_from(["axinstall-cli", "bootloader", "grub-efi", "/boot/efi"]).unwrap();
    match opt.command {
        Command::Bootloader {
            subcommand: BootloaderSubcommand::GrubEfi { efidir, secure_boot },
        } => {
            assert_eq!(efidir, PathBuf::from("/boot/efi"));
            assert!(!secure_boot);
        }
        _ => panic!("expected the bootloader grub-efi command"),
    }
}

#[test]
fn parse_bootloader_grub_legacy() {
    let opt = Opt::try_parse_from(["axinstall-cli", "bootloader", "grub-legacy", "/dev/sda"]).unwrap();
    match opt.command {
        Command::Bootloader {
            subcommand: BootloaderSubcommand::GrubLegacy { device },
        } => {
            assert_eq!(device, PathBuf::from("/dev/sda"));
        }
        _ => panic!("expected the bootloader grub-legacy command"),
    }
}

#[test]
fn parse_locale() {
    let opt = Opt::try_parse_from([
        "axinstall-cli",
        "locale",
        "colemak",
        "Europe/Berlin",
        "en_US.UTF-8",
        "UTF-8",
    ])
    .unwrap();
    match opt.command {
        Command::Locale(args) => {
            assert_eq!(args.keyboard, "colemak");
            assert_eq!(args.timezone, "Europe/Berlin");
            assert_eq!(args.locales, vec!["en_US.UTF-8", "UTF-8"]);
        }
        _ => panic!("expected the locale command"),
    }
}

#[test]
fn parse_networking_with_ipv6() {
    let opt = Opt::try_parse_from(["axinstall-cli", "networking", "axos", "--ipv6"]).unwrap();
    match opt.command {
        Command::Networking(args) => {
            assert_eq!(args.hostname, "axos");
            assert!(args.ipv6);
        }
        _ => panic!("expected the networking command"),
    }
}

#[test]
fn parse_swap_size() {
    let opt = Opt::try_parse_from(["axinstall-cli", "swap", "2048"]).unwrap();
    match opt.command {
        Command::Swap { size } => assert_eq!(size, 2048),
        _ => panic!("expected the swap command"),
    }
}

#[test]
fn parse_swap_rejects_non_number() {
    let result = Opt::try_parse_from(["axinstall-cli", "swap", "big"]);
    assert!(result.is_err());
}

#[test]
fn parse_desktops_and_plasma_alias() {
    let opt = Opt::try_parse_from(["axinstall-cli", "desktops", "kde"]).unwrap();
    match opt.command {
        Command::Desktops { desktop } => assert_eq!(desktop, DesktopSetup::Kde),
        _ => panic!("expected the desktops command"),
    }

    let opt = Opt::try_parse_from(["axinstall-cli", "desktops", "plasma"]).unwrap();
    match opt.command {
        Command::Desktops { desktop } => assert_eq!(desktop, DesktopSetup::Kde),
        _ => panic!("expected the desktops command"),
    }
}

#[test]
fn parse_desktops_rejects_unknown_desktop() {
    let result = Opt::try_parse_from(["axinstall-cli", "desktops", "gnome"]);
    assert!(result.is_err());
}

#[test]
fn parse_users_new_user_with_alias() {
    let opt = Opt::try_parse_from([
        "axinstall-cli",
        "users",
        "newUser",
        "ardox",
        "--sudoer",
        "hashedpass",
        "zsh",
    ])
    .unwrap();
    match opt.command {
        Command::Users {
            subcommand: UsersSubcommand::NewUser(args),
        } => {
            assert_eq!(args.username, "ardox");
            assert!(args.hasroot);
            assert_eq!(args.password, "hashedpass");
            assert_eq!(args.shell, "zsh");
        }
        _ => panic!("expected the users new-user command"),
    }
}

#[test]
fn parse_users_root_password() {
    let opt = Opt::try_parse_from(["axinstall-cli", "users", "root-pass", "secret"]).unwrap();
    match opt.command {
        Command::Users {
            subcommand: UsersSubcommand::RootPass { password },
        } => assert_eq!(password, "secret"),
        _ => panic!("expected the users root-password command"),
    }
}

#[test]
fn parse_verbose_flag_counts_occurrences() {
    let opt = Opt::try_parse_from(["axinstall-cli", "-vv", "genfstab"]).unwrap();
    assert_eq!(opt.verbose, 2);
    assert!(matches!(opt.command, Command::GenFstab));
}

#[test]
fn parse_config_path() {
    let opt = Opt::try_parse_from(["axinstall-cli", "config", "/tmp/config.json"]).unwrap();
    match opt.command {
        Command::Config { config } => assert_eq!(config, PathBuf::from("/tmp/config.json")),
        _ => panic!("expected the config command"),
    }
}

#[test]
fn parse_unknown_command_fails() {
    let result = Opt::try_parse_from(["axinstall-cli", "does-not-exist"]);
    assert!(result.is_err());
}
