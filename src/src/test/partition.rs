use super::{mock, mock_root, write_in_root};
use crate::args::{Partition, PartitionMode};
use crate::functions::partition::*;
use std::path::PathBuf;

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

// ---------- partition (auto mode, mocked) ----------

#[test]
fn auto_partition_sata_with_efi() {
    let (_mock, root) = mock_root("auto_sata_efi");

    partition(PathBuf::from("/dev/sda"), PartitionMode::Auto, true, &mut vec![]);

    assert!(mock::ran("parted -s /dev/sda mklabel gpt"));
    assert!(mock::ran("parted -s /dev/sda mkpart fat32 1MiB 512MiB"));
    assert!(mock::ran("parted -s /dev/sda set 1 esp on"));
    assert!(mock::ran("mkfs.fat -F32 /dev/sda1"));
    assert!(mock::ran("mkfs.ext4 -F /dev/sda2"));
    assert!(mock::ran("mount /dev/sda2 /mnt"));
    assert!(mock::ran("mount /dev/sda1 /mnt/boot/efi"));
    assert!(root.join("mnt/boot/efi").is_dir());
}

#[test]
fn auto_partition_sata_without_efi() {
    let (_mock, root) = mock_root("auto_sata_bios");

    partition(PathBuf::from("/dev/sda"), PartitionMode::Auto, false, &mut vec![]);

    assert!(mock::ran("parted -s /dev/sda mklabel msdos"));
    assert!(mock::ran("parted -s /dev/sda set 1 boot on"));
    assert!(mock::ran("mkfs.ext4 -F /dev/sda1"));
    assert!(mock::ran("mkfs.ext4 -F /dev/sda2"));
    assert!(mock::ran("mount /dev/sda2 /mnt/"));
    assert!(mock::ran("mount /dev/sda1 /mnt/boot"));
    assert!(root.join("mnt/boot").is_dir());
}

#[test]
fn auto_partition_nvme_with_efi() {
    let (_mock, root) = mock_root("auto_nvme_efi");
    write_in_root(&root, "/dev/nvme0n1", "");

    partition(PathBuf::from("/dev/nvme0n1"), PartitionMode::Auto, true, &mut vec![]);

    assert!(mock::ran("parted -s /dev/nvme0n1 mklabel gpt"));
    assert!(mock::ran("mkfs.fat -F32 /dev/nvme0n1p1"));
    assert!(mock::ran("mkfs.ext4 -F /dev/nvme0n1p2"));
    assert!(mock::ran("mount /dev/nvme0n1p2 /mnt"));
    assert!(mock::ran("mount /dev/nvme0n1p1 /mnt/boot/efi"));
}

#[test]
fn auto_partition_mmcblk_without_efi() {
    let (_mock, root) = mock_root("auto_mmc_bios");
    write_in_root(&root, "/dev/mmcblk0", "");

    partition(PathBuf::from("/dev/mmcblk0"), PartitionMode::Auto, false, &mut vec![]);

    assert!(mock::ran("parted -s /dev/mmcblk0 mklabel msdos"));
    assert!(mock::ran("mkfs.ext4 -F /dev/mmcblk0p1"));
    assert!(mock::ran("mkfs.ext4 -F /dev/mmcblk0p2"));
    assert!(mock::ran("mount /dev/mmcblk0p2 /mnt/"));
    assert!(mock::ran("mount /dev/mmcblk0p1 /mnt/boot"));
}

#[test]
#[should_panic(expected = "doesn't exist")]
fn auto_partition_crashes_on_missing_device() {
    let (_mock, _root) = mock_root("auto_missing");
    partition(PathBuf::from("/dev/sdz"), PartitionMode::Auto, true, &mut vec![]);
}

#[test]
fn failing_command_unmounts_then_crashes() {
    let (_mock, _root) = mock_root("auto_parted_fails");
    mock::fail_on("parted");

    let result = std::panic::catch_unwind(|| {
        partition(PathBuf::from("/dev/sda"), PartitionMode::Auto, true, &mut vec![]);
    });

    assert!(result.is_err());
    assert!(mock::ran("umount /mnt/boot/efi"));
    assert!(mock::ran("umount /mnt/"));
}

// ---------- partition (manual mode, mocked) ----------

fn part(mountpoint: &str, blockdevice: &str, filesystem: &str) -> Partition {
    Partition::new(
        mountpoint.to_string(),
        blockdevice.to_string(),
        filesystem.to_string(),
    )
}

#[test]
fn manual_partition_formats_and_mounts_in_order() {
    let (_mock, _root) = mock_root("manual");
    let mut partitions = vec![
        part("/boot/efi", "/dev/sda1", "fat32"),
        part("/", "/dev/sda2", "ext4"),
        part("none", "/dev/sda3", "ext4"),
        part("", "/dev/sda4", "ext4"),
    ];

    partition(PathBuf::from("/dev/sda"), PartitionMode::Manual, true, &mut partitions);

    // Partitions without a mountpoint are dropped, the others are normalized.
    assert_eq!(partitions.len(), 2);
    assert_eq!(partitions[0].mountpoint, "/mnt");
    assert_eq!(partitions[1].mountpoint, "/mnt/boot/efi");

    let commands = mock::commands();
    let root_mount = commands.iter().position(|c| c == "mount /dev/sda2 /mnt").unwrap();
    let efi_mount = commands.iter().position(|c| c == "mount /dev/sda1 /mnt/boot/efi").unwrap();
    assert!(root_mount < efi_mount, "/ must be mounted before /boot/efi");

    assert!(mock::ran("mkfs.fat -F32 /dev/sda1"));
    assert!(mock::ran("mkfs.ext4 -F /dev/sda2"));
    assert!(mock::ran("parted -s /dev/sda set 1 esp on"));
    assert!(!mock::ran("mkfs.ext4 -F /dev/sda3"));
}

