//! Names the bake's rule, and compiles the graphics card's program.
//!
//! The rule is the SHA-256 of `src/*.comp` and `src/*.rs`, one after another by name: two builds of the same sources have
//! the same. By hand: `cat $(ls src/*.comp src/*.rs | LC_ALL=C sort) | sha256sum`.

use std::process::Command;

use sha2::{Digest, Sha256};

fn main() {
    println!("cargo::rerun-if-changed=src");
    let mut sources: Vec<_> = std::fs::read_dir("src")
        .expect("the crate has sources")
        .map(|entry| entry.expect("the folder can be read").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|kind| kind == "rs" || kind == "comp")
        })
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

    let out = std::env::var("OUT_DIR").expect("cargo names it");
    for (name, flags) in [("look", &[][..]), ("ballot", &["-DEYE_BALLOT"][..])] {
        let done = Command::new("glslc")
            .args(["--target-env=vulkan1.3", "-O", "-Werror"])
            .args(flags)
            .args(["src/look.comp", "-o", &format!("{out}/{name}.spv")])
            .status()
            .expect("glslc is in the dev shell (flake.nix)");
        assert!(done.success(), "src/look.comp does not compile ({name})");
    }
}
