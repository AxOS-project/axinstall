use super::{make_temp_dir, path_str};
use crate::internal::files;
use std::fs;

#[test]
fn create_file_creates_empty_file() {
    let dir = make_temp_dir("create_file");
    let file = dir.join("hostname");

    files::create_file(&path_str(&file));

    assert!(file.exists());
    assert_eq!(fs::read_to_string(&file).unwrap(), "");
}

#[test]
fn copy_file_copies_content() {
    let dir = make_temp_dir("copy_file");
    let src = dir.join("src.txt");
    let dst = dir.join("dst.txt");
    fs::write(&src, "hello").unwrap();

    files::copy_file(&path_str(&src), &path_str(&dst));

    assert_eq!(fs::read_to_string(&dst).unwrap(), "hello");
}

#[test]
fn copy_dir_copies_nested_content() {
    let dir = make_temp_dir("copy_dir");
    let src = dir.join("src");
    let dst = dir.join("dst");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), "a").unwrap();
    fs::write(src.join("sub").join("b.txt"), "b").unwrap();

    files::copy_dir(&src, &dst).unwrap();

    assert_eq!(fs::read_to_string(dst.join("a.txt")).unwrap(), "a");
    assert_eq!(fs::read_to_string(dst.join("sub").join("b.txt")).unwrap(), "b");
}

#[test]
fn copy_dir_fails_when_source_is_missing() {
    let dir = make_temp_dir("copy_dir_missing");

    let result = files::copy_dir(dir.join("missing"), dir.join("dst"));

    assert!(result.is_err());
}

#[test]
fn append_file_adds_content_on_new_lines() {
    let dir = make_temp_dir("append_file");
    let file = dir.join("hosts");
    fs::write(&file, "first").unwrap();

    files::append_file(&path_str(&file), "second").unwrap();

    assert_eq!(fs::read_to_string(&file).unwrap(), "first\nsecond\n");
}

#[test]
fn append_file_fails_when_file_is_missing() {
    let dir = make_temp_dir("append_file_missing");

    let result = files::append_file(&path_str(&dir.join("missing")), "text");

    assert!(result.is_err());
}

#[test]
fn sed_file_replaces_all_matches() {
    let dir = make_temp_dir("sed_file");
    let file = dir.join("sudoers");
    fs::write(&file, "# %wheel ALL=(ALL:ALL) ALL\nfoo foo\n").unwrap();

    files::sed_file(&path_str(&file), "# %wheel", "%wheel").unwrap();
    files::sed_file(&path_str(&file), "foo", "bar").unwrap();

    assert_eq!(
        fs::read_to_string(&file).unwrap(),
        "%wheel ALL=(ALL:ALL) ALL\nbar bar\n"
    );
}

#[test]
fn sed_file_fails_when_file_is_missing() {
    let dir = make_temp_dir("sed_file_missing");

    let result = files::sed_file(&path_str(&dir.join("missing")), "a", "b");

    assert!(result.is_err());
}

#[test]
fn create_directory_creates_nested_directories() {
    let dir = make_temp_dir("create_directory");
    let nested = dir.join("a").join("b").join("c");

    files::create_directory(&path_str(&nested)).unwrap();

    assert!(nested.is_dir());
}

#[test]
fn write_file_creates_parents_and_overwrites() {
    let dir = make_temp_dir("write_file");
    let file = dir.join("X11").join("xorg.conf.d").join("00-keyboard.conf");

    files::write_file(&path_str(&file), "first content").unwrap();
    files::write_file(&path_str(&file), "second").unwrap();

    assert_eq!(fs::read_to_string(&file).unwrap(), "second");
}
