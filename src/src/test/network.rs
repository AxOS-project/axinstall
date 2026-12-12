use super::{mock_root, read_in_root};
use crate::functions::network::*;

#[test]
fn set_hostname_writes_hostname_file() {
    let (_mock, root) = mock_root("hostname");

    set_hostname("axos-pc");

    assert_eq!(read_in_root(&root, "/mnt/etc/hostname"), "\naxos-pc\n");
}

#[test]
fn create_hosts_with_and_without_ipv6() {
    let (_mock, root) = mock_root("hosts");

    create_hosts();
    assert_eq!(read_in_root(&root, "/mnt/etc/hosts"), "\n127.0.0.1     localhost\n");

    enable_ipv6();
    assert_eq!(
        read_in_root(&root, "/mnt/etc/hosts"),
        "\n127.0.0.1     localhost\n\n::1 localhost\n"
    );
}
