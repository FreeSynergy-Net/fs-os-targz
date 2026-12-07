//! Pattern: Adapter - the `tar.gz` object behind `OsBackend`.
//!
//! The commands are those of `fs-lib-package-command`. Who may send one was asked before.

use fs_interfaces::module::Applied;
use fs_interfaces::object::{Host, Keyed, OsBackend, Reply, Stamped};

use crate::TarGz;

impl Keyed for TarGz {
    fn key(&self) -> &'static str {
        "tar-gz"
    }
}

impl OsBackend for TarGz {
    fn fits(&self, host: &Host) -> bool {
        cfg!(unix) && host.triplet.contains("-linux")
    }

    fn serves(&self, key: &str) -> bool {
        fs_lib_package_command::serves(key)
    }

    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move { fs_lib_package_command::run(self, sent) })
    }
}
