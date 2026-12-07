#![allow(dead_code)]
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use fs_interfaces::object::Keyed;
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::{Digest, Verified, Verifier, VerifyError, VerifyRequest};
use fs_os_targz::{CancelToken, InstallError, RunningCheck, TarGz};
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

pub fn proof(bytes: &[u8]) -> Verified {
    let mut hex = String::new();
    for b in sha2::Sha256::digest(bytes) {
        write!(hex, "{b:02x}").unwrap();
    }
    let digest = Digest::parse(&hex).unwrap();
    Fake.verify(&VerifyRequest::new(Path::new("x"), &digest))
        .unwrap()
}

pub fn name(n: &str) -> PackageName {
    PackageName::new(n).unwrap()
}

pub fn targz(root: &Path) -> TarGz {
    TarGz::new(root, Box::new(Idle))
}

pub fn put(root: &Path, n: &str, v: Version, bytes: &[u8]) -> Result<(), InstallError> {
    targz(root).install(&name(n), v, &proof(bytes), bytes, &CancelToken::new())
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
