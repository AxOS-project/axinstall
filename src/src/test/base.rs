use super::{make_temp_dir, mock, mock_root, path_str, read_in_root, write_in_root};
use crate::functions::base::*;
use crate::internal::files::update_grub_cmdline;
use crate::internal::install::install;
use std::fs;
use std::path::PathBuf;

#[test]
fn strip_chaotic_aur_removes_section_and_comment() {
    let dir = make_temp_dir("strip_chaotic");
    let conf = dir.join("pacman.conf");
    fs::write(
        &conf,
        "[options]\n\
         ParallelDownloads = 5\n\
         \n\
         #Chaotic aur repo\n\
         [chaotic-aur]\n\
         SigLevel = Optional TrustAll\n\
         Include = /etc/pacman.d/chaotic-mirrorlist\n\
         [extra]\n\
         Include = /etc/pacman.d/mirrorlist\n",
    )
    .unwrap();

    strip_chaotic_aur(&path_str(&conf));

    let result = fs::read_to_string(&conf).unwrap();
    assert_eq!(
        result,
        "[options]\n\
         ParallelDownloads = 5\n\
         \n\
         [extra]\n\
         Include = /etc/pacman.d/mirrorlist\n"
    );
}

#[test]
fn strip_chaotic_aur_section_at_end_of_file() {
    let dir = make_temp_dir("strip_chaotic_end");
    let conf = dir.join("pacman.conf");
    fs::write(
        &conf,
        "[core]\nInclude = /etc/pacman.d/mirrorlist\n[chaotic-aur]\nInclude = /etc/pacman.d/chaotic-mirrorlist\n",
    )
    .unwrap();

    strip_chaotic_aur(&path_str(&conf));

    assert_eq!(
        fs::read_to_string(&conf).unwrap(),
        "[core]\nInclude = /etc/pacman.d/mirrorlist\n"
    );
}

#[test]
fn strip_chaotic_aur_keeps_file_without_chaotic() {
    let dir = make_temp_dir("strip_chaotic_none");
    let conf = dir.join("pacman.conf");
    let content = "[options]\nColor\n[core]\nInclude = /etc/pacman.d/mirrorlist\n";
    fs::write(&conf, content).unwrap();

    strip_chaotic_aur(&path_str(&conf));

    assert_eq!(fs::read_to_string(&conf).unwrap(), content);
}

#[test]
fn strip_chaotic_aur_ignores_missing_file() {
    let dir = make_temp_dir("strip_chaotic_missing");
    let conf = dir.join("pacman.conf");

    // Should not panic and should not create the file.
    strip_chaotic_aur(&path_str(&conf));

    assert!(!conf.exists());
}

// install_base_packages

/// Returns the last `pacstrap /mnt base ...` command that was run.
fn last_base_install() -> String {
    mock::commands()
        .into_iter()
        .filter(|c| c.starts_with("pacstrap /mnt base "))
        .last()
        .unwrap()
}

#[test]
fn install_base_packages_picks_kernel_and_headers() {
    let (_mock, _root) = mock_root("install_base_kernels");
    let cases = [
        (false, "", "linux", "linux-headers"),
        (false, "linux", "linux", "linux-headers"),
        (false, "linux-lts", "linux-lts", "linux-lts-headers"),
        (false, "linux-zen", "linux-zen", "linux-zen-headers"),
        (false, "linux-hardened", "linux-hardened", "linux-hardened-headers"),
        (false, "unknown", "linux", "linux-headers"),
        (true, "", "axos-linux-signed", "linux-headers"),
        (true, "linux", "axos-linux-signed", "linux-headers"),
        (true, "linux-lts", "axos-linux-lts-signed", "linux-lts-headers"),
        (true, "linux-zen", "axos-linux-zen-signed", "linux-zen-headers"),
        (true, "linux-hardened", "axos-linux-hardened-signed", "linux-hardened-headers"),
        (true, "unknown", "axos-linux-signed", "linux-headers"),
    ];

    for (secure_boot, kernel, expected_kernel, expected_headers) in cases {
        install_base_packages(String::from(kernel), secure_boot);
        let expected = format!(
            "pacstrap /mnt base {} {} linux-firmware",
            expected_kernel, expected_headers
        );
        assert!(
            last_base_install().starts_with(&expected),
            "kernel `{kernel}` (secure boot: {secure_boot})"
        );
    }
}

