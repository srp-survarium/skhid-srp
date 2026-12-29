//! Compile the single in-memory adapter with the same Flex as the movie trees.
#![forbid(unsafe_code)]

use std::{env, fmt::Write, path::PathBuf, process::Command};

/// The executable calls the virtual methods with ECX and 4-byte alignment.
/// Use the arena's same generated thiscall entries. Neither the executable
/// nor the Rust compiler has to know the other's stack alignment.
fn native_entries() {
    assert_eq!(env::var("TARGET").unwrap(), "i686-pc-windows-msvc");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut text = String::from("bits 32\n%include \"rust_hook_026g.inc\"\nsection .text\n");
    let mut tables = String::from("section .rdata align=4\n");
    // (byte offset, entry, stack words). Only the methods reached by
    // the independent movies are callable. No GFx vtable is inherited.
    let mut table = |name: &str, entries: &[(usize, &str, usize)]| {
        writeln!(tables, "global _ui_{name}\n_ui_{name}:").unwrap();
        let mut next = 0;
        for &(offset, method, words) in entries {
            assert!(offset >= next && offset % 4 == 0);
            writeln!(
                text,
                "RUST_THISCALL _ui_thunk_{method}, _ui_host_{method}, {words}"
            )
            .unwrap();
            writeln!(
                tables,
                "times {} dd 0\ndd _ui_thunk_{method}",
                (offset - next) / 4
            )
            .unwrap();
            next = offset + 4;
        }
    };
    // MovieImpl 0x8BE358, its state bag 0x8BE344 and the AS3 movie
    // root 0x8FDEA0. See tools/re-kit/v026g/abi_inputs.tsv.
    table(
        "movie_methods",
        &[
            (0x2c, "viewport", 1),
            (0x34, "scale", 1),
            (0x3c, "align", 1),
            (0x58, "restart", 1),
            (0x5c, "advance", 3),
            (0x80, "alpha", 1),
            (0x88, "handle", 1),
            (0x98, "user_data", 0),
            (0xc0, "collect", 1),
        ],
    );
    table(
        "bag_methods",
        &[(0, "states", 0), (8, "assign", 2), (0xc, "acquire", 1)],
    );
    table(
        "root_methods",
        &[
            (0x98, "object", 4),
            (0x9c, "array", 1),
            (0xa0, "function", 3),
            (0xa4, "set", 3),
            (0xa8, "get", 2),
            (0xc4, "invoke", 4),
            (0xc8, "invoke_v", 4),
        ],
    );
    table(
        "value_methods",
        &[
            (4, "retain", 2),
            (8, "release", 2),
            (0x10, "get_member", 4),
            (0x14, "member", 4),
            (0x28, "count", 1),
            (0x30, "get_element", 3),
            (0x34, "element", 3),
            (0x3c, "append", 2),
        ],
    );
    let asm = out.join("native.asm");
    let obj = out.join("native.obj");
    let lib = out.join("ui_methods.lib");
    std::fs::write(&asm, text + &tables).unwrap();
    assert!(
        Command::new("nasm")
            .args(["-f", "win32", "-I../client-patches/", "-o"])
            .arg(&obj)
            .arg(asm)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new("llvm-ar")
            .arg("rcs")
            .arg(lib)
            .arg(obj)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=ui_methods");
    println!("cargo:rerun-if-changed=../client-patches/rust_hook_026g.inc");
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        native_entries();
        println!("cargo:rerun-if-env-changed=SKHID_MSVC_LIB");
        let libs = env::var("SKHID_MSVC_LIB").expect("use tools/dev for the Windows SDK");
        println!("cargo:rustc-link-search=native={libs}");
        for (profile, entry) in [
            ("vs_4_0", "vertex"),
            ("ps_4_0", "pixel"),
            ("ps_4_0", "effect"),
        ] {
            let source = PathBuf::from("bridge/composite.hlsl")
                .canonicalize()
                .unwrap();
            let target =
                PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(format!("{entry}.dxbc"));
            let status = Command::new("../shaders/fxc.sh")
                .args(["/nologo", "/T", profile, "/E", entry, "/Fo"])
                .arg(format!("Z:{}", target.display()))
                .arg(format!("Z:{}", source.display()))
                .status()
                .expect("fxc for the D3D11 compositor");
            assert!(status.success(), "failed to build UI shader {entry}");
        }
    }
    for input in [
        "bridge",
        "../shaders/fxc.sh",
        "../shaders/fxc.nix",
        "compile_bridge.py",
        "../../tools/actionscript/flash_tree.py",
        "../../tools/actionscript/swf.py",
        "../../tools/actionscript/glyphs.py",
    ] {
        println!("cargo:rerun-if-changed={input}");
    }
    println!("cargo:rerun-if-env-changed=SKHID_FLASH_TOOLS");
    let status = Command::new("python3")
        .arg("compile_bridge.py")
        .arg(env::var_os("OUT_DIR").expect("Cargo provides OUT_DIR"))
        .status()
        .expect("python3 for the movie compiler");
    assert!(status.success(), "failed to build the movie adapter");
}
