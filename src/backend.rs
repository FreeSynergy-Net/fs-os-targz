//! Pattern: Command - the `tar.gz` object behind `OsBackend`: one object per command key it serves ([`Function`]).
//!
//! A command is text: record = package name, `version`, `digest` (SHA-256 of the checked file) and `source`. The bytes and
//! their proof are never in it; they come out of the `Stage` the object was built with. Who may send it was asked before.

use fs_interfaces::module::{Applied, Refusal};
use fs_interfaces::object::{Command, Host, Keyed, OsBackend, Reply, Stamped};
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::Digest;

use crate::ledger::Ledger;
use crate::{ManifestStore, RemoveError, TarGz, remove};

pub(crate) fn refusal(kind: &str, status: u16, detail: &str) -> Refusal {
    let mut r = Refusal::default();
    r.kind = kind.into();
    r.status = status;
    r.detail = detail.into();
    r
}

fn invalid(detail: &str) -> Refusal {
    refusal("invalid", 400, detail)
}

fn done(name: &str, text: &str) -> Applied {
    let mut done = Applied::default();
    done.record = name.into();
    done.text = text.into();
    done
}

fn record(command: &Command) -> Result<&str, Refusal> {
    command
        .what
        .record
        .as_deref()
        .ok_or_else(|| invalid("no-record"))
}

/// The record as a package name; nothing else ever becomes part of a path.
fn package(command: &Command) -> Result<PackageName, Refusal> {
    let name = record(command)?;
    PackageName::new(name)
        .filter(|n| n.as_str() == name)
        .ok_or_else(|| invalid("bad-name"))
}

/// The argument `path`; given twice it is refused, so no reader and writer ever disagree about which one counts.
fn arg<'a>(command: &'a Command, path: &str) -> Result<Option<&'a str>, Refusal> {
    let mut found = command.what.args.iter().filter(|a| a.path == path);
    let first = found.next().map(|a| a.text.as_str());
    if found.next().is_some() {
        return Err(invalid("argument-twice"));
    }
    Ok(first)
}

fn version(text: &str) -> Result<Version, Refusal> {
    Version::parse(text).ok_or_else(|| invalid("bad-version"))
}

/// Pattern: Command - ONE thing this object does; a new one is a new object in [`FUNCTIONS`].
trait Function: Sync {
    fn key(&self) -> &'static str;
    fn run(&self, on: &TarGz, command: &Command) -> Result<Applied, Refusal>;
}

/// `package.install` and `package.update`: the same work, the staged file becomes the active version.
struct Place {
    key: &'static str,
    text: &'static str,
}

impl Function for Place {
    fn key(&self) -> &'static str {
        self.key
    }

    fn run(&self, on: &TarGz, command: &Command) -> Result<Applied, Refusal> {
        let name = package(command)?;
        let version = version(arg(command, "version")?.ok_or_else(|| invalid("no-version"))?)?;
        let digest = arg(command, "digest")?.ok_or_else(|| invalid("no-digest"))?;
        let digest = Digest::parse(digest).map_err(|_| invalid("bad-digest"))?;
        let source = arg(command, "source")?.unwrap_or_default();
        let staged = on
            .stage()
            .staged(&digest)
            .ok_or_else(|| refusal("not-found", 404, "not-staged"))?;
        // the stage is not believed: what it hands out must carry the proof for the hash that was asked
        if staged.verified().digest() != &digest {
            return Err(refusal("refused", 403, "wrong-proof"));
        }
        on.install(&name, version, &staged, source)?;
        Ok(done(name.as_str(), self.text))
    }
}

/// `package.restore`: the way back of the same run.
struct Restore;

impl Function for Restore {
    fn key(&self) -> &'static str {
        "package.restore"
    }

    fn run(&self, on: &TarGz, command: &Command) -> Result<Applied, Refusal> {
        let name = package(command)?;
        // no `version` means "there was none before" and takes files away, so a misspelled argument is never read as that
        if command.what.args.iter().any(|a| a.path != "version") {
            return Err(invalid("unknown-argument"));
        }
        let previous = arg(command, "version")?.map(version).transpose()?;
        on.restore(&name, previous)?;
        Ok(done(name.as_str(), "restored"))
    }
}

struct Uninstall;

impl Function for Uninstall {
    fn key(&self) -> &'static str {
        "package.uninstall"
    }

    fn run(&self, on: &TarGz, command: &Command) -> Result<Applied, Refusal> {
        let name = record(command)?;
        remove(on.root(), name, on.running()).map_err(|e| match e {
            RemoveError::BadName => invalid("bad-name"),
            RemoveError::NotInstalled => refusal("not-found", 404, "not-installed"),
            RemoveError::Running => refusal("busy", 409, "running"),
            RemoveError::Io(text) => refusal("failed", 500, &text),
        })?;
        // The files are gone, so the lists of them go too; a list that stays is told, not swallowed.
        for store in [
            ManifestStore::new(on.root()),
            ManifestStore::previous(on.root()),
        ] {
            store
                .forget(name)
                .map_err(|e| refusal("failed", 500, &format!("list-not-forgotten: {e:?}")))?;
        }
        Ledger::new(on.root(), name).use_up()?;
        Ok(done(name, "uninstalled"))
    }
}

const FUNCTIONS: &[&dyn Function] = &[
    &Place {
        key: "package.install",
        text: "installed",
    },
    &Place {
        key: "package.update",
        text: "updated",
    },
    &Restore,
    &Uninstall,
];

fn function(key: &str) -> Option<&'static dyn Function> {
    FUNCTIONS.iter().copied().find(|f| f.key() == key)
}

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
        function(key).is_some()
    }

    fn run<'a>(&'a self, sent: &'a Stamped) -> Reply<'a, Applied> {
        Box::pin(async move {
            let command = sent.command();
            let key = &command.what.command;
            function(key)
                .ok_or_else(|| refusal("unsupported", 501, key))?
                .run(self, command)
        })
    }
}
