use super::{mock, mock_root};
use crate::args::DesktopSetup;
use crate::functions::desktops::install_desktop_setup;

#[test]
fn install_kde() {
    let (_mock, _root) = mock_root("desktop_kde");

    install_desktop_setup(DesktopSetup::Kde);

    assert!(mock::ran("pacstrap /mnt plasma-meta konsole kate dolphin ark"));
    assert!(mock::ran("chroot systemctl enable sddm"));
    assert!(mock::ran("pacstrap /mnt networkmanager"));
    assert!(mock::ran("chroot systemctl enable NetworkManager"));
}

#[test]
fn install_sleex_hides_hyprland_sessions() {
    let (_mock, _root) = mock_root("desktop_sleex");

    install_desktop_setup(DesktopSetup::Sleex);

    assert!(mock::ran("pacstrap /mnt sleex fastfetch"));
    assert!(mock::ran("chroot systemctl enable sddm"));
    assert!(mock::ran(
        "chroot mv /usr/share/wayland-sessions/hyprland.desktop /usr/share/wayland-sessions/hyprland.desktop.hidden"
    ));
    assert!(mock::ran(
        "chroot mv /usr/share/wayland-sessions/hyprland-uwsm.desktop /usr/share/wayland-sessions/hyprland-uwsm.desktop.hidden"
    ));
    assert!(mock::ran("chroot systemctl enable NetworkManager"));
}

#[test]
fn install_theom_hides_i3_sessions() {
    let (_mock, _root) = mock_root("desktop_theom");

    install_desktop_setup(DesktopSetup::Theom);

    assert!(mock::ran("pacstrap /mnt theom gammastep mousepad"));
    assert!(mock::ran("chroot systemctl enable sddm"));
    assert!(mock::ran(
        "chroot mv /usr/share/xsessions/i3.desktop /usr/share/xsessions/i3.desktop.hidden"
    ));
    assert!(mock::ran(
        "chroot mv /usr/share/xsessions/i3-with-shmlog.desktop /usr/share/xsessions/i3-with-shmlog.desktop.hidden"
    ));
}

#[test]
fn install_none_only_installs_networkmanager() {
    let (_mock, _root) = mock_root("desktop_none");

    install_desktop_setup(DesktopSetup::None);

    assert_eq!(
        mock::commands(),
        vec![
            "pacstrap /mnt networkmanager",
            "chroot systemctl enable NetworkManager",
        ]
    );
}