#[test]
fn install_base_packages_with_secure_boot_and_live_files() {
    let (_mock, root) = mock_root("install_base_secure");
    write_in_root(&root, "/etc/axos-version", "1.29");
    write_in_root(&root, "/etc/pacman.conf", "[core]\n[chaotic-aur]\nInclude = x\n");

    install_base_packages(String::from("linux"), true);

    assert!(mock::ran("pacstrap /mnt shim mokutil axos-secureboot"));
    assert!(mock::ran("chroot systemctl enable bluetooth"));
    assert!(mock::ran("chroot systemctl enable cups"));
    assert_eq!(read_in_root(&root, "/mnt/etc/axos-version"), "1.29");
    // No chaotic mirrorlist in the target: the chaotic section is removed.
    assert_eq!(read_in_root(&root, "/mnt/etc/pacman.conf"), "[core]\n");
}

#[test]
fn install_base_packages_keeps_chaotic_when_mirrorlist_exists() {
    let (_mock, root) = mock_root("install_base_chaotic");
    write_in_root(&root, "/etc/pacman.conf", "[core]\n[chaotic-aur]\nInclude = x\n");
    write_in_root(&root, "/mnt/etc/pacman.d/chaotic-mirrorlist", "");

    install_base_packages(String::from("linux"), false);

    assert!(read_in_root(&root, "/mnt/etc/pacman.conf").contains("[chaotic-aur]"));
    assert!(!mock::ran("pacstrap /mnt shim"));
}

// simple command wrappers

#[test]
fn setup_archlinux_keyring_runs_pacman_key() {
    let (_mock, _root) = mock_root("keyring");

    setup_archlinux_keyring();

    assert_eq!(
        mock::commands(),
        vec!["chroot pacman-key --init", "chroot pacman-key --populate"]
    );
}

#[test]
fn install_flatpak_adds_flathub() {
    let (_mock, _root) = mock_root("flatpak");

    install_flatpak();

    assert_eq!(
        mock::commands(),
        vec![
            "pacstrap /mnt flatpak",
            "chroot flatpak remote-add --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo",
        ]
    );
}

#[test]
fn genfstab_runs_genfstab() {
    let (_mock, _root) = mock_root("genfstab");

    genfstab();

    assert_eq!(
        mock::commands(),
        vec!["bash -c genfstab -U /mnt >> /mnt/etc/fstab"]
    );
}

// bootloader

const LSM: &str = "lsm=landlock,lockdown,yama,integrity,apparmor,bpf";

#[test]
fn install_bootloader_efi_with_secure_boot() {
    let (_mock, root) = mock_root("grub_efi_secure");

    install_bootloader_efi(PathBuf::from("/mnt/boot/efi/"), true);

    let args = "--target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=axos --disable-shim-lock --modules=tpm";
    assert!(mock::ran("pacstrap /mnt grub efibootmgr os-prober"));
    assert!(mock::ran(&format!("chroot grub-install {} --removable", args)));
    assert!(mock::commands().contains(&format!("chroot grub-install {}", args)));
    assert!(mock::ran("chroot systemctl enable apparmor.service"));
    assert!(mock::ran("chroot grub-mkconfig -o /boot/grub/grub.cfg"));
    assert_eq!(
        read_in_root(&root, "/mnt/etc/default/grub"),
        format!("GRUB_CMDLINE_LINUX_DEFAULT=\"{}\"", LSM)
    );
}

#[test]
fn install_bootloader_efi_without_secure_boot() {
    let (_mock, _root) = mock_root("grub_efi");

    install_bootloader_efi(PathBuf::from("/boot/efi"), false);

    assert!(mock::commands().contains(&String::from(
        "chroot grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=axos"
    )));
}

#[test]
#[should_panic(expected = "doesn't exist")]
fn install_bootloader_efi_crashes_on_missing_efidir() {
    let (_mock, _root) = mock_root("grub_efi_missing");
    install_bootloader_efi(PathBuf::from("/efi"), false);
}

#[test]
fn install_bootloader_legacy_installs_on_device() {
    let (_mock, root) = mock_root("grub_legacy");

    install_bootloader_legacy(PathBuf::from("/dev/sda"));

    assert!(mock::ran("pacstrap /mnt grub os-prober"));
    assert!(mock::ran("chroot grub-install --target=i386-pc /dev/sda"));
    assert!(mock::ran("chroot grub-mkconfig -o /boot/grub/grub.cfg"));
    assert!(read_in_root(&root, "/mnt/etc/default/grub").contains(LSM));
}

