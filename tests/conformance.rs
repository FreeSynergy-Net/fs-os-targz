//! Pattern: Template Method - the rules every package format runs (`fs-lib-package-command`), on the `tar.gz` object.
#![cfg(unix)] // symbolic links of Unix: Windows port open

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

mod common;

use common::{Idle, bytes};
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_signing::{Digest, Stage};
use fs_lib_package_command::fake::{
    Collecting, Shelf, Subject, conformance, transaction_conformance,
};
use fs_lib_package_command::{Bounds, Order, Packages, State, Transactions};
use fs_os_targz::TarGz;

/// The object, with a count of the switches that still go well. The switch after them is the object's own, made to fail.
struct Counted {
    object: TarGz,
    current: PathBuf,
    left: Mutex<Option<usize>>,
}

#[allow(clippy::result_large_err)] // the refusal of the contract
impl Packages for Counted {
    fn stage(&self) -> &dyn Stage {
        self.object.stage()
    }
    fn state(&self, name: &PackageName) -> Result<State, Refusal> {
        self.object.state(name)
    }
    fn place(&self, order: &Order<'_>) -> Result<(), Refusal> {
        let fails = {
            let mut left = self.left.lock().unwrap();
            let fails = *left == Some(0);
            *left = left.and_then(|n| n.checked_sub(1));
            fails
        };
        if !fails {
            return self.object.place(order);
        }
        let name = order.name().as_str();
        let jam = self
            .current
            .join(format!(".{name}.new.{}", std::process::id()));
        fs::create_dir_all(&jam).unwrap();
        let told = self.object.place(order);
        fs::remove_dir(jam).unwrap();
        told
    }
    fn transactions(&self) -> Option<&Transactions> {
        self.object.transactions()
    }
    fn look(&self, order: &Order<'_>) -> Result<(), Refusal> {
        self.object.look(order)
    }
    fn place_together(&self, orders: &[Order<'_>]) -> Option<Result<(), Refusal>> {
        self.object.place_together(orders)
    }
    fn go_back(&self, name: &PackageName, to: &State) -> Result<(), Refusal> {
        self.object.go_back(name, to)
    }
    fn settle(&self, name: &PackageName, version: Version) -> Result<(), Refusal> {
        self.object.settle(name, version)
    }
    fn remove(&self, name: &PackageName) -> Result<(), Refusal> {
        self.object.remove(name)
    }
    fn replaced(&self, name: &PackageName) -> Option<State> {
        self.object.replaced(name)
    }
    fn keep(&self, name: &PackageName, fact: Option<State>) -> Result<(), Refusal> {
        self.object.keep(name, fact)
    }
}

/// One object with its own tree.
struct Bench {
    tmp: tempfile::TempDir,
    counted: Counted,
    shelf: Arc<Shelf>,
}

impl Bench {
    fn new() -> Self {
        Self::bounded(Bounds {
            packages: 8,
            open: 8,
            seconds: 600,
        })
    }

    fn bounded(bounds: Bounds) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let shelf = Arc::new(Shelf::default());
        let stage = Arc::clone(&shelf) as Arc<dyn Stage>;
        let root = tmp.path().join("root");
        let counted = Counted {
            object: TarGz::new(&root, Box::new(Idle), stage).collecting(bounds),
            current: root.join("current"),
            left: Mutex::new(None),
        };
        Self {
            tmp,
            counted,
            shelf,
        }
    }
}

impl Collecting for Bench {
    fn fail_after(&self, switched: usize) {
        *self.counted.left.lock().unwrap() = Some(switched);
    }

    fn unstage(&self, digest: &Digest) {
        self.shelf.take(digest);
    }
}

impl Subject for Bench {
    fn packages(&self) -> &dyn Packages {
        &self.counted
    }

    fn offer(&self, name: &PackageName, version: Version) -> Digest {
        let file = format!("{}-{version}", name.as_str());
        // the content names the package too: no two packages share a hash
        let raw = bytes(self.tmp.path(), &file, &file);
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

#[test]
fn the_object_keeps_the_rules_of_a_transaction() {
    let report = transaction_conformance(&|bounds| Box::new(Bench::bounded(bounds)));
    assert_eq!(report.failures, Vec::<String>::new());
    assert!(report.checked > 35);
    // the object takes the files away itself: no removal that only says it went well
    assert_eq!(report.skipped.len(), 1);
}
