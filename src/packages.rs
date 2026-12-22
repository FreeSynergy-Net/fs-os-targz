//! Pattern: Template Method - the steps of the format `tar.gz` for a package command (`Packages` of
//! `fs-lib-package-command`, which holds the rules around them).

use std::path::PathBuf;

use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_interfaces::module::Refusal;
use fs_kernel_signing::Stage;
use fs_lib_package_command::{Order, Packages, State, Transactions, failed, refusal};

use crate::ledger::Ledger;
use crate::targz::told;
use crate::{RemoveError, TarGz, remove};

impl TarGz {
    /// The folder of `version`, which a way back needs.
    fn kept(&self, name: &str, version: Version) -> Result<PathBuf, Refusal> {
        let dir = self.dir(name, version);
        if dir.is_dir() {
            Ok(dir)
        } else {
            Err(refusal("not-found", 404, "previous-version-gone"))
        }
    }
}

impl Packages for TarGz {
    fn stage(&self) -> &dyn Stage {
        self.stage.as_ref()
    }

    fn state(&self, name: &PackageName) -> Result<State, Refusal> {
        self.active(name.as_str())
    }

    fn place(&self, order: &Order<'_>) -> Result<(), Refusal> {
        let staged = order.staged();
        self.unpack_and_switch(
            order.name(),
            order.version(),
            staged.verified().fingerprint().as_str(),
            staged.bytes(),
            order.source(),
            &|| staged.withdrawn(),
        )
    }

    fn transactions(&self) -> Option<&Transactions> {
        self.transactions.as_ref()
    }

    fn go_back(&self, name: &PackageName, to: &State) -> Result<(), Refusal> {
        let name = name.as_str();
        let ledger = Ledger::new(&self.root, name);
        match to {
            State::Absent => {
                self.take_away(name)?;
                ledger.forget_lists()
            }
            State::Present(Some(version)) => {
                let dir = self.kept(name, *version)?;
                self.point_current(name, &dir).map_err(|e| told(&e))?;
                ledger.go_back(&version.to_string())
            }
            State::Present(None) => Err(refusal("refused", 409, "not-restored")),
        }
    }

    /// The version is active already: only its list is put in order.
    fn settle(&self, name: &PackageName, version: Version) -> Result<(), Refusal> {
        self.kept(name.as_str(), version)?;
        Ledger::new(&self.root, name.as_str()).go_back(&version.to_string())
    }

    fn remove(&self, name: &PackageName) -> Result<(), Refusal> {
        let name = name.as_str();
        remove(&self.root, name, self.running.as_ref()).map_err(|e| match e {
            RemoveError::BadName => refusal("invalid", 400, "bad-name"),
            RemoveError::NotInstalled => refusal("not-found", 404, "not-installed"),
            RemoveError::Running => refusal("busy", 409, "running"),
            RemoveError::Io(text) => failed(&text),
        })?;
        // The files are gone, so the lists of them go too; a list that stays is told, not swallowed.
        Ledger::new(&self.root, name).forget_lists()
    }

    fn replaced(&self, name: &PackageName) -> Option<State> {
        let fact = Ledger::new(&self.root, name.as_str()).replaced()?;
        Some(fact.map_or(State::Absent, |v| State::Present(Some(v))))
    }

    /// A version that cannot be named is no fact: there is no way back to it.
    fn keep(&self, name: &PackageName, fact: Option<State>) -> Result<(), Refusal> {
        let fact = match fact {
            Some(State::Absent) => Some(None),
            Some(State::Present(version)) => version.map(Some),
            None => None,
        };
        Ledger::new(&self.root, name.as_str()).keep(fact)
    }
}
