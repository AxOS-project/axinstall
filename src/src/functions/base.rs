use crate::internal::exec::*;
use crate::internal::*;
use log::{warn};
use std::{path::PathBuf};

/// ### Installs the base packages for the system to proprely work. 
/// This functions takes the kernel to install as an argument. 
/// - eg: `install_base_packages("linux-zen")`.
pub fn install_base_packages(kernel: String, secure_boot: bool) {
    std::fs::create_dir_all(files::root_path("/mnt/etc")).unwrap();
    if files::path_exists("/etc/axos-version") {
        files::copy_file("/etc/axos-version", "/mnt/etc/axos-version");
    }

    let kernel_to_install = match (secure_boot, kernel.as_str()) {
        (true, "") | (true, "linux") => "axos-linux-signed",
        (true, "linux-lts") => "axos-linux-lts-signed",
        (true, "linux-zen") => "axos-linux-zen-signed",
        (true, "linux-hardened") => "axos-linux-hardened-signed",
        (false, "") | (false, "linux") => "linux",
        (false, "linux-lts") => "linux-lts",
        (false, "linux-zen") => "linux-zen",
        (false, "linux-hardened") => "linux-hardened",
        (_, _) => {
            warn!("Unknown kernel: {}, using default instead", kernel);
            if secure_boot { "axos-linux-signed" } else { "linux" }
        }
    };

    let header_to_install = match kernel.as_str() {
        "linux" | ""  => "linux-headers",
        "linux-lts"  => "linux-lts-headers",
        "linux-zen"  => "linux-zen-headers",
        "linux-hardened"  => "linux-hardened-headers",
        _ => {
            warn!("Unknown kernel: {}, using default instead", kernel);
            "linux-headers"
        }
    };
    let mut base_pkgs = vec![
        // Base Arch
        String::from("base"),
        String::from(kernel_to_install),
        String::from(header_to_install),
        String::from("linux-firmware"),
        String::from("sof-firmware"), // required for newer sound cards [ESSENTIAL]
        String::from("man-db"),
        String::from("man-pages"),
        String::from("nano"),
        String::from("sudo"),
        String::from("curl"),
        String::from("wget"),
        String::from("archlinux-keyring"),
        String::from("grep"),
        // Base AxOS
        String::from("about-axos"),
        String::from("axos-hooks"),
        String::from("axos-hooks-extra"),
        String::from("plymouth-theme-axos"),
        String::from("epsilon"),
        String::from("axos-wallpaper-collection"),
        String::from("grub-theme-axos"),
        String::from("axctl"),
        // Extra goodies
        String::from("fastfetch"), // stable now contains the AxOS ASCII logo
        String::from("plymouth"),
        String::from("plymouth-theme-axos"),
        // Fonts
        String::from("noto-fonts"),
        String::from("noto-fonts-cjk"),
        String::from("noto-fonts-extra"),
        String::from("ttf-nerd-fonts-symbols-common"),
        // Common packages for all desktops
        String::from("pipewire"),
        String::from("pipewire-pulse"),
        String::from("pipewire-alsa"),
        // String::from("pipewire-jack"),
        String::from("wireplumber"),
        String::from("power-profiles-daemon"),
        String::from("cups"),
        String::from("cups-pdf"),
        String::from("bluez"),
        String::from("bluez-cups"),
        String::from("zsh-completions"),
        String::from("ttf-liberation"),
        String::from("dnsmasq"),
        String::from("xdg-user-dirs"),
        String::from("firefox"),
        String::from("bash"),
        String::from("bash-completion"),
        String::from("inxi"),
        String::from("acpi"),
        String::from("htop"),
        String::from("fwupd"),
        String::from("ntp"),
        String::from("kf6"),
        String::from("packagekit-qt6"),
        String::from("gnome-packagekit"),
        String::from("packagekit"),
        String::from("unzip"),
        // Graphic drivers
        String::from("xf86-video-amdgpu"),
        String::from("xf86-video-intel"),
        String::from("xf86-video-nouveau"),
        // String::from("xf86-video-vmware"),
        String::from("xf86-video-vesa"),
        String::from("mesa"),
        String::from("vulkan-intel"),
        String::from("vulkan-radeon"),
        String::from("vulkan-icd-loader"),
        // String::from("virtualbox-guest-utils"),
        // Chaotic-AUR
        String::from("chaotic-keyring"),
        String::from("chaotic-mirrorlist"),
        // Display manager
        String::from("sddm"),
        String::from("sddm-theme-axos"),
        // MAC System
        String::from("apparmor"),
    ];

    // If the requested kernel is not in the local ISO repo, also install default `linux`
    // locally so the system is guaranteed bootable offline; the requested kernel will be
    // deferred and installed in Phase 2 when network is available.
    if install::has_local_repo() && !install::is_in_local_repo(kernel_to_install) {
        warn!(
            "Kernel '{}' is not in the local ISO repo; installing 'linux' locally as a bootable fallback",
            kernel_to_install
        );
        base_pkgs.push(String::from("linux"));
        base_pkgs.push(String::from("linux-headers"));
    }

    install::install(base_pkgs, true);
    if secure_boot {
        let secure_boot_pkgs = ["shim", "mokutil", "axos-secureboot"];
        install::install(secure_boot_pkgs.iter().map(|s| s.to_string()).collect(), true);
    }
    files::copy_file("/etc/pacman.conf", "/mnt/etc/pacman.conf");
    if !files::path_exists("/mnt/etc/pacman.d/chaotic-mirrorlist") {
        strip_chaotic_aur("/mnt/etc/pacman.conf");
    }

    exec_eval(
        exec_chroot(
            "systemctl",
            vec![String::from("enable"), String::from("bluetooth")],
        ),
        "Enable bluetooth",
    );

    exec_eval(
        exec_chroot(
            "systemctl",
            vec![String::from("enable"), String::from("cups")],
        ),
        "Enable CUPS",
    );
}

