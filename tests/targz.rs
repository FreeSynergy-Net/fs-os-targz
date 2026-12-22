#![cfg(unix)] // symbolic links of Unix: Windows port open

use std::fs;
use std::path::Path;

mod common;

use common::{bytes, digest, proof, put, restore, send, targz};
use fs_kernel_catalogs::software::Version;
use fs_kernel_interfaces::object::Keyed as _;
use fs_kernel_signing::Staged;
use fs_os_targz::{Basis, ManifestStore};

const V1: Version = Version::new(1, 0, 0);
const V2: Version = Version::new(1, 1, 0);
const V3: Version = Version::new(1, 2, 0);
const NOT_REPLACED: &str = "not-restored";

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
}

#[test]
fn the_way_back_puts_the_previous_version_and_its_own_list_back() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let first = ManifestStore::new(&root).load("tasks").unwrap().unwrap();
    assert_eq!(
        (first.basis, first.signer.as_str()),
        // the signer of the fake stage: the fingerprint of every proof it hands out
        (Basis::Installed, proof(b"").fingerprint().as_str())
    );
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    assert_eq!(
        restore(&root, "tasks", Some(Version::new(9, 0, 0))),
        Err(NOT_REPLACED.into())
    );
    assert_eq!(active(&root), "v2");
    restore(&root, "tasks", Some(V1)).unwrap();
    assert_eq!(active(&root), "v1");
    assert_eq!(
        ManifestStore::new(&root).load("tasks").unwrap(),
        Some(first)
    );
}

#[test]
fn the_way_back_goes_only_to_what_was_replaced_and_only_once() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    for (v, text) in [(V1, "v1"), (V2, "v2"), (V3, "v3")] {
        put(&root, "tasks", v, &bytes(tmp.path(), text, text)).unwrap();
    }
    let (object, _) = targz(&root);
    let no = send(
        &object,
        "package.restore",
        Some("tasks"),
        &[("version", "1.0.0")],
    )
    .unwrap_err();
    assert_eq!((no.kind().key(), no.detail()), ("refused", NOT_REPLACED));
    assert_eq!(active(&root), "v3");
    restore(&root, "tasks", Some(V2)).unwrap();
    assert_eq!(active(&root), "v2");
    // used up: no second step back
    assert_eq!(restore(&root, "tasks", Some(V1)), Err(NOT_REPLACED.into()));
    assert_eq!(restore(&root, "tasks", None), Err(NOT_REPLACED.into()));
    // the version that is active already: nothing to do, and fine
    restore(&root, "tasks", Some(V2)).unwrap();
    assert_eq!(active(&root), "v2");
}

#[test]
fn asking_for_the_active_version_uses_the_way_back_up() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    restore(&root, "tasks", Some(V2)).unwrap();
    assert_eq!(restore(&root, "tasks", Some(V1)), Err(NOT_REPLACED.into()));
    assert_eq!(active(&root), "v2");
}

#[test]
fn the_way_back_to_nothing_after_an_update_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    put(&root, "tasks", V2, &bytes(tmp.path(), "two", "v2")).unwrap();
    let list = ManifestStore::new(&root).load("tasks").unwrap();
    assert_eq!(restore(&root, "tasks", None), Err(NOT_REPLACED.into()));
    assert_eq!(active(&root), "v2");
    assert!(root.join("packages/tasks/1.0.0").exists());
    assert_eq!(ManifestStore::new(&root).load("tasks").unwrap(), list);
}

#[test]
fn the_way_back_to_nothing_after_a_first_install_takes_it_away() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    restore(&root, "tasks", None).unwrap();
    assert!(fs::symlink_metadata(root.join("current/tasks")).is_err());
    assert!(!root.join("packages/tasks/1.0.0").exists());
    assert!(ManifestStore::new(&root).load("tasks").unwrap().is_none());
    // asked again: nothing is there and none is asked, so it is as asked
    assert_eq!(restore(&root, "tasks", None), Ok(()));
    assert_eq!(restore(&root, "../x", None), Err("bad-name".into()));
}

#[test]
fn a_misspelled_way_back_takes_nothing_away() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let (object, _) = targz(&root);
    for args in [
        &[("previous", "1.0.0")][..],
        &[("version", "")][..],
        &[("version", "1.0.0"), ("version", "1.1.0")][..],
    ] {
        assert!(send(&object, "package.restore", Some("tasks"), args).is_err());
        assert_eq!(active(&root), "v1");
    }
}

#[test]
fn other_bytes_than_the_verified_ones_are_never_unpacked() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let checked = bytes(tmp.path(), "one", "good");
    let swapped = bytes(tmp.path(), "two", "evil");
    let (object, shelf) = targz(&root);
    let key = digest(&checked);
    let args = [("version", "1.0.0"), ("digest", key.as_str())];
    let ask = || {
        send(&object, "package.install", Some("tasks"), &args)
            .unwrap_err()
            .detail()
            .to_owned()
    };
    // nothing waits there
    assert_eq!(ask(), "not-staged");
    // the pair cannot be made wrongly any more: the proof of one file with the bytes of another is refused when the pair is made
    assert!(
        Staged::new(proof(&checked), swapped.clone()).is_err(),
        "a proof with other bytes is no stage"
    );
    // the stage hands out the proof of another hash than the one asked for
    shelf.put_as(
        key.clone(),
        Staged::new(proof(&swapped), swapped.clone()).expect("a matching pair"),
    );
    assert_eq!(ask(), "wrong-proof");
    assert!(!root.exists(), "nothing at all was written");
}

#[test]
fn a_command_that_is_not_complete_installs_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    let raw = bytes(tmp.path(), "one", "v1");
    let (object, shelf) = targz(&root);
    shelf.put(&raw);
    let key = digest(&raw);
    let d = ("digest", key.as_str());
    let v = ("version", "1.0.0");
    for (record, args, why) in [
        (None, vec![v, d], "no-record"),
        (Some("../x"), vec![v, d], "bad-name"),
        (Some("tasks"), vec![d], "no-version"),
        (Some("tasks"), vec![("version", "../1"), d], "bad-version"),
        (Some("tasks"), vec![v], "no-digest"),
        (Some("tasks"), vec![v, ("digest", "ab")], "bad-digest"),
        (Some("tasks"), vec![v, d, d], "argument-twice"),
        (
            Some("tasks"),
            vec![v, d, ("sorce", "s")],
            "unknown-argument",
        ),
    ] {
        let r = send(&object, "package.install", record, &args);
        assert_eq!(r.unwrap_err().detail(), why);
    }
    assert!(!root.exists());
}

#[test]
fn a_withdrawn_file_installs_nothing_and_leaves_the_link_where_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("root");
    put(&root, "tasks", V1, &bytes(tmp.path(), "one", "v1")).unwrap();
    let next = bytes(tmp.path(), "two", "v2");
    let (object, shelf) = targz(&root);
    shelf.put(&next).withdraw();
    let key = digest(&next);
    let args = [("version", "1.1.0"), ("digest", key.as_str())];
    let r = send(&object, "package.update", Some("tasks"), &args);
    assert_eq!(r.unwrap_err().detail(), "cancelled");
    assert_eq!(active(&root), "v1");
    assert_eq!(
        fs::read_dir(root.join("packages/tasks")).unwrap().count(),
        1
    );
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