#[test]
#[should_panic(expected = "does not exist")]
fn install_bootloader_legacy_crashes_on_missing_device() {
    let (_mock, _root) = mock_root("grub_legacy_missing");
    install_bootloader_legacy(PathBuf::from("/dev/sdz"));
}

// update_grub_cmdline

#[test]
fn update_grub_cmdline_replaces_existing_key() {
    let (_mock, root) = mock_root("grub_cmdline_replace");
    write_in_root(
        &root,
        "/mnt/etc/default/grub",
        "GRUB_TIMEOUT=5\nGRUB_CMDLINE_LINUX_DEFAULT=\"quiet lsm=old splash\"",
    );

    update_grub_cmdline("lsm", "lsm=new");

    assert_eq!(
        read_in_root(&root, "/mnt/etc/default/grub"),
        "GRUB_TIMEOUT=5\nGRUB_CMDLINE_LINUX_DEFAULT=\"quiet splash lsm=new\""
    );
}

#[test]
fn update_grub_cmdline_key_with_equal_sign() {
    let (_mock, root) = mock_root("grub_cmdline_equal");
    write_in_root(
        &root,
        "/mnt/etc/default/grub",
        "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet nvidia-drm.modeset=0\"",
    );

    update_grub_cmdline("nvidia-drm.modeset=1", "nvidia-drm.modeset=1");

    assert_eq!(
        read_in_root(&root, "/mnt/etc/default/grub"),
        "GRUB_CMDLINE_LINUX_DEFAULT=\"quiet nvidia-drm.modeset=1\""
    );
}

#[test]
fn update_grub_cmdline_adds_missing_line() {
    let (_mock, root) = mock_root("grub_cmdline_missing_line");
    write_in_root(&root, "/mnt/etc/default/grub", "GRUB_TIMEOUT=5");

    update_grub_cmdline("lsm", "lsm=new");

    assert_eq!(
        read_in_root(&root, "/mnt/etc/default/grub"),
        "GRUB_TIMEOUT=5\nGRUB_CMDLINE_LINUX_DEFAULT=\"lsm=new\""
    );
}

//  chaotic AUR 

#[test]
fn configure_chaotic_aur_adds_section_once() {
    let (_mock, root) = mock_root("chaotic_enable");
    write_in_root(&root, "/mnt/etc/pacman.d/chaotic-mirrorlist", "");

    configure_chaotic_aur(true);
    configure_chaotic_aur(true);

    let conf = read_in_root(&root, "/mnt/etc/pacman.conf");
    assert_eq!(conf.matches("[chaotic-aur]").count(), 1);
    assert!(conf.contains("Include = /etc/pacman.d/chaotic-mirrorlist"));
}

#[test]
fn configure_chaotic_aur_disabled_strips_section() {
    let (_mock, root) = mock_root("chaotic_disable");
    write_in_root(&root, "/mnt/etc/pacman.d/chaotic-mirrorlist", "");
    write_in_root(&root, "/mnt/etc/pacman.conf", "[core]\n[chaotic-aur]\nInclude = x\n");

    configure_chaotic_aur(false);

    assert_eq!(read_in_root(&root, "/mnt/etc/pacman.conf"), "[core]\n");
}

#[test]
fn configure_chaotic_aur_enabled_without_mirrorlist_strips_section() {
    let (_mock, root) = mock_root("chaotic_no_mirrorlist");
    write_in_root(&root, "/mnt/etc/pacman.conf", "[core]\n[chaotic-aur]\nInclude = x\n");

    configure_chaotic_aur(true);

    assert_eq!(read_in_root(&root, "/mnt/etc/pacman.conf"), "[core]\n");
}

//  copy_live_config 

#[test]
fn copy_live_config_copies_all_existing_files() {
    let (_mock, root) = mock_root("copy_live_full");
    write_in_root(&root, "/etc/axos-version", "1.29");
    write_in_root(&root, "/mnt/usr/bin/reload-releases", "");
    write_in_root(&root, "/etc/sddm.conf.d/settings.conf", "[Theme]");
    write_in_root(&root, "/etc/sddm.conf", "[General]");
    write_in_root(&root, "/etc/NetworkManager/system-connections/wifi.nmconnection", "ssid");

    copy_live_config();

    assert_eq!(read_in_root(&root, "/mnt/etc/axos-version"), "1.29");
    assert_eq!(read_in_root(&root, "/mnt/etc/sddm.conf.d/settings.conf"), "[Theme]");
    assert_eq!(read_in_root(&root, "/mnt/etc/sddm.conf"), "[General]");
    assert_eq!(
        read_in_root(&root, "/mnt/etc/NetworkManager/system-connections/wifi.nmconnection"),
        "ssid"
    );
    assert!(mock::ran("chroot /usr/bin/reload-releases"));
}

