//! Pattern: Memento - the list of files of one package, and the list it replaced, kept for the way back
//! (`manifests/previous/`), so a version that is put back keeps the list it was installed with.

use std::path::Path;

use fs_interfaces::module::Refusal;

use crate::backend::refusal;
use crate::manifest::{Manifest, ManifestStore, StoreError};

pub(crate) struct Ledger<'a> {
    root: &'a Path,
    name: &'a str,
    now: ManifestStore,
    before: ManifestStore,
}

fn told(e: &StoreError) -> Refusal {
    refusal("failed", 500, &format!("list: {e:?}"))
}

impl<'a> Ledger<'a> {
    pub(crate) fn new(root: &'a Path, name: &'a str) -> Self {
        Self {
            root,
            name,
            now: ManifestStore::new(root),
            before: ManifestStore::previous(root),
        }
    }

    /// The list as it is; one that cannot be read counts as none (it is about to be replaced).
    pub(crate) fn current(&self) -> Option<Manifest> {
        self.now.load(self.name).ok().flatten()
    }

    /// Writes the list of the version just unpacked; the list of another version is kept aside.
    pub(crate) fn record(&self, version: &str, source: &str, signer: &str) -> Result<(), Refusal> {
        if let Some(old) = self.current().filter(|m| m.version != version) {
            self.before.save(&old).map_err(|e| told(&e))?;
        }
        crate::record_install(self.root, self.name, version, source, signer)
            .map_err(|e| refusal("failed", 500, &e))?;
        Ok(())
    }

    /// Undoes [`Ledger::record`] after a later step failed (best effort: the first error is the one told).
    pub(crate) fn put_back(&self, old: Option<&Manifest>) {
        let _ = match old {
            Some(m) => self.now.save(m),
            None => self.now.forget(self.name),
        };
    }

    /// The list that belongs to `version`, which is active again. Without a kept one the list is dropped, and `verify`
    /// makes one that says it was made afterwards.
    pub(crate) fn go_back(&self, version: &str) -> Result<(), Refusal> {
        if self.current().is_some_and(|m| m.version == version) {
            return Ok(());
        }
        let kept = self.before.load(self.name).ok().flatten();
        match kept.filter(|m| m.version == version) {
            Some(m) => {
                self.now.save(&m).map_err(|e| told(&e))?;
                self.before.forget(self.name).map_err(|e| told(&e))
            }
            None => self.now.forget(self.name).map_err(|e| told(&e)),
        }
    }

    /// No version is left.
    pub(crate) fn forget(&self) -> Result<(), Refusal> {
        self.now.forget(self.name).map_err(|e| told(&e))?;
        self.before.forget(self.name).map_err(|e| told(&e))
    }
}
