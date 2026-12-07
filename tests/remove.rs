#![cfg(unix)] // symbolic links of Unix: Windows port open

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::task::{Context, Poll, Waker};

use common::{Idle, bytes, put, targz};
use fs_interfaces::module::{Actor, Caller, Context as Who};
use fs_interfaces::object::{Command, Host, Keyed, OsBackend, Reply};
use fs_interfaces::owner::fake::sample;
use fs_kernel_catalogs::software::Version;
use fs_os_targz::{ManifestStore, RemoveError, RunningCheck, TarGz, record_install, remove};
use fs_types::Utc;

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

#[allow(clippy::result_large_err)] // the refusal of the contract
fn now<T>(mut reply: Reply<'_, T>) -> Result<T, fs_interfaces::module::Refusal> {
    match reply.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(r) => r,
        Poll::Pending => unreachable!("the object answers at once"),
    }
}

fn run(backend: &TarGz, key: &str, record: Option<&str>) -> Result<String, String> {
    let mut command = Command::new("Package", "Delete", key);
    if let Some(r) = record {
        command = command.on(r);
    }
    let who = Who::from_connection(
        Caller::Connection {
            system_id: "1000".into(),
            system_name: None,
        },
        Actor::Person,
        sample(),
    );
    let sent = command.stamped_by_connection(who, Utc::from_millis(0));
    now(backend.run(&sent))
        .map(|a| a.text)
        .map_err(|r| r.detail)
}

#[test]
fn the_object_uninstalls_by_command_and_forgets_the_list() {
    let tmp = tempfile::tempdir().unwrap();
    let root = installed(tmp.path());
    record_install(&root, "tasks", "1.0.0", "s", "K").unwrap();
    let backend = targz(&root);
    assert_eq!(backend.key(), "tar-gz");
    assert!(backend.fits(&Host::new("x86_64-unknown-linux-gnu", Vec::new())));
    assert!(!backend.fits(&Host::new("x86_64-pc-windows-msvc", Vec::new())));
    let busy = TarGz::new(&root, Box::new(Busy));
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
fn the_object_never_installs_by_command() {
    let tmp = tempfile::tempdir().unwrap();
    let backend = targz(tmp.path());
    for key in ["package.install", "package.update"] {
        assert!(!backend.serves(key));
        assert_eq!(run(&backend, key, Some("tasks")), Err(key.into()));
    }
    assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 0);
}
