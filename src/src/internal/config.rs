use crate::args;
use crate::args::{DesktopSetup, PartitionMode};
use crate::functions::*;
use crate::internal::*;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize)]
struct Config {
    partition: Partition,
    bootloader: Bootloader,
    locale: Locale,
    networking: Networking,
    users: Vec<Users>,
    rootpass: String,
    desktop: String,
    swap: u64,
    nvidia: bool,
    extra_packages: Vec<String>,
    kernel: String,
    flatpak: bool,
    #[serde(default)]
    secure_boot: bool,
    #[serde(default)]
    chaotic_aur: bool,
}

#[derive(Serialize, Deserialize)]
struct Partition {
    device: String,
    mode: PartitionMode,
    efi: bool,
    partitions: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct Bootloader {
    r#type: String,
    location: String,
}

#[derive(Serialize, Deserialize)]
struct Locale {
    locale: Vec<String>,
    keymap: String,
    timezone: String,
}

#[derive(Serialize, Deserialize)]
struct Networking {
    hostname: String,
    ipv6: bool,
}

#[derive(Serialize, Deserialize)]
struct Users {
    name: String,
    password: String,
    hasroot: bool,
    shell: String,
}

pub fn read_config(configpath: PathBuf) {
    let data = std::fs::read_to_string(&configpath);
    match &data {
        Ok(_) => {
            log::debug!("[ \x1b[2;1;32mOK\x1b[0m ] Read config file {configpath:?}");
        }
        Err(e) => {
            crash(
                format!("Read config file {configpath:?}  ERROR: {}", e),
                e.raw_os_error().unwrap(),
            );
        }
    }
    let config: std::result::Result<Config, serde_json::Error> =
        serde_json::from_str(&data.unwrap());
    match &config {
        Ok(_) => {
            log::debug!("[ \x1b[2;1;32mOK\x1b[0m ] Parse config file {configpath:?}",);
        }
        Err(e) => {
            crash(format!("Parse config file {configpath:?}  ERROR: {}", e), 1);
        }
    }
    let config: Config = config.unwrap();
    log::info!("Block device to use : /dev/{}", config.partition.device);
    log::info!("Partitioning mode : {:?}", config.partition.mode);
    log::info!("Partitioning for EFI : {}", config.partition.efi);
    if !config.partition.device.is_empty() {
        log::info!(
            "Umounting any mounted partitions on /dev/{}",
            config.partition.device
        );
        partition::umount_partitions(config.partition.device.clone());
    }
    let mut partitions: Vec<args::Partition> = Vec::new();
    for partition in config.partition.partitions {
        let parts: Vec<&str> = partition.split(':').collect();
        if parts.len() >= 3 {
            let mp = parts[0].trim();
            if mp.is_empty() || mp == "none" || mp == "/mnt/none" {
                continue;
            }
            let (disk, _) = partition::split_partition(parts[1]);
            if !disk.is_empty() {
                partition::umount_partitions(disk);
            }
            partitions.push(args::Partition::new(
                mp.to_string(),
                parts[1].to_string(),
                parts[2].to_string(),
            ));
        }
    }
    let device = if config.partition.device.starts_with("/dev/") {
        PathBuf::from(&config.partition.device)
    } else {
        PathBuf::from("/dev/").join(config.partition.device.as_str())
    };
    partition::partition(
        device.clone(),
        config.partition.mode,
        config.partition.efi,
        &mut partitions,
    );
    base::install_base_packages(config.kernel, config.secure_boot);
    base::configure_chaotic_aur(config.chaotic_aur);
    base::setup_archlinux_keyring();
    if config.flatpak {
        install(vec![String::from("flatpak")], false);
    }
    base::genfstab();
    println!();
    log::info!("Installing bootloader : {}", config.bootloader.r#type);
    log::info!("Installing bootloader to : {}", config.bootloader.location);
    if config.bootloader.r#type == "grub-legacy" || !config.partition.efi {
        let raw_loc = if !config.bootloader.location.is_empty()
            && config.bootloader.location != "/boot/efi/"
            && config.bootloader.location != "/boot/efi"
        {
            config.bootloader.location.clone()
        } else if !config.partition.device.is_empty() {
            config.partition.device.clone()
        } else {
            partitions
                .iter()
                .find(|p| p.mountpoint == "/mnt" || p.mountpoint == "/")
                .or_else(|| partitions.first())
                .map(|p| partition::split_partition(&p.blockdevice).0)
                .unwrap_or_default()
        };
        let legacy_dev = if raw_loc.starts_with("/dev/") {
            PathBuf::from(raw_loc)
        } else {
            PathBuf::from("/dev/").join(raw_loc)
        };
        base::install_bootloader_legacy(legacy_dev);
    } else {
        base::install_bootloader_efi(PathBuf::from(config.bootloader.location), config.secure_boot);
    }
    println!();
    log::info!("Adding Locales : {:?}", config.locale.locale);
    log::info!("Using keymap : {}", config.locale.keymap);
    log::info!("Setting timezone : {}", config.locale.timezone);
    locale::set_locale(config.locale.locale.join(" "));
    locale::set_keyboard(config.locale.keymap.as_str());
    locale::set_timezone(config.locale.timezone.as_str());
    println!();
    log::info!("Hostname : {}", config.networking.hostname);
    log::info!("Enabling ipv6 : {}", config.networking.ipv6);
    network::set_hostname(config.networking.hostname.as_str());
    network::create_hosts();
    if config.networking.ipv6 {
        network::enable_ipv6();
    }
    println!();
    println!("---------");
    log::info!("Installing desktop : {:?}", config.desktop);
    /*if let Some(desktop) = &config.desktop {
        desktops::install_desktop_setup(*desktop);
    }*/
    match config.desktop.to_lowercase().as_str() {
        "kde" => desktops::install_desktop_setup(DesktopSetup::Kde),
        "plasma" => desktops::install_desktop_setup(DesktopSetup::Kde),
        "sleex" => desktops::install_desktop_setup(DesktopSetup::Sleex),
        "theom" => desktops::install_desktop_setup(DesktopSetup::Theom),
        "none/diy" => desktops::install_desktop_setup(DesktopSetup::None),
        _ => log::info!("No desktop setup selected!"),
    }
    println!();
    println!("---------");
    for i in 0..config.users.len() {
        log::info!("Creating user : {}", config.users[i].name);
        log::info!("Setting use password : {}", config.users[i].password);
        log::info!("Enabling root for user : {}", config.users[i].hasroot);
        log::info!("Setting user shell : {}", config.users[i].shell);
        users::new_user(
            config.users[i].name.as_str(),
            config.users[i].hasroot,
            config.users[i].password.as_str(),
            false,
            config.users[i].shell.as_str(),
        );
        println!("---------");
    }
    println!();
    log::info!("Setting root password : {}", config.rootpass);
    users::root_pass(config.rootpass.as_str());

    println!();
    log::info!("Copying live config");
    base::copy_live_config();
    base::configure_chaotic_aur(config.chaotic_aur);
    println!();
    log::info!("Enabling nvidia : {}", config.nvidia);
    let nvidia_deferred =
        config.nvidia && install::has_local_repo() && !install::is_in_local_repo("nvidia-dkms");
    if config.nvidia && !nvidia_deferred {
        base::install_nvidia();
    } else if nvidia_deferred {
        log::info!("Nvidia packages not in local ISO repo; deferring to online phase");
    }
    log::info!("Enabling swap: {}M ", config.swap);
    if config.swap > 0 {
        base::enable_swap(config.swap);
    }
    log::info!("Extra packages : {:?}", config.extra_packages);
    let extra_packages: Vec<String> = config.extra_packages.clone();
    install(extra_packages, false);

    // Phase 2: Online update, deferred packages, and system cleanup
    println!();
    println!("---------");
    if base::has_network() {
        log::info!("Network is available: running online update and deferred steps");
        let updated = base::update_system();
        let deferred = install::take_deferred_packages();
        let installed_deferred = if !deferred.is_empty() {
            log::info!("Installing deferred packages: {}", deferred.join(", "));
            install::chroot_install(deferred)
        } else {
            false
        };
        if nvidia_deferred {
            base::install_nvidia_online();
        }
        if config.flatpak {
            base::add_flathub_remote();
        }
        if updated || installed_deferred {
            base::regenerate_boot_config();
        }
    } else {
        let deferred = install::take_deferred_packages();
        if !deferred.is_empty() {
            log::warn!(
                "No network detected: skipping online update and deferred packages ({}). Local installation is complete and bootable.",
                deferred.join(", ")
            );
        } else {
            log::info!(
                "No network detected: skipping online update. Local installation is complete and bootable."
            );
        }
    }

    base::clean_system();
    println!();
    println!("Installation finished! You may reboot now!")
}
