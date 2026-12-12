use super::{make_temp_dir, path_str};
use crate::functions::base::strip_chaotic_aur;
use std::fs;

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
