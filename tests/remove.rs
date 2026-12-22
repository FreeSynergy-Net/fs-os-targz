#![cfg(unix)] // symbolic links of Unix: Windows port open

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{Idle, bytes, put, send, targz};
use fs_kernel_catalogs::software::Version;
use fs_kernel_interfaces::object::{Host, Keyed, OsBackend};
use fs_lib_package_command::fake::Shelf;
use fs_os_targz::{ManifestStore, RemoveError, RunningCheck, TarGz, remove};

struct Busy;
impl RunningCheck for Busy {
    fn is_running(&self, _: &str) -> bool {
        true
    }
}

fn installed(tmp: &Path) -> PathBuf {
    let root = tmp.join("root");
    put(
        &root,
        "tasks",
        Version::new(1, 0, 0),
        &bytes(tmp, "one", "v1"),
    )
    .unwrap();
    root
}

#[test]
fn remove_takes_link_and_versions_away() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    remove(&root, "tasks", &Idle).unwrap();
    assert!(fs::symlink_metadata(root.join("current/tasks")).is_err());
    assert!(!root.join("packages/tasks").exists());
    assert_eq!(
        remove(&root, "tasks", &Idle),
        Err(RemoveError::NotInstalled)
    );
}

#[test]
fn a_running_program_is_not_removed_and_bad_names_are_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    assert_eq!(remove(&root, "tasks", &Busy), Err(RemoveError::Running));
    assert!(root.join("current/tasks/bin/prog").exists());
    assert_eq!(remove(&root, "../x", &Idle), Err(RemoveError::BadName));
}

fn run(backend: &TarGz, key: &str, record: Option<&str>) -> Result<String, String> {
    send(backend, key, record, &[])
        .map(|a| a.text)
        .map_err(|r| r.detail().to_owned())
}

#[test]
fn the_object_uninstalls_by_command_and_forgets_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    let backend = targz(&root).0;
    assert_eq!(backend.key(), "tar-gz");
    assert!(backend.fits(&Host::new("x86_64-unknown-linux-gnu", Vec::new())));
    assert!(!backend.fits(&Host::new("x86_64-pc-windows-msvc", Vec::new())));
    let busy = TarGz::new(&root, Box::new(Busy), Arc::new(Shelf::default()));
    assert_eq!(
        run(&busy, "package.restore", Some("tasks")),
        Err("running".into())
    );
    assert_eq!(
        run(&busy, "package.uninstall", Some("tasks")),
        Err("running".into())
    );
    assert_eq!(
        run(&backend, "package.uninstall", None),
        Err("no-record".into())
    );
    assert_eq!(
        run(&backend, "package.uninstall", Some("../x")),
        Err("bad-name".into())
    );
    assert_eq!(
        run(&backend, "package.uninstall", Some("tasks")),
        Ok("uninstalled".into())
    );
    assert_eq!(
        ManifestStore::new(&root).names().unwrap(),
        Vec::<String>::new()
    );
}

#[test]
fn the_object_serves_the_four_package_commands_and_nothing_else() {
    let tmp = tempfile::tempdir().unwrap();
    let backend = targz(tmp.path()).0;
    for verb in ["install", "update", "restore", "uninstall"] {
        assert!(backend.serves(&format!("package.{verb}")));
    }
    assert!(!backend.serves("files.list"));
    assert_eq!(
        run(&backend, "files.list", Some("tasks")),
        Err("files.list".into())
    );
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}
