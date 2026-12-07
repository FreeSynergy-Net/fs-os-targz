//! Pattern: none (one function). Takes an installed `tar.gz` package away again.

use std::fs;
use std::io;
use std::path::Path;

use fs_kernel_catalogs::software::PackageName;

/// Pattern: Strategy - asks the system whether a program is running. Handed to the object from outside.
pub trait RunningCheck: Sync + Send {
    /// True while the named program runs.
    fn is_running(&self, name: &str) -> bool;
}

/// Why a package was not removed.
#[derive(Debug, PartialEq, Eq)]
pub enum RemoveError {
    /// Not a plain package name.
    BadName,
    /// Nothing of that name is installed.
    NotInstalled,
    /// The program is running; it is never taken away under its own feet.
    Running,
    /// The disk refused.
    Io(String),
}

/// Removes `current/<name>` and every version below `packages/<name>/`.
///
/// # Errors
/// `RemoveError`; nothing is removed when the program is running.
pub fn remove(root: &Path, name: &str, running: &dyn RunningCheck) -> Result<(), RemoveError> {
    if PackageName::new(name).is_none_or(|n| n.as_str() != name) {
        return Err(RemoveError::BadName);
    }
    let link = root.join("current").join(name);
    if fs::symlink_metadata(&link).is_err() {
        return Err(RemoveError::NotInstalled);
    }
    if running.is_running(name) {
        return Err(RemoveError::Running);
    }
    let io = |e: io::Error| RemoveError::Io(e.to_string());
    fs::remove_file(&link).map_err(io)?;
    match fs::remove_dir_all(root.join("packages").join(name)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(io(e)),
    }
}
