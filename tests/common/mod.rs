#![allow(dead_code)]
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};

use fs_interfaces::module::{Actor, Applied, Caller, Context as Who, Refusal};
use fs_interfaces::object::{Command, Keyed, OsBackend};
use fs_interfaces::owner::fake::sample;
use fs_kernel_catalogs::software::Version;
use fs_kernel_signing::{Digest, Stage, Staged, Verified, Verifier, VerifyError, VerifyRequest};
use fs_os_targz::{RunningCheck, TarGz};
use fs_types::Utc;
use sha2::Digest as _;

/// Test equipment: makes a proof for the hash of the bytes it is given.
struct Fake;
impl Keyed for Fake {
    fn key(&self) -> &'static str {
        "test"
    }
}
impl Verifier for Fake {
    fn verify(&self, request: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        Verified::by(self, request.digest.clone(), "K".into()).ok_or(VerifyError::Missing)
    }
}

pub fn digest(bytes: &[u8]) -> Digest {
    let mut hex = String::new();
    for b in sha2::Sha256::digest(bytes) {
        write!(hex, "{b:02x}").unwrap();
    }
    Digest::parse(&hex).unwrap()
}

pub fn proof(bytes: &[u8]) -> Verified {
    Fake.verify(&VerifyRequest::new(Path::new("x"), &digest(bytes)))
        .unwrap()
}

/// A stage of the test: what is put in is handed out under the given hash.
#[derive(Default)]
pub struct Shelf(Mutex<BTreeMap<Digest, Arc<Staged>>>);

impl Shelf {
    pub fn put(&self, bytes: &[u8]) -> Arc<Staged> {
        self.put_as(digest(bytes), Staged::new(proof(bytes), bytes.to_vec()))
    }

    pub fn put_as(&self, key: Digest, staged: Staged) -> Arc<Staged> {
        let staged = Arc::new(staged);
        self.0.lock().unwrap().insert(key, Arc::clone(&staged));
        staged
    }
}

impl Stage for Shelf {
    fn staged(&self, digest: &Digest) -> Option<Arc<Staged>> {
        self.0.lock().unwrap().get(digest).cloned()
    }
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
    let mut command = Command::new("Package", "Update", key);
    if let Some(r) = record {
        command = command.on(r);
    }
    for (path, text) in args {
        command = command.arg(path, text);
    }
    let who = Who::from_connection(
        Caller::Connection {
            system_id: "1000".into(),
            system_name: None,
        },
        Actor::Person,
        sample(),
    );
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
        .map_err(|r| r.detail)
}

/// Sends `package.restore`.
pub fn restore(root: &Path, n: &str, previous: Option<Version>) -> Result<(), String> {
    let previous = previous.map(|v| v.to_string());
    let args: Vec<(&str, &str)> = previous.iter().map(|v| ("version", v.as_str())).collect();
    send(&targz(root).0, "package.restore", Some(n), &args)
        .map(|_| ())
        .map_err(|r| r.detail)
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