/// ### This will setup the archlinux keyring using the `pacman-key` command.
/// It will first initialize it with the `--init` flag, then populate it with the `--populate` flag.
pub fn setup_archlinux_keyring() {
    exec_eval(
        exec_chroot("pacman-key", vec![String::from("--init")]),
        "Initialize pacman keyring",
    );
    exec_eval(
        exec_chroot(
            "pacman-key",
            vec![String::from("--populate")],
        ),
        "Populate pacman keyring",
    );
}

/// ### Install Flatpak package and add the Flathub remote.
pub fn install_flatpak() {
    install(vec![String::from("flatpak")], false);
    add_flathub_remote();
}

/// Adds the Flathub remote for Flatpak inside `/mnt` (requires network, non-fatal).
pub fn add_flathub_remote() {
    soft_exec_eval(
        exec_chroot(
            "flatpak",
            vec![
                String::from("remote-add"),
                String::from("--if-not-exists"),
                String::from("flathub"),
                String::from("https://dl.flathub.org/repo/flathub.flatpakrepo"),
            ],
        ),
        "Add Flathub remote",
    );
}

/// Generates the file system tab in `/mnt/etc/fstab` using the `genfstab` command.
pub fn genfstab() {
    exec_eval(
        exec(
            "bash",
            vec![
                String::from("-c"),
                String::from("genfstab -U /mnt >> /mnt/etc/fstab"),
            ],
        ),
        "Generate fstab",
    );
}

