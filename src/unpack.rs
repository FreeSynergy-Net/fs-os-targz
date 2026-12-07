//! Pattern: none (one value with its passes). The bytes of one archive while they are unpacked: limits, entry paths, entry
//! kinds, and the look whether the offer was taken back.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use flate2::read::GzDecoder;

/// The detail of the refusal when the staged bytes were withdrawn (the person cancelled).
pub const CANCELLED: &str = "cancelled by the person";

/// Largest unpacked size and entry count we accept from one archive (decompression-bomb limit).
const MAX_UNPACKED: u64 = 4 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 100_000;

/// The bytes of one archive; `stop` is asked between the entries.
pub(crate) struct Unpack<'a> {
    pub(crate) bytes: &'a [u8],
    pub(crate) stop: &'a dyn Fn() -> bool,
}

/// What one pass over the archive has seen so far.
#[derive(Default)]
struct Seen {
    entries: usize,
    bytes: u64,
}

impl Seen {
    /// `size` is the size the reader really takes (a PAX record overrides the header field).
    fn take(&mut self, size: u64) -> io::Result<()> {
        self.entries += 1;
        self.bytes = self.bytes.saturating_add(size);
        if self.entries > MAX_ENTRIES || self.bytes > MAX_UNPACKED {
            return Err(bad("archive is larger than allowed"));
        }
        Ok(())
    }
}

fn bad(text: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, text)
}

/// An entry path without `.` parts; `None` when it is empty (the archive root) or leaves its directory.
fn clean(path: &Path) -> io::Result<Option<PathBuf>> {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::Normal(n) => out.push(n),
            _ => return Err(bad("archive entry leaves its directory")),
        }
    }
    Ok((!out.as_os_str().is_empty()).then_some(out))
}

impl Unpack<'_> {
    /// `Err(Interrupted)` once the offer was taken back.
    pub(crate) fn stopped(&self) -> io::Result<()> {
        if (self.stop)() {
            Err(io::Error::new(io::ErrorKind::Interrupted, CANCELLED))
        } else {
            Ok(())
        }
    }

    fn open(&self) -> tar::Archive<GzDecoder<&[u8]>> {
        tar::Archive::new(GzDecoder::new(self.bytes))
    }

    /// The one directory every entry sits in, when there is exactly one and it is named after the package.
    fn common_top(&self, name: &str) -> io::Result<Option<OsString>> {
        let mut top: Option<OsString> = None;
        let mut seen = Seen::default();
        for entry in self.open().entries()? {
            self.stopped()?;
            let entry = entry?;
            seen.take(entry.size())?;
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

    /// Unpacks into `dest`. The permission bits are ours: a folder gets the default of the system, a file `755` when the
    /// archive says it can be run and `644` otherwise. So an archive can never make a tree that cannot be taken away.
    pub(crate) fn unpack_into(&self, name: &str, dest: &Path) -> io::Result<()> {
        fs::create_dir_all(dest)?;
        let top = self.common_top(name)?;
        let mut seen = Seen::default();
        for entry in self.open().entries()? {
            self.stopped()?;
            let mut entry = entry?;
            seen.take(entry.size())?;
            let kind = entry.header().entry_type();
            // the old tar form of a folder is a "file" whose name ends in `/`
            let folder = kind.is_dir() || entry.path_bytes().ends_with(b"/");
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
                return Err(bad("archive has a link or special entry"));
            }
            let target = dest.join(&rel);
            if folder {
                fs::create_dir_all(&target)?;
                continue;
            }
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            let runnable = entry.header().mode()? & 0o111 != 0;
            entry.unpack(&target)?;
            crate::platform::file_mode(&target, runnable)?;
        }
        Ok(())
    }
}
