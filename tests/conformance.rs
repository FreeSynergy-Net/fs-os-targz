//! Pattern: Template Method - the rules every package format runs (`fs-lib-package-command`), on the `tar.gz` object.
#![cfg(unix)] // symbolic links of Unix: Windows port open

use std::fs;
use std::sync::Arc;

mod common;

use common::{Idle, bytes};
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::{Digest, Stage};
use fs_lib_package_command::Packages;
use fs_lib_package_command::fake::{Shelf, Subject, conformance};
use fs_os_targz::TarGz;

/// One object with its own tree.
struct Bench {
    tmp: tempfile::TempDir,
    object: TarGz,
    shelf: Arc<Shelf>,
}

impl Bench {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let shelf = Arc::new(Shelf::default());
        let stage = Arc::clone(&shelf) as Arc<dyn Stage>;
        let object = TarGz::new(&tmp.path().join("root"), Box::new(Idle), stage);
        Self { tmp, object, shelf }
    }
}

impl Subject for Bench {
    fn packages(&self) -> &dyn Packages {
        &self.object
    }

    fn offer(&self, name: &PackageName, version: Version) -> Digest {
        let file = format!("{}-{version}", name.as_str());
        let raw = bytes(self.tmp.path(), &file, &version.to_string());
        self.shelf.put(&raw).verified().digest().clone()
    }

    /// A folder waits where the new `current` link is made first, so the switch itself fails, after the fact was kept.
    fn fail_next_switch(&self) {
        let new = format!("root/current/.sample.new.{}", std::process::id());
        fs::create_dir_all(self.tmp.path().join(new)).unwrap();
    }

    /// A file stands where the folder of the facts belongs.
    fn jam_keeping(&self) -> bool {
        let facts = self.tmp.path().join("root/replaced");
        let _ = fs::remove_dir_all(&facts);
        fs::create_dir_all(self.tmp.path().join("root")).unwrap();
        fs::write(facts, "").unwrap();
        true
    }

    /// The object takes the files away itself: there is no other program whose word it believes.
    fn ignore_removals(&self) -> bool {
        false
    }
}

#[test]
fn the_object_keeps_the_rules_of_a_package_command() {
    let report = conformance(&|| Box::new(Bench::new()));
    assert_eq!(report.failures, Vec::<String>::new());
    assert!(report.checked > 20);
    assert_eq!(report.skipped.len(), 1);
}