/// ### Install GRUB
/// This will first install the patched grub from the AxOS repo, then install efibootmgr and os-prober.
/// 
/// Then, it will use `grub-install` to install the grub in the efidir, provided as an arg to this function.
pub fn install_bootloader_efi(efidir: PathBuf, secure_boot: bool) {
    install::install(vec![String::from("grub"), String::from("efibootmgr"), String::from("os-prober")], true);
    let raw = efidir.to_string_lossy();
    let trimmed = raw.trim_start_matches("/mnt").trim_start_matches('/');
    let efi_str = format!("/{}", trimmed.trim_end_matches('/'));
    let host_efi = format!("/mnt{}", efi_str);
    if !files::path_exists(&host_efi) {
        crash(format!("The efidir {host_efi} doesn't exist"), 1);
    }
    let mut grub_args = vec![
        String::from("--target=x86_64-efi"),
        format!("--efi-directory={}", efi_str),
        String::from("--bootloader-id=axos"),
    ];
    if secure_boot {
        grub_args.push(String::from("--disable-shim-lock"));
        grub_args.push(String::from("--modules=tpm"));
    }
    exec_eval(
        exec_chroot(
            "grub-install",
            {
                let mut removable_grub_args = grub_args.clone();
                removable_grub_args.push(String::from("--removable"));
                removable_grub_args
            },
        ),
        "install grub as efi with --removable",
    );
    exec_eval(
        exec_chroot(
            "grub-install",
            grub_args,
        ),
        "install grub as efi without --removable",
    );
    exec_eval(
        exec_chroot(
            "systemctl",
            vec![String::from("enable"), String::from("apparmor.service")],
        ),
        "enable AppArmor service",
    );
    files::update_grub_cmdline("lsm", "lsm=landlock,lockdown,yama,integrity,apparmor,bpf");
    exec_eval(
        exec_chroot(
            "grub-mkconfig",
            vec![String::from("-o"), String::from("/boot/grub/grub.cfg")],
        ),
        "create grub.cfg",
    );
}

/// Install GRUB in legacy BIOS mode
pub fn install_bootloader_legacy(device: PathBuf) {
    install::install(vec![String::from("grub"), String::from("os-prober")], true);
    if !files::path_exists(&device.to_string_lossy()) {
        crash(format!("The device {device:?} does not exist"), 1);
    }
    let device = device.to_string_lossy().to_string();
    exec_eval(
        exec_chroot(
            "grub-install",
            vec![String::from("--target=i386-pc"), device],
        ),
        "install grub as legacy",
    );
    exec_eval(
        exec_chroot(
            "systemctl",
            vec![String::from("enable"), String::from("apparmor.service")],
        ),
        "enable AppArmor service",
    );
    files::update_grub_cmdline("lsm", "lsm=landlock,lockdown,yama,integrity,apparmor,bpf");
    exec_eval(
        exec_chroot(
            "grub-mkconfig",
            vec![String::from("-o"), String::from("/boot/grub/grub.cfg")],
        ),
        "create grub.cfg",
    );
}

pub fn strip_chaotic_aur(pacman_conf_path: &str) {
    let pacman_conf_path = &files::root_path(pacman_conf_path);
    if let Ok(content) = std::fs::read_to_string(pacman_conf_path) {
        let mut out = Vec::new();
        let mut in_chaotic = false;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                if trimmed == "[chaotic-aur]" {
                    in_chaotic = true;
                    continue;
                } else {
                    in_chaotic = false;
                }
            }
            if in_chaotic {
                continue;
            }
            if trimmed.starts_with("#Chaotic aur") {
                continue;
            }
            out.push(line);
        }
        let _ = std::fs::write(pacman_conf_path, out.join("\n") + "\n");
    }
}

pub fn configure_chaotic_aur(enable: bool) {
    let pacman_conf = "/mnt/etc/pacman.conf";
    if !enable || !files::path_exists("/mnt/etc/pacman.d/chaotic-mirrorlist") {
        strip_chaotic_aur(pacman_conf);
    } else if let Ok(content) = std::fs::read_to_string(files::root_path(pacman_conf)) {
        if !content.contains("[chaotic-aur]") {
            let _ = files::append_file(
                pacman_conf,
                "[chaotic-aur]\nSigLevel = Optional TrustAll\nInclude = /etc/pacman.d/chaotic-mirrorlist",
            );
        }
    }
}

