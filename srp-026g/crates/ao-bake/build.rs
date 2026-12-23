//! Names the bake's rule: the SHA-256 of `src/*.rs`, one after another by name. Two builds of the same
//! sources have the same; what one keeps for a later run is read by no other (`reuse.rs`). By hand:
//! `cat $(ls src/*.rs | LC_ALL=C sort) | sha256sum`.

use sha2::{Digest, Sha256};

fn main() {
    println!("cargo::rerun-if-changed=src");
    let mut sources: Vec<_> = std::fs::read_dir("src")
        .expect("the crate has sources")
        .map(|entry| entry.expect("the folder can be read").path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "rs"))
        .collect();
    sources.sort();
    let mut hasher = Sha256::new();
    for source in sources {
        hasher.update(std::fs::read(source).expect("a source can be read"));
    }
    let rule: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    println!("cargo::rustc-env=AO_BAKE_RULE={rule}");
}
