//! Pattern: none (tests). Several packages through `OsBackend::run`, and the way back this format can be refused: a
//! program that runs is not taken away.
#![cfg(unix)] // symbolic links of Unix: Windows port open

use fs_kernel_interfaces::object::Keyed as _;
use std::sync::Arc;

mod common;

use common::{bytes, digest, send_over};
use fs_kernel_interfaces::module::Connection;
use fs_kernel_signing::Stage;
use fs_lib_package_command::Bounds;
use fs_lib_package_command::fake::Shelf;
use fs_os_targz::{RunningCheck, TarGz};

struct Runs;

impl RunningCheck for Runs {
    fn is_running(&self, _: &str) -> bool {
        true
    }
}

#[test]
fn a_program_that_runs_stays_and_the_failed_commit_says_so() {
    let tmp = tempfile::tempdir().unwrap();
    let shelf = Arc::new(Shelf::default());
    let stage = Arc::clone(&shelf) as Arc<dyn Stage>;
    let bounds = Bounds {
        packages: 2,
        open: 1,
        seconds: 600,
    };
    let object = TarGz::new(&tmp.path().join("root"), Box::new(Runs), stage).collecting(bounds);
    let me = Connection::new();
    let good = bytes(tmp.path(), "first", "first");
    for (name, raw) in [("first", good.as_slice()), ("second", b"no archive")] {
        shelf.put(raw);
        let d = digest(raw);
        let args = [
            ("version", "1.0.0"),
            ("digest", d.as_str()),
            ("transaction", "t"),
        ];
        let sent = send_over(Some(&me), &object, "package.install", Some(name), &args);
        assert_eq!(sent.unwrap().text, "noted");
    }
    let told = send_over(Some(&me), &object, "package.commit", Some("t"), &[]).unwrap_err();
    assert_eq!(told.kind().key(), "failed");
    assert_eq!(told.detail(), "not-put-back: first=1.0.0 second=absent");
}
