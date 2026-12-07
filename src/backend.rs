//! Pattern: Strategy - the `tar.gz` object behind `OsBackend`.
//!
//! It serves only `package.uninstall`. Install and update are NOT served: a command carries text only, so neither the verified
//! bytes nor the proof (`Verified`) can travel in it; [`TarGz::install`] takes them as values. An install asked as a command is
//! refused, never done without proof.

use fs_interfaces::module::{Applied, Refusal};
use fs_interfaces::object::{Host, Keyed, OsBackend, Reply, Stamped};

use crate::{ManifestStore, RemoveError, TarGz, remove};

const UNINSTALL: &str = "package.uninstall";

fn refusal(kind: &str, status: u16, detail: &str) -> Refusal {
    let mut r = Refusal::default();
    r.kind = kind.into();
    r.status = status;
    r.detail = detail.into();
    r
}

impl Keyed for TarGz {
    fn key(&self) -> &'static str {
        "tar-gz"
    }
}

impl TarGz {
    #[allow(clippy::result_large_err)] // the refusal of the contract, returned as it is
    fn uninstall(&self, name: &str) -> Result<Applied, Refusal> {
        remove(self.root(), name, self.running()).map_err(|e| match e {
            RemoveError::BadName => refusal("invalid", 400, "bad-name"),
            RemoveError::NotInstalled => refusal("not-found", 404, "not-installed"),
            RemoveError::Running => refusal("busy", 409, "running"),
            RemoveError::Io(text) => refusal("failed", 500, &text),
        })?;
        // The files are gone, so the list of them goes too; a list that stays is told, not swallowed.
        ManifestStore::new(self.root())
            .forget(name)
            .map_err(|e| refusal("failed", 500, &format!("list-not-forgotten: {e:?}")))?;
        let mut done = Applied::default();
        done.record = name.into();
        done.text = "uninstalled".into();
        Ok(done)
    }
}

impl OsBackend for TarGz {
    fn fits(&self, host: &Host) -> bool {
        cfg!(unix) && host.triplet.contains("-linux")
    }

    fn serves(&self, key: &str) -> bool {
        key == UNINSTALL
    }

    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        let what = &sent.command().what;
        let done = if !self.serves(&what.command) {
            Err(refusal("unsupported", 501, &what.command))
        } else if let Some(name) = &what.record {
            self.uninstall(name)
        } else {
            Err(refusal("invalid", 400, "no-record"))
        };
        Box::pin(std::future::ready(done))
    }
}
