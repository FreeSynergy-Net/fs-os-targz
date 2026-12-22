#![allow(dead_code)]
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

use fs_kernel_catalogs::software::Version;
use fs_kernel_interfaces::module::{Actor, Applied, Caller, Connection, Context as Who, Refusal};
use fs_kernel_interfaces::object::{CheckedName as _, Command, CommandKey, KindName, OsBackend};
use fs_kernel_interfaces::owner::fake::sample;
use fs_kernel_signing::{Digest, Stage, Verified};
use fs_kernel_types::Utc;
use fs_lib_package_command::fake::Shelf;
use fs_os_targz::{RunningCheck, TarGz};

pub fn digest(bytes: &[u8]) -> Digest {
    Shelf::digest(bytes)
}

pub fn proof(bytes: &[u8]) -> Verified {
    Shelf::default().put(bytes).verified().clone()
}

pub fn targz(root: &Path) -> (TarGz, Arc<Shelf>) {
    let shelf = Arc::new(Shelf::default());
    let object = TarGz::new(root, Box::new(Idle), Arc::clone(&shelf) as Arc<dyn Stage>);
    (object, shelf)
}

/// Sends one command and takes the answer (the object answers at the first poll).
#[allow(clippy::result_large_err)] // the refusal of the contract
pub fn send(
    object: &TarGz,
    key: &str,
    record: Option<&str>,
    args: &[(&str, &str)],
) -> Result<Applied, Refusal> {
    send_over(None, object, key, record, args)
}

/// [`send`] over the living connection `from`.
#[allow(clippy::result_large_err)] // the refusal of the contract
pub fn send_over(
    from: Option<&Connection>,
    object: &TarGz,
    key: &str,
    record: Option<&str>,
    args: &[(&str, &str)],
) -> Result<Applied, Refusal> {
    let mut command = Command::new(
        KindName::parse("Package").expect("a kind name"),
        "Update",
        &CommandKey::parse(key).expect("a command key"),
    );
    if let Some(r) = record {
        command = command.on(r);
    }
    for (path, text) in args {
        command = command.arg(path, text);
    }
    let mut who = Who::from_connection(
        Caller::Connection {
            system_id: "1000".into(),
            system_name: None,
        },
        Actor::Person,
        sample(),
    );
    if let Some(connection) = from {
        who = who.over(connection);
    }
    let sent = command.stamped_by_connection(who, Utc::from_millis(0));
    match object
        .run(&sent)
        .as_mut()
        .poll(&mut Context::from_waker(Waker::noop()))
    {
        Poll::Ready(r) => r,
        Poll::Pending => unreachable!("the object answers at once"),
    }
}

/// Stages the bytes and sends `package.install`; the error is the detail of the refusal.
pub fn put(root: &Path, n: &str, v: Version, bytes: &[u8]) -> Result<(), String> {
    let (object, shelf) = targz(root);
    shelf.put(bytes);
    let (v, d) = (v.to_string(), digest(bytes));
    let args = [("version", v.as_str()), ("digest", d.as_str())];
    send(&object, "package.install", Some(n), &args)
        .map(|_| ())
        .map_err(|r| r.detail().to_owned())
}

/// Sends `package.restore`.
pub fn restore(root: &Path, n: &str, previous: Option<Version>) -> Result<(), String> {
    let previous = previous.map(|v| v.to_string());
    let args: Vec<(&str, &str)> = previous.iter().map(|v| ("version", v.as_str())).collect();
    send(&targz(root).0, "package.restore", Some(n), &args)
        .map(|_| ())
        .map_err(|r| r.detail().to_owned())
}

pub fn archive(dir: &Path, file: &str, content: &str) -> PathBuf {
    let path = dir.join(format!("{file}.tar.gz"));
    let enc = flate2::write::GzEncoder::new(
        fs::File::create(&path).unwrap(),
        flate2::Compression::fast(),
    );
    let mut b = tar::Builder::new(enc);
    let mut h = tar::Header::new_gnu();
    h.set_size(content.len() as u64);
    h.set_mode(0o755);
    h.set_cksum();
    b.append_data(&mut h, "bin/prog", content.as_bytes())
        .unwrap();
    b.into_inner().unwrap().finish().unwrap();
    path
}

pub fn bytes(dir: &Path, file: &str, content: &str) -> Vec<u8> {
    fs::read(archive(dir, file, content)).unwrap()
}

pub struct Idle;
impl RunningCheck for Idle {
    fn is_running(&self, _: &str) -> bool {
        false
    }
}
