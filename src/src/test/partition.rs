use crate::functions::partition::{normalize_mountpoint, split_partition};

// split_partition

#[test]
fn split_partition_sata_disk() {
    let (disk, num) = split_partition("/dev/sda2");
    assert_eq!(disk, "/dev/sda");
    assert_eq!(num, "2");
}

#[test]
fn split_partition_multi_digit_number() {
    let (disk, num) = split_partition("/dev/sdb12");
    assert_eq!(disk, "/dev/sdb");
    assert_eq!(num, "12");
}

#[test]
fn split_partition_nvme_disk() {
    let (disk, num) = split_partition("/dev/nvme0n1p2");
    assert_eq!(disk, "/dev/nvme0n1");
    assert_eq!(num, "2");
}

#[test]
fn split_partition_mmcblk_disk() {
    let (disk, num) = split_partition("/dev/mmcblk0p1");
    assert_eq!(disk, "/dev/mmcblk0");
    assert_eq!(num, "1");
}

#[test]
fn split_partition_without_number() {
    let (disk, num) = split_partition("/dev/sda");
    assert_eq!(disk, "/dev/sda");
    assert_eq!(num, "");
}

#[test]
fn split_partition_empty_string() {
    let (disk, num) = split_partition("");
    assert_eq!(disk, "");
    assert_eq!(num, "");
}

// ---------- normalize_mountpoint ----------

#[test]
fn normalize_root_variants_map_to_mnt() {
    assert_eq!(normalize_mountpoint("/"), "/mnt");
    assert_eq!(normalize_mountpoint("/mnt"), "/mnt");
    assert_eq!(normalize_mountpoint("/mnt/"), "/mnt");
}

#[test]
fn normalize_empty_and_none_return_empty() {
    assert_eq!(normalize_mountpoint(""), "");
    assert_eq!(normalize_mountpoint("   "), "");
    assert_eq!(normalize_mountpoint("none"), "");
    assert_eq!(normalize_mountpoint("/mnt/none"), "");
}

#[test]
fn normalize_absolute_path_gets_mnt_prefix() {
    assert_eq!(normalize_mountpoint("/boot/efi"), "/mnt/boot/efi");
    assert_eq!(normalize_mountpoint("/home/"), "/mnt/home");
}

#[test]
fn normalize_path_already_under_mnt_is_kept() {
    assert_eq!(normalize_mountpoint("/mnt/boot/efi"), "/mnt/boot/efi");
    assert_eq!(normalize_mountpoint("/mnt/home/"), "/mnt/home");
}

#[test]
fn normalize_relative_path_gets_mnt_prefix() {
    assert_eq!(normalize_mountpoint("home"), "/mnt/home");
    assert_eq!(normalize_mountpoint("var/log/"), "/mnt/var/log");
}

#[test]
fn normalize_trims_whitespace() {
    assert_eq!(normalize_mountpoint("  /boot  "), "/mnt/boot");
}
