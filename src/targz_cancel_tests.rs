//! Pattern: none (one test). A withdrawal at EVERY look leaves the system as it was (inside the crate: the looks can be counted only here).

use std::cell::Cell;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use fs_interfaces::object::Keyed;
use fs_kernel_catalogs::software::{PackageName, Version};
use fs_kernel_signing::{Digest, Stage, Staged, Verified, Verifier, VerifyError, VerifyRequest};
use sha2::Digest as _;

use super::TarGz;
use crate::{CANCELLED, ManifestStore, RunningCheck};

struct Fake;
impl Keyed for Fake {
    fn key(&self) -> &'static str {
        "test"
    }
}
impl Verifier for Fake {
    fn verify(&self, r: &VerifyRequest<'_>) -> Result<Verified, VerifyError> {
        Verified::by(self, r.digest.clone(), "K".into()).ok_or(VerifyError::Missing)
    }
}
struct Empty;
impl Stage for Empty {
    fn staged(&self, _: &Digest) -> Option<Arc<Staged>> {
        None
    }
}
struct Idle;
impl RunningCheck for Idle {
    fn is_running(&self, _: &str) -> bool {
        false
    }
}

fn bytes(files: &[&str]) -> (Verified, Vec<u8>) {
    let mut raw = Vec::new();
    let enc = flate2::write::GzEncoder::new(&mut raw, flate2::Compression::fast());
    let mut b = tar::Builder::new(enc);
    for file in files {
        let mut h = tar::Header::new_gnu();
        h.set_size(file.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        b.append_data(&mut h, file, file.as_bytes()).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap();
    let mut hex = String::new();
    for x in sha2::Sha256::digest(&raw) {
        write!(hex, "{x:02x}").unwrap();
    }
    let digest = Digest::parse(&hex).unwrap();
    let proof = Fake
        .verify(&VerifyRequest::new(Path::new("x"), &digest))
        .unwrap();
    (proof, raw)
}

#[test]
fn a_withdrawal_at_any_look_leaves_the_system_as_it_was() {
    let tmp = tempfile::tempdir().unwrap();
    let object = TarGz::new(tmp.path(), Box::new(Idle), Arc::new(Empty));
    let name = PackageName::new("tasks").unwrap();
    let (proof, raw) = bytes(&["a"]);
    object
        .place(&name, Version::new(1, 0, 0), (&proof, &raw), "s", &|| false)
        .unwrap();
    let list = ManifestStore::new(tmp.path()).load("tasks").unwrap();
    let fact = || fs::read_to_string(tmp.path().join("replaced/tasks")).unwrap();
    assert_eq!(fact(), "nothing");
    let (proof, raw) = bytes(&["a", "b", "c"]);
    let mut stops = 0;
    loop {
        let looks = Cell::new(0);
        let stop = || {
            looks.set(looks.get() + 1);
            looks.get() > stops
        };
        let done = object.place(&name, Version::new(2, 0, 0), (&proof, &raw), "s", &stop);
        let Err(refused) = done else { break };
        assert_eq!(refused.detail, CANCELLED, "look {stops}");
        let link = fs::read_link(tmp.path().join("current/tasks")).unwrap();
        assert!(link.ends_with("1.0.0"), "look {stops}");
        let versions = fs::read_dir(tmp.path().join("packages/tasks")).unwrap();
        assert_eq!(versions.count(), 1, "look {stops}");
        let now = ManifestStore::new(tmp.path()).load("tasks").unwrap();
        assert_eq!(now, list, "look {stops}");
        assert_eq!(fact(), "nothing", "look {stops}");
        stops += 1;
    }
    // start, the first pass (ends at the first entry), three entries, before the rename, before the switch
    assert_eq!(stops, 7);
}
