//! [incremental grids] Bakes the source digests of this crate's builds into `mapdata::source` (`OUT_DIR/source_digests.rs`):
//! the digests of the tokens the grid's and the sight tree's builds reach (`mapdata-srchash`), so a comment, a doc or a test
//! edit renames no built file, and a binary names its files by the source it was built from, not by the tree it runs in.

use std::path::PathBuf;

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR"));
    let workspace = manifest.join("../..");
    let encoded = std::env::var("CARGO_ENCODED_RUSTFLAGS").ok();
    let plain = std::env::var("RUSTFLAGS").ok();
    let cfgs = mapdata_srchash::rustflags_cfgs(encoded.as_deref(), plain.as_deref());
    let digests = mapdata_srchash::mapdata_digests(&workspace, &cfgs)
        .unwrap_or_else(|why| panic!("mapdata's source digests: {why}"));
    for input in &digests.inputs {
        println!("cargo:rerun-if-changed={}", workspace.join(input).display());
    }
    println!("cargo:rerun-if-env-changed=CARGO_ENCODED_RUSTFLAGS");
    println!("cargo:rerun-if-env-changed=RUSTFLAGS");
    // [srchash oracle] The coverage build's cfg (`src/coverage.rs`).
    println!("cargo::rustc-check-cfg=cfg(srp_coverage)");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("source_digests.rs");
    let text = format!(
        "/// The digest of every item of the crate (and the crates it uses), and the outside inputs.\n\
         pub const SRC_ALL: u128 = 0x{:032x};\n\
         /// The digest of what a grid's build and its file reach.\n\
         pub const SRC_GRID: u128 = 0x{:032x};\n\
         /// The digest of what a sight tree's build and its file reach.\n\
         pub const SRC_SIGHT: u128 = 0x{:032x};\n\
         /// [incremental grids PR 5] Each memo site's digest (`mapdata-srchash`'s `MEMO_SITES`).\n\
         pub const SITES: &[(&str, u128)] = &[{}];\n\
         /// [incremental grids] Each memo site's body fields in its key (`mapdata-srchash`'s `Digests::site_body`): None, the whole body.\n\
         pub const SITE_BODY: &[(&str, Option<&[&str]>)] = &[{}];\n\
         /// [incremental grids] The grid tables empty at every memo site (`mapdata-srchash`'s `MEMO_GRID_UNPACKED`).\n\
         pub const GRID_UNPACKED: &[&str] = &[{}];\n\
         /// Each root's items by file (`mapdata-srchash`'s report).\n\
         pub const REPORT: &str = {:?};\n",
        digests.all,
        digests.grid,
        digests.sight,
        digests.sites.iter().map(|(id, d)| format!("({id:?}, 0x{d:032x})")).collect::<Vec<_>>().join(", "),
        digests
            .site_body
            .iter()
            .map(|(id, fields)| match fields {
                Some(f) => format!("({id:?}, Some(&[{}]))", f.iter().map(|n| format!("{n:?}")).collect::<Vec<_>>().join(", ")),
                None => format!("({id:?}, None)"),
            })
            .collect::<Vec<_>>()
            .join(", "),
        mapdata_srchash::MEMO_GRID_UNPACKED.iter().map(|n| format!("{n:?}")).collect::<Vec<_>>().join(", "),
        digests.report
    );
    std::fs::write(&out, text).unwrap_or_else(|why| panic!("{}: {why}", out.display()));
}
