//! Pattern: Strategy (the way of installing a `tar.gz`); see [`TarGz`].
//! Puts bytes that carry a proof below the user's directory, and takes the way back.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fs_interfaces::module::Refusal;
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::{Digest, Stage, Staged, Verified};
use sha2::Digest as _;

use crate::RunningCheck;
use crate::backend::refusal;
use crate::ledger::{Ledger, Replaced};
use crate::unpack::{CANCELLED, Unpack};

/// The `tar.gz` object of the tree under `root`.
///
/// Layout: `root/packages/<name>/<version>/` holds the files, `root/current/<name>` is a symlink to the active
/// version. Switching is one atomic rename of a new symlink; old versions stay for the way back. An archive is
/// unpacked into a fresh sibling directory and renamed into place, so a version that is installed is never
/// touched again. Only plain files and directories are accepted: symlink and hard-link entries are refused.
///
/// The caller holds the package lock: two writes for one package at the same time are not guarded here.
pub struct TarGz {
    root: PathBuf,
    running: Box<dyn RunningCheck>,
    stage: Arc<dyn Stage>,
}

impl std::fmt::Debug for TarGz {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TarGz")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

/// A cancel is told apart from a failure.
fn told(e: &io::Error) -> Refusal {
    if e.kind() == io::ErrorKind::Interrupted {
        refusal("cancelled", 409, CANCELLED)
    } else {
        refusal("failed", 500, &e.to_string())
    }
}

/// The bytes that will be unpacked are the bytes the proof is about.
fn proven(proof: &Verified, bytes: &[u8]) -> Result<(), Refusal> {
    use std::fmt::Write;
    let hex = sha2::Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        });
    if Digest::parse(&hex).is_ok_and(|d| &d == proof.digest()) {
        Ok(())
    } else {
        Err(refusal(
            "refused",
            403,
            "the bytes are not the ones that were verified",
        ))
    }
}