/// Copy some files from the live to the installation
pub fn copy_live_config() {
    files::copy_file("/etc/pacman.conf", "/mnt/etc/pacman.conf");
    if !files::path_exists("/mnt/etc/pacman.d/chaotic-mirrorlist") {
        strip_chaotic_aur("/mnt/etc/pacman.conf");
    }
    if files::path_exists("/etc/axos-version") {
        files::copy_file("/etc/axos-version", "/mnt/etc/axos-version");
    }
    if files::path_exists("/mnt/usr/bin/reload-releases") {
        soft_exec_eval(
            exec_chroot("/usr/bin/reload-releases", vec![]),
            "Reload AxOS release info",
        );
    }
    std::fs::create_dir_all(files::root_path("/mnt/etc/sddm.conf.d")).unwrap();
    if files::path_exists("/etc/sddm.conf.d/settings.conf") {
        files::copy_file(
            "/etc/sddm.conf.d/settings.conf",
            "/mnt/etc/sddm.conf.d/settings.conf",
        );
        strip_sddm_autologin("/mnt/etc/sddm.conf.d/settings.conf");
    }
    if files::path_exists("/etc/sddm.conf") {
        files::copy_file("/etc/sddm.conf", "/mnt/etc/sddm.conf");
        strip_sddm_autologin("/mnt/etc/sddm.conf");
    }
    if files::path_exists("/etc/NetworkManager/system-connections") {
        let _ = files::copy_dir(
            files::root_path("/etc/NetworkManager/system-connections/"),
            files::root_path("/mnt/etc/NetworkManager/system-connections/"),
        );
    }
}

/// Removes any `[Autologin]` section from an SDDM config file so live-ISO autologin is never copied.
fn strip_sddm_autologin(path: &str) {
    let real_path = files::root_path(path);
    if let Ok(content) = std::fs::read_to_string(&real_path) {
        let mut out = Vec::new();
        let mut in_autologin = false;
        let mut removed = false;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with('[') && trimmed.ends_with(']') {
                in_autologin = trimmed.eq_ignore_ascii_case("[Autologin]");
                if in_autologin {
                    removed = true;
                    continue;
                }
            }
            if !in_autologin {
                out.push(line);
            }
        }
        if removed {
            let _ = std::fs::write(&real_path, out.join("\n") + "\n");
        }
    }
}

/// Checks whether network connectivity is available using a short-timeout HTTP check.
pub fn has_network() -> bool {
    let result = exec(
        "curl",
        vec![
            String::from("-fsI"),
            String::from("--connect-timeout"),
            String::from("5"),
            String::from("https://ping.archlinux.org"),
        ],
    );
    matches!(result, Ok(status) if status.success())
}

/// Updates all installed packages inside `/mnt` (`pacman -Syu --noconfirm`).
/// Non-fatal so a network drop during update leaves the locally installed system bootable.
pub fn update_system() -> bool {
    log::info!("Network detected: updating all packages in target system...");
    let result = exec_chroot(
        "pacman",
        vec![String::from("-Syu"), String::from("--noconfirm")],
    );
    match &result {
        Ok(status) if status.success() => {
            log::info!("System packages updated successfully.");
            true
        }
        _ => {
            soft_exec_eval(result, "Update system packages (pacman -Syu)");
            false
        }
    }
}

/// Cleans orphaned packages, clears the pacman package cache in `/mnt`,
/// and removes temporary offline installer files.
pub fn clean_system() {
    log::info!("Cleaning target system...");

    // Remove orphaned packages if any exist.
    if let Ok(orphans_raw) = exec_output(
        "bash",
        vec![
            String::from("-c"),
            String::from("arch-chroot /mnt pacman -Qtdq 2>/dev/null || true"),
        ],
    ) {
        let orphans: Vec<String> = orphans_raw
            .lines()
            .map(|l| l.trim().to_string())
            .filter(|l| !l.is_empty())
            .collect();
        if !orphans.is_empty() {
            log::info!("Removing orphaned packages: {}", orphans.join(", "));
            let mut args = vec![String::from("-Rns"), String::from("--noconfirm")];
            args.extend(orphans);
            soft_exec_eval(exec_chroot("pacman", args), "Remove orphaned packages");
        }
    }

    // Clear pacman package cache inside /mnt.
    soft_exec_eval(
        exec_chroot(
            "pacman",
            vec![String::from("-Scc"), String::from("--noconfirm")],
        ),
        "Clear pacman package cache",
    );

    // Clean up temporary offline repo config/db in /tmp.
    install::cleanup_offline_files();
}

