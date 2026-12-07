#![cfg(unix)] // symbolic links of Unix: Windows port open

use std::fs;
use std::path::Path;

mod common;

use common::{bytes, name, proof, put, targz};
use fs_kernel_catalogs::software::Version;
use fs_os_targz::{CANCELLED, CancelToken};

const V1: Version = Version::new(1, 0, 0);
const V2: Version = Version::new(1, 1, 0);

fn active(root: &Path) -> String {
    fs::read_to_string(root.join("current/tasks/bin/prog")).unwrap()
}

#[test]
fn install_then_update_keeps_old_version_and_switches_current() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    assert_eq!(active(&root), "v1");
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    assert_eq!(active(&root), "v2");
    assert!(root.join("packages/tasks/1.0.0/bin/prog").exists());
    targz(&root).restore("tasks", Some(V1)).unwrap();
    assert_eq!(active(&root), "v1");
    targz(&root).restore("tasks", None).unwrap();
    assert!(!root.join("current/tasks").exists());
    assert!(
        targz(&root)
            .restore("tasks", Some(Version::new(9, 0, 0)))
            .is_err()
    );
    assert!(targz(&root).restore("../x", None).is_err());
}

#[test]
fn other_bytes_than_the_verified_ones_are_never_unpacked() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let checked = bytes(tmp.path(), "one", "good");
    let swapped = bytes(tmp.path(), "two", "evil");
    let r = targz(&root).install(
        &name("tasks"),
        V1,
        &proof(&checked),
        &swapped,
        &CancelToken::new(),
    );
    assert!(r.unwrap_err().0.contains("not the ones that were verified"));
    assert!(!root.exists(), "nothing at all was written");
}

#[test]
fn a_cancel_leaves_no_folder_and_the_link_where_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let next = bytes(tmp.path(), "two", "v2");
    for looks in [1, 2] {
        let r = targz(&root).install(
            &name("tasks"),
            V2,
            &proof(&next),
            &next,
            &CancelToken::after_looks(looks),
        );
        assert_eq!(r.unwrap_err().0, CANCELLED);
        assert_eq!(active(&root), "v1");
        assert_eq!(
            fs::read_dir(root.join("packages/tasks")).unwrap().count(),
            1
        );
    }
}

#[test]
fn a_broken_archive_keeps_the_previous_version() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    assert!(put(&root, "tasks", V2, b"not a tarball").is_err());
    assert_eq!(active(&root), "v1");
    assert!(!root.join("packages/tasks/1.1.0").exists());
}

#[test]
fn failed_first_install_leaves_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    assert!(put(&root, "tasks", V1, b"nope").is_err());
    assert!(!root.join("current/tasks").exists());
    assert!(!root.join("packages/tasks/1.0.0").exists());
}

#[test]
fn a_wrapper_directory_named_after_the_package_is_stripped() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let mut raw = Vec::new();
    let enc = flate2::write::GzEncoder::new(&mut raw, flate2::Compression::fast());
    let mut b = tar::Builder::new(enc);
    for entry in ["tasks-1.0.0-linux/", "tasks-1.0.0-linux/tasks"] {
        let mut h = tar::Header::new_gnu();
        h.set_mode(0o755);
        if entry.ends_with('/') {
            h.set_entry_type(tar::EntryType::Directory);
            h.set_size(0);
            h.set_cksum();
            b.append_data(&mut h, entry, std::io::empty()).unwrap();
        } else {
            h.set_size(1);
            h.set_cksum();
            b.append_data(&mut h, entry, &b"x"[..]).unwrap();
        }
    }
    b.into_inner().unwrap().finish().unwrap();
    put(&root, "tasks", V1, &raw).unwrap();
    assert!(root.join("current/tasks/tasks").exists());
}

#[test]
fn reinstalling_the_same_version_with_a_broken_archive_keeps_the_working_install() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    // the version is already there: the archive is unpacked beside it to be compared; it cannot be read, so the install fails
    // and the working install is not touched, no temporary folder is left
    assert!(put(&root, "tasks", V1, b"nope").is_err());
    assert_eq!(
        fs::read_dir(root.join("packages/tasks")).unwrap().count(),
        1
    );
    assert_eq!(active(&root), "v1");
}

#[test]
fn a_relative_root_still_gives_working_links() {
    let tmp = tempfile::tempdir().unwrap();
    let link = tmp.path().join("root");
    // relative to the current directory of the test process
    let mut rel = std::path::PathBuf::new();
    for _ in std::env::current_dir().unwrap().components().skip(1) {
        rel.push("..");
    }
    rel.push(link.strip_prefix("/").unwrap());
    put(&rel, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    assert_eq!(active(&link), "v1");
}