/// A folder of this version is already there. It is trusted only when it is exactly what the archive holds (the same files with
/// the same checksums and permission bits, and nothing else). The same: `tmp` goes away and the folder stays. Not the same: the
/// new tree takes the place of the folder in two renames, and the changed one is removed after.
fn replace_if_changed(archive: &Unpack<'_>, tmp: &Path, dest: &Path) -> io::Result<()> {
    let fresh = crate::own_files::collect(tmp)?;
    let same = crate::own_files::collect(dest).is_ok_and(|have| have == fresh)
        && crate::own_judge::stray(dest, &fresh).is_ok_and(|s| s.is_empty());
    if same {
        return fs::remove_dir_all(tmp);
    }
    archive.stopped()?;
    let old = dest.with_extension(format!("old{}", std::process::id()));
    let _ = fs::remove_dir_all(&old);
    fs::rename(dest, &old)?;
    if let Err(e) = fs::rename(tmp, dest) {
        // put the old folder back: the version is never left without a tree
        let _ = fs::rename(&old, dest);
        return Err(e);
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

impl TarGz {
    /// The object for the tree under `root`; `running` says whether a program may be taken away, `stage` is where the
    /// checked bytes of a package wait.
    #[must_use]
    pub fn new(root: &Path, running: Box<dyn RunningCheck>, stage: Arc<dyn Stage>) -> Self {
        // Absolute, so the `current` links do not depend on the working directory.
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
        Self {
            root,
            running,
            stage,
        }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn running(&self) -> &dyn RunningCheck {
        self.running.as_ref()
    }

    pub(crate) fn stage(&self) -> &dyn Stage {
        self.stage.as_ref()
    }

    fn dir(&self, name: &str, v: Version) -> PathBuf {
        self.root.join("packages").join(name).join(v.to_string())
    }

    fn link(&self, name: &str) -> PathBuf {
        self.root.join("current").join(name)
    }

    /// What a switch of the link would replace now; `None`: that cannot be said (the link points elsewhere or cannot be read).
    fn replaces(&self, name: &str) -> Option<Replaced> {
        match fs::read_link(self.link(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Some(None),
            Err(_) => None,
            Ok(t) => {
                let version = t.file_name()?.to_str().and_then(Version::parse)?;
                (t == self.dir(name, version)).then_some(Some(version))
            }
        }
    }

    fn point_current(&self, name: &str, target: &Path) -> io::Result<()> {
        let cur = self.root.join("current");
        fs::create_dir_all(&cur)?;
        let tmp = cur.join(format!(".{name}.new.{}", std::process::id()));
        let _ = fs::remove_file(&tmp);
        crate::platform::symlink(target, &tmp)?;
        fs::rename(&tmp, self.link(name))
    }

    /// Installs the staged file as `name` `version`. A withdrawal is the cancel.
    pub(crate) fn install(
        &self,
        name: &PackageName,
        version: Version,
        staged: &Staged,
        source: &str,
    ) -> Result<(), Refusal> {
        self.place(
            name,
            version,
            (staged.verified(), staged.bytes()),
            source,
            &|| staged.withdrawn(),
        )
    }

    /// The bytes are measured here and unpacked from this buffer, no file is read again. `stop` is asked between the entries,
    /// before the unpacked folder takes its name and before the `current` link moves: a stop leaves the active version, its
    /// list and the folders as they were.
    fn place(
        &self,
        name: &PackageName,
        version: Version,
        (proof, bytes): (&Verified, &[u8]),
        source: &str,
        stop: &dyn Fn() -> bool,
    ) -> Result<(), Refusal> {
        let archive = Unpack { bytes, stop };
        archive.stopped().map_err(|e| told(&e))?;
        proven(proof, bytes)?;
        let name = name.as_str();
        let dest = self.dir(name, version);
        let new = !dest.is_dir();
        // Unpack beside the target and rename: a half-unpacked version never exists under its name.
        let tmp = dest.with_extension(format!("tmp{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let unpacked = archive
            .unpack_into(name, &tmp)
            .and_then(|()| archive.stopped())
            .and_then(|()| {
                if new {
                    fs::rename(&tmp, &dest)
                } else {
                    replace_if_changed(&archive, &tmp, &dest)
                }
            });
        if let Err(e) = unpacked {
            let _ = fs::remove_dir_all(&tmp);
            return Err(told(&e));
        }
        let ledger = Ledger::new(&self.root, name);
        let before = ledger.snapshot();
        let replaces = self.replaces(name);
        let switched = ledger
            .record(&version.to_string(), source, proof.fingerprint(), replaces)
            .and_then(|()| {
                archive
                    .stopped()
                    .and_then(|()| self.point_current(name, &dest))
                    .map_err(|e| told(&e))
            });
        if switched.is_err() {
            ledger.put_back(&before);
            if new {
                let _ = fs::remove_dir_all(&dest);
            }
        }
        switched
    }

    /// Puts back `previous`; `None`: there was no version before, the one just installed is taken away.
    ///
    /// The sender is not believed: `previous` must be what the last switch replaced (the version that is active already is
    /// fine too, nothing moves then). A way back uses that fact up.
    pub(crate) fn restore(
        &self,
        name: &PackageName,
        previous: Option<Version>,
    ) -> Result<(), Refusal> {
        let name = name.as_str();
        let ledger = Ledger::new(&self.root, name);
        let active = previous.is_some() && self.replaces(name) == Some(previous);
        if !active && ledger.replaced() != Some(previous) {
            return Err(refusal("refused", 403, "not-what-was-replaced"));
        }
        if let Some(v) = previous {
            let dir = self.dir(name, v);
            if !dir.is_dir() {
                return Err(refusal("not-found", 404, "previous-version-gone"));
            }
            if !active {
                self.point_current(name, &dir).map_err(|e| told(&e))?;
                ledger.use_up()?;
            }
            return ledger.go_back(&v.to_string());
        }
        self.take_away(name)?;
        ledger.forget()
    }

    /// Removes the `current` link and the version folder it points at; other versions stay.
    fn take_away(&self, name: &str) -> Result<(), Refusal> {
        let link = self.link(name);
        let target = match fs::read_link(&link) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(told(&e)),
        };
        if self.running.is_running(name) {
            return Err(refusal("busy", 409, "running"));
        }
        fs::remove_file(&link).map_err(|e| told(&e))?;
        // only a folder of this package is ever removed, wherever the link pointed
        let home = self.root.join("packages").join(name);
        if let Some(version) = target.file_name().filter(|v| target == home.join(v)) {
            fs::remove_dir_all(home.join(version)).map_err(|e| told(&e))?;
            let _ = fs::remove_dir(&home); // goes only when empty
        }
        Ok(())
    }
}

#[cfg(all(test, unix))]
#[path = "targz_cancel_tests.rs"]
mod cancel_tests;