#[test]
fn copy_live_config_with_minimal_live_system() {
    let (_mock, root) = mock_root("copy_live_minimal");
    write_in_root(&root, "/mnt/etc/pacman.d/chaotic-mirrorlist", "");

    copy_live_config();

    assert_eq!(read_in_root(&root, "/mnt/etc/pacman.conf"), "[options]\nColor\n");
    assert!(root.join("mnt/etc/sddm.conf.d").is_dir());
    assert!(!root.join("mnt/etc/sddm.conf").exists());
    assert!(mock::commands().is_empty());
}

//  nvidia 

const NVIDIA_MODULES: &str = "MODULES=(nvidia nvidia_modeset nvidia_uvm nvidia_drm)";

#[test]
fn install_nvidia_replaces_modules_line() {
    let (_mock, root) = mock_root("nvidia_replace");
    write_in_root(
        &root,
        "/mnt/etc/mkinitcpio.conf",
        "#MODULES=(old)\nMODULES=()\nHOOKS=(base)\n",
    );

    install_nvidia();

    assert_eq!(
        read_in_root(&root, "/mnt/etc/mkinitcpio.conf"),
        format!("#MODULES=(old)\n{}\nHOOKS=(base)\n", NVIDIA_MODULES)
    );
    assert!(read_in_root(&root, "/mnt/etc/default/grub").contains("nvidia-drm.modeset=1"));
    assert!(mock::ran("pacstrap /mnt dkms nvidia-dkms nvidia-utils egl-wayland"));
    assert!(mock::ran("chroot mkinitcpio -P"));
    assert!(mock::ran("chroot grub-mkconfig -o /boot/grub/grub.cfg"));
}

#[test]
fn install_nvidia_adds_modules_line_when_missing() {
    let (_mock, root) = mock_root("nvidia_missing");

    install_nvidia();

    assert_eq!(
        read_in_root(&root, "/mnt/etc/mkinitcpio.conf"),
        format!("{}\n", NVIDIA_MODULES)
    );
}

//  swap 

#[test]
fn enable_swap_creates_swapfile_and_fstab_entry() {
    let (_mock, root) = mock_root("swap");
    write_in_root(&root, "/mnt/swapfile", "old");

    enable_swap(2048);

    assert!(!root.join("mnt/swapfile").exists(), "old swapfile is removed");
    assert_eq!(
        mock::commands(),
        vec![
            "fallocate -l 2048M /mnt/swapfile",
            "chmod 600 /mnt/swapfile",
            "mkswap /mnt/swapfile",
        ]
    );
    assert!(read_in_root(&root, "/mnt/etc/fstab").contains("/swapfile none swap defaults 0 0"));
}

//  install (pacstrap) 

#[test]
fn install_without_retries_does_not_crash_on_failure() {
    let (_mock, _root) = mock_root("install_soft_fail");
    mock::fail_on("pacstrap");

    install(vec![String::from("vim")], false);

    assert_eq!(mock::commands(), vec!["pacstrap /mnt vim"]);
}

#[test]
fn install_with_retries_crashes_after_three_failures() {
    // Note: this test waits 3 seconds because of the retry backoff (1s + 2s).
    let (_mock, _root) = mock_root("install_retry_fail");
    mock::fail_on("pacstrap");

    let result = std::panic::catch_unwind(|| install(vec![String::from("vim")], true));

    assert!(result.is_err());
    let attempts = mock::commands().iter().filter(|c| *c == "pacstrap /mnt vim").count();
    assert_eq!(attempts, 3);
}

// local repo fallbacks, SDDM autologin stripping, network update & cleanup