// ---------- fmt_mount / mount / umount ----------

#[test]
fn fmt_mount_uses_the_right_mkfs_command() {
    let (_mock, _root) = mock_root("fmt_mount");
    let cases = [
        ("ext4", "mkfs.ext4 -F /dev/sdb1"),
        ("ext3", "mkfs.ext3 -F /dev/sdb1"),
        ("ext2", "mkfs.ext2 -F /dev/sdb1"),
        ("fat32", "mkfs.fat -F32 /dev/sdb1"),
        ("vfat", "mkfs.fat -F32 /dev/sdb1"),
        ("btrfs", "mkfs.btrfs -f /dev/sdb1"),
        ("xfs", "mkfs.xfs -f /dev/sdb1"),
        ("f2fs", "mkfs.f2fs -f /dev/sdb1"),
        ("ntfs", "mkfs.ntfs -f /dev/sdb1"),
        ("bfs", "mkfs.bfs /dev/sdb1"),
        ("cramfs", "mkfs.cramfs /dev/sdb1"),
        ("minix", "mkfs.minix /dev/sdb1"),
    ];

    for (filesystem, expected) in cases {
        fmt_mount("/mnt/data", filesystem, "/dev/sdb1");
        assert!(mock::ran(expected), "missing `{expected}` for {filesystem}");
    }
    assert!(mock::ran("mkdir -p /mnt/data"));
    assert!(mock::ran("mount /dev/sdb1 /mnt/data"));
}

#[test]
fn fmt_mount_noformat_only_mounts() {
    let (_mock, _root) = mock_root("fmt_noformat");

    fmt_mount("/mnt/home", "noformat", "/dev/sdb2");

    assert_eq!(
        mock::commands(),
        vec!["mkdir -p /mnt/home", "mount /dev/sdb2 /mnt/home"]
    );
}

#[test]
#[should_panic(expected = "Unknown filesystem")]
fn fmt_mount_crashes_on_unknown_filesystem() {
    let (_mock, _root) = mock_root("fmt_unknown");
    fmt_mount("/mnt", "zfs-but-wrong", "/dev/sdb1");
}

#[test]
fn mount_with_options() {
    let (_mock, _root) = mock_root("mount_options");

    mount("/dev/sda2", "/mnt", "compress=zstd");

    assert_eq!(mock::commands(), vec!["mount /dev/sda2 /mnt -o compress=zstd"]);
}

#[test]
fn umount_runs_umount() {
    let (_mock, _root) = mock_root("umount");

    umount("/mnt/boot");

    assert_eq!(mock::commands(), vec!["umount /mnt/boot"]);
}

// ---------- umount_partitions ----------

const LSBLK_JSON: &str = r#"{
  "blockdevices": [
    {
      "name": "sda",
      "mountpoint": "/mnt/home",
      "children": [
        {"name": "sda1", "mountpoint": "/mnt/boot/efi"},
        {"name": "sda2", "mountpoint": "/mnt"},
        {"name": "sda3", "mountpoint": null},
        {"name": "sda4", "mountpoint": ""}
      ]
    }
  ]
}"#;

#[test]
fn umount_partitions_unmounts_deepest_first() {
    let (_mock, _root) = mock_root("umount_partitions");
    mock::set_output("lsblk", LSBLK_JSON);

    umount_partitions(String::from("sda"));

    assert_eq!(
        mock::commands(),
        vec![
            "lsblk -J -o NAME,MOUNTPOINT /dev/sda",
            "umount /mnt/boot/efi",
            "umount /mnt/home",
            "umount /mnt",
        ]
    );
}

#[test]
fn umount_partitions_keeps_dev_prefix() {
    let (_mock, _root) = mock_root("umount_partitions_dev");

    umount_partitions(String::from("/dev/nvme0n1"));

    // Empty lsblk output is not valid JSON: nothing gets unmounted.
    assert_eq!(mock::commands(), vec!["lsblk -J -o NAME,MOUNTPOINT /dev/nvme0n1"]);
}

#[test]
fn umount_partitions_ignores_empty_device() {
    let (_mock, _root) = mock_root("umount_partitions_empty");

    umount_partitions(String::from("   "));

    assert!(mock::commands().is_empty());
}

#[test]
fn umount_partitions_ignores_lsblk_failure() {
    let (_mock, _root) = mock_root("umount_partitions_fail");
    mock::fail_on("lsblk");

    umount_partitions(String::from("sda"));

    assert_eq!(mock::commands(), vec!["lsblk -J -o NAME,MOUNTPOINT /dev/sda"]);
}
