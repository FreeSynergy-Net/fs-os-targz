//! Pattern: none (one function). The one file operation of this format that exists only on Unix. Windows: not ported yet; the
//! function says so openly with `unsupported-on-windows{symlink}` and does NOT act.

use std::io;
use std::path::Path;

/// The open error of a function that is not ported to Windows: kind `Unsupported`, text `unsupported-on-windows{<feature>}`.
#[cfg(not(unix))]
fn unsupported(feature: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        format!("unsupported-on-windows{{{feature}}}"),
    )
}

/// Makes a symbolic link `link` that points to `target`.
///
/// # Errors
/// `io::Error` from the system; on Windows always `Unsupported` (port open).
pub(crate) fn symlink(target: &Path, link: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(target, link)
    }
    #[cfg(not(unix))]
    {
        let _ = (target, link);
        Err(unsupported("symlink"))
    }
}