#[test]
fn copy_live_config_strips_sddm_autologin_section() {
    let (_mock, root) = mock_root("copy_live_sddm_autologin");
    write_in_root(
        &root,
        "/etc/sddm.conf.d/settings.conf",
        "[Theme]\nCurrent=axos\n[Autologin]\nUser=liveuser\nSession=plasma\n[General]\nNumlock=on\n",
    );
    write_in_root(
        &root,
        "/etc/sddm.conf",
        "[Autologin]\nUser=liveuser\n[Theme]\nCurrent=axos\n",
    );

    copy_live_config();

    let settings = read_in_root(&root, "/mnt/etc/sddm.conf.d/settings.conf");
    assert!(!settings.contains("Autologin"));
    assert!(!settings.contains("liveuser"));
    assert!(settings.contains("[Theme]\nCurrent=axos"));
    assert!(settings.contains("[General]\nNumlock=on"));

    let sddm = read_in_root(&root, "/mnt/etc/sddm.conf");
    assert!(!sddm.contains("Autologin"));
    assert!(sddm.contains("[Theme]\nCurrent=axos"));
}

#[test]
fn install_base_packages_falls_back_to_linux_when_kernel_missing_from_local_repo() {
    let (_mock, root) = mock_root("base_kernel_fallback");
    write_in_root(
        &root,
        &format!("{}/axos-repo.db", crate::internal::install::LOCAL_REPO_DIR),
        "",
    );
    mock::set_output("pacman -Slq", "base\nlinux\nlinux-headers\n");

    install_base_packages(String::from("linux-zen"), false);

    assert!(mock::ran(
        "pacstrap -C /tmp/axinstall-offline-pacman.conf /mnt base linux linux-headers"
    ));
    let deferred = crate::internal::install::take_deferred_packages();
    assert!(deferred.contains(&String::from("linux-zen")));
    assert!(deferred.contains(&String::from("linux-zen-headers")));
}

#[test]
fn install_nvidia_defers_when_missing_from_local_repo() {
    let (_mock, root) = mock_root("nvidia_local_defer");
    write_in_root(
        &root,
        &format!("{}/axos-repo.db", crate::internal::install::LOCAL_REPO_DIR),
        "",
    );
    mock::set_output("pacman -Slq", "base\n");

    install_nvidia();

    assert!(!mock::ran("pacstrap"));
    assert!(!mock::ran("chroot mkinitcpio"));
}

#[test]
fn install_nvidia_online_configures_on_success_and_skips_on_failure() {
    let (_mock, root) = mock_root("nvidia_online_ok");
    install_nvidia_online();
    assert!(mock::ran(
        "chroot pacman -S --noconfirm --needed dkms nvidia-dkms nvidia-utils egl-wayland"
    ));
    assert!(read_in_root(&root, "/mnt/etc/default/grub").contains("nvidia-drm.modeset=1"));
    assert!(mock::ran("chroot mkinitcpio -P"));

    let (_mock2, root2) = mock_root("nvidia_online_fail");
    mock::fail_on("chroot pacman");
    install_nvidia_online();
    assert!(!root2.join("mnt/etc/mkinitcpio.conf").exists());
    assert!(!mock::ran("chroot mkinitcpio"));
}

#[test]
fn has_network_checks_connectivity() {
    let (_mock, _root) = mock_root("has_network");
    assert!(has_network());
    assert!(mock::ran("curl -fsI --connect-timeout 5 https://ping.archlinux.org"));

    mock::fail_on("curl");
    assert!(!has_network());
}

#[test]
fn update_system_returns_status() {
    let (_mock, _root) = mock_root("update_system");
    assert!(update_system());
    assert!(mock::ran("chroot pacman -Syu --noconfirm"));

    mock::fail_on("chroot pacman -Syu");
    assert!(!update_system());
}

#[test]
fn clean_system_removes_orphans_clears_cache_and_temp_files() {
    let (_mock, root) = mock_root("clean_system_orphans");
    write_in_root(&root, "/tmp/axinstall-offline-pacman.conf", "tmp");
    mock::set_output("bash -c arch-chroot /mnt pacman -Qtdq", "orphan1\norphan2\n");

    clean_system();

    assert!(mock::ran("chroot pacman -Rns --noconfirm orphan1 orphan2"));
    assert!(mock::ran("chroot pacman -Scc --noconfirm"));
    assert!(!root.join("tmp/axinstall-offline-pacman.conf").exists());
}

#[test]
fn regenerate_boot_config_runs_mkinitcpio_and_grub_mkconfig() {
    let (_mock, _root) = mock_root("regen_boot");
    regenerate_boot_config();
    assert!(mock::ran("chroot mkinitcpio -P"));
    assert!(mock::ran("chroot grub-mkconfig -o /boot/grub/grub.cfg"));
}
