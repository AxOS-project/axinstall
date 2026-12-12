use super::{mock, mock_root, read_in_root};
use crate::functions::locale::*;

#[test]
fn set_timezone_links_zoneinfo_and_syncs_clock() {
    let (_mock, _root) = mock_root("timezone");

    set_timezone("Europe/Paris");

    assert_eq!(
        mock::commands(),
        vec![
            "chroot ln -sf /usr/share/zoneinfo/Europe/Paris /etc/localtime",
            "chroot hwclock --systohc",
        ]
    );
}

#[test]
fn set_locale_with_default_locale() {
    let (_mock, root) = mock_root("locale_default");

    set_locale(String::from("en_US.UTF-8 UTF-8"));

    let locale_gen = read_in_root(&root, "/mnt/etc/locale.gen");
    assert!(locale_gen.contains("en_US.UTF-8 UTF-8"));
    assert_eq!(read_in_root(&root, "/mnt/etc/locale.conf"), "\nLANG=en_US.UTF-8\n");
    assert_eq!(mock::commands(), vec!["chroot locale-gen"]);
}

#[test]
fn set_locale_with_other_locales() {
    let (_mock, root) = mock_root("locale_other");

    // The last token has no pair and is ignored.
    set_locale(String::from("fr_FR.UTF-8 UTF-8 de_DE ISO-8859-1 lonely"));

    let locale_gen = read_in_root(&root, "/mnt/etc/locale.gen");
    assert!(locale_gen.contains("fr_FR.UTF-8 UTF-8"));
    assert!(locale_gen.contains("de_DE ISO-8859-1"));
    assert!(!locale_gen.contains("lonely"));
    // The first non-English locale replaces en_US in locale.conf.
    assert_eq!(read_in_root(&root, "/mnt/etc/locale.conf"), "\nLANG=fr_FR.UTF-8\n");
}

#[test]
#[should_panic]
fn set_locale_crashes_without_locale_gen() {
    let (_mock, root) = mock_root("locale_missing");
    std::fs::remove_file(root.join("mnt/etc/locale.gen")).unwrap();

    set_locale(String::from("en_US.UTF-8 UTF-8"));
}

#[test]
fn set_keyboard_writes_vconsole_and_x11_config() {
    let (_mock, root) = mock_root("keyboard");

    set_keyboard("fr");

    assert_eq!(read_in_root(&root, "/mnt/etc/vconsole.conf"), "\nKEYMAP=fr\n");
    let x11 = read_in_root(&root, "/mnt/etc/X11/xorg.conf.d/00-keyboard.conf");
    assert!(x11.starts_with("Section \"InputClass\"\n"));
    assert!(x11.contains("Option \"XkbLayout\" \"fr\"\n"));
    assert!(x11.ends_with("EndSection\n"));
}