/// Regenerates initramfs and GRUB config inside `/mnt` (non-fatal, used after online kernel/driver updates).
pub fn regenerate_boot_config() {
    soft_exec_eval(
        exec_chroot("mkinitcpio", vec![String::from("-P")]),
        "Regenerate initramfs",
    );
    soft_exec_eval(
        exec_chroot(
            "grub-mkconfig",
            vec![String::from("-o"), String::from("/boot/grub/grub.cfg")],
        ),
        "Regenerate grub.cfg",
    );
}

/// Will install basic NVIDIA packages, and then patch the grub and initcpio config to accept nvidia GPUs it's modules.
pub fn install_nvidia() {
    let nvidia_pkgs = vec![
        String::from("dkms"),
        String::from("nvidia-dkms"),
        String::from("nvidia-utils"),
        String::from("egl-wayland"),
    ];

    if install::has_local_repo() && !install::is_in_local_repo("nvidia-dkms") {
        warn!("nvidia-dkms is not in the local ISO repo; deferring Nvidia setup to online phase");
        return;
    }

    install(nvidia_pkgs, true);
    configure_nvidia();
}

/// Installs and configures NVIDIA drivers inside `/mnt` during the online phase (non-fatal).
pub fn install_nvidia_online() {
    let nvidia_pkgs = vec![
        String::from("dkms"),
        String::from("nvidia-dkms"),
        String::from("nvidia-utils"),
        String::from("egl-wayland"),
    ];
    if install::chroot_install(nvidia_pkgs) {
        configure_nvidia();
    }
}

fn configure_nvidia() {
    // Apply nvidia module in grub
    files::update_grub_cmdline("nvidia-drm.modeset", "nvidia-drm.modeset=1");

    // Apply initcpio modules
    let mkinitcpio_content = std::fs::read_to_string(files::root_path("/mnt/etc/mkinitcpio.conf")).unwrap_or_default();
    let mut mkinitcpio_conf_found = false;
    let mapped_lines: Vec<String> = mkinitcpio_content.lines().map(|line| {
        if line.trim_start().starts_with("MODULES=") && !line.trim_start().starts_with("#") {
            mkinitcpio_conf_found = true;
            "MODULES=(nvidia nvidia_modeset nvidia_uvm nvidia_drm)".to_string()
        } else {
            line.to_string()
        }
    }).collect();
    
    let mut final_lines = mapped_lines;
    if !mkinitcpio_conf_found {
        final_lines.push("MODULES=(nvidia nvidia_modeset nvidia_uvm nvidia_drm)".to_string());
    }
    let new_initcpio_content = final_lines.join("\n") + "\n";
    std::fs::write(files::root_path("/mnt/etc/mkinitcpio.conf"), new_initcpio_content).unwrap();

    exec_eval(
        exec_chroot("mkinitcpio", vec![String::from("-P")]),
        "Regenerate initramfs with Nvidia modules",
    );
    exec_eval(
        exec_chroot(
            "grub-mkconfig",
            vec![String::from("-o"), String::from("/boot/grub/grub.cfg")],
        ),
        "Regenerate grub.cfg with Nvidia kernel parameters",
    );
}

/// Will enable swap (self explainatory)
pub fn enable_swap(size: u64) {
    let _ = std::fs::remove_file(files::root_path("/mnt/swapfile"));
    let size_mb = size.to_string();
    exec_eval(
        exec(
            "fallocate",
            vec![
                String::from("-l"),
                format!("{}M", size_mb),
                String::from("/mnt/swapfile"),
            ],
        ),
        "Create swapfile",
    );
    exec_eval(
        exec(
            "chmod",
            vec![String::from("600"), String::from("/mnt/swapfile")],
        ),
        "Set swapfile permissions",
    );
    exec_eval(
        exec("mkswap", vec![String::from("/mnt/swapfile")]),
        "Format swapfile",
    );
    files::append_file("/mnt/etc/fstab", "\n/swapfile none swap defaults 0 0\n").unwrap();
}
