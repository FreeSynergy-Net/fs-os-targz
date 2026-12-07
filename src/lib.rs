//! The OS object of the format `tar.gz`. Pattern: Strategy ([`TarGz`] behind `OsBackend`, key `tar-gz`).
//!
//! One responsibility: the format. Unpack verified bytes below the user's own tree, keep the list of the files put there,
//! judge that list, remove the package again. No catalog, no signature decision, no commands on the PATH, no menu entries.
#![deny(missing_docs)]

mod backend;
mod control;
mod manifest;
mod own_files;
mod own_judge;
mod owner;
mod platform;
mod remove;
mod targz;

pub use control::{CANCELLED, CancelToken};
pub use manifest::{Basis, FileRecord, Manifest, ManifestStore, StoreError};
pub use own_files::{Report, Verdict, adopt_missing, collect, record_install, verify};
pub use owner::{Owner, owner};
pub use remove::{RemoveError, RunningCheck, remove};
pub use targz::{InstallError, TarGz};
