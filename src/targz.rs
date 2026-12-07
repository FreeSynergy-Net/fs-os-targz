//! Pattern: Strategy (the way of installing a `tar.gz`); see [`TarGz`].
//! Unpacks bytes that carry a proof below the user's directory.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::{Digest, Verified};
use sha2::Digest as _;

use crate::{CANCELLED, CancelToken, RunningCheck};

/// Largest unpacked size and entry count we accept from one archive (decompression-bomb limit).
const MAX_UNPACKED: u64 = 4 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;

/// Why an install or a restore failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallError(pub String);

/// The `tar.gz` object of the tree under `root`.
///
/// Layout: `root/packages/<name>/<version>/` holds the files, `root/current/<name>` is a symlink to the active
/// version. Switching is one atomic rename of a new symlink; old versions stay for the rollback. An archive is
/// unpacked into a fresh sibling directory and renamed into place, so a version that is installed is never
/// touched again. Only plain files and directories are accepted: symlink and hard-link entries are refused.
///
/// The caller holds the package lock: two writes for one package at the same time are not guarded here.
pub struct TarGz {
    root: PathBuf,
    running: Box<dyn RunningCheck>,
}

impl std::fmt::Debug for TarGz {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TarGz")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

/// The bytes of one archive while they are unpacked.
struct Unpack<'a> {
    bytes: &'a [u8],
    cancel: &'a CancelToken,
}

/// An entry path without `.` parts; `None` when it is empty (the archive root) or leaves its directory.
fn clean(path: &Path) -> Result<Option<PathBuf>, io::Error> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::Normal(n) => out.push(n),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "archive entry leaves its directory",
                ));
            }
        }
    }
    Ok((!out.as_os_str().is_empty()).then_some(out))
}

impl Unpack<'_> {
    fn stopped(&self) -> io::Result<()> {
        if self.cancel.is_cancelled() {
            Err(io::Error::new(io::ErrorKind::Interrupted, CANCELLED))
        } else {
            Ok(())
        }
    }

    fn open(&self) -> tar::Archive<GzDecoder<&[u8]>> {
        tar::Archive::new(GzDecoder::new(self.bytes))
    }

    /// The one directory every entry sits in, when there is exactly one and it is named after the package.
    fn common_top(&self, name: &str) -> io::Result<Option<std::ffi::OsString>> {
        let mut top: Option<std::ffi::OsString> = None;
        for entry in self.open().entries()? {
            let entry = entry?;
            let Some(path) = clean(&entry.path()?)? else {
                continue;
            };
            let mut comps = path.components();
            let Some(Component::Normal(first)) = comps.next() else {
                return Ok(None);
            };
            let nested = comps.next().is_some() || entry.header().entry_type().is_dir();
            if !nested || top.as_ref().is_some_and(|t| t != first) {
                return Ok(None);
            }
            top = Some(first.to_owned());
        }
        // Only a directory named after the package is a wrapper; `bin/` or `share/` alone are content.
        Ok(top.filter(|t| t.to_str().is_some_and(|t| t.starts_with(name))))
    }

    /// A folder of this version is already there. It is trusted only when it is exactly what the archive holds (the same files with the
    /// same checksums and nothing else): the archive is unpacked beside it and compared. The same: `tmp` goes away and the folder
    /// stays. Not the same (a changed, missing or added file): the new tree takes the place of the folder in two renames, so there
    /// is no moment without a complete tree under the name, and the changed one is removed after.
    fn unpack_and_compare(&self, name: &str, tmp: &Path, dest: &Path) -> io::Result<()> {
        self.unpack(name, tmp)?;
        self.stopped()?;
        let fresh = crate::own_files::collect(tmp)?;
        let same = crate::own_files::collect(dest).is_ok_and(|have| {
            have.len() == fresh.len()
                && have
                    .iter()
                    .zip(&fresh)
                    .all(|(a, b)| a.path == b.path && a.hash == b.hash)
        }) && crate::own_judge::stray(dest, &fresh).is_ok_and(|s| s.is_empty());
        if same {
            return fs::remove_dir_all(tmp);
        }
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

    fn unpack(&self, name: &str, dest: &Path) -> io::Result<()> {
        fs::create_dir_all(dest)?;
        let top = self.common_top(name)?;
        let (mut total, mut count) = (0u64, 0usize);
        for entry in self.open().entries()? {
            self.stopped()?;
            let mut entry = entry?;
            count += 1;
            // the size the reader really takes (a PAX record overrides the header field)
            total = total.saturating_add(entry.size());
            if count > MAX_ENTRIES || total > MAX_UNPACKED {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "archive is larger than allowed",
                ));
            }
            let kind = entry.header().entry_type();
            let Some(path) = clean(&entry.path()?)? else {
                continue;
            };
            let rel = match &top {
                Some(t) => match path.strip_prefix(t) {
                    Ok(r) if r.as_os_str().is_empty() => continue,
                    Ok(r) => r.to_owned(),
                    Err(e) => return Err(io::Error::other(e)),
                },
                None => path,
            };
            if !(kind.is_file() || kind.is_dir()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "archive has a link or special entry",
                ));
            }
            if let Some(parent) = dest.join(&rel).parent() {
                fs::create_dir_all(parent)?;
            }
            entry.unpack(dest.join(&rel))?;
        }
        Ok(())
    }
}

