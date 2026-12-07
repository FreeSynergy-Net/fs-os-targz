//! The OS object of the format `tar.gz`. Pattern: Strategy ([`TarGz`] behind `OsBackend`, key `tar-gz`).
//!
//! One responsibility: the format. Unpack the staged, verified bytes below the user's own tree, keep the list of the files put
//! there, judge that list, take the way back, remove the package again. No catalog, no signature decision, no commands on the
//! PATH, no menu entries. What a package command means (door, proof, way back) is `fs-lib-package-command`.
#![deny(missing_docs)]
#![allow(clippy::result_large_err)] // the refusal of the contract, returned as it is

mod backend;
mod ledger;
mod manifest;
mod own_files;
mod own_judge;
mod owner;
mod packages;
mod platform;
mod remove;
mod targz;
mod unpack;

pub use manifest::{Basis, FileRecord, Manifest, ManifestStore, StoreError};
pub use own_files::{Report, Verdict, adopt_missing, collect, record_install, verify};
pub use owner::{Owner, owner};
pub use remove::{RemoveError, RunningCheck, remove};
pub use targz::TarGz;
pub use unpack::CANCELLED;