fn err(e: &io::Error) -> InstallError {
    InstallError(e.to_string())
}

fn safe_name(name: &str) -> Result<(), InstallError> {
    if PackageName::new(name).is_some_and(|n| n.as_str() == name) {
        Ok(())
    } else {
        Err(InstallError(format!("unsafe package name `{name}`")))
    }
}

/// The bytes that will be unpacked are the bytes the proof is about.
fn proven(proof: &Verified, bytes: &[u8]) -> Result<(), InstallError> {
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
        Err(InstallError(
            "the bytes are not the ones that were verified".to_owned(),
        ))
    }
}

impl TarGz {
    /// The object for the tree under `root`; `running` says whether a program may be taken away.
    #[must_use]
    pub fn new(root: &Path, running: Box<dyn RunningCheck>) -> Self {
        // Absolute, so the `current` links do not depend on the working directory.
        let root = std::path::absolute(root).unwrap_or_else(|_| root.to_owned());
        Self { root, running }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn running(&self) -> &dyn RunningCheck {
        self.running.as_ref()
    }

    fn dir(&self, name: &str, v: Version) -> PathBuf {
        self.root.join("packages").join(name).join(v.to_string())
    }

    fn point_current(&self, name: &str, target: &Path) -> io::Result<()> {
        let cur = self.root.join("current");
        fs::create_dir_all(&cur)?;
        let tmp = cur.join(format!(".{name}.new.{}", std::process::id()));
        let _ = fs::remove_file(&tmp);
        crate::platform::symlink(target, &tmp)?;
        fs::rename(&tmp, cur.join(name))
    }

    /// Installs `name` `version` from `bytes`, which must be exactly the bytes `proof` was made for: they are measured here and
    /// unpacked from this buffer, no file is read again. `proof` says nothing about name and version; the caller takes both
    /// from the same vouched description as the hash.
    ///
    /// The person's "Cancel" is looked at between the entries and before the unpacked folder takes its name: a stop leaves no
    /// folder of this version behind and the `current` link where it was. After the switch of the link there is nothing to stop.
    ///
    /// # Errors
    /// [`InstallError`]; a failed install leaves the active version as it was.
    pub fn install(
        &self,
        name: &PackageName,
        version: Version,
        proof: &Verified,
        bytes: &[u8],
        cancel: &CancelToken,
    ) -> Result<(), InstallError> {
        proven(proof, bytes)?;
        let name = name.as_str();
        let archive = Unpack { bytes, cancel };
        let dest = self.dir(name, version);
        // Unpack beside the target and rename: a half-unpacked version never exists under its name.
        let tmp = dest.with_extension(format!("tmp{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let done = if dest.is_dir() {
            archive.unpack_and_compare(name, &tmp, &dest)
        } else {
            archive
                .unpack(name, &tmp)
                .and_then(|()| archive.stopped())
                .and_then(|()| fs::rename(&tmp, &dest))
        };
        if let Err(e) = done {
            let _ = fs::remove_dir_all(&tmp);
            return Err(err(&e));
        }
        self.point_current(name, &dest).map_err(|e| err(&e))
    }

    /// Puts back `previous` (or takes the `current` link away when `None`).
    ///
    /// # Errors
    /// [`InstallError`] when the name is unsafe, the old version is gone or the link cannot be set.
    pub fn restore(&self, name: &str, previous: Option<Version>) -> Result<(), InstallError> {
        safe_name(name)?;
        match previous {
            Some(v) => {
                let dir = self.dir(name, v);
                if !dir.is_dir() {
                    return Err(InstallError(format!(
                        "previous version of `{name}` is gone"
                    )));
                }
                self.point_current(name, &dir).map_err(|e| err(&e))
            }
            None => match fs::remove_file(self.root.join("current").join(name)) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(err(&e)),
            },
        }
    }
}
